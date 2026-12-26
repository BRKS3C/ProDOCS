//! Lo que hay dentro de un ZIP: la lista de sus archivos, la búsqueda por nombre y sacar uno para
//! verlo. Solo se lee: el ZIP no se cambia.

use std::borrow::Cow;
use std::fmt;
use std::io::{self, Cursor, Read};
use std::path::PathBuf;
use std::sync::Arc;

use zip::result::ZipError;
use zip::{CompressionMethod, ZipArchive};

use crate::document::{Bytes, Document, failure_text, size_text};
use crate::search::SearchIndex;

/// Con más archivos que estos no se hace la lista: cada uno ocupa memoria.
pub const MAX_ENTRIES: usize = 100_000;

/// Lo más grande, ya descomprimido, que se saca de un ZIP. Lo que no cabe en memoria va a disco.
pub const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    entries: usize,
    entry_bytes: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            entries: MAX_ENTRIES,
            entry_bytes: MAX_ENTRY_BYTES,
        }
    }
}

/// Por qué no se puede ver la lista de un ZIP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Está cortado, roto o no es un ZIP.
    Damaged,
    TooMany,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Error::Damaged => "El ZIP está incompleto o dañado: no se puede ver su lista.",
            Error::TooMany => "El ZIP lleva demasiados archivos para hacer su lista.",
        })
    }
}

/// Por qué no se puede sacar un archivo del ZIP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryError {
    Encrypted,
    /// Comprimido de una forma que no se admite.
    Unsupported,
    /// Descomprimido ocupa esto.
    TooLarge(u64),
    /// Al descomprimirse pasa del tamaño que dice el ZIP.
    Overflows,
    Damaged,
    /// No se ha podido escribir lo sacado.
    Failed(&'static str),
}

impl fmt::Display for EntryError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EntryError::Encrypted => {
                out.write_str("Está protegido con contraseña: no se puede abrir.")
            }
            EntryError::Unsupported => {
                out.write_str("Está comprimido de una forma que no se admite: no se puede abrir.")
            }
            EntryError::TooLarge(size) => write!(
                out,
                "Descomprimido ocupa {}: es demasiado grande para abrirlo desde un ZIP.",
                size_text(*size)
            ),
            EntryError::Overflows => out.write_str(
                "Ocupa más de lo que dice el ZIP: puede ser demasiado grande y no se abre.",
            ),
            EntryError::Damaged => out.write_str("Está dañado: no se puede sacar del ZIP."),
            EntryError::Failed(why) => out.write_str(why),
        }
    }
}

/// Un archivo de dentro del ZIP.
#[derive(Debug)]
pub struct Entry {
    pub name: String,
    /// Sus carpetas, con «/» entre ellas; vacía en la raíz.
    pub folder: String,
    /// Lo que ocupa descomprimido, según el ZIP.
    pub size: u64,
    pub encrypted: bool,
    /// Sin comprimir o con *deflate*: lo único que se admite.
    supported: bool,
    /// Qué lugar ocupa en el ZIP.
    at: usize,
}

impl Entry {
    /// Lo que se dice de él bajo su nombre.
    pub fn detail(&self) -> String {
        let mut detail = if self.folder.is_empty() {
            size_text(self.size)
        } else {
            format!("{} · {}", self.folder, size_text(self.size))
        };
        if self.encrypted {
            detail.push_str(" · con contraseña");
        }
        detail
    }
}

/// Un ZIP abierto. Copiarlo no copia su contenido.
#[derive(Debug, Clone)]
pub struct Archive {
    name: String,
    bytes: Bytes,
    /// Dónde dejar lo que se saque y no quepa en memoria.
    spill_dir: PathBuf,
    /// Por carpeta y nombre.
    entries: Arc<Vec<Entry>>,
    index: Arc<SearchIndex>,
    limits: Limits,
}

impl Archive {
    pub fn open(document: &Document) -> Result<Archive, Error> {
        Archive::open_with(document, Limits::default())
    }

    fn open_with(document: &Document, limits: Limits) -> Result<Archive, Error> {
        // Antes de leer la lista, que ocupa memoria.
        if declared_entries(&document.bytes).is_some_and(|count| count > limits.entries as u64) {
            return Err(Error::TooMany);
        }
        let zip =
            ZipArchive::new(Cursor::new(document.bytes.clone())).map_err(|_| Error::Damaged)?;
        if zip.len() > limits.entries {
            return Err(Error::TooMany);
        }
        let mut entries = Vec::with_capacity(zip.len());
        for at in 0..zip.len() {
            let file = zip.by_index_data(at).map_err(|_| Error::Damaged)?;
            // Los nombres que no dicen estar en UTF-8 a menudo lo están (Android, macOS).
            let path = match std::str::from_utf8(file.name_raw()) {
                Ok(path) => Cow::Borrowed(path),
                Err(_) => file.name().map_err(|_| Error::Damaged)?,
            };
            let path = path.replace('\\', "/");
            if path.ends_with('/') {
                continue; // una carpeta
            }
            let mut parts: Vec<&str> = path
                .split('/')
                .filter(|part| !part.is_empty() && *part != ".")
                .collect();
            let Some(name) = parts.pop() else { continue };
            entries.push(Entry {
                name: name.to_owned(),
                folder: parts.join("/"),
                size: file.size(),
                encrypted: file.encrypted(),
                supported: matches!(
                    file.compression(),
                    CompressionMethod::Stored | CompressionMethod::Deflated
                ),
                at,
            });
        }
        entries
            .sort_by_cached_key(|entry| (entry.folder.to_lowercase(), entry.name.to_lowercase()));
        let mut index = SearchIndex::empty(entries.len());
        for entry in &entries {
            if entry.folder.is_empty() {
                index.push([entry.name.as_str()]);
            } else {
                index.push([format!("{}/{}", entry.folder, entry.name).as_str()]);
            }
        }
        Ok(Archive {
            name: document.name.clone(),
            bytes: document.bytes.clone(),
            spill_dir: document.spill_dir().to_owned(),
            entries: Arc::new(entries),
            index: Arc::new(index),
            limits,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Las entradas (en orden) con `query` en su nombre o en el de sus carpetas. `None` si no se
    /// busca nada: se ven todas.
    pub fn matching(&self, query: &str) -> Option<Vec<usize>> {
        self.index.matching_rows(query)
    }

    /// Qué se está viendo; `found` es cuántos quedan a la vista al buscar.
    pub fn summary(&self, found: Option<usize>) -> String {
        let total = self.entries.len();
        let files = if total == 1 { "archivo" } else { "archivos" };
        match found {
            Some(found) => format!("ZIP · {found} de {total} {files} · Solo lectura"),
            None => {
                let size = self
                    .entries
                    .iter()
                    .fold(0_u64, |sum, entry| sum.saturating_add(entry.size));
                format!("ZIP · {total} {files} · {} · Solo lectura", size_text(size))
            }
        }
    }

    pub fn description(&self) -> String {
        self.summary(None)
    }

    /// Lo que se avisa encima de la lista.
    pub fn notice(&self) -> Option<&'static str> {
        (!self.entries.is_empty() && self.entries.iter().all(|entry| entry.encrypted)).then_some(
            "Está protegido con contraseña: se ven los nombres, pero no se pueden abrir.",
        )
    }

    /// Lo que se sabe sin descomprimir de que la entrada `row` no se puede sacar.
    pub fn check(&self, row: usize) -> Result<(), EntryError> {
        let entry = self.entries.get(row).ok_or(EntryError::Damaged)?;
        if entry.encrypted {
            Err(EntryError::Encrypted)
        } else if !entry.supported {
            Err(EntryError::Unsupported)
        } else if entry.size > self.limits.entry_bytes {
            Err(EntryError::TooLarge(entry.size))
        } else {
            Ok(())
        }
    }

    /// Saca la entrada `row`, con su nombre. Puede tardar: lo grande va a disco.
    pub fn read(&self, row: usize) -> Result<Document, EntryError> {
        self.check(row)?;
        let entry = &self.entries[row];
        let mut zip =
            ZipArchive::new(Cursor::new(self.bytes.clone())).map_err(|_| EntryError::Damaged)?;
        let file = zip.by_index(entry.at).map_err(|error| match error {
            ZipError::UnsupportedArchive(_) => EntryError::Unsupported,
            _ => EntryError::Damaged,
        })?;
        // Quien descomprime falla en cuanto sale más de lo que dice el ZIP, así que no se pasa
        // del límite; `take` lo vuelve a asegurar.
        let source = file.take(self.limits.entry_bytes + 1);
        Document::read(entry.name.clone(), source, &self.spill_dir).map_err(unreadable)
    }
}

/// Por qué no ha salido entero.
fn unreadable(error: io::Error) -> EntryError {
    match error.kind() {
        // Así lo dice quien descomprime; si cambia, lo avisa el test de la entrada que miente.
        io::ErrorKind::InvalidData if error.to_string().contains("declared uncompressed size") => {
            EntryError::Overflows
        }
        io::ErrorKind::InvalidData
        | io::ErrorKind::InvalidInput
        | io::ErrorKind::UnexpectedEof
        | io::ErrorKind::Other => EntryError::Damaged,
        _ => EntryError::Failed(failure_text(&error)),
    }
}

/// Si el nombre o el tipo dicen que es un ZIP.
pub fn suggested(name: &str, mime: Option<&str>) -> bool {
    let by_name = name
        .rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("zip"));
    by_name
        || mime.is_some_and(|mime| {
            let mime = mime.split(';').next().unwrap_or_default().trim();
            [
                "application/zip",
                "application/x-zip",
                "application/x-zip-compressed",
            ]
            .iter()
            .any(|known| mime.eq_ignore_ascii_case(known))
        })
}

/// Cuántos archivos dice llevar el final del ZIP, si se encuentra.
fn declared_entries(bytes: &[u8]) -> Option<u64> {
    let last = |from: usize, to: usize, mark: &[u8]| {
        bytes[from..to]
            .windows(mark.len())
            .rposition(|window| window == mark)
            .map(|at| from + at)
    };
    // El final son 22 bytes más un comentario de hasta 65.535.
    let from = bytes.len().saturating_sub(22 + 0xFFFF);
    let end = last(from, bytes.len(), b"PK\x05\x06")?;
    let count = u16::from_le_bytes(bytes.get(end + 10..end + 12)?.try_into().ok()?);
    if count != 0xFFFF {
        return Some(count.into());
    }
    // Con más, lo dice el registro de 64 bits, que va antes de su localizador.
    let Some(locator) = end
        .checked_sub(20)
        .filter(|&at| bytes[at..].starts_with(b"PK\x06\x07"))
    else {
        return Some(count.into());
    };
    let record = last(locator.saturating_sub(0x1_0000), locator, b"PK\x06\x06")?;
    let total = bytes.get(record + 32..record + 40)?.try_into().ok()?;
    Some(u64::from_le_bytes(total))
}

#[cfg(test)]
mod tests;

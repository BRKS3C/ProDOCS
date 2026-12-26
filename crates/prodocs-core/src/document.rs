//! Un archivo abierto: su nombre y sus bytes, tal como son.

use std::fs::File;
use std::io::{self, Read, Write};
use std::ops::{Deref, Range};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Hasta este tamaño, el archivo se guarda en memoria.
pub const MEMORY_LIMIT: usize = 16 * 1024 * 1024;

/// Los bytes de un archivo abierto. Copiarlos no copia el contenido: se comparte hasta que se
/// edita.
#[derive(Debug, Clone)]
pub enum Bytes {
    InMemory(Arc<Vec<u8>>),
    /// Copia privada en disco, mapeada: un archivo grande no ocupa la memoria de la app.
    Mapped(Arc<memmap2::Mmap>),
}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Bytes::InMemory(bytes) => bytes,
            Bytes::Mapped(map) => map,
        }
    }
}

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

#[derive(Debug)]
pub struct Document {
    pub name: String,
    pub bytes: Bytes,
    /// El tipo que dice quien lo entrega (`text/csv`…), si lo dice.
    pub mime: Option<String>,
    /// Dónde dejar lo que no quepa en memoria, y a partir de cuánto.
    spill_dir: PathBuf,
    limit: usize,
}

impl Document {
    /// Lee `source` hasta el final. Lo que pase de [`MEMORY_LIMIT`] se copia a un archivo sin
    /// nombre en `spill_dir`, que desaparece al soltar el documento o al morir el proceso.
    pub fn read(name: String, source: impl Read, spill_dir: &Path) -> io::Result<Document> {
        Self::read_with_limit(name, source, spill_dir, MEMORY_LIMIT)
    }

    fn read_with_limit(
        name: String,
        mut source: impl Read,
        spill_dir: &Path,
        limit: usize,
    ) -> io::Result<Document> {
        // Un byte más que el límite basta para saber si cabe.
        let mut start = Vec::new();
        source
            .by_ref()
            .take(limit as u64 + 1)
            .read_to_end(&mut start)?;
        let bytes = if start.len() <= limit {
            start.shrink_to_fit();
            Bytes::InMemory(Arc::new(start))
        } else {
            let mut copy = tempfile::tempfile_in(spill_dir)?;
            copy.write_all(&start)?;
            drop(start);
            io::copy(&mut source, &mut copy)?;
            map(&copy)?
        };
        Ok(Document {
            name,
            bytes,
            mime: None,
            spill_dir: spill_dir.to_owned(),
            limit,
        })
    }

    /// Dónde se deja lo que no cabe en memoria.
    pub(crate) fn spill_dir(&self) -> &Path {
        &self.spill_dir
    }

    /// Cambia los bytes de `range` por `with`. Si falla, se quedan como estaban.
    pub fn replace(&mut self, range: Range<usize>, with: &[u8]) -> io::Result<()> {
        let length = self.bytes.len() - range.len() + with.len();
        if length > self.limit {
            let mut copy = tempfile::tempfile_in(&self.spill_dir)?;
            for part in [&self.bytes[..range.start], with, &self.bytes[range.end..]] {
                copy.write_all(part)?;
            }
            self.bytes = map(&copy)?;
            return Ok(());
        }
        match &mut self.bytes {
            Bytes::InMemory(bytes) => {
                Arc::make_mut(bytes).splice(range, with.iter().copied());
            }
            Bytes::Mapped(old) => {
                let bytes = [&old[..range.start], with, &old[range.end..]].concat();
                self.bytes = Bytes::InMemory(Arc::new(bytes));
            }
        }
        Ok(())
    }
}

fn map(copy: &File) -> io::Result<Bytes> {
    // SAFETY: la copia no tiene nombre y solo la tiene este proceso, así que nadie puede
    // cambiarla ni recortarla mientras está mapeada. Al editar se hace otra copia.
    let map = unsafe { memmap2::Mmap::map(copy)? };
    Ok(Bytes::Mapped(Arc::new(map)))
}

/// Por qué no se ha abierto un archivo, sin palabras técnicas.
pub fn failure_text(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::PermissionDenied => "No hay permiso para leerlo.",
        io::ErrorKind::NotFound => "El archivo ya no está.",
        // Quien lo guarda dice tenerlo, pero no lo da (en la nube y sin poder descargarlo).
        io::ErrorKind::NotConnected => {
            "La app que lo guarda no lo ha entregado. Comprueba que se abre en ella."
        }
        io::ErrorKind::StorageFull => "No queda espacio en el móvil para abrirlo.",
        _ => "No se ha podido leer.",
    }
}

/// Por qué no se ha guardado, sin palabras técnicas.
pub fn save_failure_text(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::PermissionDenied => "No hay permiso para cambiarlo.",
        io::ErrorKind::NotFound => "El archivo ya no está.",
        io::ErrorKind::StorageFull => "No queda espacio en el móvil.",
        _ => "No se ha podido escribir.",
    }
}

/// El nombre con el que se muestra un archivo: el que da quien lo entrega o, si no da ninguno,
/// el último tramo de su dirección.
pub fn display_name(given: Option<&str>, last_segment: Option<&str>) -> String {
    given
        .filter(|name| !name.trim().is_empty())
        // Un tramo como `primary:Download/notas.txt` lleva delante la carpeta.
        .or_else(|| last_segment.and_then(|segment| segment.rsplit(['/', ':']).next()))
        .filter(|name| !name.trim().is_empty())
        .unwrap_or("Sin nombre")
        .to_owned()
}

/// Un tamaño para leer, en unidades de mil como el explorador de Android: `1,5 MB`.
pub fn size_text(bytes: u64) -> String {
    if bytes == 1 {
        return "1 byte".into();
    }
    if bytes < 1_000 {
        return format!("{bytes} bytes");
    }
    let tenths = |unit: u64| bytes.saturating_add(unit / 20) / (unit / 10);
    // Si al redondear llega a 1000,0, se pasa a la unidad siguiente.
    let (value, name) = [(1_000, "kB"), (1_000_000, "MB")]
        .into_iter()
        .map(|(unit, name)| (tenths(unit), name))
        .find(|&(value, _)| value < 10_000)
        .unwrap_or_else(|| (tenths(1_000_000_000), "GB"));
    format!("{},{} {name}", value / 10, value % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Pasa con archivos en la nube que la app que los guarda no consigue descargar.
    #[test]
    fn a_file_the_other_app_does_not_hand_over_is_not_said_to_be_gone() {
        let text = failure_text(&io::ErrorKind::NotConnected.into());
        assert!(text.contains("no lo ha entregado"), "{text}");
        assert_ne!(text, failure_text(&io::ErrorKind::NotFound.into()));
    }

    /// Bytes de todo tipo: marca de orden, ceros, finales de línea de Windows y no UTF-8.
    fn awkward_bytes(length: usize) -> Vec<u8> {
        let start = b"\xEF\xBB\xBFa\r\n\0\xFF\xFE";
        (0..length)
            .map(|at| start.get(at).copied().unwrap_or((at % 251) as u8))
            .collect()
    }

    fn files_in(dir: &Path) -> usize {
        std::fs::read_dir(dir).unwrap().count()
    }

    #[test]
    fn a_small_file_arrives_with_its_name_and_its_exact_bytes() {
        let spill = tempfile::tempdir().unwrap();
        let bytes = awkward_bytes(1000);
        let document =
            Document::read("Año señalado (v2).txt".into(), &bytes[..], spill.path()).unwrap();
        assert_eq!(document.name, "Año señalado (v2).txt");
        assert_eq!(&*document.bytes, &bytes[..]);
        assert!(matches!(document.bytes, Bytes::InMemory(_)));
    }

    #[test]
    fn an_empty_file_opens_too() {
        let spill = tempfile::tempdir().unwrap();
        let document = Document::read("vacío".into(), io::empty(), spill.path()).unwrap();
        assert!(document.bytes.is_empty());
    }

    #[test]
    fn a_file_over_the_limit_goes_to_disk_with_the_same_bytes_and_leaves_nothing_behind() {
        let spill = tempfile::tempdir().unwrap();
        for length in [101, 100_000] {
            let bytes = awkward_bytes(length);
            let document =
                Document::read_with_limit("grande".into(), &bytes[..], spill.path(), 100).unwrap();
            assert!(matches!(document.bytes, Bytes::Mapped(_)), "{length}");
            assert_eq!(&*document.bytes, &bytes[..], "{length}");
            drop(document);
            assert_eq!(files_in(spill.path()), 0, "{length}");
        }
    }

    #[test]
    fn a_file_right_at_the_limit_stays_in_memory() {
        let spill = tempfile::tempdir().unwrap();
        let bytes = awkward_bytes(100);
        let document =
            Document::read_with_limit("justo".into(), &bytes[..], spill.path(), 100).unwrap();
        assert!(matches!(document.bytes, Bytes::InMemory(_)));
        assert_eq!(&*document.bytes, &bytes[..]);
    }

    #[test]
    fn replacing_bytes_works_in_memory_and_on_disk_and_across_the_limit() {
        let spill = tempfile::tempdir().unwrap();
        let start = awkward_bytes(90);
        let mut document =
            Document::read_with_limit("x".into(), &start[..], spill.path(), 100).unwrap();
        let mut expected = start.clone();
        // Crece hasta pasar el límite, se cambia en disco y vuelve a caber.
        for (range, with) in [
            (10..20, &b"corto"[..]),
            (0..0, &[9; 40]),
            (50..60, b"otra cosa"),
            (0..80, b""),
        ] {
            let before = document.bytes.clone();
            let old = before.to_vec();
            expected.splice(range.clone(), with.iter().copied());
            document.replace(range, with).unwrap();
            assert_eq!(&*document.bytes, &expected[..]);
            assert_eq!(
                matches!(document.bytes, Bytes::Mapped(_)),
                expected.len() > 100
            );
            assert_eq!(&*before, &old[..], "la copia de antes no cambia");
        }
        assert_eq!(files_in(spill.path()), 0);
    }

    /// Como una tubería de otra app: entrega poco cada vez y a veces hay que reintentar.
    struct Trickle<'a> {
        left: &'a [u8],
        interrupt: bool,
    }

    impl Read for Trickle<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.interrupt = !self.interrupt;
            if self.interrupt {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let count = self.left.len().min(buffer.len()).min(7);
            buffer[..count].copy_from_slice(&self.left[..count]);
            self.left = &self.left[count..];
            Ok(count)
        }
    }

    #[test]
    fn a_source_that_delivers_little_by_little_is_read_whole() {
        let spill = tempfile::tempdir().unwrap();
        let bytes = awkward_bytes(500);
        for limit in [100, 1000] {
            let source = Trickle {
                left: &bytes,
                interrupt: false,
            };
            let document =
                Document::read_with_limit("tubería".into(), source, spill.path(), limit).unwrap();
            assert_eq!(&*document.bytes, &bytes[..], "{limit}");
        }
    }

    /// Falla después de entregar `left` bytes, como un archivo que deja de estar disponible.
    struct Broken {
        left: usize,
    }

    impl Read for Broken {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.left == 0 {
                return Err(io::Error::other("se ha cortado"));
            }
            let count = self.left.min(buffer.len());
            buffer[..count].fill(7);
            self.left -= count;
            Ok(count)
        }
    }

    #[test]
    fn a_source_that_fails_gives_an_error_and_not_half_a_file() {
        let spill = tempfile::tempdir().unwrap();
        for left in [50, 5000] {
            let result =
                Document::read_with_limit("roto".into(), Broken { left }, spill.path(), 100);
            assert!(result.is_err(), "{left}");
            assert_eq!(files_in(spill.path()), 0, "{left}");
        }
    }

    #[test]
    fn the_name_is_the_given_one_or_else_the_end_of_the_address() {
        assert_eq!(display_name(Some("notas.txt"), Some("1234")), "notas.txt");
        assert_eq!(display_name(None, Some("informe.pdf")), "informe.pdf");
        assert_eq!(display_name(Some("  "), Some("informe.pdf")), "informe.pdf");
        assert_eq!(display_name(None, Some("")), "Sin nombre");
        assert_eq!(display_name(None, None), "Sin nombre");
        assert_eq!(
            display_name(None, Some("primary:Download/año.csv")),
            "año.csv"
        );
    }

    #[test]
    fn a_failure_is_explained_without_technical_words() {
        for (kind, text) in [
            (
                io::ErrorKind::PermissionDenied,
                "No hay permiso para leerlo.",
            ),
            (io::ErrorKind::NotFound, "El archivo ya no está."),
            (
                io::ErrorKind::StorageFull,
                "No queda espacio en el móvil para abrirlo.",
            ),
            (io::ErrorKind::Other, "No se ha podido leer."),
        ] {
            assert_eq!(
                failure_text(&io::Error::new(kind, "EIO (os error 5)")),
                text
            );
        }
    }

    #[test]
    fn a_failure_to_save_is_explained_without_technical_words() {
        for (kind, text) in [
            (
                io::ErrorKind::PermissionDenied,
                "No hay permiso para cambiarlo.",
            ),
            (io::ErrorKind::NotFound, "El archivo ya no está."),
            (io::ErrorKind::StorageFull, "No queda espacio en el móvil."),
            (io::ErrorKind::Other, "No se ha podido escribir."),
        ] {
            assert_eq!(
                save_failure_text(&io::Error::new(kind, "EIO (os error 5)")),
                text
            );
        }
    }

    #[test]
    fn sizes_are_written_as_in_spanish() {
        for (bytes, text) in [
            (0, "0 bytes"),
            (1, "1 byte"),
            (999, "999 bytes"),
            (1_000, "1,0 kB"),
            (1_234, "1,2 kB"),
            (999_949, "999,9 kB"),
            (999_950, "1,0 MB"),
            (52_428_800, "52,4 MB"),
            (2_000_000_000, "2,0 GB"),
            (5_300_000_000_000, "5300,0 GB"),
        ] {
            assert_eq!(size_text(bytes), text, "{bytes}");
        }
    }
}

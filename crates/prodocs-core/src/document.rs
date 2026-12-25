//! Un archivo abierto: su nombre y sus bytes, tal como son.

use std::io::{self, Read, Write};
use std::ops::Deref;
use std::path::Path;

/// Hasta este tamaño, el archivo se guarda en memoria.
pub const MEMORY_LIMIT: usize = 16 * 1024 * 1024;

/// Los bytes de un archivo abierto.
#[derive(Debug)]
pub enum Bytes {
    InMemory(Vec<u8>),
    /// Copia privada en disco, mapeada: un archivo grande no ocupa la memoria de la app.
    Mapped(memmap2::Mmap),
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

#[derive(Debug)]
pub struct Document {
    pub name: String,
    pub bytes: Bytes,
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
        if start.len() <= limit {
            start.shrink_to_fit();
            return Ok(Document {
                name,
                bytes: Bytes::InMemory(start),
            });
        }
        let mut copy = tempfile::tempfile_in(spill_dir)?;
        copy.write_all(&start)?;
        drop(start);
        io::copy(&mut source, &mut copy)?;
        // SAFETY: la copia no tiene nombre y solo la tiene este proceso, así que nadie puede
        // cambiarla ni recortarla mientras está mapeada.
        let map = unsafe { memmap2::Mmap::map(&copy)? };
        Ok(Document {
            name,
            bytes: Bytes::Mapped(map),
        })
    }
}

impl Document {
    /// Lo que dice la pantalla del archivo mientras la app no sepa enseñar su contenido.
    pub fn summary(&self) -> String {
        format!(
            "{}. Todavía no se puede ver el contenido.",
            size_text(self.bytes.len() as u64)
        )
    }
}

/// Por qué no se ha abierto un archivo, sin palabras técnicas.
pub fn failure_text(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::PermissionDenied => "No hay permiso para leerlo.",
        io::ErrorKind::NotFound => "El archivo ya no está.",
        io::ErrorKind::StorageFull => "No queda espacio en el móvil para abrirlo.",
        _ => "No se ha podido leer.",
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
    fn the_summary_says_the_size_and_that_the_content_cannot_be_seen_yet() {
        let spill = tempfile::tempdir().unwrap();
        let bytes = awkward_bytes(1_234);
        let document = Document::read("notas".into(), &bytes[..], spill.path()).unwrap();
        assert_eq!(
            document.summary(),
            "1,2 kB. Todavía no se puede ver el contenido."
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

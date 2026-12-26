//! Los archivos a los que se llega por su ruta: los que se encuentran al buscar en el teléfono.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use crate::document::Document;

/// Lee el archivo de `path`. Puede tardar: no se llama en el hilo de la interfaz.
pub fn read(path: &Path, spill_dir: &Path) -> io::Result<Document> {
    let name = path
        .file_name()
        .ok_or(io::ErrorKind::NotFound)?
        .to_string_lossy()
        .into_owned();
    Document::read(name, File::open(path)?, spill_dir)
}

/// Si el archivo está y se puede escribir en él. No lo cambia.
pub fn can_write(path: &Path) -> bool {
    OpenOptions::new().write(true).open(path).is_ok()
}

/// Sustituye todo el contenido del archivo de `path`. Si ya no está, no lo vuelve a crear.
pub fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).truncate(true).open(path)?;
    file.write_all(content)?;
    // Que un disco lleno se sepa ahora.
    file.sync_data()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;

    use super::*;

    fn folder() -> tempfile::TempDir {
        tempfile::tempdir().expect("carpeta temporal")
    }

    #[test]
    fn reads_the_file_with_its_name() {
        let folder = folder();
        let path = folder.path().join("Año señalado.csv");
        fs::write(&path, b"a;b\r\n").expect("se escribe");
        let document = read(&path, folder.path()).expect("se lee");
        assert_eq!(document.name, "Año señalado.csv");
        assert_eq!(&document.bytes[..], b"a;b\r\n");
        assert_eq!(document.mime, None, "lo dirá el nombre");
    }

    #[test]
    fn a_file_that_is_gone_is_not_found() {
        let folder = folder();
        let error = read(&folder.path().join("no"), folder.path()).expect_err("no está");
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn writing_replaces_the_whole_content() {
        let folder = folder();
        let path = folder.path().join("a.txt");
        fs::write(&path, b"un texto bastante largo").expect("se escribe");
        write(&path, b"corto").expect("se guarda");
        assert_eq!(fs::read(&path).expect("se lee"), b"corto");
    }

    #[test]
    fn writing_does_not_bring_back_a_file_that_is_gone() {
        let folder = folder();
        let path = folder.path().join("borrado.txt");
        let error = write(&path, b"x").expect_err("ya no está");
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(!path.exists());
    }

    #[test]
    fn only_what_can_be_opened_for_writing_is_writable() {
        let folder = folder();
        let path = folder.path().join("a.txt");
        assert!(!can_write(&path), "no existe");
        assert!(!path.exists(), "preguntarlo no lo crea");
        fs::write(&path, b"igual").expect("se escribe");
        assert!(can_write(&path));
        assert_eq!(fs::read(&path).expect("se lee"), b"igual", "sin tocarlo");

        let mut permissions = fs::metadata(&path).expect("datos").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions.clone()).expect("solo lectura");
        assert!(!can_write(&path));
        // Para que la carpeta temporal se pueda borrar.
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&path, permissions).expect("se restaura");
    }
}

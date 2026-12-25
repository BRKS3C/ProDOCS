//! Qué se enseña de un archivo, mirando lo que lleva dentro y no su nombre: un libro de Excel
//! como hoja de cálculo y lo demás, como texto o en hexadecimal.

use crate::book::Book;
use crate::document::Document;
use crate::view::View;
use crate::xlsx::{self, Workbook};

pub enum Content {
    /// Texto o binario, fila a fila.
    Rows(View),
    Book(Book),
}

impl From<View> for Content {
    fn from(view: View) -> Content {
        Content::Rows(view)
    }
}

/// Prepara el documento para una pantalla de `width` caracteres de ancho. Un libro que no se
/// puede leer se enseña como lo que es, sus bytes, diciendo por qué.
pub fn prepare(document: Document, width: usize) -> Content {
    let why = match workbook(&document.bytes) {
        Found::Book(workbook) => {
            let size = document.bytes.len() as u64;
            let book = Book::new(document.name.clone(), size, workbook);
            return Content::Book(book.with_document(document));
        }
        Found::Broken(why) => Some(why),
        Found::Nothing => None,
    };
    let mut view = View::new(document, width);
    if let Some(why) = why {
        view.set_notice(why);
    }
    Content::Rows(view)
}

enum Found {
    Book(Workbook),
    /// Era un libro, pero no se puede leer.
    Broken(String),
    /// No es un libro.
    Nothing,
}

/// Así empiezan un ZIP con algo dentro y los archivos de Office antiguos.
const ZIP: &[u8] = b"PK\x03\x04";
const OLD_OFFICE: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

fn workbook(bytes: &[u8]) -> Found {
    if bytes.starts_with(ZIP) {
        return match xlsx::read(bytes) {
            Ok(workbook) => Found::Book(workbook),
            // Los nombres de las partes van sin comprimir: se ven aunque el ZIP esté cortado.
            Err(error)
                if error != xlsx::Error::NotWorkbook
                    && (contains(bytes, b"xl/workbook") || contains(bytes, b"xl/worksheets/")) =>
            {
                Found::Broken(match error {
                    // Lleva un libro dentro, pero no el final del ZIP.
                    xlsx::Error::NotZip => "El libro está incompleto: no se puede abrir.".into(),
                    other => other.to_string(),
                })
            }
            Err(_) => Found::Nothing,
        };
    }
    if bytes.starts_with(OLD_OFFICE) {
        // El envoltorio también lo usan Word, PowerPoint y otros: lo dice lo que lleva dentro.
        if has_entry(bytes, "EncryptedPackage") {
            return Found::Broken(
                "Está protegido con contraseña: todavía no se puede abrir.".into(),
            );
        }
        if has_entry(bytes, "Workbook") || has_entry(bytes, "Book\0") {
            return Found::Broken(
                "Es un Excel antiguo (.xls): todavía no se puede abrir como hoja de cálculo."
                    .into(),
            );
        }
    }
    Found::Nothing
}

fn contains(bytes: &[u8], wanted: &[u8]) -> bool {
    bytes.windows(wanted.len()).any(|window| window == wanted)
}

/// Si el directorio de un archivo de Office antiguo nombra `entry`, que va en UTF-16.
fn has_entry(bytes: &[u8], entry: &str) -> bool {
    let wanted: Vec<u8> = entry.encode_utf16().flat_map(u16::to_le_bytes).collect();
    contains(bytes, &wanted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xlsx::testing::{book_of, zip_of};

    fn prepared(name: &str, bytes: &[u8]) -> Content {
        let document = Document::read(name.into(), bytes, &std::env::temp_dir()).unwrap();
        prepare(document, 48)
    }

    /// El aviso de un archivo que se enseña fila a fila.
    fn notice(bytes: &[u8]) -> Option<String> {
        match prepared("x", bytes) {
            Content::Rows(view) => view.notice().map(str::to_owned),
            Content::Book(_) => panic!("es un libro"),
        }
    }

    fn old_office(entry: &str) -> Vec<u8> {
        let mut bytes = OLD_OFFICE.to_vec();
        bytes.resize(512, 0);
        bytes.extend(entry.encode_utf16().flat_map(u16::to_le_bytes));
        bytes.resize(1024, 0);
        bytes
    }

    #[test]
    fn un_libro_se_reconoce_se_llame_como_se_llame() {
        let bytes = book_of(&[("Uno", "", "")]);
        for name in ["libro.xlsx", "libro.txt", "libro"] {
            assert!(matches!(prepared(name, &bytes), Content::Book(_)), "{name}");
        }
        assert!(matches!(prepared("libro.xlsx", b"texto"), Content::Rows(_)));
    }

    #[test]
    fn un_zip_cualquiera_no_tiene_aviso() {
        assert_eq!(notice(&zip_of(&[("notas.txt", "hola")])), None);
        // Ni siquiera cortado.
        let zip = zip_of(&[("notas.txt", &"hola ".repeat(200))]);
        assert_eq!(notice(&zip[..zip.len() / 2]), None);
    }

    #[test]
    fn un_libro_cortado_dice_que_esta_incompleto() {
        let bytes = book_of(&[("Uno", "", "")]);
        let why = notice(&bytes[..bytes.len() - 30]).expect("un aviso");
        assert!(why.contains("incompleto"), "{why}");
    }

    #[test]
    fn los_de_office_antiguo_solo_avisan_si_son_de_excel_o_van_cifrados() {
        for (entry, why) in [
            ("Workbook", "Excel antiguo"),
            ("Book\0", "Excel antiguo"),
            ("EncryptedPackage", "contraseña"),
        ] {
            let notice = notice(&old_office(entry)).expect("un aviso");
            assert!(notice.contains(why), "{notice}");
        }
        assert_eq!(notice(&old_office("WordDocument")), None);
        assert_eq!(notice(&old_office("PowerPoint Document")), None);
    }
}

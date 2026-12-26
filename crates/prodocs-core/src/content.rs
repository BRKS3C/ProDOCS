//! Qué se enseña de un archivo, mirando lo que lleva dentro: un libro de Excel como hoja de
//! cálculo, un documento de Word con su formato, un PDF por sus páginas, una imagen como imagen
//! y lo demás, como texto o en hexadecimal. Un CSV, un TSV, un Markdown o un ZIP necesitan además
//! que el nombre o el tipo lo sugieran: los tres primeros son por dentro un texto como otro, y un
//! ZIP que dice ser otra cosa se ve como bytes.

use crate::archive::{self, Archive};
use crate::book::Book;
use crate::csv::{self, CsvTable};
use crate::document::Document;
use crate::docx;
use crate::markdown;
use crate::pdf::{self, PdfFile, Sniff};
use crate::picture;
use crate::rich::{RichDoc, RichFile};
use crate::view::View;
use crate::xlsx::{self, Workbook, XlsError};

pub enum Content {
    /// Texto o binario, fila a fila. Una imagen va aquí también, con la imagen dentro.
    Rows(View),
    Book(Book),
    Pdf(PdfFile),
    /// Un documento con formato, de solo lectura.
    Rich(RichFile),
    /// La lista de lo que lleva un ZIP, de solo lectura.
    Archive(Archive),
}

impl From<View> for Content {
    fn from(view: View) -> Content {
        Content::Rows(view)
    }
}

/// Prepara el documento para una pantalla de `width` caracteres de ancho. Un libro, un documento,
/// un PDF, un ZIP o una tabla que no se pueden leer se enseñan como lo que son, sus bytes,
/// diciendo por qué.
pub fn prepare(document: Document, width: usize) -> Content {
    if let Some(format) = picture::sniff(&document.bytes) {
        return pictured(document, width, format);
    }
    let zip = archive::suggested(&document.name, document.mime.as_deref());
    let sniffed = pdf::sniff(&document.bytes);
    // Un ZIP con un PDF sin comprimir al principio lleva su marca: sigue siendo un ZIP.
    if sniffed != Sniff::Other && !(zip && document.bytes.starts_with(ZIP)) {
        match PdfFile::open(document.name.clone(), document.bytes.clone()) {
            Ok(file) => return Content::Pdf(file),
            Err(error) if sniffed == Sniff::Pdf => {
                return rows(document, width, Some(error.notice().to_owned()));
            }
            // La marca venía en medio de otra cosa: no era un PDF.
            Err(_) => {}
        }
    }
    let found = match word(&document.bytes) {
        Found::Nothing => workbook(&document.bytes),
        found => found,
    };
    let mut why = match found {
        Found::Rich(doc) => {
            let size = document.bytes.len() as u64;
            return Content::Rich(RichFile::new(document.name, size, "Word", doc));
        }
        Found::Book(workbook) => {
            let size = document.bytes.len() as u64;
            // Sin los bytes, un libro solo se puede ver: es lo que pasa con un `.xls`.
            let legacy = workbook.legacy();
            let book = Book::new(document.name.clone(), size, workbook);
            return Content::Book(match legacy {
                true => book,
                false => book.with_document(document),
            });
        }
        // En lo que dice ser un ZIP, el fallo que cuenta es el del ZIP.
        Found::Broken(why) if !zip => Some(why),
        Found::Broken(_) | Found::Nothing => None,
    };
    if zip {
        match Archive::open(&document) {
            Ok(archive) => return Content::Archive(archive),
            // Lo que ni empieza como un ZIP no es un ZIP roto: es otra cosa.
            Err(error) if error != archive::Error::Damaged || document.bytes.starts_with(b"PK") => {
                why = Some(error.to_string());
            }
            Err(_) => {}
        }
    }
    if why.is_none() && markdown::suggested(&document.name, document.mime.as_deref()) {
        return formatted(document, width);
    }
    if why.is_none()
        && let Some(hint) = csv::hint(&document.name, document.mime.as_deref())
    {
        match CsvTable::open(document.bytes.clone(), hint) {
            Ok(table) => {
                let book = Book::from_table(document.name.clone(), table);
                return Content::Book(book.with_document(document));
            }
            Err(error) => why = error.notice().map(str::to_owned),
        }
    }
    rows(document, width, why)
}

fn rows(document: Document, width: usize, why: Option<String>) -> Content {
    let mut view = View::new(document, width);
    if let Some(why) = why {
        view.set_notice(why);
    }
    Content::Rows(view)
}

/// Una imagen: se ve ella y, si no se puede, sus bytes diciendo por qué.
fn pictured(document: Document, width: usize, format: picture::Format) -> Content {
    let read = picture::read(&document.bytes, format);
    let mut view = View::new(document, width);
    match read {
        Ok(picture) => view.set_picture(picture),
        Err(error) => view.set_notice(error.notice()),
    }
    Content::Rows(view)
}

/// Un Markdown: con formato si es un texto y no es demasiado grande.
fn formatted(document: Document, width: usize) -> Content {
    let size = document.bytes.len();
    let mut view = View::new(document, width);
    if !view.is_text() {
        return Content::Rows(view);
    }
    if size > markdown::MAX_BYTES {
        view.set_notice("Es demasiado grande para verlo con formato: se ve como texto.".to_owned());
        return Content::Rows(view);
    }
    let doc = markdown::read(&view.text().unwrap_or_default());
    view.set_formatted(doc);
    Content::Rows(view)
}

enum Found {
    Book(Workbook),
    Rich(RichDoc),
    /// Era un libro o un documento, pero no se puede leer.
    Broken(String),
    /// No es ni un libro ni un documento.
    Nothing,
}

/// Así empiezan un ZIP con algo dentro y los archivos de Office antiguos.
const ZIP: &[u8] = b"PK\x03\x04";
const OLD_OFFICE: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// Un documento de Word es un ZIP, como un libro.
fn word(bytes: &[u8]) -> Found {
    if !bytes.starts_with(ZIP) {
        return Found::Nothing;
    }
    match docx::read(bytes) {
        Ok(doc) => Found::Rich(doc),
        // Los nombres de las partes van sin comprimir: se ven aunque el ZIP esté cortado.
        Err(error) if error != docx::Error::NotDocument && contains(bytes, b"word/document") => {
            Found::Broken(error.to_string())
        }
        Err(_) => Found::Nothing,
    }
}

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
        return old_office(bytes);
    }
    Found::Nothing
}

/// Así empieza un libro de Excel 97 o posterior, con o sin el directorio que lo nombra.
const BIFF8_START: &[u8] = &[0x09, 0x08, 0x10, 0x00, 0x00, 0x06, 0x05, 0x00];

/// El envoltorio antiguo también lo usan Word, PowerPoint y otros: lo dice lo que lleva dentro.
fn old_office(bytes: &[u8]) -> Found {
    match xlsx::read_xls(bytes) {
        Ok(workbook) => Found::Book(workbook),
        Err(XlsError::NotWorkbook) => Found::Nothing,
        // Si no se puede abrir, se mira qué nombra lo que haya quedado.
        Err(XlsError::NotCompound) => {
            if has_entry(bytes, "EncryptedPackage") {
                Found::Broken(XlsError::Protected.to_string())
            } else if has_entry(bytes, "Workbook")
                || has_entry(bytes, "Book\0")
                || contains(bytes, BIFF8_START)
            {
                Found::Broken(XlsError::Damaged.to_string())
            } else {
                Found::Nothing
            }
        }
        Err(error) => Found::Broken(error.to_string()),
    }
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
    use crate::docx::testing::docx;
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
            Content::Pdf(_) => panic!("es un PDF"),
            Content::Rich(_) => panic!("es un documento"),
            Content::Archive(_) => panic!("es un ZIP"),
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

    fn delivered(name: &str, mime: &str, bytes: &[u8]) -> Content {
        let mut document = Document::read(name.into(), bytes, &std::env::temp_dir()).unwrap();
        document.mime = Some(mime.into());
        prepare(document, 48)
    }

    fn is_table(content: &Content) -> bool {
        matches!(content, Content::Book(book) if book.is_table())
    }

    #[test]
    fn un_csv_lo_sugiere_el_nombre_o_el_tipo_y_lo_confirma_el_contenido() {
        const TABLE: &[u8] = b"a;b\n1;2\n";
        for name in ["datos.csv", "DATOS.CSV", "datos.tsv"] {
            assert!(is_table(&prepared(name, TABLE)), "{name}");
        }
        assert!(is_table(&delivered("sin nombre", "text/csv", TABLE)));
        for name in ["datos.txt", "datos", "datos.log"] {
            assert!(matches!(prepared(name, TABLE), Content::Rows(_)), "{name}");
        }
        assert!(matches!(
            delivered("notas", "text/plain", TABLE),
            Content::Rows(_)
        ));
    }

    #[test]
    fn un_csv_que_no_es_una_tabla_se_ve_como_texto_y_lo_dice() {
        for (bytes, part) in [
            (&b"a,b\n\"sin cerrar\n"[..], "comillas"),
            (b"<!DOCTYPE html><p>hola</p>", "web"),
            (b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR", "no es un texto"),
        ] {
            let Content::Rows(view) = prepared("x.csv", bytes) else {
                panic!("es una tabla: {bytes:?}");
            };
            let notice = view.notice().expect("un aviso");
            assert!(notice.contains(part), "{notice}");
        }
    }

    #[test]
    fn un_csv_vacio_se_ve_como_un_texto_vacio_sin_aviso() {
        for bytes in [&b""[..], b"\xEF\xBB\xBF"] {
            let Content::Rows(view) = prepared("vacio.csv", bytes) else {
                panic!("es una tabla");
            };
            assert_eq!(view.notice(), None);
        }
    }

    #[test]
    fn un_word_se_reconoce_se_llame_como_se_llame() {
        let bytes = docx("<w:p><w:r><w:t>hola</w:t></w:r></w:p>");
        for name in ["informe.docx", "informe.xlsx", "informe.csv", "informe"] {
            assert!(matches!(prepared(name, &bytes), Content::Rich(_)), "{name}");
        }
        assert!(matches!(
            prepared("informe.docx", b"texto"),
            Content::Rows(_)
        ));
    }

    #[test]
    fn un_word_cortado_o_danado_lo_dice() {
        let bytes = docx("<w:p/>");
        let why = notice(&bytes[..bytes.len() - 30]).expect("un aviso");
        assert!(
            why.contains("documento") && why.contains("incompleto"),
            "{why}"
        );
        let broken = zip_of(&[("word/document.xml", "<w:document><w:body>")]);
        let why = notice(&broken).expect("un aviso");
        assert!(why.contains("dañado"), "{why}");
    }

    fn is_markdown(content: &Content) -> bool {
        matches!(content, Content::Rows(view) if view.formatted().is_some())
    }

    fn is_plain_text(content: &Content) -> bool {
        matches!(content, Content::Rows(view) if view.formatted().is_none())
    }

    #[test]
    fn un_markdown_lo_dicen_el_nombre_o_el_tipo() {
        const TEXT: &[u8] = b"# Uno\n\ntexto\n";
        for name in [
            "notas.md",
            "NOTAS.MD",
            "a.markdown",
            "a.mdown",
            "a.mkd",
            "a.mkdn",
        ] {
            assert!(is_markdown(&prepared(name, TEXT)), "{name}");
        }
        for mime in [
            "text/markdown",
            "text/x-markdown",
            "Text/Markdown; charset=utf-8",
        ] {
            assert!(is_markdown(&delivered("sin nombre", mime, TEXT)), "{mime}");
        }
        for name in ["notas.txt", "notas", "notas.mdx.txt", "md"] {
            assert!(is_plain_text(&prepared(name, TEXT)), "{name}");
        }
        // En UTF-16 también es un texto.
        let wide: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("# Año\n".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        let Content::Rows(view) = prepared("a.md", &wide) else {
            panic!("no es un texto");
        };
        assert_eq!(view.formatted().expect("un Markdown").len(), 1);
    }

    #[test]
    fn un_binario_con_nombre_de_markdown_se_ve_como_bytes() {
        assert!(is_plain_text(&prepared(
            "x.md",
            b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"
        )));
        // Y lo que lleva dentro manda: un libro sigue siendo un libro.
        assert!(matches!(
            prepared("x.md", &book_of(&[("Uno", "", "")])),
            Content::Book(_)
        ));
    }

    #[test]
    fn un_markdown_demasiado_grande_se_ve_como_texto_y_lo_dice() {
        let bytes = b"# a\n\n".repeat(crate::markdown::MAX_BYTES / 5 + 1);
        let Content::Rows(view) = prepared("enorme.md", &bytes) else {
            panic!("se prepara con formato");
        };
        assert!(view.formatted().is_none());
        let notice = view.notice().expect("un aviso");
        assert!(notice.contains("grande"), "{notice}");
    }

    #[test]
    fn un_excel_con_nombre_de_csv_es_un_excel() {
        let content = prepared("datos.csv", &book_of(&[("Uno", "", "")]));
        assert!(matches!(&content, Content::Book(book) if !book.is_table()));
    }
}

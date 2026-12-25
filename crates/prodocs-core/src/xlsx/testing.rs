//! Para montar libros en los tests.

use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const WORKSHEET: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";

pub(crate) fn zip_of<C: AsRef<[u8]>>(parts: &[(&str, C)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(*name, SimpleFileOptions::default())
            .expect("entrada");
        zip.write_all(content.as_ref()).expect("escribir");
    }
    zip.finish().expect("cerrar").into_inner()
}

/// Un libro con esas hojas: nombre, atributos de la pestaña y contenido de `<worksheet>`.
pub(crate) fn book_of(sheets: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut book = String::from(r#"<workbook xmlns:r="r"><sheets>"#);
    let mut links = String::from("<Relationships>");
    let mut parts = Vec::new();
    for (number, (name, attributes, body)) in sheets.iter().enumerate() {
        book.push_str(&format!(
            "<sheet name=\"{name}\"{attributes} r:id=\"r{number}\"/>"
        ));
        links.push_str(&format!(
            "<Relationship Id=\"r{number}\" Type=\"{WORKSHEET}\" Target=\"hoja{number}.xml\"/>"
        ));
        parts.push((
            format!("xl/hoja{number}.xml"),
            format!("<worksheet>{body}</worksheet>"),
        ));
    }
    book.push_str("</sheets></workbook>");
    links.push_str("</Relationships>");
    let mut all = vec![
        ("xl/workbook.xml".to_owned(), book),
        ("xl/_rels/workbook.xml.rels".to_owned(), links),
    ];
    all.append(&mut parts);
    let all: Vec<(&str, &String)> = all.iter().map(|(n, c)| (n.as_str(), c)).collect();
    zip_of(&all)
}

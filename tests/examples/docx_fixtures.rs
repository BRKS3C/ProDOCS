//! Genera los DOCX sintéticos de `fixtures/documents/docx`. Todo lo que dicen es inventado.
//!
//! `cargo run -p prodocs-tests --example docx_fixtures`
//!
//! Con `-- grande <archivo>` escribe ahí uno largo, para medir en Android: 3.000 párrafos bajo
//! 100 títulos y una tabla de 2.000 filas.
//!
//! Los tests describen lo que hay en estos archivos: si cambia el contenido, cambian los tests.

use std::io::{Cursor, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n";

/// Los párrafos de relleno del final, para que haya que desplazarse.
const NOTES: u32 = 40;

fn zip_of(parts: &[(&str, String)]) -> Vec<u8> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(*name, options).expect("entrada");
        zip.write_all(content.as_bytes()).expect("escribir");
    }
    zip.finish().expect("cerrar").into_inner()
}

fn run(properties: &str, text: &str) -> String {
    format!("<w:r><w:rPr>{properties}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

fn paragraph(properties: &str, runs: &str) -> String {
    format!("<w:p><w:pPr>{properties}</w:pPr>{runs}</w:p>")
}

fn styled(style: &str, text: &str) -> String {
    paragraph(&format!("<w:pStyle w:val=\"{style}\"/>"), &run("", text))
}

fn item(list: u32, text: &str) -> String {
    paragraph(
        &format!("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"{list}\"/></w:numPr>"),
        &run("", text),
    )
}

fn row(header: bool, cells: [&str; 3]) -> String {
    let properties = if header {
        "<w:trPr><w:tblHeader/></w:trPr>"
    } else {
        ""
    };
    let cells: String = cells
        .iter()
        .map(|text| format!("<w:tc><w:tcPr/>{}</w:tc>", paragraph("", &run("", text))))
        .collect();
    format!("<w:tr>{properties}{cells}</w:tr>")
}

fn body() -> String {
    let mut body = styled("Ttulo", "Informe de ejemplo");
    body += &styled("Ttulo1", "Equipo");
    body += &paragraph(
        "",
        &(run("", "La reunión es el ")
            + &run("<w:b/>", "martes")
            + &run("", " en la ")
            + &run("<w:i/>", "sala azul")
            + &run("", ".")),
    );
    body += &styled("Ttulo2", "Turnos");
    body += "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"4000\"/><w:gridCol w:w=\"2500\"/>\
             <w:gridCol w:w=\"2500\"/></w:tblGrid>";
    body += &row(true, ["Nombre", "Turno", "Sala"]);
    body += &row(false, ["Ana Ejemplo", "Mañana", "Roja"]);
    body += &row(false, ["Berta Prueba", "Tarde", "Azul"]);
    body += &row(false, ["Carlos Inventado", "Noche", "Verde"]);
    body += "</w:tbl>";
    body += &styled("Ttulo1", "Tareas");
    body += &item(1, "Revisar el almacén");
    body += &item(1, "Pedir material");
    body += &item(2, "Abrir la caja");
    body += &item(2, "Contar el cambio");
    body += &styled("Ttulo1", "Anexo");
    for note in 1..=NOTES {
        body += &paragraph(
            "",
            &run(
                "",
                &format!(
                    "Nota número {note}: texto inventado para llenar la página, con bastantes \
                     palabras para que ocupe más de una línea."
                ),
            ),
        );
    }
    body
}

fn style(id: &str, name: &str) -> String {
    format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/></w:style>")
}

fn level(format: &str, text: &str) -> String {
    format!(
        "<w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/>\
         <w:lvlText w:val=\"{text}\"/></w:lvl>"
    )
}

fn parts(document: String) -> Vec<(&'static str, String)> {
    let types = "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
        <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
        <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
        <Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>\
        </Types>";
    let root = format!(
        "<Relationships xmlns=\"{PACKAGE}\"><Relationship Id=\"rId1\" \
         Type=\"{RELATIONSHIPS}/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
    );
    let links = format!(
        "<Relationships xmlns=\"{PACKAGE}\">\
         <Relationship Id=\"rId1\" Type=\"{RELATIONSHIPS}/styles\" Target=\"styles.xml\"/>\
         <Relationship Id=\"rId2\" Type=\"{RELATIONSHIPS}/numbering\" Target=\"numbering.xml\"/>\
         </Relationships>"
    );
    let styles = format!(
        "<w:styles xmlns:w=\"{WORD}\">{}{}{}</w:styles>",
        style("Ttulo", "Title"),
        style("Ttulo1", "heading 1"),
        style("Ttulo2", "heading 2")
    );
    let numbering = format!(
        "<w:numbering xmlns:w=\"{WORD}\">\
         <w:abstractNum w:abstractNumId=\"0\">{}</w:abstractNum>\
         <w:abstractNum w:abstractNumId=\"1\">{}</w:abstractNum>\
         <w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>\
         <w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/></w:num></w:numbering>",
        level("bullet", "\u{F0B7}"),
        level("decimal", "%1.")
    );
    vec![
        ("[Content_Types].xml", format!("{DECLARATION}{types}")),
        ("_rels/.rels", format!("{DECLARATION}{root}")),
        (
            "word/_rels/document.xml.rels",
            format!("{DECLARATION}{links}"),
        ),
        ("word/document.xml", document),
        ("word/styles.xml", format!("{DECLARATION}{styles}")),
        ("word/numbering.xml", format!("{DECLARATION}{numbering}")),
    ]
}

fn document(body: &str) -> String {
    format!(
        "{DECLARATION}<w:document xmlns:w=\"{WORD}\" xmlns:r=\"{RELATIONSHIPS}\"><w:body>{body}\
         <w:sectPr/></w:body></w:document>"
    )
}

fn large() -> String {
    let mut body = styled("Ttulo", "Documento largo");
    for section in 1..=100 {
        body += &styled("Ttulo1", &format!("Sección {section}"));
        for note in 1..=30 {
            body += &paragraph(
                "",
                &run(
                    "",
                    &format!(
                        "Párrafo {note} de la sección {section}: texto inventado para llenar la \
                         página, con bastantes palabras para que ocupe más de una línea."
                    ),
                ),
            );
        }
    }
    body += "<w:tbl><w:tblGrid><w:gridCol w:w=\"4000\"/><w:gridCol w:w=\"2500\"/>\
             <w:gridCol w:w=\"2500\"/></w:tblGrid>";
    body += &row(true, ["Nombre", "Turno", "Sala"]);
    for person in 1..=2000 {
        body += &row(false, [&format!("persona {person}"), "Noche", "Verde"]);
    }
    body + "</w:tbl>"
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [mode, path] = arguments.as_slice()
        && mode == "grande"
    {
        let bytes = zip_of(&parts(document(&large())));
        std::fs::write(path, &bytes).expect("escribir");
        println!("{path}: {} bytes", bytes.len());
        return;
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/documents/docx");
    std::fs::create_dir_all(&folder).expect("carpeta");
    let report = zip_of(&parts(document(&body())));
    // El XML se corta a la mitad: el ZIP está entero, pero el documento no se puede leer.
    let whole = document(&body());
    let broken = zip_of(&parts(whole[..whole.len() / 2].to_owned()));
    for (name, bytes) in [("informe-sintetico.docx", report), ("danado.docx", broken)] {
        std::fs::write(folder.join(name), &bytes).expect("escribir");
        println!("{name}: {} bytes", bytes.len());
    }
}

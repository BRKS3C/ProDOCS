//! Los DOCX sintéticos de `fixtures/documents/docx`, de principio a fin: se reconocen por lo
//! que llevan dentro, se leen y se busca en ellos sin tocar sus bytes.

use prodocs_core::content::{Content, prepare};
use prodocs_core::document::Document;
use prodocs_core::rich::{Block, RichFile};

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/documents/docx")
        .join(name);
    std::fs::read(path).expect("se lee el fixture")
}

fn opened(name: &str, bytes: &[u8]) -> Content {
    let document = Document::read(name.into(), bytes, &std::env::temp_dir()).expect("se lee");
    prepare(document, 48)
}

fn report(name: &str) -> RichFile {
    match opened(name, &fixture("informe-sintetico.docx")) {
        Content::Rich(file) => file,
        _ => panic!("no se reconoce"),
    }
}

/// El texto de una pieza, con «|» entre celdas.
fn text(file: &RichFile, index: usize) -> String {
    let unit = file.doc().unit(index);
    match &file.doc().blocks()[unit.block] {
        Block::Paragraph(paragraph) => paragraph.text(),
        Block::Table(table) => {
            let cells: Vec<String> = table.rows[unit.row]
                .cells
                .iter()
                .map(|cell| cell.text())
                .collect();
            cells.join("|")
        }
    }
}

#[test]
fn el_informe_se_reconoce_aunque_no_se_llame_docx() {
    for name in ["informe.docx", "informe.zip", "informe"] {
        let file = report(name);
        assert_eq!(file.name(), name);
        assert!(
            file.description().starts_with("Word · "),
            "{}",
            file.description()
        );
    }
}

#[test]
fn al_buscar_un_nombre_queda_su_fila_con_la_cabecera_y_los_titulos() {
    let file = report("informe.docx");
    let shown = file.doc().matching("berta").expect("se busca");
    let shown: Vec<String> = shown.iter().map(|&index| text(&file, index)).collect();
    assert_eq!(
        shown,
        [
            "Informe de ejemplo",
            "Equipo",
            "Turnos",
            "Nombre|Turno|Sala",
            "Berta Prueba|Tarde|Azul"
        ]
    );
}

#[test]
fn un_documento_danado_dice_cual_es_la_parte_que_no_se_lee() {
    let Content::Rows(view) = opened("danado.docx", &fixture("danado.docx")) else {
        panic!("se ha abierto como si estuviera bien");
    };
    let notice = view.notice().expect("un aviso");
    assert!(
        notice.contains("dañado") && notice.contains("word/document.xml"),
        "{notice}"
    );
}

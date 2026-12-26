//! El Markdown sintético de `fixtures/documents/markdown`, de principio a fin: se reconoce por el
//! nombre o el tipo, se ve con su formato, se busca y sus bytes no cambian al editar otra línea.

use prodocs_core::content::{Content, prepare};
use prodocs_core::document::Document;
use prodocs_core::rich::{Block, RichDoc};
use prodocs_core::view::View;

const NOTES: &[u8] = include_bytes!("../fixtures/documents/markdown/notas-sinteticas.md");

/// El texto abierto y su vista con formato.
fn opened(name: &str, bytes: &[u8]) -> (View, RichDoc) {
    let document = Document::read(name.into(), bytes, &std::env::temp_dir()).expect("se lee");
    let Content::Rows(mut view) = prepare(document, 48) else {
        panic!("no se abre como texto");
    };
    let doc = view.take_formatted().expect("no se reconoce como Markdown");
    (view, doc)
}

/// El texto de una pieza, con «|» entre celdas.
fn text(doc: &RichDoc, index: usize) -> String {
    let unit = doc.unit(index);
    match &doc.blocks()[unit.block] {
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

fn found(doc: &RichDoc, query: &str) -> Vec<String> {
    let shown = doc.matching(query).expect("se busca");
    shown.iter().map(|&index| text(doc, index)).collect()
}

#[test]
fn las_notas_se_ven_con_formato_y_el_texto_sigue_ahi() {
    let (view, doc) = opened("notas.md", NOTES);
    let all: Vec<String> = (0..doc.len()).map(|index| text(&doc, index)).collect();
    assert_eq!(all[0], "Notas de ejemplo");
    assert!(all.iter().all(|line| !line.contains("comentario")));
    assert!(all.iter().any(|line| line == "Berta Prueba|Tarde|Azul"));
    assert!(all.iter().any(|line| line == "    apagar_luces();"));
    assert!(all.iter().any(|line| line == "[Imagen: plano del local]"));
    assert_eq!(view.name(), "notas.md");
    assert!(view.rows() > 10, "el texto, fila a fila");
    // Ver con formato no cambia ni un byte.
    assert_eq!(&view.snapshot().bytes[..], NOTES);
}

#[test]
fn al_buscar_un_nombre_queda_su_fila_con_la_cabecera_y_los_titulos() {
    let (_, doc) = opened("notas.md", NOTES);
    assert_eq!(
        found(&doc, "berta"),
        [
            "Notas de ejemplo",
            "Turnos",
            "Nombre|Turno|Sala",
            "Berta Prueba|Tarde|Azul"
        ]
    );
    assert_eq!(
        found(&doc, "bombillas"),
        ["Notas de ejemplo", "Tareas", "Pedir bombillas"]
    );
    // En el código, las líneas de alrededor.
    assert_eq!(
        found(&doc, "apagar"),
        [
            "Notas de ejemplo",
            "Anexo",
            "fn cerrar() {",
            "    apagar_luces();",
            "    echar_llave();",
            "}"
        ]
    );
}

#[test]
fn editar_una_linea_solo_cambia_esa_linea() {
    let (mut view, _) = opened("notas.md", NOTES);
    view.allow_saving();
    let line = view.fragment(0).expect("la primera línea");
    view.replace(&line, "# Apuntes").expect("se cambia");
    let expected =
        String::from_utf8(NOTES.to_vec())
            .unwrap()
            .replacen("# Notas de ejemplo", "# Apuntes", 1);
    assert_eq!(&view.snapshot().bytes[..], expected.as_bytes());
}

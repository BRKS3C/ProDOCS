//! Un CSV como libro de una sola hoja. Se escribieron antes que la función.

use std::sync::Arc;

use super::super::*;
use crate::csv::{CsvTable, Hint};
use crate::document::{Bytes, Document, size_text};
use crate::xlsx::{Align, EditError, Look};

fn named(name: &str, bytes: &[u8], hint: Hint) -> Book {
    let bytes = Bytes::InMemory(Arc::new(bytes.to_vec()));
    let table = CsvTable::open(bytes, hint).expect("es una tabla");
    Book::from_table(name.into(), table)
}

fn book(text: &str) -> Book {
    named("datos.csv", text.as_bytes(), Hint::Csv)
}

const PEOPLE: &str = "nombre;ciudad\nAna;León\nLuz;Vigo\nBegoña;Vigo\n";

/// Las filas que se ven (por su número) y las coincidencias.
fn search(book: &Book, query: &str) -> Option<(Vec<usize>, usize)> {
    let found = book.index(0).search(query)?;
    let grid = book.focused(0, &found);
    let rows = (0..grid.rows()).filter_map(|row| grid.row_number(row));
    Some((rows.collect(), found.matches()))
}

#[test]
fn dice_que_es_y_que_es_de_solo_lectura() {
    for (book, wanted) in [
        (book("a,b\n1,2\n"), "CSV · UTF-8 · 8 bytes · Solo lectura"),
        (
            book("\u{FEFF}a,b\n"),
            "CSV · UTF-8 con BOM · 7 bytes · Solo lectura",
        ),
        (
            named("x.tsv", b"a\tb\n", Hint::Tsv),
            "TSV · UTF-8 · 4 bytes · Solo lectura",
        ),
        (
            named("x.csv", b"caf\xE9;1\n", Hint::Csv),
            "CSV · Windows-1252 · 7 bytes · Solo lectura",
        ),
    ] {
        assert_eq!(book.description(), wanted);
        assert!(book.is_table());
    }
}

#[test]
fn es_una_sola_hoja_con_la_primera_fila_fija() {
    let book = book(PEOPLE);
    assert_eq!(book.tabs().count(), 1);
    let grid = book.grid(0);
    assert_eq!((grid.rows(), grid.columns()), (4, 2));
    assert_eq!((grid.frozen_rows(), grid.frozen_columns()), (1, 0));
    assert_eq!(grid.row_number(0), Some(1));
    assert_eq!(grid.row_number(3), Some(4));
    assert_eq!(grid.column_label(1), "B");
    assert_eq!(book.cell(&grid, 2, 1).text, "Vigo");
    assert_eq!(book.grid(1).rows(), 0);
}

#[test]
fn las_columnas_se_ensanchan_con_lo_que_llevan_hasta_un_tope() {
    let long = "x".repeat(400);
    let book = book(&format!("a,nombre completo de la persona,{long}\n1,2,3\n"));
    let grid = book.grid(0);
    let widths: Vec<f32> = (0..3)
        .map(|at| grid.column(at).expect("columna").width)
        .collect();
    assert!(widths[0] >= 48.0, "{widths:?}");
    assert!(widths[0] < widths[1], "{widths:?}");
    assert!(widths[1] < widths[2], "{widths:?}");
    assert!(widths[2] <= 320.0, "{widths:?}");
    // Van una detrás de otra.
    assert_eq!(grid.width_of(2), widths[0] + widths[1]);
}

#[test]
fn cada_celda_va_en_una_linea_y_sin_formato() {
    let book = book("\"uno\ndos\tx\",b\n");
    let grid = book.grid(0);
    let shown = book.cell(&grid, 0, 0);
    assert_eq!(shown.text, "uno dos x");
    assert_eq!(
        shown.look,
        Look {
            fill: None,
            color: None,
            bold: false,
            align: Align::Left
        }
    );
}

#[test]
fn buscar_deja_la_cabecera_y_las_filas_que_coinciden() {
    let book = book(PEOPLE);
    assert_eq!(search(&book, "vigo"), Some((vec![1, 3, 4], 2)));
    assert_eq!(search(&book, "leon"), Some((vec![1, 2], 1)));
    assert_eq!(search(&book, "begona"), Some((vec![1, 4], 1)));
    // Solo en la cabecera: se queda la cabecera.
    assert_eq!(search(&book, "ciudad"), Some((vec![1], 1)));
    assert_eq!(search(&book, "zzz"), Some((vec![], 0)));
    assert_eq!(search(&book, ""), None);
    assert_eq!(book.search_summary(&[2]), "2 coincidencias · Solo lectura");
    assert_eq!(
        book.search_summary(&[0]),
        "Sin coincidencias · Solo lectura"
    );
}

#[test]
fn las_coincidencias_dejan_fija_la_cabecera() {
    let book = book(PEOPLE);
    let found = book.index(0).search("vigo").expect("se busca");
    assert_eq!(book.focused(0, &found).frozen_rows(), 1);
}

/// El libro como lo entrega otra app, con sus bytes.
fn opened(text: &str) -> Book {
    let document =
        Document::read("datos.csv".into(), text.as_bytes(), &std::env::temp_dir()).expect("se lee");
    let table = CsvTable::open(document.bytes.clone(), Hint::Csv).expect("es una tabla");
    Book::from_table(document.name.clone(), table).with_document(document)
}

fn writable(text: &str) -> Book {
    let mut book = opened(text);
    book.allow_saving();
    book
}

fn target(book: &Book, row: usize, column: usize) -> Target {
    book.target(&book.grid(0), row, column)
        .expect("hay celda")
        .expect("se puede cambiar")
}

#[test]
fn sin_permiso_para_escribir_no_se_cambia() {
    let book = opened(PEOPLE);
    assert!(!book.is_editable());
    assert!(book.description().ends_with("Solo lectura"));
    let grid = book.grid(0);
    assert_eq!(book.target(&grid, 1, 0), Some(Err(EditError::ReadOnly)));
    assert!(!book.has_changes());
    assert!(
        book.snapshot()
            .is_some_and(|s| *s.bytes == *PEOPLE.as_bytes())
    );
}

#[test]
fn una_fila_o_una_columna_que_no_esta_no_tiene_celda() {
    let book = writable(PEOPLE);
    let grid = book.grid(0);
    assert_eq!(book.target(&grid, 4, 0), None);
    assert_eq!(book.target(&grid, 0, 2), None);
}

#[test]
fn con_permiso_se_cambia_y_queda_por_guardar() {
    let mut book = writable(PEOPLE);
    assert!(book.is_editable());
    assert!(book.description().ends_with("Editable"));
    let at = target(&book, 1, 1);
    assert_eq!((at.name.as_str(), at.text.as_str()), ("B2", "León"));
    assert_eq!(book.change(&at, "León"), Ok(false));
    assert!(!book.has_changes());

    assert_eq!(book.change(&at, "Ourense"), Ok(true));
    assert!(book.has_changes());
    assert_eq!(book.cell(&book.grid(0), 1, 1).text, "Ourense");
    let wanted = PEOPLE.replace("León", "Ourense");
    let size = size_text(wanted.len() as u64);
    assert_eq!(
        book.description(),
        format!("CSV · UTF-8 · {size} · Sin guardar")
    );
    let snapshot = book.snapshot().expect("se puede guardar");
    assert_eq!(*snapshot.bytes, *wanted.as_bytes());
    assert_eq!(
        *book.saved_bytes().expect("lo del archivo"),
        *PEOPLE.as_bytes()
    );

    book.mark_saved(&snapshot);
    assert!(!book.has_changes() && book.description().ends_with("Guardado"));
    assert_eq!(
        *book.saved_bytes().expect("lo del archivo"),
        *wanted.as_bytes()
    );
    assert_eq!(book.warning(), None);
}

#[test]
fn lo_que_se_ofrece_es_lo_que_hay_entero_y_con_sus_saltos() {
    let long = "ñ".repeat(2_000);
    let book = writable(&format!("a;b\n\"uno\r\ndos\";{long}\n"));
    assert_eq!(target(&book, 1, 0).text, "uno\ndos");
    assert_eq!(target(&book, 1, 1).text, long);
}

#[test]
fn la_columna_se_ensancha_con_lo_escrito() {
    let mut book = writable(PEOPLE);
    let before = book.grid(0).column(1).expect("columna").width;
    let at = target(&book, 1, 1);
    book.change(&at, "un sitio con un nombre muy largo")
        .expect("se puede");
    assert!(book.grid(0).column(1).expect("columna").width > before);
}

#[test]
fn buscar_mira_lo_que_hay_ahora() {
    let mut book = writable(PEOPLE);
    let at = target(&book, 1, 1);
    book.change(&at, "Vigo").expect("se puede");
    assert_eq!(search(&book, "vigo"), Some((vec![1, 2, 3, 4], 3)));
    assert_eq!(search(&book, "leon"), Some((vec![], 0)));
}

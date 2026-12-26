//! Un CSV como libro de una sola hoja. Se escribieron antes que la función.

use std::sync::Arc;

use super::super::*;
use crate::csv::{CsvTable, Hint};
use crate::document::Bytes;
use crate::xlsx::{Align, Look};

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

#[test]
fn de_momento_no_se_puede_cambiar() {
    let mut book = book(PEOPLE);
    book.allow_saving();
    assert!(!book.is_editable());
    assert!(book.snapshot().is_none());
    assert!(!book.has_changes());
    assert!(book.warning().is_none());
    let grid = book.grid(0);
    assert!(book.target(&grid, 1, 0).is_none());
}

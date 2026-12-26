//! Un CSV o un TSV como libro de una sola hoja: sin formato y con la primera fila fija.

use super::{Book, Column, Grid, SheetIndex, Sheets, Shown, one_line};
use crate::csv::CsvTable;
use crate::detect::Encoding;
use crate::xlsx::{Align, Look};

/// Lo que ocupa más o menos una letra, y el margen de la celda.
const LETTER: f32 = 8.0;
const MARGIN: f32 = 16.0;
/// Una columna mide como poco lo de estas letras y como mucho lo de estas: lo demás se corta.
const NARROWEST: usize = 4;
const WIDEST: usize = 36;

/// La rejilla con las filas `rows` del archivo, en orden, y las primeras `frozen` fijas.
pub(super) fn grid(table: &CsvTable, rows: Vec<u32>, frozen: usize) -> Grid {
    let mut left = 0.0;
    let columns = (0..table.columns())
        .map(|index| {
            let letters = table.column_chars(index).clamp(NARROWEST, WIDEST);
            let width = letters as f32 * LETTER + MARGIN;
            let column = Column { index, left, width };
            left += width;
            column
        })
        .collect();
    Grid {
        sheet: 0,
        rows,
        columns,
        frozen_rows: frozen,
        frozen_columns: 0,
        merges: Vec::new(),
        tallest: 0,
    }
}

/// La rejilla entera.
pub(super) fn whole(table: &CsvTable) -> Grid {
    let rows = all_rows(table);
    let frozen = rows.len().min(1);
    grid(table, rows, frozen)
}

fn all_rows(table: &CsvTable) -> Vec<u32> {
    (0..table.rows())
        .map(|row| u32::try_from(row).unwrap_or(u32::MAX))
        .collect()
}

/// Lo que se enseña de una celda: su texto, sin formato.
pub(super) fn shown(table: &CsvTable, row: usize, column: usize) -> Shown {
    Shown {
        text: one_line(&table.cell(row, column)),
        look: Look {
            fill: None,
            color: None,
            bold: false,
            align: Align::Left,
        },
    }
}

/// Lo preparado para buscar: cada fila es una unidad y la primera, la cabecera.
pub(super) fn index(table: &CsvTable) -> SheetIndex {
    SheetIndex::of_rows(all_rows(table), table.index())
}

/// Qué es el archivo, para la línea que dice lo que se está viendo.
pub(super) fn kind(table: &CsvTable) -> String {
    let kind = match table.separator() {
        '\t' => "TSV",
        _ => "CSV",
    };
    let mark = if table.bom() && table.encoding() == Encoding::Utf8 {
        " con BOM"
    } else {
        ""
    };
    format!("{kind} · {}{mark}", table.encoding().name())
}

impl Book {
    /// Un CSV o un TSV visto como un libro de una sola hoja. Como un libro de Excel, para
    /// cambiarlo necesita además sus bytes (`with_document`).
    pub fn from_table(name: String, table: CsvTable) -> Book {
        Book {
            name,
            size: table.size(),
            sheets: Sheets::Table(table),
            source: None,
        }
    }

    /// Es un CSV o un TSV y no un libro de Excel.
    pub fn is_table(&self) -> bool {
        matches!(self.sheets, Sheets::Table(_))
    }
}

#[cfg(test)]
mod tests;

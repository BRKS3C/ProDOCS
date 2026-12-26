//! Un libro abierto para verlo: las hojas que tienen pestaña y, de cada una, dónde va cada fila,
//! cada columna y cada bloque combinado. Las medidas son las de Excel: un píxel suyo, un punto de
//! pantalla (dp). Un CSV o un TSV es un libro de una sola hoja (ver `table`).

mod edit;
mod focus;
mod table;

use std::ops::Range;

pub use edit::Target;
pub use focus::{Found, SheetIndex};

use crate::csv::{CsvTable, MAX_CELL as MAX_CELL_TEXT};
use crate::document::size_text;
use crate::grid::Span;
use crate::xlsx::{Align, CellRef, Look, Sheet, Workbook, column_name};

pub struct Book {
    name: String,
    size: u64,
    sheets: Sheets,
    /// Lo que hace falta para cambiarlo; sin ello solo se puede ver.
    source: Option<edit::Source>,
}

/// De dónde salen las hojas.
enum Sheets {
    Excel {
        workbook: Workbook,
        /// Las hojas con pestaña, por su número en el libro.
        tabs: Vec<usize>,
    },
    /// Un CSV o un TSV: una sola hoja.
    Table(CsvTable),
}

/// Lo que se enseña de una celda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub text: String,
    pub look: Look,
}

/// Una columna a la vista.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Column {
    /// Cuál es en la hoja, desde 0.
    pub index: usize,
    /// Lo que ocupan las que van antes.
    pub left: f32,
    pub width: f32,
}

/// Un bloque de celdas combinadas, en filas y columnas a la vista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    pub rows: Range<usize>,
    pub columns: Range<usize>,
    /// La celda que tiene su texto y su aspecto: la primera del bloque.
    anchor: CellRef,
}

/// La rejilla de una hoja: solo lo que se ve, sin las filas ni las columnas ocultas.
pub struct Grid {
    sheet: usize,
    /// La fila de la hoja de cada fila a la vista.
    rows: Vec<u32>,
    columns: Vec<Column>,
    frozen_rows: usize,
    frozen_columns: usize,
    /// Ordenados por su primera fila.
    merges: Vec<Merge>,
    /// Las filas del bloque más alto.
    tallest: usize,
}

/// El ancho de una columna de `characters` caracteres, como lo calcula Excel.
fn column_width(characters: f32) -> f32 {
    ((256.0 * characters.clamp(0.0, 255.0) + 18.0) / 256.0 * 7.0).floor()
}

impl Book {
    pub fn new(name: String, size: u64, workbook: Workbook) -> Book {
        let all = 0..workbook.sheets().len();
        let mut tabs: Vec<usize> = all
            .clone()
            .filter(|&sheet| !workbook.sheets()[sheet].hidden())
            .collect();
        // Excel no deja ocultarlas todas; si un archivo lo hace, se enseñan.
        if tabs.is_empty() {
            tabs = all.collect();
        }
        Book {
            name,
            size,
            sheets: Sheets::Excel { workbook, tabs },
            source: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Qué se está viendo, en una línea.
    pub fn description(&self) -> String {
        let kind = match &self.sheets {
            Sheets::Excel { workbook, .. } if workbook.legacy() => "Excel antiguo".to_owned(),
            Sheets::Excel { .. } => "Excel".to_owned(),
            Sheets::Table(table) => table::kind(table),
        };
        format!(
            "{kind} · {} · {}",
            size_text(self.current_size()),
            self.state()
        )
    }

    /// Si es un `.xls`, que solo se puede ver.
    fn is_legacy(&self) -> bool {
        matches!(&self.sheets, Sheets::Excel { workbook, .. } if workbook.legacy())
    }

    /// Los nombres de las pestañas. La única de una tabla lleva el nombre del archivo.
    pub fn tabs(&self) -> impl Iterator<Item = &str> {
        let (sheets, only) = match &self.sheets {
            Sheets::Excel { workbook, tabs } => {
                let names = tabs.iter().map(|&sheet| workbook.sheets()[sheet].name());
                (Some(names), None)
            }
            Sheets::Table(_) => (None, Some(self.name.as_str())),
        };
        sheets.into_iter().flatten().chain(only)
    }

    /// La rejilla de la hoja de la pestaña `tab`; vacía si no la hay.
    pub fn grid(&self, tab: usize) -> Grid {
        match &self.sheets {
            Sheets::Excel { workbook, tabs } => match tabs.get(tab) {
                Some(&sheet) => Grid::new(sheet, &workbook.sheets()[sheet]),
                None => Grid::empty(),
            },
            Sheets::Table(table) if tab == 0 => table::whole(table),
            Sheets::Table(_) => Grid::empty(),
        }
    }

    /// La celda de una fila y una columna a la vista. Lo que tapa un bloque combinado no dice
    /// nada: lo dice el bloque.
    pub fn cell(&self, grid: &Grid, row: usize, column: usize) -> Shown {
        match (grid.rows.get(row), grid.columns.get(column)) {
            (Some(&at_row), Some(at)) => {
                let mut shown = self.shown(grid.sheet, at_row as usize, at.index);
                if grid.covered(row, column) {
                    shown.text.clear();
                }
                shown
            }
            _ => Shown {
                text: String::new(),
                look: Look {
                    fill: None,
                    color: None,
                    bold: false,
                    align: Align::Left,
                },
            },
        }
    }

    /// Lo que se enseña en un bloque combinado.
    pub fn merged(&self, grid: &Grid, merge: &Merge) -> Shown {
        self.shown(grid.sheet, merge.anchor.row, merge.anchor.column)
    }

    fn shown(&self, sheet: usize, row: usize, column: usize) -> Shown {
        match &self.sheets {
            Sheets::Excel { workbook, .. } => {
                let sheet = &workbook.sheets()[sheet];
                Shown {
                    text: one_line(&sheet.text(row, column)),
                    look: sheet.look(row, column),
                }
            }
            Sheets::Table(table) => table::shown(table, row, column),
        }
    }
}

/// El texto de una celda como se enseña: en una fila de una línea no caben los saltos.
fn one_line(text: &str) -> String {
    text.chars()
        .take(MAX_CELL_TEXT)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

impl Grid {
    fn empty() -> Grid {
        Grid {
            sheet: 0,
            rows: Vec::new(),
            columns: Vec::new(),
            frozen_rows: 0,
            frozen_columns: 0,
            merges: Vec::new(),
            tallest: 0,
        }
    }

    fn new(number: usize, sheet: &Sheet) -> Grid {
        let (rows, columns) = sheet.extent();
        let rows: Vec<u32> = (0..rows)
            .filter(|&row| !sheet.row_hidden(row))
            .map(|row| row as u32)
            .collect();
        let mut left = 0.0;
        let columns: Vec<Column> = (0..columns)
            .filter(|&column| !sheet.column_hidden(column))
            .filter_map(|index| {
                let width = column_width(sheet.column_width(index));
                let column = Column { index, left, width };
                left += width;
                // Sin ancho es como oculta.
                (width > 0.0).then_some(column)
            })
            .collect();

        let frozen = sheet.frozen();
        let frozen_rows = rows.partition_point(|&shown| (shown as usize) < frozen.rows);
        let frozen_columns = columns.partition_point(|shown| shown.index < frozen.columns);

        let mut grid = Grid {
            sheet: number,
            rows,
            columns,
            frozen_rows,
            frozen_columns,
            merges: Vec::new(),
            tallest: 0,
        };
        grid.place_merges(sheet);
        grid
    }

    /// La misma rejilla con solo `rows` (filas de la hoja, en orden), las primeras `frozen` fijas.
    fn with_rows(mut self, sheet: &Sheet, rows: Vec<u32>, frozen: usize) -> Grid {
        self.rows = rows;
        self.frozen_rows = frozen;
        self.place_merges(sheet);
        self
    }

    /// Coloca los bloques combinados en las filas y columnas que se ven.
    fn place_merges(&mut self, sheet: &Sheet) {
        let row_at = |row: usize| self.rows.partition_point(|&shown| (shown as usize) < row);
        let column_at = |column: usize| self.columns.partition_point(|shown| shown.index < column);
        let mut merges: Vec<Merge> = sheet
            .merges()
            .iter()
            .map(|range| Merge {
                rows: row_at(range.first.row)..row_at(range.last.row + 1),
                columns: column_at(range.first.column)..column_at(range.last.column + 1),
                anchor: range.first,
            })
            .filter(|merge| !merge.rows.is_empty() && !merge.columns.is_empty())
            .collect();
        merges.sort_by_key(|merge| merge.rows.start);
        self.tallest = merges
            .iter()
            .map(|merge| merge.rows.len())
            .max()
            .unwrap_or(0);
        self.merges = merges;
    }

    /// Filas a la vista.
    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    /// Columnas a la vista.
    pub fn columns(&self) -> usize {
        self.columns.len()
    }

    /// El número que tiene en la hoja una fila a la vista, contando desde 1.
    pub fn row_number(&self, row: usize) -> Option<usize> {
        self.rows.get(row).map(|&row| row as usize + 1)
    }

    pub fn column(&self, column: usize) -> Option<Column> {
        self.columns.get(column).copied()
    }

    /// La columna a la vista que ocupa el punto `x`, medido desde el borde de la hoja.
    pub fn column_at(&self, x: f32) -> Option<usize> {
        let column = self
            .columns
            .partition_point(|column| column.left + column.width <= x);
        (x >= 0.0 && column < self.columns.len()).then_some(column)
    }

    /// Las letras de una columna a la vista.
    pub fn column_label(&self, column: usize) -> String {
        self.columns
            .get(column)
            .map_or_else(String::new, |column| column_name(column.index))
    }

    /// Lo que ocupan las primeras `columns` columnas.
    pub fn width_of(&self, columns: usize) -> f32 {
        let last = columns.min(self.columns.len()).checked_sub(1);
        last.map_or(0.0, |last| {
            self.columns[last].left + self.columns[last].width
        })
    }

    /// Cuántas filas de arriba no se mueven.
    pub fn frozen_rows(&self) -> usize {
        self.frozen_rows
    }

    /// Cuántas columnas de la izquierda no se mueven.
    pub fn frozen_columns(&self) -> usize {
        self.frozen_columns
    }

    /// Las columnas de `range` que hay que dibujar en una ventana de ancho `view` desplazada
    /// `offset` desde el principio de `range`. La cuenta no cambia al desplazarse, para reutilizar
    /// lo ya creado.
    pub fn column_span(&self, offset: f32, view: f32, range: Range<usize>) -> Span {
        let end = range.end.min(self.columns.len());
        let start = range.start.min(end);
        let columns = &self.columns[start..end];
        if columns.is_empty() || view <= 0.0 {
            return Span { first: 0, count: 0 };
        }
        // Las que asoman, como mucho, empezando justo antes de acabar cada una.
        let (mut count, mut after) = (0, 0);
        for (first, column) in columns.iter().enumerate() {
            let edge = column.left + column.width + view;
            while after < columns.len() && columns[after].left < edge {
                after += 1;
            }
            count = count.max(after - first);
        }
        let at = columns[0].left + offset.max(0.0);
        let first = columns
            .partition_point(|column| column.left + column.width <= at)
            .min(columns.len() - count);
        Span {
            first: start + first,
            count,
        }
    }

    /// Los bloques combinados que asoman en esas filas y columnas.
    pub fn merges_in(
        &self,
        rows: Range<usize>,
        columns: Range<usize>,
    ) -> impl Iterator<Item = &Merge> {
        let from = self
            .merges
            .partition_point(|merge| merge.rows.start + self.tallest <= rows.start);
        self.merges[from..]
            .iter()
            .take_while(move |merge| merge.rows.start < rows.end)
            .filter(move |merge| {
                merge.rows.end > rows.start
                    && merge.columns.start < columns.end
                    && merge.columns.end > columns.start
            })
    }

    fn covered(&self, row: usize, column: usize) -> bool {
        self.merges_in(row..row + 1, column..column + 1)
            .next()
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xlsx::testing::book_of;

    /// Un libro de una hoja con `body` dentro de `<worksheet>`.
    fn book(body: &str) -> Book {
        books(&[("Uno", "", body)])
    }

    /// Un libro con esas hojas: nombre, atributos de la pestaña y contenido.
    fn books(sheets: &[(&str, &str, &str)]) -> Book {
        let workbook = crate::xlsx::read(&book_of(sheets)).expect("se lee");
        Book::new("libro.xlsx".into(), 2_048, workbook)
    }

    fn row(cells: &str) -> String {
        format!("<sheetData><row r=\"1\">{cells}</row></sheetData>")
    }

    const TEN_BY_FIVE: &str = concat!(
        r#"<sheetData><row r="1"><c r="E1"><v>1</v></c></row>"#,
        r#"<row r="10"><c r="A10"><v>2</v></c></row></sheetData>"#,
    );

    #[test]
    fn las_hojas_ocultas_no_tienen_pestana() {
        let book = books(&[
            ("Primera", "", ""),
            ("Escondida", " state=\"hidden\"", ""),
            ("Muy escondida", " state=\"veryHidden\"", ""),
            ("Última", "", ""),
        ]);
        assert_eq!(book.tabs().collect::<Vec<_>>(), ["Primera", "Última"]);
        assert_eq!(book.description(), "Excel · 2,0 kB · Solo lectura");
    }

    #[test]
    fn si_todas_estan_ocultas_se_ensenan() {
        let book = books(&[
            ("A", " state=\"hidden\"", ""),
            ("B", " state=\"hidden\"", ""),
        ]);
        assert_eq!(book.tabs().count(), 2);
    }

    #[test]
    fn los_anchos_son_los_pixeles_de_excel() {
        assert_eq!(column_width(9.140625), 64.0);
        assert_eq!(column_width(36.0), 252.0);
        assert_eq!(column_width(0.0), 0.0);
        let body = format!(
            "<cols><col min=\"2\" max=\"2\" width=\"36\"/></cols>{}",
            row(r#"<c r="C1"><v>1</v></c>"#)
        );
        let grid = book(&body).grid(0);
        let places: Vec<(f32, f32)> = (0..grid.columns())
            .filter_map(|i| grid.column(i))
            .map(|c| (c.left, c.width))
            .collect();
        assert_eq!(places, [(0.0, 64.0), (64.0, 252.0), (316.0, 64.0)]);
        assert_eq!(grid.width_of(0), 0.0);
        assert_eq!(grid.width_of(2), 316.0);
        assert_eq!(grid.width_of(9), 380.0);
    }

    #[test]
    fn las_ocultas_y_las_de_ancho_cero_no_estan() {
        let body = concat!(
            r#"<cols><col min="2" max="2" hidden="1"/><col min="3" max="3" width="0"/></cols>"#,
            r#"<sheetData><row r="1"><c r="D1"><v>1</v></c></row>"#,
            r#"<row r="2" hidden="1"><c r="A2"><v>2</v></c></row>"#,
            r#"<row r="3"><c r="A3"><v>3</v></c></row></sheetData>"#,
        );
        let book = book(body);
        let grid = book.grid(0);
        assert_eq!(grid.rows(), 2);
        assert_eq!(grid.row_number(1), Some(3));
        assert_eq!(grid.row_number(2), None);
        let labels: Vec<String> = (0..grid.columns()).map(|i| grid.column_label(i)).collect();
        assert_eq!(labels, ["A", "D"]);
        assert_eq!(book.cell(&grid, 1, 0).text, "3");
    }

    #[test]
    fn las_inmovilizadas_se_cuentan_entre_las_que_se_ven() {
        let body = concat!(
            r#"<sheetViews><sheetView><pane xSplit="3" ySplit="3" state="frozen"/></sheetView></sheetViews>"#,
            r#"<cols><col min="2" max="2" hidden="1"/></cols>"#,
            r#"<sheetData><row r="2" hidden="1"/><row r="9"><c r="F9"><v>1</v></c></row></sheetData>"#,
        );
        let grid = book(body).grid(0);
        assert_eq!((grid.frozen_rows(), grid.frozen_columns()), (2, 2));
    }

    #[test]
    fn un_bloque_combinado_dice_lo_de_su_primera_celda_y_tapa_el_resto() {
        let body = concat!(
            r#"<sheetData><row r="2"><c r="B2" t="str"><v>nombre</v></c></row>"#,
            r#"<row r="3"><c r="B3" t="str"><v>escondido</v></c></row></sheetData>"#,
            r#"<mergeCells><mergeCell ref="B2:C4"/></mergeCells>"#,
        );
        let book = book(body);
        let grid = book.grid(0);
        assert_eq!((grid.rows(), grid.columns()), (4, 3));
        let merges: Vec<&Merge> = grid.merges_in(0..4, 0..3).collect();
        assert_eq!(merges.len(), 1);
        assert_eq!(
            (merges[0].rows.clone(), merges[0].columns.clone()),
            (1..4, 1..3)
        );
        assert_eq!(book.merged(&grid, merges[0]).text, "nombre");
        for (row, column) in [(1, 1), (2, 1), (3, 2)] {
            assert_eq!(book.cell(&grid, row, column).text, "", "{row} {column}");
        }
        // También se ve desde una ventana que solo pilla su final.
        assert_eq!(grid.merges_in(3..4, 2..3).count(), 1);
        assert_eq!(grid.merges_in(0..1, 0..3).count(), 0);
        assert_eq!(grid.merges_in(0..4, 0..1).count(), 0);
    }

    #[test]
    fn un_bloque_con_filas_ocultas_encoge_y_uno_oculto_entero_no_esta() {
        let body = concat!(
            r#"<sheetData><row r="1" hidden="1"><c r="A1" t="str"><v>x</v></c></row>"#,
            r#"<row r="5" hidden="1"/></sheetData>"#,
            r#"<mergeCells><mergeCell ref="A1:A3"/><mergeCell ref="B5:C5"/></mergeCells>"#,
        );
        let book = book(body);
        let grid = book.grid(0);
        let merges: Vec<&Merge> = grid.merges_in(0..grid.rows(), 0..grid.columns()).collect();
        assert_eq!(merges.len(), 1);
        assert_eq!(merges[0].rows, 0..2);
        // Aunque su primera fila no se vea, el texto es el suyo.
        assert_eq!(book.merged(&grid, merges[0]).text, "x");
    }

    #[test]
    fn el_tramo_de_columnas_cubre_la_ventana_este_donde_este() {
        // Anchos muy distintos.
        let body = concat!(
            r#"<cols><col min="1" max="1" width="36"/><col min="2" max="3" width="2"/>"#,
            r#"<col min="4" max="4" width="20"/></cols>"#,
            r#"<sheetData><row r="1"><c r="L1"><v>1</v></c></row></sheetData>"#,
        );
        let grid = book(body).grid(0);
        let view = 300.0;
        for range in [0..12, 1..12, 0..1] {
            let start = grid.width_of(range.start);
            let end = grid.width_of(range.end);
            let count = grid.column_span(0.0, view, range.clone()).count;
            let mut offset = -50.0;
            while offset < end - start {
                let span = grid.column_span(offset, view, range.clone());
                assert_eq!(span.count, count, "{offset}");
                assert!(span.first >= range.start && span.first + span.count <= range.end);
                for index in range.clone() {
                    let column = grid.column(index).expect("columna");
                    let left = column.left - start;
                    if left < offset + view && left + column.width > offset {
                        assert!(
                            (span.first..span.first + span.count).contains(&index),
                            "{offset}: falta {index} en {span:?}"
                        );
                    }
                }
                offset += 5.3;
            }
        }
        assert_eq!(grid.column_span(0.0, 0.0, 0..12).count, 0);
        assert_eq!(grid.column_span(0.0, view, 3..3).count, 0);
        assert_eq!(grid.column_span(0.0, view, 20..30).count, 0);
    }

    #[test]
    fn una_hoja_sin_nada_no_tiene_rejilla() {
        let book = book("");
        let grid = book.grid(0);
        assert_eq!((grid.rows(), grid.columns()), (0, 0));
        assert_eq!(book.grid(7).rows(), 0);
        assert_eq!(book.cell(&grid, 0, 0).text, "");
    }

    #[test]
    fn el_texto_de_una_celda_va_en_una_linea_y_no_sin_fin() {
        let long = "ñ".repeat(2_000);
        let body = row(&format!(
            "<c r=\"A1\" t=\"str\"><v>uno&#10;dos&#9;tres</v></c><c r=\"B1\" t=\"str\"><v>{long}</v></c>"
        ));
        let book = book(&body);
        let grid = book.grid(0);
        assert_eq!(book.cell(&grid, 0, 0).text, "uno dos tres");
        assert_eq!(book.cell(&grid, 0, 1).text.chars().count(), MAX_CELL_TEXT);
        assert_eq!(grid.rows(), 1);
        let merged = grid.merges_in(0..1, 0..2).count();
        assert_eq!(merged, 0);
    }

    #[test]
    fn la_extension_llega_hasta_lo_que_se_ve() {
        let grid = book(TEN_BY_FIVE).grid(0);
        assert_eq!((grid.rows(), grid.columns()), (10, 5));
    }
}

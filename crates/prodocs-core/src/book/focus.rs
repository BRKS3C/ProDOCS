//! La búsqueda con enfoque en un libro: de cada hoja se ven las cabeceras y las unidades con
//! coincidencias (`PLANS.md`, «R2»).

use std::cmp::Reverse;
use std::ops::Range;

use super::{Book, Grid, Merge, Sheets, one_line, table};
use crate::search::SearchIndex;
use crate::xlsx::{Sheet, Value};

/// Lo más que puede medir una cabecera deducida de dónde empieza el primer bloque.
const MAX_HEADER: usize = 10;
/// Entre cuántas columnas de la izquierda se busca la de las etiquetas.
const LABEL_COLUMNS: usize = 3;

/// Una hoja preparada para buscar en ella mientras se escribe. Sus filas son las de la rejilla
/// entera: lo oculto no se busca, ni lo que tapa un bloque combinado.
pub struct SheetIndex {
    /// La fila de la hoja de cada una.
    rows: Vec<u32>,
    /// El texto de las celdas sueltas de cada fila.
    cells: SearchIndex,
    /// El texto de cada bloque combinado y las filas que ocupa.
    merged: SearchIndex,
    merged_rows: Vec<Range<usize>>,
    /// Los bloques de registro, ordenados.
    blocks: Vec<Range<usize>>,
    /// Cuántas filas de arriba son cabecera.
    header: usize,
}

/// Lo que queda a la vista de una hoja al buscar en ella.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Las filas de la hoja que se ven, en orden.
    rows: Vec<u32>,
    /// Cuántas de las primeras son de cabecera.
    header: usize,
    matches: usize,
}

impl Found {
    /// Cuántas unidades (bloques o filas sueltas) tienen alguna coincidencia.
    pub fn matches(&self) -> usize {
        self.matches
    }
}

impl SheetIndex {
    fn new(sheet: &Sheet, grid: &Grid) -> SheetIndex {
        let mut merged = SearchIndex::empty(grid.merges.len());
        let merged_rows = grid
            .merges
            .iter()
            .map(|merge| {
                let text = one_line(&sheet.text(merge.anchor.row, merge.anchor.column));
                merged.push([text.as_str()]);
                merge.rows.clone()
            })
            .collect();

        let blocks = record_blocks(grid);
        // La cabecera llega hasta donde empieza el primer bloque: los cuadrantes no siempre
        // inmovilizan todas sus filas de arriba. Sin bloques cerca, lo inmovilizado o la
        // primera fila.
        let frozen = grid.frozen_rows;
        let header = match blocks.iter().find(|block| block.end > frozen) {
            Some(block) if block.start <= MAX_HEADER => block.start,
            _ => frozen.max(1),
        };

        SheetIndex {
            rows: grid.rows.clone(),
            cells: loose_cells(sheet, grid),
            merged,
            merged_rows,
            blocks,
            header: header.min(grid.rows.len()),
        }
    }

    /// Filas sueltas, cada una por sí misma, con la primera como cabecera: las de una tabla.
    pub(super) fn of_rows(rows: Vec<u32>, cells: SearchIndex) -> SheetIndex {
        SheetIndex {
            header: rows.len().min(1),
            rows,
            cells,
            merged: SearchIndex::empty(0),
            merged_rows: Vec::new(),
            blocks: Vec::new(),
        }
    }

    /// Lo que se ve al buscar `query`: la cabecera y cada unidad con coincidencias, o nada si no
    /// las hay. `None` si no se busca nada: se ve todo.
    pub fn search(&self, query: &str) -> Option<Found> {
        let mut hits = self.cells.matching_rows(query)?;
        for merge in self.merged.matching_rows(query).unwrap_or_default() {
            hits.extend(self.merged_rows[merge].clone());
        }
        hits.sort_unstable();
        hits.dedup();

        let mut shown: Vec<usize> = (0..self.header).collect();
        let (mut matches, mut done) = (0, 0);
        for hit in hits {
            if hit < done {
                continue; // su unidad ya está
            }
            let unit = self.unit(hit);
            matches += 1;
            done = unit.end;
            shown.extend(unit.start.max(self.header)..unit.end);
        }
        let (header, shown) = match matches {
            0 => (0, Vec::new()),
            _ => (self.header, shown),
        };
        Some(Found {
            rows: shown.into_iter().map(|row| self.rows[row]).collect(),
            header,
            matches,
        })
    }

    /// El bloque de la fila `row` o, si no está en ninguno, ella sola.
    fn unit(&self, row: usize) -> Range<usize> {
        let after = self.blocks.partition_point(|block| block.start <= row);
        match after.checked_sub(1).map(|at| &self.blocks[at]) {
            Some(block) if block.end > row => block.clone(),
            _ => row..row + 1,
        }
    }
}

/// Los bloques de registro: las filas de las combinadas verticales de la columna de etiquetas,
/// que es la que más tiene de las primeras.
fn record_blocks(grid: &Grid) -> Vec<Range<usize>> {
    let in_column = |column: usize| {
        grid.merges
            .iter()
            .filter(move |merge| merge.columns.start == column && merge.rows.len() > 1)
    };
    let labels = (0..grid.columns().min(LABEL_COLUMNS))
        .max_by_key(|&column| (in_column(column).count(), Reverse(column)));
    labels.map_or_else(Vec::new, |column| {
        in_column(column).map(|merge| merge.rows.clone()).collect()
    })
}

/// El texto de las celdas que se ven y no tapa ningún bloque, una fila por fila de la rejilla.
fn loose_cells(sheet: &Sheet, grid: &Grid) -> SearchIndex {
    let mut index = SearchIndex::empty(grid.rows.len());
    let mut written = sheet.cells().peekable();
    // Los bloques que tocan la fila en la que se va.
    let mut merges = grid.merges.iter().peekable();
    let mut active: Vec<&Merge> = Vec::new();
    let mut line = Vec::new();
    for (row, &sheet_row) in grid.rows.iter().enumerate() {
        while let Some(merge) = merges.next_if(|merge| merge.rows.start <= row) {
            active.push(merge);
        }
        active.retain(|merge| merge.rows.end > row);

        line.clear();
        while let Some((at, cell)) = written.next_if(|(at, _)| at.row <= sheet_row as usize) {
            if at.row < sheet_row as usize || cell.value == Value::Empty {
                continue; // de una fila oculta, o sin nada
            }
            let Ok(column) = grid
                .columns
                .binary_search_by_key(&at.column, |shown| shown.index)
            else {
                continue; // columna oculta
            };
            if !active.iter().any(|merge| merge.columns.contains(&column)) {
                line.push(one_line(&sheet.shown(cell)));
            }
        }
        index.push(line.iter().map(String::as_str));
    }
    index
}

impl Book {
    /// Prepara la búsqueda en la hoja de la pestaña `tab`.
    pub fn index(&self, tab: usize) -> SheetIndex {
        match &self.sheets {
            Sheets::Excel { workbook, tabs } => {
                if let Some(&number) = tabs.get(tab) {
                    let sheet = &workbook.sheets()[number];
                    return SheetIndex::new(sheet, &Grid::new(number, sheet));
                }
            }
            Sheets::Table(table) if tab == 0 => return table::index(table),
            Sheets::Table(_) => {}
        }
        SheetIndex::of_rows(Vec::new(), SearchIndex::empty(0))
    }

    /// La rejilla de la pestaña `tab` reducida a lo que se ha encontrado en ella, con la cabecera
    /// fija.
    pub fn focused(&self, tab: usize, found: &Found) -> Grid {
        match &self.sheets {
            Sheets::Excel { workbook, tabs } => match tabs.get(tab) {
                Some(&number) => {
                    let sheet = &workbook.sheets()[number];
                    Grid::new(number, sheet).with_rows(sheet, found.rows.clone(), found.header)
                }
                None => Grid::empty(),
            },
            Sheets::Table(table) if tab == 0 => {
                table::grid(table, found.rows.clone(), found.header)
            }
            Sheets::Table(_) => Grid::empty(),
        }
    }

    /// Qué dice la búsqueda, con las coincidencias de cada pestaña.
    pub fn search_summary(&self, matches: &[usize]) -> String {
        let sheets = matches.iter().filter(|&&matches| matches > 0).count();
        let found = match (sheets, self.tabs().count()) {
            (0, _) => "Sin coincidencias".to_owned(),
            (_, 1) => match matches.iter().sum() {
                1 => "1 coincidencia".to_owned(),
                several => format!("{several} coincidencias"),
            },
            (_, all) => format!("Coincidencias en {sheets} de {all} hojas"),
        };
        format!("{found} · {}", self.state())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xlsx::testing::book_of;

    /// Una hoja: las celdas de texto (referencia y texto), las combinadas, cuántas filas
    /// inmovilizadas y lo que va antes de las filas (columnas) o dentro de ellas (filas ocultas).
    #[derive(Default)]
    struct Sheet<'a> {
        cells: &'a [(&'a str, &'a str)],
        merges: &'a [&'a str],
        frozen: usize,
        cols: &'a str,
        hidden_rows: &'a [usize],
    }

    impl Sheet<'_> {
        fn xml(&self) -> String {
            let mut xml = String::new();
            if self.frozen > 0 {
                xml.push_str(&format!(
                    "<sheetViews><sheetView><pane ySplit=\"{}\" state=\"frozen\"/>\
                     </sheetView></sheetViews>",
                    self.frozen
                ));
            }
            xml.push_str(self.cols);
            let mut rows: std::collections::BTreeMap<usize, String> = Default::default();
            for &(at, text) in self.cells {
                let digits = at.trim_start_matches(|c: char| c.is_ascii_alphabetic());
                let row: usize = digits.parse().expect("una fila");
                rows.entry(row)
                    .or_default()
                    .push_str(&format!("<c r=\"{at}\" t=\"str\"><v>{text}</v></c>"));
            }
            for &row in self.hidden_rows {
                rows.entry(row).or_default();
            }
            xml.push_str("<sheetData>");
            for (number, cells) in rows {
                let hidden = if self.hidden_rows.contains(&number) {
                    " hidden=\"1\""
                } else {
                    ""
                };
                xml.push_str(&format!("<row r=\"{number}\"{hidden}>{cells}</row>"));
            }
            xml.push_str("</sheetData>");
            if !self.merges.is_empty() {
                xml.push_str("<mergeCells>");
                for range in self.merges {
                    xml.push_str(&format!("<mergeCell ref=\"{range}\"/>"));
                }
                xml.push_str("</mergeCells>");
            }
            xml
        }
    }

    fn book(sheet: Sheet) -> Book {
        books(&[("Uno", sheet)])
    }

    fn books(sheets: &[(&str, Sheet)]) -> Book {
        let bodies: Vec<String> = sheets.iter().map(|(_, sheet)| sheet.xml()).collect();
        let all: Vec<(&str, &str, &str)> = sheets
            .iter()
            .zip(&bodies)
            .map(|((name, _), body)| (*name, "", body.as_str()))
            .collect();
        let workbook = crate::xlsx::read(&book_of(&all)).expect("se lee");
        Book::new("libro.xlsx".into(), 2_048, workbook)
    }

    /// Las filas que se ven (por su número en la hoja) y las coincidencias.
    fn search(book: &Book, query: &str) -> Option<(Vec<usize>, usize)> {
        let found = book.index(0).search(query)?;
        let grid = book.focused(0, &found);
        let rows = (0..grid.rows()).filter_map(|row| grid.row_number(row));
        Some((rows.collect(), found.matches()))
    }

    fn rows(book: &Book, query: &str) -> Vec<usize> {
        search(book, query).expect("se busca algo").0
    }

    /// Un cuadrante: dos cabeceras, tres bloques de 3 filas, los totales y una leyenda.
    fn roster(frozen: usize) -> Book {
        book(Sheet {
            cells: &[
                ("A1", "DICIEMBRE"),
                ("B1", "1"),
                ("C1", "2"),
                ("A2", "NOMBRE"),
                ("B2", "M"),
                ("C2", "X"),
                ("A3", "1001 ANA RUIZ"),
                ("B3", "7:00"),
                ("B4", "15:00"),
                ("A6", "1002 ESTEFANÍA MUÑOZ"),
                ("C6", "V"),
                ("B7", "23:00"),
                ("A9", "BEGOÑA SOLÍS"),
                ("B10", "CUR"),
                ("A12", "TOTAL HORAS"),
                ("A13", "TOTAL VACACIONES"),
                ("B14", "leyenda"),
                ("C14", "VACACIONES"),
                ("B15", "BAJA"),
            ],
            merges: &["A3:A5", "A6:A8", "A9:A11"],
            frozen,
            ..Sheet::default()
        })
    }

    #[test]
    fn se_ven_las_dos_cabeceras_y_el_bloque_de_la_persona() {
        // Los cuadrantes reales solo inmovilizan la primera fila.
        for frozen in [0, 1, 2] {
            let book = roster(frozen);
            assert_eq!(
                search(&book, "estefanía"),
                Some((vec![1, 2, 6, 7, 8], 1)),
                "inmovilizadas: {frozen}"
            );
        }
    }

    #[test]
    fn da_igual_en_que_celda_del_bloque_este() {
        let book = roster(1);
        assert_eq!(rows(&book, "cur"), [1, 2, 9, 10, 11]);
        assert_eq!(rows(&book, "15:00"), [1, 2, 3, 4, 5]);
        assert_eq!(rows(&book, "23:00"), [1, 2, 6, 7, 8]);
    }

    #[test]
    fn varias_coincidencias_en_un_bloque_cuentan_una() {
        let book = roster(1);
        // «an» está en Ana (bloque 1) y en Estefanía (bloque 2), no en Begoña.
        assert_eq!(search(&book, "an"), Some((vec![1, 2, 3, 4, 5, 6, 7, 8], 2)));
    }

    #[test]
    fn sin_acentos_ni_mayusculas_y_por_trozos() {
        let book = roster(1);
        for query in ["estefania", "ESTEFANÍA", "munoz", "  muÑoz ", "tefan"] {
            assert_eq!(rows(&book, query), [1, 2, 6, 7, 8], "{query}");
        }
        assert_eq!(rows(&book, "begona solis"), [1, 2, 9, 10, 11]);
    }

    #[test]
    fn lo_que_no_esta_no_deja_nada_ni_las_cabeceras() {
        let book = roster(1);
        assert_eq!(search(&book, "zzz"), Some((vec![], 0)));
    }

    #[test]
    fn una_busqueda_vacia_no_enfoca() {
        let book = roster(1);
        for query in ["", " ", " \t "] {
            assert_eq!(search(&book, query), None, "«{query}»");
        }
    }

    #[test]
    fn lo_que_solo_esta_en_las_cabeceras_deja_las_cabeceras() {
        let book = roster(1);
        assert_eq!(search(&book, "diciembre"), Some((vec![1, 2], 1)));
    }

    #[test]
    fn lo_que_esta_fuera_de_los_bloques_va_por_filas() {
        let book = roster(1);
        assert_eq!(rows(&book, "total"), [1, 2, 12, 13]);
        assert_eq!(rows(&book, "vacaciones"), [1, 2, 13, 14]);
    }

    #[test]
    fn sin_combinadas_la_unidad_es_la_fila_y_la_primera_es_la_cabecera() {
        let book = book(Sheet {
            cells: &[
                ("A1", "NOMBRE"),
                ("B1", "PUESTO"),
                ("A2", "Ana"),
                ("A3", "Berta"),
                ("A4", "Ana María"),
                ("A5", "Carlos"),
            ],
            ..Sheet::default()
        });
        assert_eq!(search(&book, "ana"), Some((vec![1, 2, 4], 2)));
        assert_eq!(rows(&book, "carlos"), [1, 5]);
    }

    #[test]
    fn sin_combinadas_las_inmovilizadas_son_la_cabecera() {
        let book = book(Sheet {
            cells: &[
                ("A1", "Título"),
                ("A2", "NOMBRE"),
                ("A3", "Ana"),
                ("A4", "Berta"),
            ],
            frozen: 2,
            ..Sheet::default()
        });
        assert_eq!(rows(&book, "berta"), [1, 2, 4]);
    }

    #[test]
    fn inmovilizar_de_mas_no_arrastra_el_primer_bloque() {
        // Inmovilizadas 4 filas, pero el primer bloque empieza en la 3.
        let book = roster(4);
        assert_eq!(rows(&book, "estefania"), [1, 2, 6, 7, 8]);
    }

    #[test]
    fn un_bloque_dentro_de_lo_inmovilizado_es_parte_de_la_cabecera() {
        let book = book(Sheet {
            cells: &[
                ("A1", "Título"),
                ("A2", "NOMBRE"),
                ("A4", "Ana"),
                ("A7", "Berta"),
            ],
            merges: &["A2:A3", "A4:A6", "A7:A9"],
            frozen: 3,
            ..Sheet::default()
        });
        assert_eq!(rows(&book, "berta"), [1, 2, 3, 7, 8, 9]);
    }

    #[test]
    fn la_columna_de_etiquetas_puede_no_ser_la_primera() {
        let book = book(Sheet {
            cells: &[
                ("A1", "N.º"),
                ("B1", "NOMBRE"),
                ("A2", "1"),
                ("B2", "Ana"),
                ("A5", "2"),
                ("B5", "Berta"),
            ],
            merges: &["B2:B4", "B5:B7"],
            ..Sheet::default()
        });
        assert_eq!(rows(&book, "berta"), [1, 5, 6, 7]);
    }

    #[test]
    fn lo_que_no_se_ve_no_se_encuentra() {
        let book = book(Sheet {
            cells: &[
                ("A1", "NOMBRE"),
                ("A2", "secreto en fila"),
                ("B3", "secreto en columna"),
                ("A4", "Ana"),
                ("C4", "tapado"),
                ("B5", "Berta"),
            ],
            merges: &["B4:C4"],
            cols: "<cols><col min=\"2\" max=\"2\" hidden=\"1\"/></cols>",
            hidden_rows: &[2],
            ..Sheet::default()
        });
        assert_eq!(rows(&book, "secreto"), [0usize; 0]);
        assert_eq!(rows(&book, "berta"), [0usize; 0]);
        // La C4 la tapa el bloque, que dice lo de B4 (vacía).
        assert_eq!(rows(&book, "tapado"), [0usize; 0]);
        assert_eq!(rows(&book, "ana"), [1, 4]);
    }

    #[test]
    fn el_texto_de_un_bloque_se_encuentra_en_todas_sus_filas() {
        // Una combinada que no está en la columna de etiquetas: se ven sus dos filas.
        let book = book(Sheet {
            cells: &[
                ("A1", "x"),
                ("A2", "Ana"),
                ("B5", "compartido"),
                ("A8", "cinco"),
            ],
            merges: &["A2:A3", "B5:B6"],
            ..Sheet::default()
        });
        assert_eq!(rows(&book, "compartido"), [1, 5, 6]);
    }

    #[test]
    fn una_coincidencia_no_pasa_de_una_celda_a_otra() {
        let book = book(Sheet {
            cells: &[("A1", "NOMBRE"), ("A2", "ab"), ("B2", "cd")],
            ..Sheet::default()
        });
        assert_eq!(rows(&book, "bc"), [0usize; 0]);
    }

    #[test]
    fn la_rejilla_enfocada_conserva_columnas_y_numeros_y_fija_las_cabeceras() {
        let book = roster(1);
        let full = book.grid(0);
        let found = book.index(0).search("estefania").expect("se busca");
        let grid = book.focused(0, &found);
        assert_eq!(grid.columns(), full.columns());
        assert_eq!(grid.frozen_columns(), full.frozen_columns());
        assert_eq!(grid.frozen_rows(), 2);
        assert_eq!(grid.row_number(2), Some(6));
        let merges: Vec<_> = grid.merges_in(0..grid.rows(), 0..grid.columns()).collect();
        assert_eq!(merges.len(), 1);
        assert_eq!(merges[0].rows, 2..5);
        assert_eq!(book.merged(&grid, merges[0]).text, "1002 ESTEFANÍA MUÑOZ");
        assert_eq!(book.cell(&grid, 3, 1).text, "23:00");
    }

    #[test]
    fn la_rejilla_enfocada_sin_nada_no_tiene_filas() {
        let book = roster(1);
        let found = book.index(0).search("zzz").expect("se busca");
        let grid = book.focused(0, &found);
        assert_eq!((grid.rows(), grid.frozen_rows()), (0, 0));
    }

    #[test]
    fn una_hoja_sin_nada_se_puede_buscar() {
        let book = book(Sheet::default());
        assert_eq!(search(&book, "a"), Some((vec![], 0)));
        assert_eq!(book.index(7).search("a").map(|f| f.matches()), Some(0));
    }

    #[test]
    fn el_resumen_dice_en_cuantas_hojas_hay_coincidencias() {
        let one = book(Sheet::default());
        assert_eq!(one.search_summary(&[0]), "Sin coincidencias · Solo lectura");
        assert_eq!(one.search_summary(&[1]), "1 coincidencia · Solo lectura");
        assert_eq!(one.search_summary(&[3]), "3 coincidencias · Solo lectura");
        let three = books(&[
            ("A", Sheet::default()),
            ("B", Sheet::default()),
            ("C", Sheet::default()),
        ]);
        assert_eq!(
            three.search_summary(&[0, 0, 0]),
            "Sin coincidencias · Solo lectura"
        );
        assert_eq!(
            three.search_summary(&[0, 4, 1]),
            "Coincidencias en 2 de 3 hojas · Solo lectura"
        );
    }
}

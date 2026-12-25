//! Libros XLSX (Excel): hojas, valores, fórmulas, celdas combinadas y lo que enseña cada
//! celda (su texto y su aspecto).
//!
//! Solo lee. El archivo no se toca: quien lo abre conserva sus bytes, y cada hoja recuerda de
//! qué parte del ZIP salió para que, al editar, se pueda reescribir solo esa.

mod format;
mod read;
mod styles;
mod xml;

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use crate::table::Table;

pub use read::read;

/// Un color opaco.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Color {
    /// De un número como `0xRRGGBB`.
    pub const fn rgb(value: u32) -> Color {
        let [_, red, green, blue] = value.to_be_bytes();
        Color { red, green, blue }
    }
}

/// Hacia dónde va el texto dentro de su celda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// El aspecto de una celda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// El color de fondo; sin él, el de la app.
    pub fill: Option<Color>,
    /// El color de la letra. Sin él, el de la app; sobre un relleno siempre hay uno.
    pub color: Option<Color>,
    pub bold: bool,
    pub align: Align,
}

/// Cuántas filas de arriba y columnas de la izquierda no se mueven al desplazarse.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Frozen {
    pub rows: usize,
    pub columns: usize,
}

/// Las dimensiones de una hoja de Excel.
const MAX_ROWS: usize = 1_048_576;
const MAX_COLUMNS: usize = 16_384;

/// Por qué no se puede leer un libro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No es un ZIP, o está cortado.
    NotZip,
    /// El envoltorio antiguo de Office: un `.xls`, o un `.xlsx` con contraseña.
    OldOrProtected,
    /// Un ZIP sin un libro dentro (un `.docx`, un `.zip` cualquiera…).
    NotWorkbook,
    /// Un `.xlsb`: el libro va en binario en lugar de en XML.
    Binary,
    /// Una parte del libro falta o no se entiende.
    Damaged(String),
    /// Una parte descomprimida no cabe.
    TooLarge,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotZip => {
                f.write_str("No es un libro de Excel: está incompleto o es otra cosa.")
            }
            Error::OldOrProtected => f.write_str(
                "Es un Excel antiguo (.xls) o está protegido con contraseña: todavía no se puede \
                 abrir.",
            ),
            Error::NotWorkbook => {
                f.write_str("Es un archivo comprimido, pero no lleva dentro un libro de Excel.")
            }
            Error::Binary => f.write_str("Es un Excel binario (.xlsb): todavía no se puede abrir."),
            Error::Damaged(part) => {
                write!(f, "El libro está dañado: no se puede leer «{part}».")
            }
            Error::TooLarge => f.write_str("El libro es demasiado grande para abrirlo."),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug)]
pub struct Workbook {
    sheets: Vec<Sheet>,
    date_1904: bool,
}

impl Workbook {
    /// Las hojas de cálculo, en el orden de sus pestañas. Las de gráfico no salen.
    pub fn sheets(&self) -> &[Sheet] {
        &self.sheets
    }

    /// Si las fechas se cuentan desde 1904 en lugar de desde 1900.
    pub fn date_1904(&self) -> bool {
        self.date_1904
    }
}

/// Una celda por su posición, contando desde 0: «B3» es la fila 2 y la columna 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRef {
    pub row: usize,
    pub column: usize,
}

impl CellRef {
    /// Lee una referencia como «B3» o «$AH$5».
    pub fn parse(text: &str) -> Option<CellRef> {
        let text = text.strip_prefix('$').unwrap_or(text);
        let letters = text.bytes().take_while(u8::is_ascii_alphabetic).count();
        let (letters, digits) = text.split_at(letters);
        let digits = digits.strip_prefix('$').unwrap_or(digits);
        if letters.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let mut column = 0;
        for letter in letters.bytes() {
            column = column * 26 + usize::from(letter.to_ascii_uppercase() - b'A') + 1;
            if column > MAX_COLUMNS {
                return None;
            }
        }
        let row: usize = digits.parse().ok()?;
        (1..=MAX_ROWS).contains(&row).then(|| CellRef {
            row: row - 1,
            column: column - 1,
        })
    }
}

impl fmt::Display for CellRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut letters = Vec::new();
        let mut column = self.column + 1;
        while column > 0 {
            column -= 1;
            letters.push(char::from(b'A' + (column % 26) as u8));
            column /= 26;
        }
        letters.iter().rev().try_for_each(|c| write!(f, "{c}"))?;
        write!(f, "{}", self.row + 1)
    }
}

/// Un rectángulo de celdas, con las dos esquinas dentro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRange {
    pub first: CellRef,
    pub last: CellRef,
}

impl CellRange {
    /// Lee un rango como «A3:A5»; una sola celda también vale.
    pub fn parse(text: &str) -> Option<CellRange> {
        let (first, last) = text.split_once(':').unwrap_or((text, text));
        let (first, last) = (CellRef::parse(first)?, CellRef::parse(last)?);
        Some(CellRange {
            first: CellRef {
                row: first.row.min(last.row),
                column: first.column.min(last.column),
            },
            last: CellRef {
                row: first.row.max(last.row),
                column: first.column.max(last.column),
            },
        })
    }

    pub fn contains(&self, cell: CellRef) -> bool {
        (self.first.row..=self.last.row).contains(&cell.row)
            && (self.first.column..=self.last.column).contains(&cell.column)
    }
}

impl fmt::Display for CellRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.first, self.last)
    }
}

/// Lo que hay guardado en una celda. El formato de número no se aplica aquí.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value<'a> {
    Empty,
    Number(f64),
    Text(&'a str),
    Bool(bool),
    /// Un error de cálculo, como `#DIV/0!`.
    Error(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formula<'a> {
    /// El texto de la fórmula, sin el `=`.
    Own(&'a str),
    /// La misma que la de otra celda, con las referencias desplazadas.
    Shared(CellRef),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell<'a> {
    /// En una celda con fórmula, el resultado que guardó quien escribió el archivo.
    pub value: Value<'a>,
    /// Su formato: un índice en `cellXfs` de `styles.xml`.
    pub style: u32,
    pub formula: Option<Formula<'a>>,
}

const BLANK: Cell<'static> = Cell {
    value: Value::Empty,
    style: 0,
    formula: None,
};

/// Muchos textos seguidos en una sola reserva de memoria.
#[derive(Debug, Default)]
struct Strings {
    text: String,
    ends: Vec<u32>,
}

impl Strings {
    fn push(&mut self, text: &str) -> Result<u32, Error> {
        let index = u32::try_from(self.ends.len()).map_err(|_| Error::TooLarge)?;
        self.text.push_str(text);
        let end = u32::try_from(self.text.len()).map_err(|_| Error::TooLarge)?;
        self.ends.push(end);
        Ok(index)
    }

    fn len(&self) -> usize {
        self.ends.len()
    }

    fn get(&self, index: u32) -> &str {
        let index = index as usize;
        let start = index.checked_sub(1).map_or(0, |i| self.ends[i]);
        &self.text[start as usize..self.ends[index] as usize]
    }
}

#[derive(Debug, Clone, Copy)]
enum StoredValue {
    Empty,
    Number(f64),
    /// En la tabla de textos del libro.
    Shared(u32),
    /// En los textos de la hoja.
    Text(u32),
    Bool(bool),
    Error(u32),
}

#[derive(Debug, Clone, Copy)]
enum StoredFormula {
    None,
    Own(u32),
    Shared(CellRef),
}

#[derive(Debug, Clone, Copy)]
struct Stored {
    column: u32,
    style: u32,
    value: StoredValue,
    formula: StoredFormula,
}

#[derive(Debug)]
pub struct Sheet {
    name: String,
    part: String,
    hidden: bool,
    /// Las celdas escritas, por filas y, en cada una, por columnas.
    cells: Vec<Stored>,
    /// Cada fila con celdas y dónde empiezan las suyas en `cells`.
    row_starts: Vec<(usize, usize)>,
    merges: Vec<CellRange>,
    rows: usize,
    columns: usize,
    shared: Arc<Strings>,
    own: Strings,
}

impl Sheet {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// La entrada del ZIP de la que salió la hoja.
    pub fn part(&self) -> &str {
        &self.part
    }

    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// Filas hasta la última con una celda escrita o combinada.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Columnas hasta la última con una celda escrita o combinada.
    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn merges(&self) -> &[CellRange] {
        &self.merges
    }

    /// La celda de una fila y una columna; vacía y sin formato si no está escrita.
    pub fn cell(&self, row: usize, column: usize) -> Cell<'_> {
        let Ok(found) = self.row_starts.binary_search_by_key(&row, |&(row, _)| row) else {
            return BLANK;
        };
        let cells = &self.cells[self.row_range(found)];
        cells
            .binary_search_by_key(&column, |cell| cell.column as usize)
            .map_or(BLANK, |found| self.show(&cells[found]))
    }

    /// Las celdas escritas, en orden de lectura.
    pub fn cells(&self) -> impl Iterator<Item = (CellRef, Cell<'_>)> {
        self.row_starts
            .iter()
            .enumerate()
            .flat_map(move |(index, &(row, _))| {
                self.cells[self.row_range(index)].iter().map(move |cell| {
                    let column = cell.column as usize;
                    (CellRef { row, column }, self.show(cell))
                })
            })
    }

    fn row_range(&self, index: usize) -> std::ops::Range<usize> {
        let end = self
            .row_starts
            .get(index + 1)
            .map_or(self.cells.len(), |&(_, start)| start);
        self.row_starts[index].1..end
    }

    /// El texto que enseñaría Excel en la celda: el número con su formato, o su valor si el
    /// formato no se sabe aplicar.
    pub fn text(&self, _row: usize, _column: usize) -> Cow<'_, str> {
        todo!()
    }

    pub fn look(&self, _row: usize, _column: usize) -> Look {
        todo!()
    }

    /// El ancho de una columna en caracteres, como lo guarda Excel.
    pub fn column_width(&self, _column: usize) -> f32 {
        todo!()
    }

    pub fn column_hidden(&self, _column: usize) -> bool {
        todo!()
    }

    pub fn row_hidden(&self, _row: usize) -> bool {
        todo!()
    }

    pub fn frozen(&self) -> Frozen {
        todo!()
    }

    /// El texto de la hoja para la rejilla, con las letras de Excel de cabecera. Llega hasta la
    /// última celda con un valor o un color de fondo, o combinada.
    pub fn table(&self) -> Result<Table, Error> {
        todo!()
    }

    fn show(&self, cell: &Stored) -> Cell<'_> {
        Cell {
            value: match cell.value {
                StoredValue::Empty => Value::Empty,
                StoredValue::Number(number) => Value::Number(number),
                StoredValue::Shared(index) => Value::Text(self.shared.get(index)),
                StoredValue::Text(index) => Value::Text(self.own.get(index)),
                StoredValue::Bool(value) => Value::Bool(value),
                StoredValue::Error(index) => Value::Error(self.own.get(index)),
            },
            style: cell.style,
            formula: match cell.formula {
                StoredFormula::None => None,
                StoredFormula::Own(index) => Some(Formula::Own(self.own.get(index))),
                StoredFormula::Shared(master) => Some(Formula::Shared(master)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_referencias_van_de_a1_a_la_ultima_celda_de_excel() {
        for (text, row, column) in [
            ("A1", 0, 0),
            ("Z1", 0, 25),
            ("AA1", 0, 26),
            ("AH5", 4, 33),
            ("XFD1048576", 1_048_575, 16_383),
        ] {
            let cell = CellRef { row, column };
            assert_eq!(CellRef::parse(text), Some(cell));
            assert_eq!(cell.to_string(), text);
        }
        assert_eq!(CellRef::parse("$b$3"), CellRef::parse("B3"));
    }

    #[test]
    fn lo_que_no_es_una_referencia_se_rechaza() {
        for text in [
            "",
            "A",
            "7",
            "A0",
            "1A",
            "A1B",
            "A-1",
            "XFE1",
            "AAAAAAAAAAAAAAAAAAAA1",
            "A1048577",
            "A99999999999999999999",
        ] {
            assert_eq!(CellRef::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn un_rango_va_de_su_primera_esquina_a_la_ultima() {
        let range = CellRange::parse("C5:A3").expect("un rango");
        assert_eq!(range.to_string(), "A3:C5");
        assert!(range.contains(CellRef::parse("B4").expect("celda")));
        assert!(!range.contains(CellRef::parse("D4").expect("celda")));
        assert_eq!(
            CellRange::parse("B2").expect("una celda").to_string(),
            "B2:B2"
        );
        assert_eq!(CellRange::parse("A:A"), None);
    }
}

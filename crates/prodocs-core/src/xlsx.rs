//! Libros de Excel: hojas, valores, fórmulas, celdas combinadas y lo que enseña cada celda (su
//! texto y su aspecto), y cambiar una celda, con sus totales al día, sin alterar lo demás. Los
//! `.xls` antiguos (`biff`) se leen al mismo modelo, solo para verlos.
//!
//! Leer no toca el archivo: quien lo abre conserva sus bytes, y cada hoja recuerda de qué parte
//! del ZIP salió para que, al editar, se reescriba solo esa.

mod biff;
mod calc;
mod edit;
mod format;
mod formula;
mod input;
pub(crate) mod read;
mod styles;
#[cfg(test)]
pub(crate) mod testing;
mod write;
pub(crate) mod xml;

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use crate::table::Table;
use format::Entry;
use styles::Styles;

pub use biff::{XlsError, read as read_xls};
pub use edit::{Change, EditError};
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
/// Lo más que puede tener la tabla de una hoja: celdas y bytes de texto.
const MAX_TABLE_CELLS: usize = 5_000_000;
const MAX_TABLE_TEXT: usize = 256 * 1024 * 1024;
/// El ancho de una columna de Excel a la que no se le ha puesto otro, en caracteres.
const DEFAULT_WIDTH: f32 = 9.140625;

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
    /// La entrada del ZIP con la lista de hojas.
    part: String,
    sheets: Vec<Sheet>,
    date_1904: bool,
    /// De un `.xls`: solo se puede ver.
    legacy: bool,
}

impl Workbook {
    /// Si es un Excel antiguo (`.xls`), que no se sabe cambiar.
    pub fn legacy(&self) -> bool {
        self.legacy
    }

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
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
        write!(f, "{}{}", column_name(self.column), self.row + 1)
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

/// Las letras de una columna, contando desde 0: A, B… Z, AA…
pub fn column_name(column: usize) -> String {
    let mut letters = Vec::new();
    let mut column = column + 1;
    while column > 0 {
        column -= 1;
        letters.push(char::from(b'A' + (column % 26) as u8));
        column /= 26;
    }
    letters.iter().rev().collect()
}

/// Un error de cálculo como lo escribe un Excel en español.
fn spanish_error(error: &str) -> &str {
    match error {
        "#DIV/0!" => "#¡DIV/0!",
        "#NAME?" => "#¿NOMBRE?",
        "#VALUE!" => "#¡VALOR!",
        "#REF!" => "#¡REF!",
        "#NUM!" => "#¡NUM!",
        "#NULL!" => "#¡NULO!",
        other => other,
    }
}

/// Lo que hay guardado en una celda. El formato de número no se aplica aquí: lo que se enseña
/// lo da [`Sheet::text`].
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
    styles: Arc<Styles>,
    date_1904: bool,
    /// Los tramos de columnas con algo propio (ancho, ocultas o estilo).
    column_spans: Vec<ColumnSpan>,
    default_width: f32,
    /// Ordenadas.
    hidden_rows: Vec<usize>,
    /// Las filas con un estilo para todas sus celdas, ordenadas.
    row_styles: Vec<(usize, u32)>,
    frozen: Frozen,
    /// Lo que no se puede cambiar aunque no tenga una fórmula propia.
    locks: Vec<(CellRange, EditError)>,
    has_formulas: bool,
}

/// Lo que dice un `<col>`: vale para las columnas de `first` a `last`.
#[derive(Debug, Clone, Copy)]
struct ColumnSpan {
    first: usize,
    last: usize,
    width: Option<f32>,
    hidden: bool,
    style: u32,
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
        self.stored(row, column)
            .map_or(BLANK, |cell| self.show(cell))
    }

    fn stored(&self, row: usize, column: usize) -> Option<&Stored> {
        let found = self
            .row_starts
            .binary_search_by_key(&row, |&(row, _)| row)
            .ok()?;
        let cells = &self.cells[self.row_range(found)];
        let found = cells
            .binary_search_by_key(&column, |cell| cell.column as usize)
            .ok()?;
        Some(&cells[found])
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

    /// Las celdas escritas de un rango, en orden de lectura, con su valor.
    fn within(&self, range: CellRange) -> impl Iterator<Item = (CellRef, Value<'_>)> {
        let first = self
            .row_starts
            .partition_point(|&(row, _)| row < range.first.row);
        self.row_starts[first..]
            .iter()
            .take_while(move |&&(row, _)| row <= range.last.row)
            .enumerate()
            .flat_map(move |(index, &(row, _))| {
                let cells = &self.cells[self.row_range(first + index)];
                let from =
                    cells.partition_point(|cell| (cell.column as usize) < range.first.column);
                cells[from..]
                    .iter()
                    .take_while(move |cell| cell.column as usize <= range.last.column)
                    .map(move |cell| {
                        let column = cell.column as usize;
                        (CellRef { row, column }, self.show(cell).value)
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
    pub fn text(&self, row: usize, column: usize) -> Cow<'_, str> {
        self.shown(self.cell(row, column))
    }

    /// Lo mismo con una celda ya encontrada.
    pub(crate) fn shown<'a>(&self, cell: Cell<'a>) -> Cow<'a, str> {
        let format = &self.styles.get(cell.style).format;
        match cell.value {
            Value::Empty => Cow::Borrowed(""),
            Value::Number(number) => Cow::Owned(format.number(number, self.date_1904)),
            Value::Text(text) => format.text(text),
            Value::Bool(true) => Cow::Borrowed("VERDADERO"),
            Value::Bool(false) => Cow::Borrowed("FALSO"),
            Value::Error(error) => Cow::Borrowed(spanish_error(error)),
        }
    }

    /// El aspecto de la celda. Una sin escribir toma el de su fila o el de su columna.
    pub fn look(&self, row: usize, column: usize) -> Look {
        let value = self.cell(row, column).value;
        let style = self.styles.get(self.style_at(row, column));
        let (format_color, natural) = match value {
            Value::Number(number) => (style.format.color(Some(number)), Align::Right),
            Value::Text(_) => (style.format.color(None), Align::Left),
            Value::Bool(_) | Value::Error(_) => (None, Align::Center),
            Value::Empty => (None, Align::Left),
        };
        const BLACK: Color = Color::rgb(0);
        let color = format_color.or(style.color);
        Look {
            fill: style.fill,
            // La letra negra es la de Excel por defecto: sin relleno, vale la de la app.
            color: match style.fill {
                Some(_) => color.or(Some(BLACK)),
                None => color.filter(|&color| color != BLACK),
            },
            bold: style.bold,
            align: style.align.unwrap_or(natural),
        }
    }

    /// El formato de una celda: el suyo y, si no está escrita, el de su fila o su columna.
    fn style_at(&self, row: usize, column: usize) -> u32 {
        self.stored(row, column).map_or_else(
            || match self.row_styles.binary_search_by_key(&row, |&(row, _)| row) {
                Ok(found) => self.row_styles[found].1,
                Err(_) => self.column_span(column).map_or(0, |span| span.style),
            },
            |cell| cell.style,
        )
    }

    /// Dónde se escribe al escribir en `at`: en un bloque combinado, en su primera celda.
    pub fn anchor(&self, at: CellRef) -> CellRef {
        self.merges
            .iter()
            .find(|merge| merge.contains(at))
            .map_or(at, |merge| merge.first)
    }

    /// Por qué no se puede cambiar una celda, si no se puede.
    pub fn locked(&self, row: usize, column: usize) -> Option<EditError> {
        let at = self.anchor(CellRef { row, column });
        if self.cell(at.row, at.column).formula.is_some() {
            return Some(EditError::Formula);
        }
        self.locks
            .iter()
            .find(|(range, _)| range.contains(at))
            .map(|(_, why)| why.clone())
    }

    /// Lo que se ofrece para editar una celda: aceptarlo tal cual no cambia nada. Es lo que hay
    /// en ella, no como se ve (ver [`Sheet::text`]); en un bloque combinado, lo del bloque.
    pub fn input(&self, row: usize, column: usize) -> String {
        let CellRef { row, column } = self.anchor(CellRef { row, column });
        match self.cell(row, column).value {
            Value::Empty => String::new(),
            Value::Text(text) => text.to_owned(),
            Value::Number(number) => {
                let entry = self.styles.get(self.style_at(row, column)).format.entry();
                input::number_input(number, entry, self.date_1904)
            }
            Value::Bool(true) => "VERDADERO".to_owned(),
            Value::Bool(false) => "FALSO".to_owned(),
            Value::Error(error) => spanish_error(error).to_owned(),
        }
    }

    fn has_formulas(&self) -> bool {
        self.has_formulas
    }

    /// Si la hoja guarda las horas como texto: hay textos que son una hora y ningún número con
    /// formato de hora.
    fn keeps_times_as_text(&self) -> bool {
        let mut texts = false;
        for (_, cell) in self.cells() {
            match cell.value {
                Value::Number(_) => {
                    let entry = self.styles.get(cell.style).format.entry();
                    if matches!(entry, Entry::Time { .. }) {
                        return false;
                    }
                }
                Value::Text(text) => texts = texts || input::is_time(text),
                _ => {}
            }
        }
        texts
    }

    fn column_span(&self, column: usize) -> Option<&ColumnSpan> {
        self.column_spans
            .iter()
            .find(|span| (span.first..=span.last).contains(&column))
    }

    /// El ancho de una columna en caracteres, como lo guarda Excel.
    pub fn column_width(&self, column: usize) -> f32 {
        self.column_span(column)
            .and_then(|span| span.width)
            .unwrap_or(self.default_width)
    }

    pub fn column_hidden(&self, column: usize) -> bool {
        self.column_span(column).is_some_and(|span| span.hidden)
    }

    pub fn row_hidden(&self, row: usize) -> bool {
        self.hidden_rows.binary_search(&row).is_ok()
    }

    pub fn frozen(&self) -> Frozen {
        self.frozen
    }

    /// El texto de la hoja para la rejilla, con las letras de Excel de cabecera. Llega hasta la
    /// última celda con un valor o un color de fondo, o combinada: las que solo tienen formato
    /// suelen seguir hasta el final de la hoja. Las filas y columnas ocultas van también.
    pub fn table(&self) -> Result<Table, Error> {
        let (rows, columns) = self.extent();
        if rows.saturating_mul(columns) > MAX_TABLE_CELLS {
            return Err(Error::TooLarge);
        }
        let mut table = Table::new((0..columns).map(column_name));
        let mut length = 0;
        let mut line = vec![Cow::Borrowed(""); columns];
        let mut written = 0;
        for row in 0..rows {
            line.fill(Cow::Borrowed(""));
            if self
                .row_starts
                .get(written)
                .is_some_and(|&(next, _)| next == row)
            {
                for cell in &self.cells[self.row_range(written)] {
                    if let Some(slot) = line.get_mut(cell.column as usize) {
                        *slot = self.shown(self.show(cell));
                        length += slot.len();
                    }
                }
                written += 1;
            }
            if length > MAX_TABLE_TEXT {
                return Err(Error::TooLarge);
            }
            table.push_row(&line);
        }
        Ok(table)
    }

    /// Cuántas filas y columnas ocupa lo que se ve: hasta la última celda con un valor o un
    /// color de fondo, o combinada.
    pub fn extent(&self) -> (usize, usize) {
        let (mut rows, mut columns) = (0, 0);
        for (at, cell) in self.cells() {
            if cell.value != Value::Empty || self.styles.get(cell.style).fill.is_some() {
                rows = rows.max(at.row + 1);
                columns = columns.max(at.column + 1);
            }
        }
        for merge in &self.merges {
            rows = rows.max(merge.last.row + 1);
            columns = columns.max(merge.last.column + 1);
        }
        (rows, columns)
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

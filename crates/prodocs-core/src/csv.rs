//! Un CSV o un TSV visto como tabla. No guarda el texto: al abrir recorre el archivo una vez para
//! saber dónde empieza cada fila, y cada celda se descifra cuando se enseña. Para cambiar una solo
//! se escribe de nuevo lo que ocupa (ver `edit`).

mod edit;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;

use crate::detect::{Encoding, Kind, detect};
use crate::document::Bytes;
use crate::search::SearchIndex;
use crate::text::decode;

/// Lo más que se descifra de una celda: el resto no cabe en ninguna pantalla.
pub const MAX_CELL: usize = 500;
/// Más columnas que estas no caben en ninguna hoja de cálculo.
const MAX_COLUMNS: usize = 16_384;
/// Cuántas filas del principio deciden el separador.
const SEPARATOR_SAMPLE: usize = 100;
/// Cuántas filas y celdas del principio deciden el ancho de las columnas.
const WIDTH_ROWS: usize = 200;
const WIDTH_CELLS: usize = 20_000;
/// Más letras que estas no ensanchan una columna.
const WIDTH_LETTERS: usize = 64;
/// Filas de las que se recuerda dónde está cada celda: las de una pantalla se piden seguidas.
const REMEMBERED: usize = 8;

const QUOTE: u16 = b'"' as u16;
const LINE_FEED: u16 = b'\n' as u16;
const CARRIAGE_RETURN: u16 = b'\r' as u16;

/// Lo que sugieren el nombre o el tipo de un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    Csv,
    Tsv,
}

/// Si el nombre o el tipo que da quien lo entrega dicen que es una tabla. Manda el nombre.
pub fn hint(name: &str, mime: Option<&str>) -> Option<Hint> {
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    match extension.as_deref() {
        Some("csv") => return Some(Hint::Csv),
        Some("tsv") => return Some(Hint::Tsv),
        _ => {}
    }
    let mime = mime?.split(';').next()?.trim().to_ascii_lowercase();
    match mime.as_str() {
        "text/csv"
        | "text/x-csv"
        | "text/comma-separated-values"
        | "application/csv"
        | "application/x-csv" => Some(Hint::Csv),
        "text/tab-separated-values" => Some(Hint::Tsv),
        _ => None,
    }
}

/// Por qué un archivo que parecía una tabla no se ve como tal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotTable {
    Empty,
    Binary,
    /// Una página web o un XML con nombre de tabla.
    Markup,
    UnclosedQuote,
    TooManyColumns,
}

impl NotTable {
    /// Lo que se avisa al enseñarlo de otra manera. De uno vacío no hay nada que decir.
    pub fn notice(self) -> Option<&'static str> {
        match self {
            NotTable::Empty => None,
            NotTable::Binary => Some("Este archivo no es un texto: no se puede ver como tabla."),
            NotTable::Markup => Some("Es una página web o un XML, no una tabla: se ve como texto."),
            NotTable::UnclosedQuote => Some(
                "Tiene unas comillas sin cerrar: no se puede ver como tabla y se ve como texto.",
            ),
            NotTable::TooManyColumns => {
                Some("Tiene demasiadas columnas para verse como tabla: se ve como texto.")
            }
        }
    }
}

/// El archivo como lo recorre el lector: de byte en byte o, en UTF-16, de dos en dos. Lo que
/// manda en una tabla es ASCII, y en UTF-8 y Windows-1252 ningún byte de otra letra se confunde
/// con ello.
#[derive(Clone, Copy)]
struct Units<'a> {
    bytes: &'a [u8],
    encoding: Encoding,
}

impl Units<'_> {
    fn width(self) -> usize {
        match self.encoding {
            Encoding::Utf16Le | Encoding::Utf16Be => 2,
            Encoding::Utf8 | Encoding::Windows1252 => 1,
        }
    }

    fn get(self, at: usize) -> Option<u16> {
        let pair = || match self.bytes.get(at..at + 2) {
            Some(&[first, second]) => Some([first, second]),
            _ => None,
        };
        match self.encoding {
            Encoding::Utf8 | Encoding::Windows1252 => self.bytes.get(at).map(|&b| b.into()),
            _ if at >= self.bytes.len() => None,
            // Un byte suelto al final no es ninguna de las letras que mandan.
            Encoding::Utf16Le => Some(pair().map_or(u16::MAX, u16::from_le_bytes)),
            Encoding::Utf16Be => Some(pair().map_or(u16::MAX, u16::from_be_bytes)),
        }
    }
}

/// Unas comillas que no se cierran.
#[derive(Debug)]
struct Unclosed;

/// Cómo acaba un campo.
enum End {
    Separator,
    Line,
    File,
}

/// Dónde acaba el campo que empieza en `start`, cómo y dónde sigue lo siguiente.
fn field(units: Units, start: usize, separator: u16) -> Result<(usize, End, usize), Unclosed> {
    let width = units.width();
    let mut at = start;
    if units.get(at) == Some(QUOTE) {
        at += width;
        loop {
            match units.get(at) {
                None => return Err(Unclosed),
                Some(QUOTE) if units.get(at + width) == Some(QUOTE) => at += 2 * width,
                Some(QUOTE) => break,
                Some(_) => at += width,
            }
        }
        at += width;
    }
    loop {
        match units.get(at) {
            None => {
                let end = units.bytes.len();
                return Ok((end, End::File, end));
            }
            Some(unit) if unit == separator => return Ok((at, End::Separator, at + width)),
            Some(CARRIAGE_RETURN) => {
                let line_feed = units.get(at + width) == Some(LINE_FEED);
                let next = at + width * if line_feed { 2 } else { 1 };
                return Ok((at, End::Line, next));
            }
            Some(LINE_FEED) => return Ok((at, End::Line, at + width)),
            Some(_) => at += width,
        }
    }
}

/// Recorre la fila que empieza en `at`, pasando por `each` lo que ocupa cada campo, con sus
/// comillas. Devuelve cuántos tiene y dónde empieza la siguiente.
fn record(
    units: Units,
    mut at: usize,
    separator: u16,
    mut each: impl FnMut(Range<usize>),
) -> Result<(usize, usize), Unclosed> {
    let mut count = 0;
    loop {
        let (end, how, next) = field(units, at, separator)?;
        each(at..end);
        count += 1;
        match how {
            End::Separator => at = next,
            End::Line | End::File => return Ok((count, next)),
        }
    }
}

/// Lo que dice el campo que ocupa `raw`: sin las comillas que lo envuelven y con las dobles como
/// una. No se descifran más de `limit` letras.
fn value(units: Units, raw: Range<usize>, limit: usize) -> String {
    let Units { bytes, encoding } = units;
    let mut out = String::new();
    let mut letters = 0;
    let mut at = raw.start;
    let mut quoted = units.get(at) == Some(QUOTE) && at < raw.end;
    if quoted {
        at += units.width();
    }
    while at < raw.end && letters < limit {
        let (c, length) = decode(bytes, at, encoding);
        at += length;
        if quoted && c == '"' {
            if at < raw.end && units.get(at) == Some(QUOTE) {
                at += units.width();
            } else {
                quoted = false; // lo que sigue va tal cual
                continue;
            }
        }
        out.push(c);
        letters += 1;
    }
    out
}

/// Una página web o un XML guardado con nombre de tabla.
fn is_markup(bytes: &[u8], encoding: Encoding, mut at: usize) -> bool {
    let mut start = String::new();
    while at < bytes.len() && start.len() < 16 {
        let (c, length) = decode(bytes, at, encoding);
        at += length;
        if !(start.is_empty() && c.is_whitespace()) {
            start.push(c.to_ascii_lowercase());
        }
    }
    ["<!doctype", "<html", "<?xml"]
        .iter()
        .any(|mark| start.starts_with(mark))
}

/// El separador que parte en celdas más filas del principio, todas en las mismas. En un empate,
/// el punto y coma antes que el tabulador y este antes que la coma: los decimales llevan comas.
fn guess_separator(units: Units, start: usize) -> u16 {
    let mut best = (0, 0, u16::from(b','));
    for separator in (*b";\t,").map(u16::from) {
        let mut rows_with = BTreeMap::<usize, usize>::new();
        let mut at = start;
        for _ in 0..SEPARATOR_SAMPLE {
            if at >= units.bytes.len() {
                break;
            }
            let Ok((fields, next)) = record(units, at, separator, |_| {}) else {
                break;
            };
            if fields > 1 {
                *rows_with.entry(fields).or_default() += 1;
            }
            at = next;
        }
        if let Some((rows, fields)) = rows_with.iter().map(|(&f, &r)| (r, f)).max()
            && (rows, fields) > (best.0, best.1)
        {
            best = (rows, fields, separator);
        }
    }
    best.2
}

/// Un archivo de valores separados, listo para verse como tabla.
pub struct CsvTable {
    bytes: Bytes,
    encoding: Encoding,
    bom: bool,
    separator: u16,
    /// El separador se ha deducido de lo que hay dentro, y al volver a abrirlo se deducirá otra
    /// vez.
    guessed: bool,
    /// Dónde empieza cada fila, en bytes del archivo.
    rows: Vec<usize>,
    columns: usize,
    /// Las letras de la celda más larga de cada columna, contando las primeras filas.
    widths: Vec<usize>,
    /// Dónde está cada celda de las últimas filas que se han pedido.
    remembered: RefCell<Vec<(usize, Vec<Range<usize>>)>>,
    #[cfg(test)]
    read: std::cell::Cell<usize>,
}

impl CsvTable {
    /// Lee los bytes como tabla, o dice por qué no lo son.
    pub fn open(bytes: Bytes, hint: Hint) -> Result<CsvTable, NotTable> {
        let kind = detect(&bytes);
        let Kind::Text { encoding, bom } = kind else {
            return Err(NotTable::Binary);
        };
        let start = kind.bom_length();
        if start >= bytes.len() {
            return Err(NotTable::Empty);
        }
        if is_markup(&bytes, encoding, start) {
            return Err(NotTable::Markup);
        }
        let units = Units {
            bytes: &bytes,
            encoding,
        };
        let separator = match hint {
            Hint::Tsv => u16::from(b'\t'),
            Hint::Csv => guess_separator(units, start),
        };

        let (mut rows, mut columns) = (Vec::new(), 0);
        let mut at = start;
        while at < bytes.len() {
            rows.push(at);
            let (fields, next) =
                record(units, at, separator, |_| {}).map_err(|Unclosed| NotTable::UnclosedQuote)?;
            columns = columns.max(fields);
            if columns > MAX_COLUMNS {
                return Err(NotTable::TooManyColumns);
            }
            at = next;
        }

        let mut table = CsvTable {
            bytes,
            encoding,
            bom,
            separator,
            guessed: hint == Hint::Csv,
            rows,
            columns,
            widths: Vec::new(),
            remembered: RefCell::default(),
            #[cfg(test)]
            read: std::cell::Cell::new(0),
        };
        table.widths = table.measure();
        Ok(table)
    }

    fn units(&self) -> Units<'_> {
        Units {
            bytes: &self.bytes,
            encoding: self.encoding,
        }
    }

    /// Dónde está cada celda de una fila.
    fn fields(&self, start: usize) -> Vec<Range<usize>> {
        #[cfg(test)]
        self.read.set(self.read.get() + 1);
        let mut fields = Vec::new();
        // Lo que se ha abierto no tiene comillas sin cerrar.
        let _ = record(self.units(), start, self.separator, |raw| fields.push(raw));
        fields
    }

    fn measure(&self) -> Vec<usize> {
        let sample = WIDTH_ROWS.min((WIDTH_CELLS / self.columns.max(1)).max(1));
        let mut widths = vec![0; self.columns];
        for &start in self.rows.iter().take(sample) {
            for (column, raw) in self.fields(start).into_iter().enumerate() {
                let letters = value(self.units(), raw, WIDTH_LETTERS).chars().count();
                widths[column] = widths[column].max(letters);
            }
        }
        widths
    }

    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    /// Las de la fila que más tiene.
    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn separator(&self) -> char {
        char::from(u8::try_from(self.separator).unwrap_or(b','))
    }

    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Empieza por la marca de orden.
    pub fn bom(&self) -> bool {
        self.bom
    }

    /// El tamaño del archivo.
    pub fn size(&self) -> u64 {
        self.bytes.len() as u64
    }

    /// Las letras de la celda más larga de una columna, contando las primeras filas.
    pub fn column_chars(&self, column: usize) -> usize {
        self.widths.get(column).copied().unwrap_or(0)
    }

    /// El texto de una celda; vacío si la fila no tiene tantas.
    pub fn cell(&self, row: usize, column: usize) -> String {
        let Some(&start) = self.rows.get(row) else {
            return String::new();
        };
        let mut remembered = self.remembered.borrow_mut();
        let at = match remembered.iter().position(|(known, _)| *known == row) {
            Some(at) => at,
            None => {
                if remembered.len() >= REMEMBERED {
                    remembered.remove(0);
                }
                remembered.push((row, self.fields(start)));
                remembered.len() - 1
            }
        };
        remembered[at]
            .1
            .get(column)
            .map_or_else(String::new, |raw| {
                value(self.units(), raw.clone(), MAX_CELL)
            })
    }

    /// Lo que dice cada celda, preparado para buscar en ellas mientras se escribe.
    pub fn index(&self) -> SearchIndex {
        let mut index = SearchIndex::empty(self.rows.len());
        let mut cells = Vec::new();
        for &start in &self.rows {
            cells.clear();
            cells.extend(self.fields(start).into_iter().map(|raw| {
                // Como se ve: en una fila de una línea, los saltos son espacios.
                value(self.units(), raw, MAX_CELL).replace(char::is_control, " ")
            }));
            index.push(cells.iter().map(String::as_str));
        }
        index
    }

    /// Cuántas filas se han descifrado desde que se abrió.
    #[cfg(test)]
    fn records_read(&self) -> usize {
        self.read.get()
    }
}

#[cfg(test)]
mod tests;

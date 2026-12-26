//! Una hoja: de sus registros a las celdas, las combinadas, las columnas, las filas y los
//! paneles.

use super::records::{Chunks, Record, Records};
use super::{BOF, EOF, Tab, XlsError, expect_bof};
use crate::xlsx::read::{Builder, Context};
use crate::xlsx::{
    CellRange, CellRef, ColumnSpan, Frozen, MAX_COLUMNS, MAX_ROWS, Sheet, Stored, StoredFormula,
    StoredValue,
};

const FORMULA: u16 = 0x0006;
const DEFCOLWIDTH: u16 = 0x0055;
const COLINFO: u16 = 0x007D;
const STANDARDWIDTH: u16 = 0x0099;
const PANE: u16 = 0x0041;
const MULRK: u16 = 0x00BD;
const MULBLANK: u16 = 0x00BE;
const RSTRING: u16 = 0x00D6;
const MERGEDCELLS: u16 = 0x00E5;
const LABELSST: u16 = 0x00FD;
const BLANK: u16 = 0x0201;
const NUMBER: u16 = 0x0203;
const LABEL: u16 = 0x0204;
const BOOLERR: u16 = 0x0205;
const STRING: u16 = 0x0207;
const ROW: u16 = 0x0208;
const WINDOW2: u16 = 0x023E;
const RK: u16 = 0x027E;

/// Columnas que puede decir un `COLINFO`: una hoja de este formato tiene 256.
const MOST_COLUMN_SPANS: usize = 1024;

/// La esquina por la que está desplazada la vista y lo que hay inmovilizado.
#[derive(Default)]
struct Window {
    /// Ya se ha visto la primera vista, que es la que cuenta.
    seen: bool,
    frozen: bool,
    top: usize,
    left: usize,
}

/// Los números que no caben en `NUMBER`: un entero o los bits de arriba de uno con decimales,
/// quizá en céntimos.
fn rk(bits: u32) -> f64 {
    let number = if bits & 2 != 0 {
        f64::from((bits as i32) >> 2)
    } else {
        f64::from_bits(u64::from(bits & !3) << 32)
    };
    if bits & 1 != 0 {
        number / 100.0
    } else {
        number
    }
}

/// El error de una celda, como lo escribe Excel en inglés: se traduce al enseñarlo.
fn error_name(code: u8) -> &'static str {
    match code {
        0x00 => "#NULL!",
        0x07 => "#DIV/0!",
        0x0F => "#VALUE!",
        0x17 => "#REF!",
        0x1D => "#NAME?",
        0x24 => "#NUM!",
        _ => "#N/A",
    }
}

struct Reader<'a> {
    context: &'a Context,
    builder: Builder,
    /// La celda de una fórmula cuyo texto viene en el registro siguiente, por su sitio en
    /// `builder.cells`.
    awaiting: Option<usize>,
    window: Window,
    /// La hoja dice el ancho por defecto exacto, que puede más que el de caracteres.
    standard_width: bool,
}

impl Reader<'_> {
    fn put(&mut self, row: u16, column: u16, style: u16, value: StoredValue) {
        let stored = Stored {
            column: u32::from(column),
            style: u32::from(style),
            value,
            formula: StoredFormula::None,
        };
        self.builder.cells.push((usize::from(row), stored));
    }

    fn own(&mut self, text: &str) -> Result<u32, XlsError> {
        self.builder.own.push(text).map_err(|_| XlsError::TooLarge)
    }

    /// Los tres primeros datos de una celda: fila, columna y estilo.
    fn place(data: &mut Chunks<'_>) -> Result<(u16, u16, u16), XlsError> {
        Ok((data.u16()?, data.u16()?, data.u16()?))
    }

    fn formula(&mut self, data: &mut Chunks<'_>) -> Result<(), XlsError> {
        let (row, column, style) = Self::place(data)?;
        let mut result = [0; 8];
        for byte in &mut result {
            *byte = data.u8()?;
        }
        // Un resultado que no es un número va marcado con los dos últimos bytes a uno.
        let value = if result[6..] == [0xFF, 0xFF] {
            match result[0] {
                0 | 3 => StoredValue::Text(self.own("")?),
                1 => StoredValue::Bool(result[2] != 0),
                _ => StoredValue::Error(self.own(error_name(result[2]))?),
            }
        } else {
            StoredValue::Number(f64::from_le_bytes(result))
        };
        self.awaiting =
            (result[0] == 0 && result[6..] == [0xFF, 0xFF]).then_some(self.builder.cells.len());
        self.put(row, column, style, value);
        Ok(())
    }

    fn cell<'r>(&mut self, record: Record<'r>, records: &mut Records<'r>) -> Result<(), XlsError> {
        let mut data = Chunks::single(record.data);
        match record.kind {
            BLANK => {
                let (row, column, style) = Self::place(&mut data)?;
                self.put(row, column, style, StoredValue::Empty);
            }
            MULBLANK | MULRK => {
                let (row, first) = (data.u16()?, data.u16()?);
                let size = if record.kind == MULBLANK { 2 } else { 6 };
                let count = record.data.len().saturating_sub(6) / size;
                for n in 0..count {
                    let style = data.u16()?;
                    let value = if record.kind == MULBLANK {
                        StoredValue::Empty
                    } else {
                        StoredValue::Number(rk(data.u32()?))
                    };
                    let column = u16::try_from(n)
                        .ok()
                        .and_then(|n| first.checked_add(n))
                        .ok_or(XlsError::Damaged)?;
                    self.put(row, column, style, value);
                }
            }
            NUMBER => {
                let (row, column, style) = Self::place(&mut data)?;
                let number = data.f64()?;
                self.put(row, column, style, StoredValue::Number(number));
            }
            RK => {
                let (row, column, style) = Self::place(&mut data)?;
                let number = rk(data.u32()?);
                self.put(row, column, style, StoredValue::Number(number));
            }
            LABELSST => {
                let (row, column, style) = Self::place(&mut data)?;
                let index = data.u32()?;
                if index as usize >= self.context.shared.len() {
                    return Err(XlsError::Damaged);
                }
                self.put(row, column, style, StoredValue::Shared(index));
            }
            LABEL | RSTRING => {
                let mut data = records.with_continuations(record)?;
                let (row, column, style) = Self::place(&mut data)?;
                let text = data.string()?;
                let index = self.own(&text)?;
                self.put(row, column, style, StoredValue::Text(index));
            }
            BOOLERR => {
                let (row, column, style) = Self::place(&mut data)?;
                let (value, is_error) = (data.u8()?, data.u8()?);
                let value = if is_error == 0 {
                    StoredValue::Bool(value != 0)
                } else {
                    StoredValue::Error(self.own(error_name(value))?)
                };
                self.put(row, column, style, value);
            }
            FORMULA => self.formula(&mut data)?,
            STRING => {
                if let Some(at) = self.awaiting.take() {
                    let text = records.with_continuations(record)?.string()?;
                    let index = self.own(&text)?;
                    self.builder.cells[at].1.value = StoredValue::Text(index);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn layout(&mut self, record: Record<'_>) -> Result<(), XlsError> {
        let mut data = Chunks::single(record.data);
        match record.kind {
            ROW => {
                let row = usize::from(data.u16()?);
                data.skip(10)?;
                let flags = data.u32()?;
                if flags & 0x20 != 0 {
                    self.builder.hidden_rows.push(row);
                }
                // El estilo de la fila solo cuenta si está marcado.
                if flags & 0x80 != 0 {
                    self.builder.row_styles.push((row, (flags >> 16) & 0x0FFF));
                }
            }
            COLINFO => {
                let (first, last) = (data.u16()?, data.u16()?);
                let (width, style) = (data.u16()?, data.u16()?);
                let flags = data.u16()?;
                if self.builder.column_spans.len() < MOST_COLUMN_SPANS {
                    self.builder.column_spans.push(ColumnSpan {
                        first: usize::from(first),
                        last: usize::from(last).min(MAX_COLUMNS - 1),
                        width: Some(f32::from(width) / 256.0),
                        hidden: flags & 1 != 0 || width == 0,
                        style: u32::from(style),
                    });
                }
            }
            DEFCOLWIDTH => {
                let characters = data.u16()?;
                // Ocho es el de siempre; con otro, Excel redondea a múltiplos de ocho píxeles.
                if characters != 8 && !self.standard_width {
                    let pixels = (u32::from(characters) * 7 + 5).div_ceil(8) * 8;
                    let width = (pixels as f32 / 7.0 * 256.0).floor() / 256.0;
                    self.builder.default_width = Some(width.min(255.0));
                }
            }
            STANDARDWIDTH => {
                self.standard_width = true;
                self.builder.default_width = Some(f32::from(data.u16()?) / 256.0);
            }
            MERGEDCELLS => {
                for _ in 0..data.u16()? {
                    let (top, bottom) = (data.u16()?, data.u16()?);
                    let (left, right) = (data.u16()?, data.u16()?);
                    let corner = |row, column| CellRef {
                        row: usize::from(row),
                        column: usize::from(column),
                    };
                    self.builder.merges.push(CellRange {
                        first: corner(top.min(bottom), left.min(right)),
                        last: corner(top.max(bottom), left.max(right)),
                    });
                }
            }
            WINDOW2 if !self.window.seen => {
                let options = data.u16()?;
                self.window = Window {
                    seen: true,
                    frozen: options & 0x0008 != 0,
                    top: usize::from(data.u16()?),
                    left: usize::from(data.u16()?),
                };
            }
            PANE if self.window.frozen => {
                let (columns, rows) = (data.u16()?, data.u16()?);
                let count = |split: u16, before: usize, most: usize| match split {
                    0 => 0,
                    split => (before + usize::from(split)).min(most),
                };
                self.builder.frozen = Frozen {
                    rows: count(rows, self.window.top, MAX_ROWS),
                    columns: count(columns, self.window.left, MAX_COLUMNS),
                };
                self.window.frozen = false;
            }
            _ => {}
        }
        Ok(())
    }
}

/// Lee la hoja de una pestaña.
pub(super) fn read(stream: &[u8], tab: Tab, context: &Context) -> Result<Sheet, XlsError> {
    if tab.offset >= stream.len() {
        return Err(XlsError::Damaged);
    }
    let mut records = Records::new(stream, tab.offset);
    expect_bof(records.next_record()?)?;
    let mut reader = Reader {
        context,
        builder: Builder::default(),
        awaiting: None,
        window: Window::default(),
        standard_width: false,
    };
    // Las hojas pueden llevar dentro un gráfico, con su principio y su fin.
    let mut inside = 0usize;
    loop {
        let record = records.next_record()?.ok_or(XlsError::Damaged)?;
        match record.kind {
            BOF => inside += 1,
            EOF if inside == 0 => break,
            EOF => inside -= 1,
            _ if inside > 0 => {}
            FORMULA | MULRK | MULBLANK | RSTRING | LABELSST | BLANK | NUMBER | LABEL | BOOLERR
            | STRING | RK => reader.cell(record, &mut records)?,
            _ => reader.layout(record)?,
        }
    }
    Ok(reader
        .builder
        .finish(tab.name, String::new(), tab.hidden, context))
}

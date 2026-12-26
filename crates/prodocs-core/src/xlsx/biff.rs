//! Los libros de Excel 97-2003 (`.xls`): registros BIFF8 dentro de un archivo compuesto. Se leen
//! al mismo modelo que los XLSX, así que se ven y se busca en ellos igual, pero solo se ven.
//!
//! Se lee lo mismo que de un XLSX: valores (de las fórmulas, el resultado guardado), combinadas,
//! formatos de número, rellenos, color y negrita de la letra, alineación, anchos, filas y
//! columnas ocultas y paneles inmovilizados. No se leen los colores de tema que Excel 2007 y
//! posteriores añaden aparte: se ven los de la paleta, como en Excel 2003.

mod records;
mod sheet;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io::{Cursor, Read};
use std::sync::Arc;

use self::records::{Chunks, Record, Records};
use super::format::{NumberFormat, builtin};
use super::read::Context;
use super::styles::{Style, Styles, indexed};
use super::{Align, Color, Strings, Workbook};

/// Los tipos de registro que se leen de lo que vale para todo el libro.
const EOF: u16 = 0x000A;
const DATEMODE: u16 = 0x0022;
const FILEPASS: u16 = 0x002F;
const FONT: u16 = 0x0031;
const BOUNDSHEET: u16 = 0x0085;
const PALETTE: u16 = 0x0092;
const XF: u16 = 0x00E0;
const SST: u16 = 0x00FC;
const FORMAT: u16 = 0x041E;
const BOF: u16 = 0x0809;

/// La versión de Excel 97 en adelante.
const BIFF8: u16 = 0x0600;
/// El color de la letra que pone cada app: ninguno.
const AUTOMATIC: u16 = 0x7FFF;

/// Por qué no se puede leer un `.xls`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XlsError {
    /// No es un archivo compuesto entero.
    NotCompound,
    /// Lo es, pero no lleva un libro dentro (un `.doc`, por ejemplo).
    NotWorkbook,
    /// Lleva contraseña.
    Protected,
    /// De antes de Excel 97.
    TooOld,
    Damaged,
    TooLarge,
}

impl fmt::Display for XlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            XlsError::NotCompound | XlsError::Damaged => {
                "Es un Excel antiguo (.xls) incompleto o dañado: no se puede abrir como hoja de \
                 cálculo."
            }
            XlsError::NotWorkbook => "No lleva dentro un libro de Excel.",
            XlsError::Protected => "Está protegido con contraseña: todavía no se puede abrir.",
            XlsError::TooOld => {
                "Es un Excel antiguo (.xls) de antes de 1997: todavía no se puede abrir como hoja \
                 de cálculo."
            }
            XlsError::TooLarge => "El libro es demasiado grande para abrirlo.",
        })
    }
}

impl std::error::Error for XlsError {}

/// Lee un libro de Excel 97-2003. `bytes` no se modifica.
pub fn read(bytes: &[u8]) -> Result<Workbook, XlsError> {
    let stream = workbook_stream(bytes)?;
    let globals = Globals::read(&stream)?;
    let context = Context {
        styles: Arc::new(globals.styles()),
        shared: Arc::new(globals.shared),
        date_1904: globals.date_1904,
    };
    let mut seen = HashSet::new();
    let mut sheets = Vec::new();
    for tab in globals.sheets {
        // Dos pestañas no comparten hoja: un archivo que lo dijera la haría leer sin fin.
        if !seen.insert(tab.offset) {
            return Err(XlsError::Damaged);
        }
        sheets.push(sheet::read(&stream, tab, &context)?);
    }
    if sheets.is_empty() {
        return Err(XlsError::Damaged);
    }
    Ok(Workbook {
        part: String::new(),
        sheets,
        date_1904: context.date_1904,
        legacy: true,
    })
}

/// El flujo del libro, sacado del archivo compuesto.
fn workbook_stream(bytes: &[u8]) -> Result<Vec<u8>, XlsError> {
    let mut file =
        cfb::CompoundFile::open(Cursor::new(bytes)).map_err(|_| XlsError::NotCompound)?;
    // Así va un XLSX con contraseña: cifrado dentro de un archivo compuesto.
    if file.is_stream("/EncryptedPackage") {
        return Err(XlsError::Protected);
    }
    let name = ["/Workbook", "/Book"]
        .into_iter()
        .find(|name| file.is_stream(name))
        .ok_or(XlsError::NotWorkbook)?;
    let mut entry = file.open_stream(name).map_err(|_| XlsError::Damaged)?;
    let length = entry.len();
    if length > bytes.len() as u64 {
        return Err(XlsError::Damaged);
    }
    let mut stream = Vec::new();
    entry
        .read_to_end(&mut stream)
        .map_err(|_| XlsError::Damaged)?;
    if stream.len() as u64 != length {
        return Err(XlsError::Damaged);
    }
    Ok(stream)
}

/// El primer registro de un libro o de una hoja: dice de qué versión de Excel es.
fn expect_bof(record: Option<Record<'_>>) -> Result<(), XlsError> {
    let Some(record) = record else {
        return Err(XlsError::Damaged);
    };
    match record.kind {
        BOF => match Chunks::single(record.data).u16()? {
            BIFF8 => Ok(()),
            _ => Err(XlsError::TooOld),
        },
        // Los `BOF` de Excel 2, 3 y 4.
        0x0009 | 0x0209 | 0x0409 => Err(XlsError::TooOld),
        _ => Err(XlsError::Damaged),
    }
}

/// Una pestaña: dónde empieza su hoja en el flujo.
struct Tab {
    offset: usize,
    name: String,
    hidden: bool,
}

struct Font {
    bold: bool,
    color: u16,
}

/// Lo que se usa de un estilo de celda (`XF`).
struct CellFormat {
    font: u16,
    format: u16,
    align: u8,
    pattern: u8,
    foreground: u16,
}

/// Lo que vale para todo el libro.
#[derive(Default)]
struct Globals {
    sheets: Vec<Tab>,
    shared: Strings,
    date_1904: bool,
    fonts: Vec<Font>,
    formats: HashMap<u16, String>,
    cells: Vec<CellFormat>,
    /// Los colores propios, a partir del 8 de la paleta.
    palette: Vec<Color>,
}

impl Globals {
    fn read(stream: &[u8]) -> Result<Globals, XlsError> {
        let mut records = Records::new(stream, 0);
        expect_bof(records.next_record()?)?;
        let mut globals = Globals::default();
        loop {
            let record = records.next_record()?.ok_or(XlsError::Damaged)?;
            let mut data = Chunks::single(record.data);
            match record.kind {
                EOF => return Ok(globals),
                FILEPASS => return Err(XlsError::Protected),
                DATEMODE => globals.date_1904 = data.u16()? == 1,
                BOUNDSHEET => {
                    let offset = data.u32()? as usize;
                    let state = data.u8()?;
                    // Las hojas de gráfico o de macros no tienen celdas que enseñar.
                    if data.u8()? != 0 {
                        continue;
                    }
                    let name = data.short_string()?;
                    globals.sheets.push(Tab {
                        offset,
                        name,
                        hidden: state & 3 != 0,
                    });
                }
                FONT => {
                    data.skip(4)?;
                    let color = data.u16()?;
                    let bold = data.u16()? >= 600;
                    globals.fonts.push(Font { bold, color });
                }
                FORMAT => {
                    let mut data = records.with_continuations(record)?;
                    let id = data.u16()?;
                    globals.formats.insert(id, data.string()?);
                }
                XF => {
                    let font = data.u16()?;
                    let format = data.u16()?;
                    data.skip(2)?;
                    let align = data.u8()? & 7;
                    data.skip(7)?;
                    let pattern = (data.u32()? >> 26) as u8;
                    let foreground = data.u16()? & 0x7F;
                    globals.cells.push(CellFormat {
                        font,
                        format,
                        align,
                        pattern,
                        foreground,
                    });
                }
                PALETTE => {
                    let count = data.u16()?;
                    globals.palette.clear();
                    for _ in 0..count {
                        let value = data.u32()?.to_le_bytes();
                        globals.palette.push(Color {
                            red: value[0],
                            green: value[1],
                            blue: value[2],
                        });
                    }
                }
                SST => {
                    let mut chunks = records.with_continuations(record)?;
                    chunks.skip(4)?;
                    let count = chunks.u32()?;
                    for _ in 0..count {
                        let text = chunks.string()?;
                        globals.shared.push(&text).map_err(|_| XlsError::TooLarge)?;
                    }
                }
                _ => {}
            }
        }
    }

    fn color(&self, index: u16) -> Option<Color> {
        if index == AUTOMATIC {
            return None;
        }
        let index = usize::from(index);
        index
            .checked_sub(8)
            .and_then(|custom| self.palette.get(custom).copied())
            .or_else(|| indexed(index))
    }

    fn styles(&self) -> Styles {
        let mut formats = HashMap::new();
        let cells = self
            .cells
            .iter()
            .map(|cell| {
                let format = formats.entry(cell.format).or_insert_with(|| {
                    let code = self.formats.get(&cell.format).map(String::as_str);
                    Arc::new(NumberFormat::parse(
                        code.unwrap_or_else(|| builtin(u32::from(cell.format))),
                    ))
                });
                // La fuente 4 no existe: las de después van un sitio antes.
                let font = usize::from(cell.font);
                let font = self.fonts.get(font - usize::from(font > 4));
                Style {
                    format: Arc::clone(format),
                    // Solo los rellenos sólidos.
                    fill: (cell.pattern == 1)
                        .then(|| self.color(cell.foreground))
                        .flatten(),
                    color: font.and_then(|font| self.color(font.color)),
                    bold: font.is_some_and(|font| font.bold),
                    align: match cell.align {
                        1 | 5 => Some(Align::Left),
                        2 | 6 | 7 => Some(Align::Center),
                        3 => Some(Align::Right),
                        _ => None,
                    },
                }
            })
            .collect();
        Styles::new(cells)
    }
}

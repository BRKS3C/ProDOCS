//! Los mismos libros, como los guarda Excel 97-2003: BIFF8 dentro de un archivo compuesto. Se
//! escriben aquí a mano, sin nada de la lógica de la app, para que lo que lea la app se compare
//! con lo que describen los datos de `xlsx_fixtures.rs` y no con lo que ella misma escribiría.
//!
//! Se comprueban con un lector independiente (`xlrd`); ver `SKILLS.md`, «XLS: leerlo y generar
//! los de prueba».

use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Write};

use prodocs_core::xlsx::CellRange;

use super::{Content, Result_, Sheet};

/// Los primeros XF de un libro de Excel son los de estilo y la celda sin formato; los de las
/// celdas van detrás.
const PLAIN_XF: u16 = 15;

/// El XF de un índice de estilo de `xlsx_fixtures.rs`.
fn xf_of(style: u32) -> u16 {
    match style {
        0 => PLAIN_XF,
        other => PLAIN_XF + other as u16,
    }
}

/// Lo más que puede llevar la parte de datos de un registro.
const MAX_RECORD: usize = 8224;

/// Un estilo de celda: formato, fuente, color de fondo (su sitio en la paleta) y alineación.
struct Xf {
    format: u16,
    font: usize,
    fill: Option<u16>,
    align: u8,
}

const fn xf(format: u16, font: usize, fill: Option<u16>, align: u8) -> Xf {
    Xf {
        format,
        font,
        fill,
        align,
    }
}

/// Negrita y color (en la paleta; `AUTO` es el de la app).
type Font = (bool, u16);

const AUTO: u16 = 0x7FFF;
const WHITE: u16 = 9;
const RED: u16 = 10;
const BLUE: u16 = 12;
const YELLOW: u16 = 13;
const GREY: u16 = 22;
const SKY: u16 = 40;
const GREEN: u16 = 50;
const ACCENT: u16 = 54;
const PALE: u16 = 55;

const CENTER: u8 = 2;

/// Lo que cambia de la paleta de Excel, para tener los colores de los XLSX.
const PALETTE_CHANGES: [(u16, u32); 6] = [
    (GREY, 0xD9D9D9),
    (SKY, 0x00B0F0),
    (GREEN, 0x92D050),
    (ACCENT, 0x336699),
    (PALE, 0xD1E0F0),
    // El tema del libro de formatos.
    (YELLOW, 0xFFFF00),
];

/// Los estilos de un libro: los formatos propios, las fuentes y los de celda.
struct Styles {
    formats: &'static [(u16, &'static str)],
    fonts: &'static [Font],
    xfs: &'static [Xf],
}

/// Los de los cuadrantes (`styles_xml`).
const ROSTER: Styles = Styles {
    formats: &[(164, "h:mm"), (165, "[h]:mm")],
    fonts: &[(false, AUTO), (true, AUTO)],
    xfs: &[
        xf(0, 0, None, 0),
        xf(0, 1, Some(GREY), 0),
        xf(164, 0, None, 0),
        xf(165, 1, None, 0),
        xf(0, 1, None, 0),
        xf(0, 0, Some(YELLOW), 0),
        xf(0, 0, Some(RED), 0),
        xf(0, 0, Some(SKY), 0),
        xf(0, 0, Some(GREEN), 0),
        xf(1, 0, None, 0),
    ],
};

/// Los del libro de formatos (`formats_styles`).
const FORMATS: Styles = Styles {
    formats: &[
        (164, "hh:mm"),
        (165, "[h]:mm"),
        (166, r"[$-C0A]h\:mm"),
        (167, r"[$-C0A]mmm\-yy"),
        (168, r"[$-F800]dddd\,\ mmmm\ dd\,\ yyyy"),
        (169, "#,##0.00\\ \"€\";[Red]\\-#,##0.00\\ \"€\""),
        (170, "0;-0;;@"),
    ],
    fonts: &[(false, AUTO), (true, WHITE), (false, BLUE)],
    xfs: &[
        xf(0, 0, None, 0),
        xf(0, 1, Some(ACCENT), CENTER),
        xf(20, 0, None, 0),
        xf(164, 0, None, 0),
        xf(165, 0, None, 0),
        xf(166, 0, None, 0),
        xf(14, 0, None, 0),
        xf(167, 0, None, 0),
        xf(168, 0, None, 0),
        xf(3, 0, None, 0),
        xf(2, 0, None, 0),
        xf(169, 0, None, 0),
        xf(10, 0, None, 0),
        xf(11, 0, None, 0),
        xf(20, 0, Some(PALE), 0),
        xf(0, 2, Some(YELLOW), 0),
        xf(0, 0, Some(GREY), 0),
        xf(170, 0, None, 0),
        xf(0, 0, None, CENTER),
    ],
};

/// Lo que en los XLSX dicen `sheetViews`, `sheetFormatPr`, `cols` y los atributos de las filas.
struct Layout {
    /// Filas y columnas inmovilizadas.
    frozen: (u16, u16),
    /// El ancho por defecto en caracteres, si no es el de Excel.
    default_width: Option<u16>,
    /// Primera y última columna, ancho en caracteres, oculta y estilo.
    columns: &'static [(u16, u16, f32, bool, u32)],
    /// Filas ocultas y con estilo propio, contando desde 1.
    hidden_rows: &'static [u32],
    row_styles: &'static [(u32, u32)],
}

const ROSTER_LAYOUT: Layout = Layout {
    frozen: (2, 0),
    default_width: None,
    columns: &[
        (0, 0, 36.0, false, 0),
        (1, 32, 9.5, false, 0),
        (33, 33, 11.5, false, 0),
    ],
    hidden_rows: &[],
    row_styles: &[],
};

const FORMATS_LAYOUT: Layout = Layout {
    frozen: (1, 1),
    default_width: Some(11),
    columns: &[
        (0, 0, 24.0, false, 0),
        (1, 1, 14.5, false, 0),
        (2, 2, 9.0, true, 0),
        (3, 4, 6.0, false, 14),
    ],
    hidden_rows: &[17],
    row_styles: &[(18, 16)],
};

fn record(out: &mut Vec<u8>, kind: u16, data: &[u8]) {
    assert!(data.len() <= MAX_RECORD, "un registro demasiado largo");
    out.extend(kind.to_le_bytes());
    out.extend((data.len() as u16).to_le_bytes());
    out.extend(data);
}

fn words(values: &[u16]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

/// Los caracteres de un texto de BIFF8: en un byte si caben, y en UTF-16 si no.
fn characters(text: &str) -> (bool, Vec<u8>) {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.iter().all(|&unit| unit <= 0xFF) {
        (false, units.iter().map(|&unit| unit as u8).collect())
    } else {
        (true, words(&units))
    }
}

/// Un texto con su largo en dos bytes (`XLUnicodeString`).
fn long_string(text: &str) -> Vec<u8> {
    let (wide, bytes) = characters(text);
    let mut out = words(&[text.encode_utf16().count() as u16]);
    out.push(u8::from(wide));
    out.extend(bytes);
    out
}

/// Un texto con su largo en un byte (`ShortXLUnicodeString`).
fn short_string(text: &str) -> Vec<u8> {
    let (wide, bytes) = characters(text);
    let mut out = vec![text.encode_utf16().count() as u8, u8::from(wide)];
    out.extend(bytes);
    out
}

fn bof(out: &mut Vec<u8>, kind: u16) {
    let mut data = words(&[0x0600, kind, 0x0DBB, 0x07CC]);
    data.extend(0x0000_00C1u32.to_le_bytes());
    data.extend(0x0000_0006u32.to_le_bytes());
    record(out, 0x0809, &data);
}

fn font(out: &mut Vec<u8>, (bold, color): Font) {
    let weight = if bold { 700 } else { 400 };
    let mut data = words(&[220, 0, color, weight, 0]);
    data.extend([0, 2, 0, 0]);
    data.extend(short_string("Calibri"));
    record(out, 0x0031, &data);
}

/// Una fuente se nombra por su posición, saltándose el 4.
fn font_index(position: usize) -> u16 {
    (if position < 4 { position } else { position + 1 }) as u16
}

fn xf_record(out: &mut Vec<u8>, font: u16, format: u16, fill: Option<u16>, align: u8, style: bool) {
    let flags: u16 = if style { 0xFFF5 } else { 0x0001 };
    let mut data = words(&[font, format, flags]);
    data.extend([align | 0x20, 0, 0, 0xFC]);
    data.extend(words(&[0, 0]));
    let pattern = u32::from(fill.is_some());
    data.extend((pattern << 26).to_le_bytes());
    let foreground = fill.unwrap_or(64);
    data.extend((foreground | (65 << 7)).to_le_bytes());
    record(out, 0x00E0, &data);
}

/// La tabla de textos, partida en registros `CONTINUE` cada `limit` bytes. Una cadena partida
/// repite al principio del siguiente si sus caracteres ocupan uno o dos bytes.
fn shared_strings(out: &mut Vec<u8>, texts: &[String], total: u32, limit: usize) {
    let mut chunks = vec![Vec::new()];
    let first = chunks.last_mut().expect("uno");
    first.extend(total.to_le_bytes());
    first.extend((texts.len() as u32).to_le_bytes());
    for text in texts {
        let (wide, bytes) = characters(text);
        // La cabecera de una cadena no se parte.
        if chunks.last().expect("uno").len() + 3 > limit {
            chunks.push(Vec::new());
        }
        let chunk = chunks.last_mut().expect("uno");
        chunk.extend((text.encode_utf16().count() as u16).to_le_bytes());
        chunk.push(u8::from(wide));
        let size = if wide { 2 } else { 1 };
        let mut rest = bytes.as_slice();
        loop {
            let chunk = chunks.last_mut().expect("uno");
            let room = limit.saturating_sub(chunk.len()) / size * size;
            let (now, later) = rest.split_at(room.min(rest.len()));
            chunk.extend(now);
            rest = later;
            if rest.is_empty() {
                break;
            }
            chunks.push(vec![u8::from(wide)]);
        }
    }
    for (n, chunk) in chunks.iter().enumerate() {
        record(out, if n == 0 { 0x00FC } else { 0x003C }, chunk);
    }
}

/// Un número como `RK`, si cabe sin perder nada: entero, en céntimos o con los bits bajos a cero.
fn rk(number: f64) -> Option<u32> {
    let whole = |value: f64| {
        (value.fract() == 0.0 && (-536_870_912.0..536_870_912.0).contains(&value))
            .then_some((value as i32) << 2)
    };
    if let Some(bits) = whole(number) {
        return Some(bits as u32 | 2);
    }
    let bits = number.to_bits();
    if bits & 0x3_FFFF_FFFF == 0 {
        return Some((bits >> 32) as u32);
    }
    let cents = number * 100.0;
    if cents / 100.0 == number
        && let Some(bits) = whole(cents)
    {
        return Some(bits as u32 | 3);
    }
    None
}

/// Con `master`, la fórmula la comparte y la define la de esa celda.
fn formula(
    out: &mut Vec<u8>,
    (row, column, style): (u16, u16, u16),
    value: [u8; 8],
    master: Option<(u16, u16)>,
) {
    let mut data = words(&[row, column, style]);
    data.extend(value);
    // Si la define otra, se señala; si no, un cero de relleno: solo cuenta lo guardado.
    let flags: u16 = if master.is_some() { 0x0008 } else { 0 };
    data.extend(flags.to_le_bytes());
    data.extend(0u32.to_le_bytes());
    let tokens: Vec<u8> = match master {
        Some((row, column)) => {
            let mut tokens = vec![0x01];
            tokens.extend(words(&[row, column]));
            tokens
        }
        None => vec![0x1E, 0, 0],
    };
    data.extend((tokens.len() as u16).to_le_bytes());
    data.extend(tokens);
    record(out, 0x0006, &data);
}

/// El resultado guardado de una fórmula que no es un número.
fn other_result(kind: u8, value: u8) -> [u8; 8] {
    [kind, 0, value, 0, 0, 0, 0xFF, 0xFF]
}

/// La definición de una fórmula compartida, que va tras la primera celda que la usa.
fn shared_formula(out: &mut Vec<u8>, first: (u16, u16), last: (u16, u16)) {
    let mut data = words(&[first.0, last.0]);
    data.extend([first.1 as u8, last.1 as u8, 0, 2]);
    data.extend(3u16.to_le_bytes());
    data.extend([0x1E, 0, 0]);
    record(out, 0x04BC, &data);
}

/// Las celdas de una fila, juntando en `MULRK` y `MULBLANK` las que van seguidas, como Excel.
fn cells(
    out: &mut Vec<u8>,
    row: u16,
    line: &[(u16, u16, &Content)],
    masters: &mut HashMap<u32, (u16, u16)>,
    texts: &mut Option<&mut Vec<String>>,
    total: &mut u32,
) {
    let mut at = 0;
    while at < line.len() {
        let (column, style, content) = line[at];
        let following = |accepts: &dyn Fn(&Content) -> bool| {
            line[at..]
                .iter()
                .enumerate()
                .take_while(|&(n, &(next, _, content))| {
                    usize::from(next) == usize::from(column) + n && accepts(content)
                })
                .count()
        };
        match content {
            Content::Empty => {
                let count = following(&|c| matches!(c, Content::Empty));
                if count > 1 {
                    let mut data = words(&[row, column]);
                    for &(_, style, _) in &line[at..at + count] {
                        data.extend(style.to_le_bytes());
                    }
                    data.extend((column + count as u16 - 1).to_le_bytes());
                    record(out, 0x00BE, &data);
                    at += count;
                    continue;
                }
                record(out, 0x0201, &words(&[row, column, style]));
            }
            Content::Number(number) => {
                let is_rk = |c: &Content| matches!(c, Content::Number(n) if rk(*n).is_some());
                let count = following(&is_rk);
                if count > 1 {
                    let mut data = words(&[row, column]);
                    for &(_, style, content) in &line[at..at + count] {
                        let Content::Number(number) = content else {
                            unreachable!("son números");
                        };
                        data.extend(style.to_le_bytes());
                        data.extend(rk(*number).expect("cabe").to_le_bytes());
                    }
                    data.extend((column + count as u16 - 1).to_le_bytes());
                    record(out, 0x00BD, &data);
                    at += count;
                    continue;
                }
                let mut data = words(&[row, column, style]);
                match rk(*number) {
                    Some(bits) => {
                        data.extend(bits.to_le_bytes());
                        record(out, 0x027E, &data);
                    }
                    None => {
                        data.extend(number.to_le_bytes());
                        record(out, 0x0203, &data);
                    }
                }
            }
            Content::Text(text) => match texts {
                Some(texts) => {
                    let index = texts.iter().position(|t| t == text).unwrap_or_else(|| {
                        texts.push(text.clone());
                        texts.len() - 1
                    });
                    *total += 1;
                    let mut data = words(&[row, column, style]);
                    data.extend((index as u32).to_le_bytes());
                    record(out, 0x00FD, &data);
                }
                None => {
                    let mut data = words(&[row, column, style]);
                    data.extend(long_string(text));
                    record(out, 0x0204, &data);
                }
            },
            Content::Formula(_, result) => match result {
                Result_::Number(number) => {
                    formula(out, (row, column, style), number.to_le_bytes(), None)
                }
                Result_::Text(text) => {
                    formula(out, (row, column, style), other_result(0, 0), None);
                    record(out, 0x0207, &long_string(text));
                }
                Result_::Bool(value) => {
                    let value = other_result(1, u8::from(*value));
                    formula(out, (row, column, style), value, None);
                }
                Result_::Error(error) => {
                    let code = match *error {
                        "#DIV/0!" => 0x07,
                        "#VALUE!" => 0x0F,
                        "#REF!" => 0x17,
                        _ => 0x2A,
                    };
                    formula(out, (row, column, style), other_result(2, code), None);
                }
            },
            Content::Master(range, group, _, value) => {
                masters.insert(*group, (row, column));
                let value = value.to_le_bytes();
                formula(out, (row, column, style), value, Some((row, column)));
                let range = CellRange::parse(range).expect("un rango");
                let corner = |at: prodocs_core::xlsx::CellRef| (at.row as u16, at.column as u16);
                shared_formula(out, corner(range.first), corner(range.last));
            }
            Content::Follower(group, value) => {
                let master = masters.get(group).copied();
                formula(out, (row, column, style), value.to_le_bytes(), master);
            }
        }
        at += 1;
    }
}

fn worksheet(
    sheet: &Sheet,
    layout: &Layout,
    texts: &mut Option<&mut Vec<String>>,
    total: &mut u32,
) -> Vec<u8> {
    let mut out = Vec::new();
    bof(&mut out, 0x0010);
    record(&mut out, 0x0055, &words(&[8]));
    if let Some(width) = layout.default_width {
        record(&mut out, 0x0099, &words(&[width * 256]));
    }
    for &(first, last, width, hidden, style) in layout.columns {
        let width = (width * 256.0).round() as u16;
        let flags = u16::from(hidden);
        record(
            &mut out,
            0x007D,
            &words(&[first, last, width, xf_of(style), flags, 0]),
        );
    }

    // Filas y columnas desde 0, como en el archivo.
    let mut rows: BTreeMap<u16, Vec<(u16, u16, &Content)>> = BTreeMap::new();
    for (&(row, column), (style, content)) in &sheet.cells {
        let line = rows.entry((row - 1) as u16).or_default();
        line.push((column as u16, xf_of(*style), content));
    }
    let last_row = rows.keys().max().copied().unwrap_or(0);
    let last_column = sheet.cells.keys().map(|&(_, c)| c).max().unwrap_or(0);
    let mut dimensions = 0u32.to_le_bytes().to_vec();
    dimensions.extend((u32::from(last_row) + 1).to_le_bytes());
    dimensions.extend(words(&[0, last_column as u16 + 1, 0]));
    record(&mut out, 0x0200, &dimensions);

    for (&row, line) in &rows {
        let number = u32::from(row) + 1;
        let hidden = layout.hidden_rows.contains(&number);
        let style = layout.row_styles.iter().find(|&&(r, _)| r == number);
        let mut flags: u32 = 0x0100;
        if hidden {
            flags |= 0x20;
        }
        if let Some(&(_, style)) = style {
            flags |= 0x80 | (u32::from(xf_of(style)) << 16);
        } else {
            flags |= u32::from(PLAIN_XF) << 16;
        }
        let first = line.first().map_or(0, |cell| cell.0);
        let last = line.last().map_or(0, |cell| cell.0);
        let mut data = words(&[row, first, last + 1, 300, 0, 0]);
        data.extend(flags.to_le_bytes());
        record(&mut out, 0x0208, &data);
    }
    let mut masters = HashMap::new();
    for (&row, line) in &rows {
        cells(&mut out, row, line, &mut masters, texts, total);
    }

    if !sheet.merges.is_empty() {
        let mut data = words(&[sheet.merges.len() as u16]);
        for range in &sheet.merges {
            let range = CellRange::parse(range).expect("un rango");
            data.extend(words(&[
                range.first.row as u16,
                range.last.row as u16,
                range.first.column as u16,
                range.last.column as u16,
            ]));
        }
        record(&mut out, 0x00E5, &data);
    }

    let (frozen_rows, frozen_columns) = layout.frozen;
    let window = words(&[0x06B6 | 0x0008, 0, 0, 64, 0, 0, 0, 0, 0]);
    record(&mut out, 0x023E, &window);
    let pane = words(&[frozen_columns, frozen_rows, frozen_rows, frozen_columns, 0]);
    record(&mut out, 0x0041, &pane);
    record(&mut out, 0x000A, &[]);
    out
}

/// El libro entero, como lo guardaría Excel 97-2003, con los textos en la tabla común o en las
/// celdas según `shared`.
fn stream(sheets: &[Sheet], shared: bool, styles: &Styles, layout: &Layout) -> Vec<u8> {
    let mut texts = Vec::new();
    let mut total = 0;
    let written: Vec<Vec<u8>> = sheets
        .iter()
        .map(|sheet| {
            let mut texts = shared.then_some(&mut texts);
            worksheet(sheet, layout, &mut texts, &mut total)
        })
        .collect();

    let mut globals = Vec::new();
    bof(&mut globals, 0x0005);
    record(&mut globals, 0x0042, &words(&[1200]));
    record(&mut globals, 0x0022, &words(&[0]));
    record(
        &mut globals,
        0x003D,
        &words(&[0, 0, 14400, 9000, 0x38, 0, 0, 1, 600]),
    );
    for _ in 0..4 {
        font(&mut globals, (false, AUTO));
    }
    for &used in styles.fonts {
        font(&mut globals, used);
    }
    for &(id, code) in styles.formats {
        let mut data = words(&[id]);
        data.extend(long_string(code));
        record(&mut globals, 0x041E, &data);
    }
    // Quince de estilo, la celda sin formato y los de las celdas.
    for _ in 0..15 {
        xf_record(&mut globals, 0, 0, None, 0, true);
    }
    xf_record(&mut globals, 0, 0, None, 0, false);
    for xf in &styles.xfs[1..] {
        let font = font_index(4 + xf.font);
        xf_record(&mut globals, font, xf.format, xf.fill, xf.align, false);
    }
    record(&mut globals, 0x0293, &[0x00, 0x80, 0x00, 0xFF]);

    let mut palette = words(&[56]);
    for index in 8..64u16 {
        let color = PALETTE_CHANGES
            .iter()
            .find(|&&(changed, _)| changed == index)
            .map_or_else(|| default_color(index), |&(_, color)| color);
        let [_, red, green, blue] = color.to_be_bytes();
        palette.extend([red, green, blue, 0]);
    }
    record(&mut globals, 0x0092, &palette);

    // La posición de cada hoja se sabe cuando se sabe cuánto ocupa todo lo de antes.
    let mut places = Vec::new();
    for sheet in sheets {
        let mut data = vec![0; 4];
        data.extend([0, 0]);
        data.extend(short_string(sheet.name));
        record(&mut globals, 0x0085, &data);
        places.push(globals.len() - data.len());
    }
    if shared {
        // Partida a propósito muy corta, para que haya cadenas a caballo entre registros.
        shared_strings(&mut globals, &texts, total, 64);
    }
    record(&mut globals, 0x000A, &[]);

    let mut offset = globals.len();
    for (place, sheet) in places.into_iter().zip(&written) {
        globals[place..place + 4].copy_from_slice(&(offset as u32).to_le_bytes());
        offset += sheet.len();
    }
    for sheet in written {
        globals.extend(sheet);
    }
    globals
}

/// El color de la paleta de Excel en el sitio `index` (de 8 a 63).
fn default_color(index: u16) -> u32 {
    const PALETTE: [u32; 56] = [
        0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, //
        0x800000, 0x008000, 0x000080, 0x808000, 0x800080, 0x008080, 0xC0C0C0, 0x808080, //
        0x9999FF, 0x993366, 0xFFFFCC, 0xCCFFFF, 0x660066, 0xFF8080, 0x0066CC, 0xCCCCFF, //
        0x000080, 0xFF00FF, 0xFFFF00, 0x00FFFF, 0x800080, 0x800000, 0x008080, 0x0000FF, //
        0x00CCFF, 0xCCFFFF, 0xCCFFCC, 0xFFFF99, 0x99CCFF, 0xFF99CC, 0xCC99FF, 0xFFCC99, //
        0x3366FF, 0x33CCCC, 0x99CC00, 0xFFCC00, 0xFF9900, 0xFF6600, 0x666699, 0x969696, //
        0x003366, 0x339966, 0x003300, 0x333300, 0x993300, 0x993366, 0x333399, 0x333333,
    ];
    PALETTE[usize::from(index - 8)]
}

/// El archivo compuesto con el flujo del libro.
fn container(stream: &[u8]) -> Vec<u8> {
    let mut file =
        cfb::CompoundFile::create_with_version(cfb::Version::V3, Cursor::new(Vec::new()))
            .expect("el contenedor");
    file.create_stream("/Workbook")
        .expect("el flujo")
        .write_all(stream)
        .expect("escribir");
    file.flush().expect("cerrar");
    file.into_inner().into_inner()
}

/// Un cuadrante, con o sin tabla de textos.
pub fn roster(sheets: &[Sheet], shared: bool) -> Vec<u8> {
    container(&stream(sheets, shared, &ROSTER, &ROSTER_LAYOUT))
}

/// El libro de formatos.
pub fn formats(sheet: Sheet) -> Vec<u8> {
    container(&stream(&[sheet], true, &FORMATS, &FORMATS_LAYOUT))
}

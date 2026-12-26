//! Del ZIP a las hojas.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::Arc;

use zip::ZipArchive;
use zip::result::ZipError;

use super::styles::{self, Styles};
use super::xml::{Element, Xml, attribute, name, prefixed_attribute};
use super::{
    CellRange, CellRef, ColumnSpan, DEFAULT_WIDTH, EditError, Error, Frozen, MAX_COLUMNS, MAX_ROWS,
    Sheet, Stored, StoredFormula, StoredValue, Strings, Workbook,
};

/// Lo más que puede ocupar descomprimida una parte del libro.
const MAX_PART: u64 = 512 * 1024 * 1024;

/// Así empiezan los archivos de Office antiguos, que también envuelven a los cifrados.
const OLD_OFFICE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// Lee un libro XLSX. `bytes` no se modifica.
pub fn read(bytes: &[u8]) -> Result<Workbook, Error> {
    if bytes.starts_with(&OLD_OFFICE) {
        return Err(Error::OldOrProtected);
    }
    let mut package = Package::open(bytes)?;

    // El paquete dice dónde está el libro; casi siempre, en `xl/workbook.xml`.
    let book_part = match package.part("_rels/.rels")? {
        Some(xml) => relations(&xml, "_rels/.rels", "")?
            .into_iter()
            .find(|relation| relation.kind.ends_with("/officeDocument"))
            .map(|relation| relation.target),
        None => None,
    };
    let book_part = book_part.unwrap_or_else(|| "xl/workbook.xml".to_owned());
    if book_part.ends_with(".bin") {
        return Err(Error::Binary);
    }
    let Some(book) = package.part(&book_part)? else {
        return Err(Error::NotWorkbook);
    };
    let (tabs, date_1904) = tabs(&book, &book_part)?;

    let links_part = relations_part(&book_part);
    let links = package.required(&links_part)?;
    let links = relations(&links, &links_part, &book_part)?;

    let shared = match links.iter().find(|r| r.kind.ends_with("/sharedStrings")) {
        Some(relation) => {
            let xml = package.required(&relation.target)?;
            shared_strings(&xml, &relation.target)?
        }
        None => Strings::default(),
    };
    let shared = Arc::new(shared);

    let theme = package.optional(&links, "/theme", styles::theme);
    let theme = theme.unwrap_or(styles::OFFICE_THEME);
    let styles = package.optional(&links, "/styles", |xml, part| {
        styles::read(xml, part, &theme)
    });
    let context = Context {
        shared,
        styles: Arc::new(styles.unwrap_or_default()),
        date_1904,
    };

    let mut sheets = Vec::with_capacity(tabs.len());
    for tab in tabs {
        let relation = links
            .iter()
            .find(|relation| relation.id == tab.relation)
            .ok_or_else(|| Error::Damaged(book_part.clone()))?;
        // Las hojas de gráfico o de macros no tienen celdas que enseñar.
        if !relation.kind.ends_with("/worksheet") {
            continue;
        }
        let part = relation.target.clone();
        let xml = package.required(&part)?;
        let tables = package.tables(&part);
        let mut sheet = sheet(&xml, tab.name, part, tab.hidden, &context)?;
        sheet
            .locks
            .extend(tables.into_iter().map(|range| (range, EditError::Table)));
        sheets.push(sheet);
    }
    Ok(Workbook {
        part: book_part,
        sheets,
        date_1904,
        legacy: false,
    })
}

/// Lo que comparten las hojas de un libro.
pub(super) struct Context {
    pub(super) shared: Arc<Strings>,
    pub(super) styles: Arc<Styles>,
    pub(super) date_1904: bool,
}

/// El ZIP del libro.
pub(crate) struct Package<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
}

impl<'a> Package<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Package<'a>, Error> {
        Ok(Package {
            archive: ZipArchive::new(Cursor::new(bytes)).map_err(|_| Error::NotZip)?,
        })
    }

    /// El número de entrada de una parte y lo que lleva, o `None` si no está.
    pub fn bytes(&mut self, part: &str) -> Result<Option<(usize, Vec<u8>)>, Error> {
        let damaged = || Error::Damaged(part.to_owned());
        // Los nombres de las partes no distinguen mayúsculas.
        let entry = match self.archive.index_for_name(part) {
            Some(index) => Some(index),
            None => (0..self.archive.len()).find(|&index| {
                matches!(
                    self.archive.name_for_index(index),
                    Some(Ok(name)) if name.eq_ignore_ascii_case(part)
                )
            }),
        };
        let Some(index) = entry else {
            return Ok(None);
        };
        let file = match self.archive.by_index(index) {
            Ok(file) => file,
            Err(ZipError::FileNotFound) => return Ok(None),
            Err(_) => return Err(damaged()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_PART + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| damaged())?;
        if bytes.len() as u64 > MAX_PART {
            return Err(Error::TooLarge);
        }
        Ok(Some((index, bytes)))
    }

    /// El texto de una parte que tiene que estar, con su número de entrada y su codificación.
    pub(super) fn text(&mut self, part: &str) -> Result<(usize, Encoding, String), Error> {
        let damaged = || Error::Damaged(part.to_owned());
        let (index, bytes) = self.bytes(part)?.ok_or_else(damaged)?;
        let (encoding, text) = decode(bytes).ok_or_else(damaged)?;
        Ok((index, encoding, text))
    }

    /// El texto de una parte, o `None` si no está.
    pub fn part(&mut self, part: &str) -> Result<Option<String>, Error> {
        match self.bytes(part)? {
            Some((_, bytes)) => decode(bytes)
                .map(|(_, text)| Some(text))
                .ok_or_else(|| Error::Damaged(part.to_owned())),
            None => Ok(None),
        }
    }

    fn required(&mut self, part: &str) -> Result<String, Error> {
        self.part(part)?
            .ok_or_else(|| Error::Damaged(part.to_owned()))
    }

    /// Una parte que solo cambia el aspecto: si falta o está dañada, el libro se abre sin ella.
    pub fn optional<T>(
        &mut self,
        links: &[Relation],
        kind: &str,
        parse: impl FnOnce(&str, &str) -> Result<T, Error>,
    ) -> Option<T> {
        let part = &links.iter().find(|r| r.kind.ends_with(kind))?.target;
        let xml = self.part(part).ok()??;
        parse(&xml, part).ok()
    }

    /// Los encabezados y totales de las tablas de una hoja: no se pueden cambiar, porque la
    /// tabla repite lo que dicen. Una tabla que no se entiende no impide abrir el libro.
    fn tables(&mut self, sheet: &str) -> Vec<CellRange> {
        let links_part = relations_part(sheet);
        let Ok(Some(links)) = self.part(&links_part) else {
            return Vec::new();
        };
        let Ok(links) = relations(&links, &links_part, sheet) else {
            return Vec::new();
        };
        let mut locked = Vec::new();
        for link in links.iter().filter(|link| link.kind.ends_with("/table")) {
            if let Ok(Some(xml)) = self.part(&link.target) {
                locked.extend(table_edges(&xml, &link.target).unwrap_or_default());
            }
        }
        locked
    }
}

/// Las filas de encabezado y de totales de una tabla.
fn table_edges(xml: &str, part: &str) -> Result<Vec<CellRange>, Error> {
    let mut xml = Xml::new(xml, part);
    let table = xml.root()?;
    let Some(range) = attribute(&table, "ref").and_then(|range| CellRange::parse(&range)) else {
        return Ok(Vec::new());
    };
    let header = number::<usize>(&table, "headerRowCount").unwrap_or(1);
    let totals = number::<usize>(&table, "totalsRowCount").unwrap_or(0);
    let rows = |first: usize, last: usize| CellRange {
        first: CellRef {
            row: first,
            column: range.first.column,
        },
        last: CellRef {
            row: last,
            column: range.last.column,
        },
    };
    let mut edges = Vec::new();
    if header > 0 {
        edges.push(rows(range.first.row, range.first.row + header - 1));
    }
    if totals > 0 {
        edges.push(rows(
            range.last.row.saturating_sub(totals - 1),
            range.last.row,
        ));
    }
    Ok(edges)
}

/// Cómo estaba escrito el XML de una parte, para devolverlo igual.
#[derive(Debug, Clone, Copy)]
pub(super) enum Encoding {
    Utf8 { mark: bool },
    Utf16 { big_endian: bool },
}

impl Encoding {
    pub fn encode(self, text: &str) -> Vec<u8> {
        match self {
            Encoding::Utf8 { mark: false } => text.as_bytes().to_vec(),
            Encoding::Utf8 { mark: true } => [&UTF8_MARK, text.as_bytes()].concat(),
            Encoding::Utf16 { big_endian } => std::iter::once(0xFEFF)
                .chain(text.encode_utf16())
                .flat_map(|unit| match big_endian {
                    true => unit.to_be_bytes(),
                    false => unit.to_le_bytes(),
                })
                .collect(),
        }
    }
}

const UTF8_MARK: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// El XML va en UTF-8 o, con marca de orden, en UTF-16.
fn decode(mut bytes: Vec<u8>) -> Option<(Encoding, String)> {
    let big_endian = match bytes.as_slice() {
        [0xFF, 0xFE, ..] => false,
        [0xFE, 0xFF, ..] => true,
        _ => {
            let mark = bytes.starts_with(&UTF8_MARK);
            if mark {
                bytes.drain(..UTF8_MARK.len());
            }
            let text = String::from_utf8(bytes).ok()?;
            return Some((Encoding::Utf8 { mark }, text));
        }
    };
    let (units, odd) = bytes[2..].as_chunks::<2>();
    let units: Vec<u16> = units
        .iter()
        .map(|&unit| match big_endian {
            true => u16::from_be_bytes(unit),
            false => u16::from_le_bytes(unit),
        })
        .collect();
    let text = odd
        .is_empty()
        .then(|| String::from_utf16(&units).ok())
        .flatten()?;
    Some((Encoding::Utf16 { big_endian }, text))
}

/// Un enlace de una parte del paquete a otra.
pub(crate) struct Relation {
    pub id: String,
    pub kind: String,
    pub target: String,
}

/// Dónde están los enlaces que salen de `part`.
pub(crate) fn relations_part(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((folder, file)) => format!("{folder}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

/// El destino de un enlace que sale de `from`, como nombre de entrada del ZIP.
fn resolve(from: &str, target: &str) -> String {
    if let Some(absolute) = target.strip_prefix('/') {
        return absolute.to_owned();
    }
    let mut path: Vec<&str> = from.split('/').collect();
    path.pop();
    for step in target.split('/') {
        match step {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            name => path.push(name),
        }
    }
    path.join("/")
}

pub(crate) fn relations(xml: &str, part: &str, from: &str) -> Result<Vec<Relation>, Error> {
    let mut xml = Xml::new(xml, part);
    xml.root()?;
    let mut relations = Vec::new();
    while let Some(element) = xml.child()? {
        if name(&element) == "Relationship"
            && attribute(&element, "TargetMode").as_deref() != Some("External")
            && let (Some(id), Some(kind), Some(target)) = (
                attribute(&element, "Id"),
                attribute(&element, "Type"),
                attribute(&element, "Target"),
            )
        {
            relations.push(Relation {
                id: id.into_owned(),
                kind: kind.into_owned(),
                target: resolve(from, &target),
            });
        }
        xml.skip()?;
    }
    xml.finish()?;
    Ok(relations)
}

/// Una pestaña del libro.
struct Tab {
    name: String,
    relation: String,
    hidden: bool,
}

fn flag(element: &Element<'_>, name: &str) -> bool {
    matches!(attribute(element, name).as_deref(), Some("1" | "true"))
}

/// Las pestañas y si las fechas cuentan desde 1904.
fn tabs(text: &str, part: &str) -> Result<(Vec<Tab>, bool), Error> {
    let mut xml = Xml::new(text, part);
    // Un `.docx` llega hasta aquí con un documento en lugar de un libro.
    if name(&xml.root()?) != "workbook" {
        return Err(Error::NotWorkbook);
    }
    let mut tabs = Vec::new();
    let mut date_1904 = false;
    while let Some(element) = xml.child()? {
        match name(&element) {
            "workbookPr" => {
                date_1904 = flag(&element, "date1904");
                xml.skip()?;
            }
            "sheets" => {
                while let Some(sheet) = xml.child()? {
                    let tab = Tab {
                        name: attribute(&sheet, "name")
                            .ok_or_else(|| xml.damaged())?
                            .into_owned(),
                        relation: prefixed_attribute(&sheet, "id")
                            .ok_or_else(|| xml.damaged())?
                            .into_owned(),
                        hidden: matches!(
                            attribute(&sheet, "state").as_deref(),
                            Some("hidden" | "veryHidden")
                        ),
                    };
                    tabs.push(tab);
                    xml.skip()?;
                }
            }
            _ => xml.skip()?,
        }
    }
    xml.finish()?;
    Ok((tabs, date_1904))
}

/// Excel escribe como `_x000D_` los caracteres que XML no admite.
fn unescape(text: &str) -> Cow<'_, str> {
    /// La unidad UTF-16 de un `_xHHHH_` al principio de `text`.
    fn unit(text: &str) -> Option<u16> {
        let code = text.strip_prefix("_x")?;
        let (digits, rest) = code.split_at_checked(4)?;
        let hex = digits.bytes().all(|byte| byte.is_ascii_hexdigit());
        (hex && rest.starts_with('_'))
            .then(|| u16::from_str_radix(digits, 16).ok())
            .flatten()
    }
    const LENGTH: usize = "_x0000_".len();

    if !text.contains("_x") {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('_') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(first) = unit(rest) else {
            out.push('_');
            rest = &rest[1..];
            continue;
        };
        // Lo que no cabe en una unidad va en dos seguidas.
        let second = unit(&rest[LENGTH..]);
        let mut decoded = char::decode_utf16([first].into_iter().chain(second));
        match decoded.next() {
            Some(Ok(character)) => {
                out.push(character);
                rest = &rest[LENGTH * character.len_utf16()..];
            }
            _ => {
                out.push_str(&rest[..LENGTH]);
                rest = &rest[LENGTH..];
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// El texto de un `<si>` o un `<is>`: sus `<t>`, sueltos o en tramos con formato. La guía de
/// pronunciación (`<rPh>`) no es parte del texto.
fn rich_text(xml: &mut Xml<'_>, out: &mut String) -> Result<(), Error> {
    while let Some(element) = xml.child()? {
        match name(&element) {
            "t" => xml.content(out)?,
            "r" => {
                while let Some(inner) = xml.child()? {
                    match name(&inner) {
                        "t" => xml.content(out)?,
                        _ => xml.skip()?,
                    }
                }
            }
            _ => xml.skip()?,
        }
    }
    Ok(())
}

fn shared_strings(text: &str, part: &str) -> Result<Strings, Error> {
    let mut xml = Xml::new(text, part);
    xml.root()?;
    let mut strings = Strings::default();
    let mut text = String::new();
    while let Some(element) = xml.child()? {
        if name(&element) == "si" {
            text.clear();
            rich_text(&mut xml, &mut text)?;
            strings.push(&unescape(&text))?;
        } else {
            xml.skip()?;
        }
    }
    xml.finish()?;
    Ok(strings)
}

/// Lo que se va reuniendo de una hoja.
#[derive(Default)]
pub(super) struct Builder {
    /// Cada celda con su fila, según aparecen.
    pub(super) cells: Vec<(usize, Stored)>,
    pub(super) merges: Vec<CellRange>,
    pub(super) own: Strings,
    /// La celda que define cada fórmula compartida.
    masters: HashMap<u32, CellRef>,
    /// Las celdas (por su índice en `cells`) que usan una fórmula compartida.
    followers: Vec<(usize, u32)>,
    pub(super) column_spans: Vec<ColumnSpan>,
    pub(super) default_width: Option<f32>,
    pub(super) hidden_rows: Vec<usize>,
    pub(super) row_styles: Vec<(usize, u32)>,
    pub(super) frozen: Frozen,
    /// Lo que ocupan las fórmulas de varias celdas.
    locks: Vec<(CellRange, EditError)>,
    has_formulas: bool,
    // Reutilizados de celda en celda.
    value: String,
    inline: String,
    formula: String,
}

impl Builder {
    fn rows(&mut self, xml: &mut Xml<'_>, shared: &Strings) -> Result<(), Error> {
        let mut next_row = 0;
        while let Some(row) = xml.child()? {
            if name(&row) != "row" {
                xml.skip()?;
                continue;
            }
            // Sin `r`, la fila sigue a la anterior; y la celda, igual.
            let index = match attribute(&row, "r") {
                Some(number) => number
                    .parse::<usize>()
                    .ok()
                    .and_then(|number| number.checked_sub(1))
                    .ok_or_else(|| xml.damaged())?,
                None => next_row,
            };
            if index >= MAX_ROWS {
                return Err(xml.damaged());
            }
            next_row = index + 1;
            if flag(&row, "hidden") {
                self.hidden_rows.push(index);
            }
            // El estilo de la fila solo cuenta si lo dice `customFormat`.
            if flag(&row, "customFormat")
                && let Some(style) = number(&row, "s")
            {
                self.row_styles.push((index, style));
            }
            let mut next = CellRef {
                row: index,
                column: 0,
            };
            while let Some(cell) = xml.child()? {
                if name(&cell) != "c" {
                    xml.skip()?;
                    continue;
                }
                let at = match attribute(&cell, "r") {
                    Some(text) => CellRef::parse(&text).ok_or_else(|| xml.damaged())?,
                    None => next,
                };
                if at.column >= MAX_COLUMNS {
                    return Err(xml.damaged());
                }
                next = CellRef {
                    row: at.row,
                    column: at.column + 1,
                };
                self.cell(xml, &cell, at, shared)?;
            }
        }
        Ok(())
    }

    fn cell(
        &mut self,
        xml: &mut Xml<'_>,
        element: &Element<'_>,
        at: CellRef,
        shared: &Strings,
    ) -> Result<(), Error> {
        let style = number(element, "s").unwrap_or(0);
        let kind = attribute(element, "t");
        let (mut has_value, mut has_inline) = (false, false);
        let mut formula = StoredFormula::None;
        let mut follows = None;
        while let Some(child) = xml.child()? {
            match name(&child) {
                "v" => {
                    has_value = true;
                    self.value.clear();
                    xml.content(&mut self.value)?;
                }
                "is" => {
                    has_inline = true;
                    self.inline.clear();
                    rich_text(xml, &mut self.inline)?;
                }
                "f" => {
                    self.has_formulas = true;
                    let kind = attribute(&child, "t");
                    if matches!(kind.as_deref(), Some("array" | "dataTable"))
                        && let Some(range) =
                            attribute(&child, "ref").and_then(|range| CellRange::parse(&range))
                    {
                        self.locks.push((range, EditError::ArrayFormula));
                    }
                    let group = (attribute(&child, "t").as_deref() == Some("shared"))
                        .then(|| attribute(&child, "si")?.parse::<u32>().ok())
                        .flatten();
                    self.formula.clear();
                    xml.content(&mut self.formula)?;
                    if !self.formula.is_empty() {
                        formula = StoredFormula::Own(self.own.push(&self.formula)?);
                        if let Some(group) = group {
                            self.masters.insert(group, at);
                        }
                    } else {
                        follows = group;
                    }
                }
                _ => xml.skip()?,
            }
        }

        let value = self.value.as_str();
        let value = match kind.as_deref() {
            Some("inlineStr") if has_inline => {
                StoredValue::Text(self.own.push(&unescape(&self.inline))?)
            }
            _ if !has_value || value.is_empty() => StoredValue::Empty,
            Some("s") => {
                let index: u32 = value.trim().parse().map_err(|_| xml.damaged())?;
                if index as usize >= shared.len() {
                    return Err(xml.damaged());
                }
                StoredValue::Shared(index)
            }
            Some("str") => StoredValue::Text(self.own.push(&unescape(value))?),
            Some("b") => StoredValue::Bool(matches!(value.trim(), "1" | "true")),
            Some("e") => StoredValue::Error(self.own.push(value)?),
            // Un número que no se entiende se enseña como está escrito.
            _ => match value.trim().parse() {
                Ok(number) => StoredValue::Number(number),
                Err(_) => StoredValue::Text(self.own.push(value)?),
            },
        };
        if let Some(group) = follows {
            self.followers.push((self.cells.len(), group));
        }
        let column = at.column as u32;
        self.cells.push((
            at.row,
            Stored {
                column,
                style,
                value,
                formula,
            },
        ));
        Ok(())
    }

    fn merges(&mut self, xml: &mut Xml<'_>) -> Result<(), Error> {
        while let Some(element) = xml.child()? {
            if name(&element) == "mergeCell" {
                let range = attribute(&element, "ref")
                    .and_then(|text| CellRange::parse(&text))
                    .ok_or_else(|| xml.damaged())?;
                self.merges.push(range);
            }
            xml.skip()?;
        }
        Ok(())
    }

    fn columns(&mut self, xml: &mut Xml<'_>) -> Result<(), Error> {
        while let Some(element) = xml.child()? {
            // Las columnas se numeran desde 1.
            let index = |key| {
                number::<usize>(&element, key)
                    .filter(|n| (1..=MAX_COLUMNS).contains(n))
                    .map(|n| n - 1)
            };
            if name(&element) == "col"
                && let (Some(first), Some(last)) = (index("min"), index("max"))
            {
                self.column_spans.push(ColumnSpan {
                    first,
                    last,
                    width: number(&element, "width"),
                    hidden: flag(&element, "hidden"),
                    style: number(&element, "style").unwrap_or(0),
                });
            }
            xml.skip()?;
        }
        Ok(())
    }

    /// Los paneles inmovilizados de la primera vista de la hoja.
    fn views(&mut self, xml: &mut Xml<'_>) -> Result<(), Error> {
        let mut first = true;
        while let Some(view) = xml.child()? {
            if !first || name(&view) != "sheetView" {
                xml.skip()?;
                continue;
            }
            first = false;
            // Lo que ya estaba desplazado al inmovilizar queda encima.
            let corner = attribute(&view, "topLeftCell")
                .and_then(|text| CellRef::parse(&text))
                .unwrap_or(CellRef { row: 0, column: 0 });
            while let Some(pane) = xml.child()? {
                let state = attribute(&pane, "state");
                if name(&pane) == "pane"
                    && matches!(state.as_deref(), Some("frozen" | "frozenSplit"))
                {
                    let count = |key, before: usize, most: usize| match number::<f64>(&pane, key) {
                        Some(count) if count >= 1.0 => (before + count as usize).min(most),
                        _ => 0,
                    };
                    self.frozen = Frozen {
                        rows: count("ySplit", corner.row, MAX_ROWS),
                        columns: count("xSplit", corner.column, MAX_COLUMNS),
                    };
                }
                xml.skip()?;
            }
        }
        Ok(())
    }

    pub(super) fn finish(
        mut self,
        name: String,
        part: String,
        hidden: bool,
        context: &Context,
    ) -> Sheet {
        for (index, group) in self.followers {
            // Sin la celda que la define, queda solo el valor guardado.
            if let Some(&master) = self.masters.get(&group) {
                self.cells[index].1.formula = StoredFormula::Shared(master);
            }
        }

        let key = |(row, cell): &(usize, Stored)| (*row, cell.column);
        if !self.cells.is_sorted_by(|a, b| key(a) < key(b)) {
            self.cells.sort_by_key(key);
            // De dos celdas en el mismo sitio vale la última.
            self.cells.dedup_by(|later, kept| {
                let same = key(later) == key(kept);
                if same {
                    std::mem::swap(later, kept);
                }
                same
            });
        }

        let mut row_starts: Vec<(usize, usize)> = Vec::new();
        let (mut rows, mut columns) = (0, 0);
        for (index, (row, cell)) in self.cells.iter().enumerate() {
            if row_starts.last().is_none_or(|&(last, _)| last != *row) {
                row_starts.push((*row, index));
            }
            rows = rows.max(row + 1);
            columns = columns.max(cell.column as usize + 1);
        }
        for merge in &self.merges {
            rows = rows.max(merge.last.row + 1);
            columns = columns.max(merge.last.column + 1);
        }

        self.hidden_rows.sort_unstable();
        self.row_styles.sort_unstable_by_key(|&(row, _)| row);

        Sheet {
            name,
            part,
            hidden,
            cells: self.cells.into_iter().map(|(_, cell)| cell).collect(),
            row_starts,
            merges: self.merges,
            rows,
            columns,
            shared: Arc::clone(&context.shared),
            own: self.own,
            styles: Arc::clone(&context.styles),
            date_1904: context.date_1904,
            column_spans: self.column_spans,
            default_width: self.default_width.unwrap_or(DEFAULT_WIDTH),
            hidden_rows: self.hidden_rows,
            row_styles: self.row_styles,
            frozen: self.frozen,
            locks: self.locks,
            has_formulas: self.has_formulas,
        }
    }
}

/// Un atributo que es un número.
fn number<T: std::str::FromStr>(element: &Element<'_>, key: &str) -> Option<T> {
    attribute(element, key)?.parse().ok()
}

fn sheet(
    text: &str,
    tab: String,
    part: String,
    hidden: bool,
    context: &Context,
) -> Result<Sheet, Error> {
    let mut builder = Builder::default();
    let mut xml = Xml::new(text, &part);
    if name(&xml.root()?) != "worksheet" {
        return Err(xml.damaged());
    }
    while let Some(element) = xml.child()? {
        match name(&element) {
            "sheetViews" => builder.views(&mut xml)?,
            "sheetFormatPr" => {
                builder.default_width = number(&element, "defaultColWidth");
                xml.skip()?;
            }
            "cols" => builder.columns(&mut xml)?,
            "sheetData" => builder.rows(&mut xml, &context.shared)?,
            "mergeCells" => builder.merges(&mut xml)?,
            _ => xml.skip()?,
        }
    }
    xml.finish()?;
    Ok(builder.finish(tab, part, hidden, context))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xlsx::testing::zip_of as zip;
    use crate::xlsx::{Formula, Value};

    const WORKSHEET: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";

    /// Un libro de una hoja, con `body` dentro de `<worksheet>`.
    fn book_with(body: &str, shared: Option<&str>) -> Vec<u8> {
        let book = concat!(
            r#"<workbook xmlns:r="r"><sheets>"#,
            r#"<sheet name="Uno" sheetId="1" r:id="a"/></sheets></workbook>"#,
        );
        let mut links = format!(
            r#"<Relationships><Relationship Id="a" Type="{WORKSHEET}" Target="/xl/hoja.xml"/>"#
        );
        let sheet = format!("<worksheet>{body}</worksheet>");
        let mut parts = vec![("xl/workbook.xml", book.as_bytes())];
        if let Some(shared) = shared {
            links.push_str(
                r#"<Relationship Id="b" Type="x/sharedStrings" Target="sharedStrings.xml"/>"#,
            );
            // Con otra mayúscula: los nombres de las partes no las distinguen.
            parts.push(("xl/SharedStrings.xml", shared.as_bytes()));
        }
        links.push_str("</Relationships>");
        parts.push(("xl/_rels/workbook.xml.rels", links.as_bytes()));
        parts.push(("xl/hoja.xml", sheet.as_bytes()));
        zip(&parts)
    }

    fn values(sheet: &Sheet) -> Vec<(String, Value<'_>)> {
        sheet
            .cells()
            .map(|(at, cell)| (at.to_string(), cell.value))
            .collect()
    }

    fn texts(cells: &[(&'static str, Value<'static>)]) -> Vec<(String, Value<'static>)> {
        cells
            .iter()
            .map(|&(at, value)| (at.to_owned(), value))
            .collect()
    }

    #[test]
    fn las_celdas_sin_referencia_siguen_a_la_anterior() {
        let body = concat!(
            "<sheetData><row><c><v>1</v></c><c><v>2</v></c></row>",
            r#"<row r="4"><c r="C4"><v>3</v></c><c><v>4</v></c></row>"#,
            "<row><c><v>5</v></c></row></sheetData>",
        );
        let book = read(&book_with(body, None)).expect("se lee");
        assert_eq!(
            values(&book.sheets()[0]),
            texts(&[
                ("A1", Value::Number(1.0)),
                ("B1", Value::Number(2.0)),
                ("C4", Value::Number(3.0)),
                ("D4", Value::Number(4.0)),
                ("A5", Value::Number(5.0)),
            ])
        );
    }

    #[test]
    fn las_celdas_desordenadas_o_repetidas_quedan_en_su_sitio() {
        let body = concat!(
            r#"<sheetData><row r="2"><c r="B2"><v>1</v></c><c r="A2"><v>2</v></c></row>"#,
            r#"<row r="1"><c r="A1"><v>3</v></c></row>"#,
            r#"<row r="2"><c r="B2"><v>4</v></c></row></sheetData>"#,
        );
        let book = read(&book_with(body, None)).expect("se lee");
        let sheet = &book.sheets()[0];
        assert_eq!(
            values(sheet),
            texts(&[
                ("A1", Value::Number(3.0)),
                ("A2", Value::Number(2.0)),
                ("B2", Value::Number(4.0)),
            ])
        );
        assert_eq!(sheet.cell(1, 1).value, Value::Number(4.0));
    }

    #[test]
    fn los_textos_con_entidades_tramos_y_escapes_salen_como_se_ven() {
        let shared = concat!(
            "<sst>",
            "<si><t>Pérez &amp; hijos &lt;&#65;&gt;</t></si>",
            r#"<si><r><rPr><b/></rPr><t xml:space="preserve">dos </t></r><r><t>tramos</t></r>"#,
            "<rPh><t>fonética</t></rPh></si>",
            "<si><t>a_x000A_b _x005F_x000A_ _xD83C__xDFB5_ x_y _x12_</t></si>",
            "<si/>",
            "</sst>",
        );
        let body = concat!(
            r#"<sheetData><row r="1">"#,
            r#"<c t="s"><v>0</v></c><c t="s"><v>1</v></c><c t="s"><v>2</v></c>"#,
            r#"<c t="s"><v>3</v></c>"#,
            r#"<c t="inlineStr"><is><t xml:space="preserve">  <![CDATA[<>]]>  </t></is></c>"#,
            "</row></sheetData>",
        );
        let book = read(&book_with(body, Some(shared))).expect("se lee");
        assert_eq!(
            values(&book.sheets()[0]),
            texts(&[
                ("A1", Value::Text("Pérez & hijos <A>")),
                ("B1", Value::Text("dos tramos")),
                ("C1", Value::Text("a\nb _x000A_ 🎵 x_y _x12_")),
                ("D1", Value::Text("")),
                ("E1", Value::Text("  <>  ")),
            ])
        );
    }

    #[test]
    fn un_libro_con_prefijos_de_espacio_de_nombres_se_lee_igual() {
        let book = concat!(
            r#"<x:workbook xmlns:x="m" xmlns:rel="r"><x:workbookPr date1904="1"/><x:sheets>"#,
            r#"<x:sheet name="Oculta" sheetId="1" state="hidden" rel:id="a"/>"#,
            r#"<x:sheet name="Gráfico" sheetId="2" rel:id="g"/>"#,
            r#"</x:sheets></x:workbook>"#,
        );
        let links = concat!(
            r#"<Relationships><Relationship Id="a" Type="x/worksheet" Target="./h/../hoja.xml"/>"#,
            r#"<Relationship Id="g" Type="x/chartsheet" Target="grafico.xml"/></Relationships>"#,
        );
        let sheet = concat!(
            r#"<x:worksheet xmlns:x="m"><x:sheetData><x:row r="1">"#,
            r#"<x:c r="A1" t="str"><x:f>"a"&amp;"b"</x:f><x:v>ab</x:v></x:c>"#,
            r#"</x:row></x:sheetData><x:mergeCells><x:mergeCell ref="A1:B1"/></x:mergeCells>"#,
            "</x:worksheet>",
        );
        // La hoja, en UTF-16.
        let sheet: Vec<u8> = std::iter::once(0xFEFF)
            .chain(sheet.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        let bytes = zip(&[
            ("xl/workbook.xml", book.as_bytes()),
            ("xl/_rels/workbook.xml.rels", links.as_bytes()),
            ("xl/hoja.xml", &sheet),
        ]);
        let book = read(&bytes).expect("se lee");
        assert!(book.date_1904());
        assert_eq!(book.sheets().len(), 1);
        let sheet = &book.sheets()[0];
        assert_eq!((sheet.name(), sheet.hidden()), ("Oculta", true));
        assert_eq!(sheet.part(), "xl/hoja.xml");
        assert_eq!(sheet.cell(0, 0).value, Value::Text("ab"));
        assert_eq!(sheet.cell(0, 0).formula, Some(Formula::Own("\"a\"&\"b\"")));
        assert_eq!((sheet.rows(), sheet.columns()), (1, 2));
    }

    #[test]
    fn lo_que_apunta_a_ninguna_parte_es_un_libro_danado() {
        let damaged = Err(Error::Damaged("xl/hoja.xml".into()));
        for body in [
            // Un texto compartido que no existe.
            r#"<sheetData><row><c t="s"><v>1</v></c></row></sheetData>"#,
            r#"<sheetData><row><c r="?"><v>1</v></c></row></sheetData>"#,
            r#"<sheetData><row r="0"/></sheetData>"#,
            r#"<sheetData><row r="9999999"/></sheetData>"#,
            r#"<mergeCells><mergeCell ref="A1:"/></mergeCells>"#,
            "<sheetData><row><c><v>&nada;</v></c></row></sheetData>",
            "<sheetData></row>",
        ] {
            let bytes = book_with(body, Some("<sst><si><t>uno</t></si></sst>"));
            assert_eq!(read(&bytes).map(|_| ()), damaged, "{body}");
        }
    }
}

//! Reescribir del libro lo imprescindible: en el XML de la hoja, solo la celda que cambia y el
//! resultado de las fórmulas que dependen de ella; en el del libro, que Excel tiene que
//! recalcular; y en el ZIP, las demás partes tal como estaban.

use std::collections::HashMap;
use std::io::{Cursor, Write};
use std::ops::Range;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::calc::Outcome;
use super::input::NewValue;
use super::xml::attribute;
use super::{CellRange, CellRef, EditError, Error};

/// El ZIP de `original` con el contenido nuevo de las entradas de `changes` (por su número). Las
/// demás conservan su orden y sus bytes comprimidos.
pub(super) fn package(original: &[u8], changes: &[(usize, Vec<u8>)]) -> Result<Vec<u8>, Error> {
    let broken = |_| Error::NotZip;
    let mut archive = ZipArchive::new(Cursor::new(original)).map_err(broken)?;
    let mut zip = ZipWriter::new(Cursor::new(Vec::with_capacity(original.len())));
    zip.set_raw_comment(archive.comment().into())
        .map_err(broken)?;
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index).map_err(broken)?;
        match changes.iter().find(|&&(changed, _)| changed == index) {
            Some((_, content)) => {
                let name = file.name().map_err(broken)?.into_owned();
                let method = match file.compression() {
                    CompressionMethod::Stored => CompressionMethod::Stored,
                    _ => CompressionMethod::Deflated,
                };
                let mut options = SimpleFileOptions::default().compression_method(method);
                if let Some(modified) = file.last_modified() {
                    options = options.last_modified_time(modified);
                }
                drop(file);
                zip.start_file(name, options).map_err(broken)?;
                zip.write_all(content).map_err(|_| Error::TooLarge)?;
            }
            None => zip.raw_copy_file(file).map_err(broken)?,
        }
    }
    Ok(zip.finish().map_err(broken)?.into_inner())
}

/// Un elemento de un XML: su etiqueta y dónde está.
struct Tag<'a> {
    element: BytesStart<'a>,
    /// Del `<` al `>` de la etiqueta de apertura.
    open: Range<usize>,
    /// `<x/>`: no tiene etiqueta de cierre ni nada dentro.
    empty: bool,
}

enum Child<'a> {
    Element(Tag<'a>),
    /// La etiqueta de cierre del elemento en curso.
    End(Range<usize>),
}

/// Recorre un XML sabiendo dónde está cada etiqueta, para cambiar solo un trozo.
struct Scanner<'a> {
    text: &'a str,
    reader: Reader<&'a [u8]>,
    part: &'a str,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str, part: &'a str) -> Self {
        Scanner {
            text,
            reader: Reader::from_str(text),
            part,
        }
    }

    fn damaged(&self) -> Error {
        Error::Damaged(self.part.to_owned())
    }

    fn event(&mut self) -> Result<(Event<'a>, Range<usize>), Error> {
        let event = self.reader.read_event().map_err(|_| self.damaged())?;
        let end = self.reader.buffer_position() as usize;
        // Dentro de una etiqueta no puede haber un `<`: empieza en el último que haya.
        let start = self.text.get(..end).and_then(|read| read.rfind('<'));
        Ok((event, start.unwrap_or(0)..end))
    }

    /// El siguiente hijo del elemento en curso, o su cierre. Cada hijo hay que cerrarlo (con
    /// [`Scanner::close`] o recorriéndolo hasta su `End`) antes de pedir el siguiente.
    fn child(&mut self) -> Result<Child<'a>, Error> {
        loop {
            let (event, open) = self.event()?;
            let (element, empty) = match event {
                Event::Start(element) => (element, false),
                Event::Empty(element) => (element, true),
                Event::End(_) => return Ok(Child::End(open)),
                Event::Eof => return Err(self.damaged()),
                _ => continue,
            };
            return Ok(Child::Element(Tag {
                element,
                open,
                empty,
            }));
        }
    }

    /// Pasa de largo lo que queda de `tag` y dice dónde acaba.
    fn close(&mut self, tag: &Tag<'_>) -> Result<usize, Error> {
        if tag.empty {
            return Ok(tag.open.end);
        }
        let mut depth = 0;
        loop {
            let (event, span) = self.event()?;
            match event {
                Event::Start(_) => depth += 1,
                Event::End(_) if depth == 0 => return Ok(span.end),
                Event::End(_) => depth -= 1,
                Event::Eof => return Err(self.damaged()),
                _ => {}
            }
        }
    }

    /// El elemento que envuelve el documento.
    fn root(&mut self) -> Result<Tag<'a>, Error> {
        match self.child()? {
            Child::Element(tag) if !tag.empty => Ok(tag),
            _ => Err(self.damaged()),
        }
    }
}

/// El prefijo de espacio de nombres de un elemento, con sus dos puntos: casi siempre, ninguno.
fn prefix<'e>(element: &'e BytesStart<'_>) -> &'e str {
    let name = element.name().into_inner();
    name.rfind(':').map_or("", |colon| &name[..=colon])
}

fn local<'e>(element: &'e BytesStart<'_>) -> &'e str {
    element.local_name().into_inner()
}

/// La etiqueta de apertura de `element`, sin su final, con los atributos de `set` puestos o
/// cambiados y sin los de `without`. Los demás quedan como estaban escritos.
fn start_tag(element: &BytesStart<'_>, set: &[(&str, &str)], without: &[&str]) -> String {
    let mut tag = format!("<{}", element.name().into_inner());
    let mut pending: Vec<&(&str, &str)> = set.iter().collect();
    for attribute in element.attributes().flatten() {
        let key = attribute.key.into_inner();
        if without.contains(&key) {
            continue;
        }
        match pending.iter().position(|(name, _)| *name == key) {
            Some(at) => push_attribute(&mut tag, key, pending.remove(at).1),
            None => push_attribute(&mut tag, key, &attribute.value.replace('"', "&quot;")),
        }
    }
    for (key, value) in pending {
        push_attribute(&mut tag, key, value);
    }
    tag
}

fn push_attribute(tag: &mut String, key: &str, value: &str) {
    tag.push(' ');
    tag.push_str(key);
    tag.push_str("=\"");
    tag.push_str(value);
    tag.push('"');
}

/// Si en `text` empieza un `_xHHHH_`, que al leer se tomaría por un carácter.
fn looks_escaped(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 7
        && bytes.starts_with(b"_x")
        && bytes[2..6].iter().all(u8::is_ascii_hexdigit)
        && bytes[6] == b'_'
}

/// Un texto tal como va dentro de un elemento. Lo que XML no admite (o cambiaría al leerlo), con
/// los `_xHHHH_` de Excel.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (at, character) in text.char_indices() {
        match character {
            '_' if looks_escaped(&text[at..]) => out.push_str("_x005F_"),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' => out.push(character),
            '\u{0}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}' => {
                out.push_str(&format!("_x{:04X}_", u32::from(character)));
            }
            _ => out.push(character),
        }
    }
    out
}

/// El elemento `<c>` entero: el de `element` (sus atributos, menos los que dicen de qué tipo era
/// lo que había) con el valor nuevo y, detrás, lo que hubiera en `extensions`.
fn cell_xml(element: &BytesStart<'_>, value: NewValue<'_>, extensions: &str) -> String {
    let kind: &[(&str, &str)] = match value {
        NewValue::Text(_) => &[("t", "inlineStr")],
        NewValue::Bool(_) => &[("t", "b")],
        NewValue::Empty | NewValue::Number(_) => &[],
    };
    // `vm` y `cm` son datos sobre el valor o la fórmula que había.
    let mut xml = start_tag(element, kind, &["t", "vm", "cm"]);
    let p = prefix(element);
    let content = match value {
        NewValue::Empty => String::new(),
        NewValue::Number(number) => format!("<{p}v>{number}</{p}v>"),
        NewValue::Bool(value) => format!("<{p}v>{}</{p}v>", u8::from(value)),
        NewValue::Text(text) => format!(
            "<{p}is><{p}t xml:space=\"preserve\">{}</{p}t></{p}is>",
            escape(text)
        ),
    };
    match content.is_empty() && extensions.is_empty() {
        true => xml.push_str("/>"),
        false => {
            xml.push('>');
            xml.push_str(&content);
            xml.push_str(extensions);
            xml.push_str(&format!("</{}>", element.name().into_inner()));
        }
    }
    xml
}

/// La fila en la que se escribe, si ya está.
struct Row<'a> {
    tag: Tag<'a>,
    /// Dónde iría la celda: delante de la primera de más a la derecha o al final.
    insert: usize,
}

/// La celda que se cambia, si ya está escrita.
struct Old<'a> {
    tag: Tag<'a>,
    end: usize,
    formula: bool,
    /// Su `<extLst>`, que se conserva.
    extensions: Range<usize>,
}

/// Lo que hay en la hoja alrededor de la celda que se cambia.
#[derive(Default)]
struct Found<'a> {
    dimension: Option<Tag<'a>>,
    sheet_data: Option<Tag<'a>>,
    /// Dónde iría una fila nueva.
    new_row: usize,
    row: Option<Row<'a>>,
    cell: Option<Old<'a>>,
}

fn old_cell<'a>(scanner: &mut Scanner<'a>, tag: Tag<'a>) -> Result<Old<'a>, Error> {
    let mut old = Old {
        end: tag.open.end,
        formula: false,
        extensions: 0..0,
        tag,
    };
    if old.tag.empty {
        return Ok(old);
    }
    loop {
        match scanner.child()? {
            Child::End(close) => {
                old.end = close.end;
                return Ok(old);
            }
            Child::Element(child) => {
                let end = scanner.close(&child)?;
                match local(&child.element) {
                    "f" => old.formula = true,
                    "extLst" => old.extensions = child.open.start..end,
                    _ => {}
                }
            }
        }
    }
}

/// Recorre la fila `tag`, que es la de `at`.
fn scan_row<'a>(
    scanner: &mut Scanner<'a>,
    tag: Tag<'a>,
    at: CellRef,
    found: &mut Found<'a>,
) -> Result<(), Error> {
    let mut insert = None;
    let mut end = tag.open.end;
    // Sin `r`, cada celda sigue a la anterior (como al leer).
    let mut next = 0;
    if !tag.empty {
        loop {
            match scanner.child()? {
                Child::End(close) => {
                    end = close.start;
                    break;
                }
                Child::Element(cell) => {
                    if local(&cell.element) != "c" {
                        scanner.close(&cell)?;
                        continue;
                    }
                    let column = attribute(&cell.element, "r")
                        .and_then(|text| CellRef::parse(&text))
                        .map_or(next, |cell| cell.column);
                    next = column + 1;
                    if column == at.column {
                        // De dos en el mismo sitio vale la última.
                        found.cell = Some(old_cell(scanner, cell)?);
                    } else {
                        if column > at.column {
                            insert.get_or_insert(cell.open.start);
                        }
                        scanner.close(&cell)?;
                    }
                }
            }
        }
    }
    found.row = Some(Row {
        insert: insert.unwrap_or(end),
        tag,
    });
    Ok(())
}

fn scan_sheet_data<'a>(
    scanner: &mut Scanner<'a>,
    at: CellRef,
    found: &mut Found<'a>,
) -> Result<(), Error> {
    let mut next = 0;
    let mut new_row = None;
    loop {
        match scanner.child()? {
            Child::End(close) => {
                found.new_row = new_row.unwrap_or(close.start);
                return Ok(());
            }
            Child::Element(row) => {
                if local(&row.element) != "row" {
                    scanner.close(&row)?;
                    continue;
                }
                let index = attribute(&row.element, "r")
                    .and_then(|number| number.parse::<usize>().ok()?.checked_sub(1))
                    .unwrap_or(next);
                next = index + 1;
                if index == at.row {
                    scan_row(scanner, row, at, found)?;
                } else {
                    if index > at.row {
                        new_row.get_or_insert(row.open.start);
                    }
                    scanner.close(&row)?;
                }
            }
        }
    }
}

fn scan_sheet<'a>(scanner: &mut Scanner<'a>, at: CellRef) -> Result<Found<'a>, Error> {
    let mut found = Found::default();
    scanner.root()?;
    loop {
        match scanner.child()? {
            Child::End(_) => return Ok(found),
            Child::Element(tag) => match local(&tag.element) {
                "dimension" => {
                    scanner.close(&tag)?;
                    found.dimension = Some(tag);
                }
                "sheetData" => {
                    if !tag.empty {
                        scan_sheet_data(scanner, at, &mut found)?;
                    }
                    found.sheet_data = Some(tag);
                }
                _ => {
                    scanner.close(&tag)?;
                }
            },
        }
    }
}

/// La etiqueta de una fila en la que entra una celda nueva, con su pista `spans` al día.
fn row_tag(row: &BytesStart<'_>, column: usize) -> Option<String> {
    let spans = attribute(row, "spans")?;
    let (first, last) = spans.split_once(':')?;
    let (first, last) = (first.parse::<usize>().ok()?, last.parse::<usize>().ok()?);
    let column = column + 1;
    if (first..=last).contains(&column) {
        return None;
    }
    let spans = format!("{}:{}", first.min(column), last.max(column));
    Some(start_tag(row, &[("spans", &spans)], &[]))
}

/// El XML de la hoja `part` con `value` en la celda `at`. `style` es el formato que tiene si no
/// estaba escrita.
pub(super) fn sheet_with(
    xml: &str,
    part: &str,
    at: CellRef,
    style: u32,
    value: NewValue<'_>,
) -> Result<String, EditError> {
    let mut scanner = Scanner::new(xml, part);
    let found = scan_sheet(&mut scanner, at)?;
    let Some(sheet_data) = &found.sheet_data else {
        return Err(EditError::Book(scanner.damaged()));
    };
    // Los trozos que se cambian, en el orden en que están.
    let mut changes: Vec<(Range<usize>, String)> = Vec::new();

    if let Some(dimension) = &found.dimension
        && let Some(range) =
            attribute(&dimension.element, "ref").and_then(|range| CellRange::parse(&range))
        && !range.contains(at)
    {
        let grown = CellRange {
            first: CellRef {
                row: range.first.row.min(at.row),
                column: range.first.column.min(at.column),
            },
            last: CellRef {
                row: range.last.row.max(at.row),
                column: range.last.column.max(at.column),
            },
        };
        let mut tag = start_tag(&dimension.element, &[("ref", &grown.to_string())], &[]);
        tag.push_str(if dimension.empty { "/>" } else { ">" });
        changes.push((dimension.open.clone(), tag));
    }

    if let Some(old) = &found.cell {
        if old.formula {
            return Err(EditError::Formula);
        }
        let new = cell_xml(&old.tag.element, value, &xml[old.extensions.clone()]);
        changes.push((old.tag.open.start..old.end, new));
    } else {
        let p = prefix(&sheet_data.element);
        let mut element = BytesStart::new(format!("{p}c"));
        element.push_attribute(("r", at.to_string().as_str()));
        if style != 0 {
            element.push_attribute(("s", style.to_string().as_str()));
        }
        let cell = cell_xml(&element, value, "");
        match &found.row {
            Some(row) => {
                let tag = row_tag(&row.tag.element, at.column);
                if row.tag.empty {
                    let name = row.tag.element.name().into_inner();
                    let mut new = tag.unwrap_or_else(|| start_tag(&row.tag.element, &[], &[]));
                    new.push_str(&format!(">{cell}</{name}>"));
                    changes.push((row.tag.open.clone(), new));
                } else {
                    if let Some(tag) = tag {
                        changes.push((row.tag.open.clone(), format!("{tag}>")));
                    }
                    changes.push((row.insert..row.insert, cell));
                }
            }
            None => {
                let row = format!("<{p}row r=\"{}\">{cell}</{p}row>", at.row + 1);
                if sheet_data.empty {
                    let name = sheet_data.element.name().into_inner();
                    let mut new = start_tag(&sheet_data.element, &[], &[]);
                    new.push_str(&format!(">{row}</{name}>"));
                    changes.push((sheet_data.open.clone(), new));
                } else {
                    changes.push((found.new_row..found.new_row, row));
                }
            }
        }
    }
    Ok(splice(xml, &changes))
}

/// Pone en la celda `cell`, que tiene una fórmula, su resultado nuevo. Lo demás que lleve se
/// queda como está.
fn result(
    scanner: &mut Scanner<'_>,
    cell: &Tag<'_>,
    value: &Outcome,
    changes: &mut Vec<(Range<usize>, String)>,
) -> Result<(), Error> {
    let (kind, text) = match value {
        // `+ 0.0` quita el signo al cero negativo.
        Outcome::Number(number) => (None, (number + 0.0).to_string()),
        Outcome::Bool(value) => (Some("b"), u8::from(*value).to_string()),
        Outcome::Error(error) => (Some("e"), escape(error)),
    };
    let old = attribute(&cell.element, "t");
    // La etiqueta solo se reescribe si hace falta.
    if old.as_deref().filter(|&old| old != "n") != kind || attribute(&cell.element, "vm").is_some()
    {
        let set = kind.map(|kind| ("t", kind));
        let without: &[&str] = if kind.is_none() {
            &["t", "vm"]
        } else {
            &["vm"]
        };
        let mut tag = start_tag(&cell.element, set.as_slice(), without);
        tag.push('>');
        changes.push((cell.open.clone(), tag));
    }
    // Sin resultado guardado, va detrás de la fórmula.
    let (mut formula_end, mut saved) = (cell.open.end, None);
    while let Child::Element(child) = scanner.child()? {
        let end = scanner.close(&child)?;
        match local(&child.element) {
            "f" => formula_end = end,
            "v" => saved = Some(child.open.start..end),
            _ => {}
        }
    }
    let p = prefix(&cell.element);
    changes.push((
        saved.unwrap_or(formula_end..formula_end),
        format!("<{p}v>{text}</{p}v>"),
    ));
    Ok(())
}

/// El XML de la hoja `part` con el resultado nuevo de las fórmulas de `results`.
pub(super) fn results(
    xml: &str,
    part: &str,
    results: &HashMap<CellRef, &Outcome>,
) -> Result<String, Error> {
    let mut scanner = Scanner::new(xml, part);
    scanner.root()?;
    let mut changes = Vec::new();
    while let Child::Element(data) = scanner.child()? {
        if local(&data.element) != "sheetData" || data.empty {
            scanner.close(&data)?;
            continue;
        }
        // Sin `r`, cada fila y cada celda siguen a la anterior (como al leer).
        let mut next_row = 0;
        while let Child::Element(row) = scanner.child()? {
            if local(&row.element) != "row" || row.empty {
                scanner.close(&row)?;
                continue;
            }
            let index = attribute(&row.element, "r")
                .and_then(|number| number.parse::<usize>().ok()?.checked_sub(1))
                .unwrap_or(next_row);
            next_row = index + 1;
            let mut next = 0;
            while let Child::Element(cell) = scanner.child()? {
                if local(&cell.element) != "c" {
                    scanner.close(&cell)?;
                    continue;
                }
                let at = attribute(&cell.element, "r")
                    .and_then(|text| CellRef::parse(&text))
                    .unwrap_or(CellRef {
                        row: index,
                        column: next,
                    });
                next = at.column + 1;
                match results.get(&at) {
                    Some(value) if !cell.empty => {
                        result(&mut scanner, &cell, value, &mut changes)?;
                    }
                    _ => {
                        scanner.close(&cell)?;
                    }
                }
            }
        }
    }
    Ok(splice(xml, &changes))
}

/// `text` con cada trozo cambiado; van en orden y no se pisan.
fn splice(text: &str, changes: &[(Range<usize>, String)]) -> String {
    let mut out = String::with_capacity(text.len() + 128);
    let mut done = 0;
    for (range, new) in changes {
        out.push_str(&text[done..range.start]);
        out.push_str(new);
        done = range.end;
    }
    out.push_str(&text[done..]);
    out
}

/// El XML del libro `part` diciendo que hay que recalcularlo al abrirlo, o `None` si ya lo dice.
pub(super) fn recalculated(xml: &str, part: &str) -> Result<Option<String>, Error> {
    const FLAG: &str = "fullCalcOnLoad";
    let mut scanner = Scanner::new(xml, part);
    let root = scanner.root()?;
    // `calcPr` tiene su sitio: detrás de estos.
    let mut after = None;
    loop {
        match scanner.child()? {
            Child::End(close) => {
                let p = prefix(&root.element);
                let new = format!("<{p}calcPr {FLAG}=\"1\"/>");
                let at = after.unwrap_or(close.start);
                return Ok(Some(splice(xml, &[(at..at, new)])));
            }
            Child::Element(tag) => {
                let end = scanner.close(&tag)?;
                match local(&tag.element) {
                    "calcPr" => {
                        if matches!(attribute(&tag.element, FLAG).as_deref(), Some("1" | "true")) {
                            return Ok(None);
                        }
                        let mut new = start_tag(&tag.element, &[(FLAG, "1")], &[]);
                        new.push_str(if tag.empty { "/>" } else { ">" });
                        return Ok(Some(splice(xml, &[(tag.open, new)])));
                    }
                    "sheets" | "functionGroups" | "externalReferences" | "definedNames" => {
                        after = Some(end);
                    }
                    _ => {}
                }
            }
        }
    }
}

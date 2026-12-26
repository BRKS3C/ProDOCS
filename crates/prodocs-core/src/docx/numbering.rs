//! Las listas de un documento (`numbering.xml`): la viñeta o el número de cada párrafo.

use std::collections::{HashMap, HashSet};

use super::styles::{Styles, val};
use crate::xlsx::Error;
use crate::xlsx::xml::{Xml, name, prefixed_attribute};

/// Los niveles que puede tener una lista.
const LEVELS: usize = 9;

#[derive(Debug, Clone)]
struct Level {
    start: u32,
    /// `bullet`, `decimal`, `lowerLetter`…
    format: String,
    /// La viñeta o el dibujo del número: `%1.%2)`.
    text: String,
}

impl Default for Level {
    fn default() -> Level {
        Level {
            start: 1,
            format: "decimal".into(),
            text: String::new(),
        }
    }
}

#[derive(Debug, Default)]
struct Definition {
    levels: HashMap<u8, Level>,
    /// Toma los niveles de la lista de este estilo de numeración.
    style_link: Option<String>,
}

/// Lo que un párrafo nombra con `w:numId`: una definición y lo que le cambia.
#[derive(Debug, Default)]
struct List {
    definition: String,
    starts: HashMap<u8, u32>,
    levels: HashMap<u8, Level>,
}

#[derive(Debug, Default)]
pub(super) struct Numbering {
    definitions: HashMap<String, Definition>,
    lists: HashMap<String, List>,
}

/// Por dónde va cada lista, mientras se lee el documento.
#[derive(Debug, Default)]
pub(super) struct Counters {
    counts: HashMap<String, [Option<u32>; LEVELS]>,
    restarted: HashSet<(String, u8)>,
}

impl Numbering {
    /// La viñeta o el número del siguiente párrafo de la lista `id` en el nivel `level`, o
    /// `None` si no es una lista.
    pub fn mark(
        &self,
        id: &str,
        level: u8,
        styles: &Styles,
        counters: &mut Counters,
    ) -> Option<String> {
        let list = self.lists.get(id)?;
        let mut key = list.definition.as_str();
        if let Some(link) = &self.definitions.get(key)?.style_link
            && let Some(other) = styles
                .get(link)
                .and_then(|style| style.paragraph.list.as_ref())
                .and_then(|id| self.lists.get(id))
        {
            key = other.definition.as_str();
        }
        let definition = self.definitions.get(key)?;
        let level_of = |level: u8| {
            list.levels
                .get(&level)
                .or_else(|| definition.levels.get(&level))
        };
        let this = level_of(level)?;
        let at = usize::from(level).min(LEVELS - 1);

        let counts = counters.counts.entry(key.to_owned()).or_default();
        // Una lista que empieza de nuevo lo hace la primera vez que aparece.
        let restart = list.starts.get(&level).copied();
        if restart.is_some() && counters.restarted.insert((id.to_owned(), level)) {
            counts[at] = None;
        }
        let start = restart.unwrap_or(this.start);
        counts[at] = Some(counts[at].map_or(start, |count| count.saturating_add(1)));
        counts[at + 1..].fill(None);

        if this.format == "bullet" {
            return Some(bullet(&this.text));
        }
        let mut mark = this.text.clone();
        for (above, count) in (0_u8..).zip(counts.iter()) {
            let placeholder = format!("%{}", above + 1);
            if mark.contains(&placeholder) {
                let other = level_of(above);
                let count = count.unwrap_or_else(|| other.map_or(1, |level| level.start));
                let format = other.map_or("decimal", |level| level.format.as_str());
                mark = mark.replace(&placeholder, &number(count, format));
            }
        }
        Some(mark)
    }
}

/// Las viñetas de las fuentes de símbolos de Word, como letras que tiene cualquier fuente.
fn bullet(text: &str) -> String {
    let bullet = match text.chars().next() {
        None | Some('\u{F0B7}' | '·' | '•') => "•",
        Some('o') => "◦",
        Some('\u{F0A7}' | '§') => "▪",
        Some('\u{F0D8}') => "➢",
        Some('\u{F0FC}') => "✓",
        Some('\u{E000}'..='\u{F8FF}') => "•",
        Some(_) => return text.to_owned(),
    };
    bullet.to_owned()
}

fn number(value: u32, format: &str) -> String {
    match format {
        "lowerLetter" => letters(value),
        "upperLetter" => letters(value).to_uppercase(),
        "lowerRoman" => roman(value),
        "upperRoman" => roman(value).to_uppercase(),
        "decimalZero" if value < 10 => format!("0{value}"),
        "ordinal" => format!("{value}.º"),
        "none" => String::new(),
        _ => value.to_string(),
    }
}

/// Como Word: a, b… z, aa, bb…
fn letters(value: u32) -> String {
    match value.checked_sub(1) {
        Some(zero) if zero < 26 * 30 => {
            let letter = char::from(b'a' + (zero % 26) as u8);
            std::iter::repeat_n(letter, (zero / 26 + 1) as usize).collect()
        }
        _ => value.to_string(),
    }
}

fn roman(value: u32) -> String {
    const PARTS: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    if value == 0 || value > 3999 {
        return value.to_string();
    }
    let mut left = value;
    let mut out = String::new();
    for (part, letters) in PARTS {
        while left >= part {
            left -= part;
            out.push_str(letters);
        }
    }
    out
}

/// Lee el `w:lvl` en curso.
fn level(xml: &mut Xml<'_>) -> Result<Level, Error> {
    let mut level = Level::default();
    while let Some(element) = xml.child()? {
        match name(&element) {
            "start" => {
                level.start = val(&element)
                    .and_then(|start| start.parse().ok())
                    .unwrap_or(1);
            }
            "numFmt" => level.format = val(&element).unwrap_or_default(),
            "lvlText" => level.text = val(&element).unwrap_or_default(),
            _ => {}
        }
        xml.skip()?;
    }
    Ok(level)
}

fn definition(xml: &mut Xml<'_>) -> Result<Definition, Error> {
    let mut definition = Definition::default();
    while let Some(element) = xml.child()? {
        match name(&element) {
            "lvl" => {
                let number = prefixed_attribute(&element, "ilvl").and_then(|n| n.parse().ok());
                let level = level(xml)?;
                if let Some(number) = number {
                    definition.levels.insert(number, level);
                }
                continue;
            }
            "numStyleLink" => definition.style_link = val(&element),
            _ => {}
        }
        xml.skip()?;
    }
    Ok(definition)
}

fn list(xml: &mut Xml<'_>) -> Result<List, Error> {
    let mut list = List::default();
    while let Some(element) = xml.child()? {
        match name(&element) {
            "lvlOverride" => {
                let number: Option<u8> =
                    prefixed_attribute(&element, "ilvl").and_then(|n| n.parse().ok());
                while let Some(inside) = xml.child()? {
                    match name(&inside) {
                        "lvl" => {
                            let level = level(xml)?;
                            if let Some(number) = number {
                                list.levels.insert(number, level);
                            }
                            continue;
                        }
                        "startOverride" => {
                            let start = val(&inside).and_then(|start| start.parse().ok());
                            if let (Some(number), Some(start)) = (number, start) {
                                list.starts.insert(number, start);
                            }
                        }
                        _ => {}
                    }
                    xml.skip()?;
                }
                continue;
            }
            "abstractNumId" => list.definition = val(&element).unwrap_or_default(),
            _ => {}
        }
        xml.skip()?;
    }
    Ok(list)
}

pub(super) fn read(xml: &str, part: &str) -> Result<Numbering, Error> {
    let mut xml = Xml::new(xml, part);
    xml.root()?;
    let mut numbering = Numbering::default();
    while let Some(element) = xml.child()? {
        match name(&element) {
            "abstractNum" => {
                let id = prefixed_attribute(&element, "abstractNumId").map(|id| id.into_owned());
                let definition = definition(&mut xml)?;
                if let Some(id) = id {
                    numbering.definitions.insert(id, definition);
                }
            }
            "num" => {
                let id = prefixed_attribute(&element, "numId").map(|id| id.into_owned());
                let list = list(&mut xml)?;
                if let Some(id) = id {
                    numbering.lists.insert(id, list);
                }
            }
            _ => xml.skip()?,
        }
    }
    xml.finish()?;
    Ok(numbering)
}

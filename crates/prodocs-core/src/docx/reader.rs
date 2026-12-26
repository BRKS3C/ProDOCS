//! Del cuerpo de un documento (`document.xml`) a sus párrafos y tablas.

use super::Error;
use super::numbering::{Counters, Numbering};
use super::styles::{
    Look, ParagraphProperties, Styles, on, paragraph_properties, run_properties, val,
};
use crate::rich::{Block, Cell, Paragraph, Role, Run, Table, TableRow};
use crate::xlsx::xml::{Element, Xml, name, prefixed_attribute};

/// Cuántos elementos unos dentro de otros se siguen; lo de más adentro no se lee.
const MAX_DEPTH: u8 = 64;
/// Las columnas que puede tener una tabla de Word.
const MAX_COLUMNS: usize = 63;

/// Lo que se lleva entre un párrafo y el siguiente.
struct Body<'s> {
    styles: &'s Styles,
    numbering: &'s Numbering,
    counters: Counters,
    /// Por cada campo abierto, si ya se está en su resultado (antes van las instrucciones).
    fields: Vec<bool>,
}

/// El párrafo que se está leyendo.
#[derive(Default)]
struct Building {
    properties: ParagraphProperties,
    runs: Vec<Run>,
    images: usize,
    /// Lo que llevan sus cuadros de texto, que va detrás.
    after: Vec<Block>,
}

pub(super) fn read(
    text: &str,
    part: &str,
    styles: &Styles,
    numbering: &Numbering,
) -> Result<Vec<Block>, Error> {
    let mut xml = Xml::new(text, part);
    if name(&xml.root()?) != "document" {
        return Err(Error::NotDocument);
    }
    let mut body = Body {
        styles,
        numbering,
        counters: Counters::default(),
        fields: Vec::new(),
    };
    let mut blocks = Vec::new();
    let mut found = false;
    while let Some(element) = xml.child()? {
        if name(&element) == "body" {
            found = true;
            body.blocks(&mut xml, 0, &mut blocks)?;
        } else {
            xml.skip()?;
        }
    }
    xml.finish()?;
    // Sin cuerpo no hay documento que enseñar: se verá como lo que es, sus bytes.
    if !found {
        return Err(Error::NotDocument);
    }
    Ok(blocks)
}

impl Body<'_> {
    /// Lee los párrafos y tablas que hay dentro del elemento en curso.
    fn blocks(&mut self, xml: &mut Xml<'_>, depth: u8, out: &mut Vec<Block>) -> Result<(), Error> {
        while let Some(element) = xml.child()? {
            self.block(xml, &element, depth, out)?;
        }
        Ok(())
    }

    fn block(
        &mut self,
        xml: &mut Xml<'_>,
        element: &Element<'_>,
        depth: u8,
        out: &mut Vec<Block>,
    ) -> Result<(), Error> {
        if depth >= MAX_DEPTH {
            return Ok(xml.skip()?);
        }
        match name(element) {
            "p" => self.paragraph(xml, depth + 1, out),
            "tbl" => self.table(xml, depth + 1, out),
            // Envoltorios: controles de contenido, índices, cambios insertados…
            "sdt" | "sdtContent" | "customXml" | "ins" | "moveTo" | "smartTag" => {
                self.blocks(xml, depth + 1, out)
            }
            "AlternateContent" => self.choice(xml, |body, xml| body.blocks(xml, depth + 1, out)),
            _ => Ok(xml.skip()?),
        }
    }

    /// Lo mismo escrito de dos maneras (una para programas nuevos y otra para antiguos): se lee
    /// solo la primera.
    fn choice(
        &mut self,
        xml: &mut Xml<'_>,
        mut read: impl FnMut(&mut Self, &mut Xml<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let mut taken = false;
        while let Some(element) = xml.child()? {
            if !taken && matches!(name(&element), "Choice" | "Fallback") {
                taken = true;
                read(self, xml)?;
            } else {
                xml.skip()?;
            }
        }
        Ok(())
    }

    fn paragraph(
        &mut self,
        xml: &mut Xml<'_>,
        depth: u8,
        out: &mut Vec<Block>,
    ) -> Result<(), Error> {
        let mut building = Building::default();
        self.inline(xml, depth, &mut building)?;
        let paragraph = self.finish(&mut building);
        out.push(Block::Paragraph(paragraph));
        out.append(&mut building.after);
        Ok(())
    }

    /// Lee los trozos de texto que hay dentro del elemento en curso.
    fn inline(
        &mut self,
        xml: &mut Xml<'_>,
        depth: u8,
        building: &mut Building,
    ) -> Result<(), Error> {
        while let Some(element) = xml.child()? {
            if depth >= MAX_DEPTH {
                xml.skip()?;
                continue;
            }
            match name(&element) {
                "pPr" => building.properties = paragraph_properties(xml)?,
                "r" => self.run(xml, depth + 1, building)?,
                // Lo borrado con el control de cambios (`del`, `moveFrom`) no está en la lista.
                "hyperlink" | "ins" | "moveTo" | "smartTag" | "customXml" | "sdt"
                | "sdtContent" | "fldSimple" | "dir" | "bdo" => {
                    self.inline(xml, depth + 1, building)?;
                }
                "oMath" | "oMathPara" => {
                    let mut text = String::new();
                    math(xml, depth + 1, &mut text)?;
                    self.add(building, text, Look::default(), None);
                }
                "AlternateContent" => {
                    self.choice(xml, |body, xml| body.inline(xml, depth + 1, building))?;
                }
                _ => xml.skip()?,
            }
        }
        Ok(())
    }

    fn run(&mut self, xml: &mut Xml<'_>, depth: u8, building: &mut Building) -> Result<(), Error> {
        let mut look = Look::default();
        let mut style = None;
        let mut text = String::new();
        while let Some(element) = xml.child()? {
            let shown = self.fields.iter().all(|&result| result);
            let character = match name(&element) {
                "rPr" => {
                    (look, style) = run_properties(xml)?;
                    continue;
                }
                "t" if shown => {
                    xml.content(&mut text)?;
                    continue;
                }
                "drawing" | "pict" | "object" => {
                    self.add(building, std::mem::take(&mut text), look, style.as_deref());
                    self.drawing(xml, depth + 1, building)?;
                    continue;
                }
                "AlternateContent" => {
                    self.add(building, std::mem::take(&mut text), look, style.as_deref());
                    self.choice(xml, |body, xml| body.drawing(xml, depth + 1, building))?;
                    continue;
                }
                "fldChar" => {
                    match prefixed_attribute(&element, "fldCharType").as_deref() {
                        Some("begin") => self.fields.push(false),
                        Some("separate") => {
                            if let Some(result) = self.fields.last_mut() {
                                *result = true;
                            }
                        }
                        Some("end") => {
                            self.fields.pop();
                        }
                        _ => {}
                    }
                    None
                }
                "tab" | "ptab" => Some("    "),
                // Los saltos de página y de columna no parten el párrafo.
                "br" => match prefixed_attribute(&element, "type").as_deref() {
                    Some("page" | "column") => None,
                    _ => Some("\n"),
                },
                "cr" => Some("\n"),
                "noBreakHyphen" => Some("\u{2011}"),
                // Una letra de una fuente de símbolos, casi siempre una casilla.
                "sym" => Some("□"),
                _ => None,
            };
            if let Some(character) = character.filter(|_| shown) {
                text.push_str(character);
            }
            xml.skip()?;
        }
        self.add(building, text, look, style.as_deref());
        Ok(())
    }

    /// Un dibujo o una forma: cuenta sus imágenes y lee el texto de sus cuadros.
    fn drawing(
        &mut self,
        xml: &mut Xml<'_>,
        depth: u8,
        building: &mut Building,
    ) -> Result<(), Error> {
        while let Some(element) = xml.child()? {
            if depth >= MAX_DEPTH {
                xml.skip()?;
                continue;
            }
            match name(&element) {
                "AlternateContent" => {
                    self.choice(xml, |body, xml| body.drawing(xml, depth + 1, building))?;
                }
                "txbxContent" => self.blocks(xml, depth + 1, &mut building.after)?,
                "blip" | "imagedata" => {
                    building.images += 1;
                    xml.skip()?;
                }
                _ => self.drawing(xml, depth + 1, building)?,
            }
        }
        Ok(())
    }

    /// Añade al párrafo un trozo con su aspecto: el suyo, el de su estilo de letra, el del
    /// estilo del párrafo y el del documento, por ese orden.
    fn add(&self, building: &mut Building, text: String, look: Look, style: Option<&str>) {
        if text.is_empty() {
            return;
        }
        let styles = self.styles;
        let paragraph = building
            .properties
            .style
            .as_deref()
            .or(styles.default_paragraph.as_deref());
        let look = look
            .over(styles.look(style))
            .over(styles.look(paragraph))
            .over(styles.defaults);
        if look.hidden == Some(true) {
            return;
        }
        let text = match look.caps {
            Some(true) => text.to_uppercase(),
            _ => text,
        };
        let (bold, italic) = (look.bold == Some(true), look.italic == Some(true));
        match building.runs.last_mut() {
            Some(last) if last.bold == bold && last.italic == italic => last.text.push_str(&text),
            _ => building.runs.push(Run {
                text,
                bold,
                italic,
                ..Run::default()
            }),
        }
    }

    /// El párrafo ya leído, con su papel, su alineación y su sitio en la lista.
    fn finish(&mut self, building: &mut Building) -> Paragraph {
        let styles = self.styles;
        let properties = &building.properties;
        let chain = styles.chain(
            properties
                .style
                .as_deref()
                .or(styles.default_paragraph.as_deref()),
        );
        let align = properties
            .align
            .or_else(|| chain.iter().find_map(|style| style.paragraph.align))
            .unwrap_or_default();
        let list = properties.list.as_deref().or_else(|| {
            chain
                .iter()
                .find_map(|style| style.paragraph.list.as_deref())
        });
        let level = properties
            .level
            .or_else(|| chain.iter().find_map(|style| style.paragraph.level))
            .unwrap_or(0)
            .min(8);
        let outline = |level: u8| match level {
            0..=8 => Role::Heading(level + 1),
            _ => Role::Body,
        };
        let role = properties.outline.map_or_else(
            || {
                chain
                    .iter()
                    .find_map(|style| {
                        if style.name == "title" {
                            return Some(Role::Title);
                        }
                        let numbered = style
                            .name
                            .strip_prefix("heading ")
                            .and_then(|number| number.parse::<u8>().ok())
                            .filter(|number| (1..=9).contains(number));
                        numbered
                            .map(Role::Heading)
                            .or_else(|| style.paragraph.outline.map(outline))
                    })
                    .unwrap_or_default()
            },
            outline,
        );

        let mut paragraph = Paragraph {
            align,
            runs: std::mem::take(&mut building.runs),
            images: building.images,
            ..Paragraph::default()
        };
        // Un título vacío no encabeza nada.
        if !paragraph.text().trim().is_empty() {
            paragraph.role = role;
        }
        if let Some(list) = list
            && let Some(marker) = self.numbering.mark(list, level, styles, &mut self.counters)
        {
            paragraph.marker = marker;
            if paragraph.role == Role::Body {
                paragraph.indent = level + 1;
            }
        }
        paragraph
    }

    fn table(&mut self, xml: &mut Xml<'_>, depth: u8, out: &mut Vec<Block>) -> Result<(), Error> {
        let mut grid = Vec::new();
        let mut rows = Vec::new();
        self.rows(xml, depth, &mut grid, &mut rows)?;
        let columns = rows
            .iter()
            .flat_map(|row: &TableRow| &row.cells)
            .map(|cell| cell.column + cell.span)
            .max()
            .unwrap_or(0)
            .max(grid.len())
            .min(MAX_COLUMNS);
        if rows.is_empty() || columns == 0 {
            return Ok(());
        }
        let total: f32 = grid.iter().sum();
        let widths = if grid.len() == columns && grid.iter().all(|&width| width > 0.0) {
            grid.iter().map(|width| width / total).collect()
        } else {
            vec![1.0 / columns as f32; columns]
        };
        out.push(Block::Table(Table {
            columns: widths,
            rows,
        }));
        Ok(())
    }

    fn rows(
        &mut self,
        xml: &mut Xml<'_>,
        depth: u8,
        grid: &mut Vec<f32>,
        rows: &mut Vec<TableRow>,
    ) -> Result<(), Error> {
        while let Some(element) = xml.child()? {
            if depth >= MAX_DEPTH {
                xml.skip()?;
                continue;
            }
            match name(&element) {
                "tblGrid" => {
                    while let Some(column) = xml.child()? {
                        if name(&column) == "gridCol" {
                            let width = prefixed_attribute(&column, "w")
                                .and_then(|width| width.parse().ok());
                            grid.push(width.unwrap_or(0.0));
                        }
                        xml.skip()?;
                    }
                }
                "tr" => {
                    let mut row = TableRow::default();
                    let mut deleted = false;
                    let mut column = 0;
                    self.cells(xml, depth + 1, &mut row, &mut deleted, &mut column)?;
                    if !deleted {
                        rows.push(row);
                    }
                }
                "sdt" | "sdtContent" | "customXml" | "ins" | "moveTo" => {
                    self.rows(xml, depth + 1, grid, rows)?;
                }
                _ => xml.skip()?,
            }
        }
        Ok(())
    }

    fn cells(
        &mut self,
        xml: &mut Xml<'_>,
        depth: u8,
        row: &mut TableRow,
        deleted: &mut bool,
        column: &mut usize,
    ) -> Result<(), Error> {
        while let Some(element) = xml.child()? {
            if depth >= MAX_DEPTH {
                xml.skip()?;
                continue;
            }
            match name(&element) {
                "trPr" => {
                    while let Some(property) = xml.child()? {
                        match name(&property) {
                            "tblHeader" => row.header = on(&property),
                            "del" => *deleted = true,
                            "gridBefore" => {
                                *column = count(val(&property)).unwrap_or(0);
                            }
                            _ => {}
                        }
                        xml.skip()?;
                    }
                }
                "tc" => {
                    let cell = self.cell(xml, depth + 1, *column)?;
                    *column = (cell.column + cell.span).min(MAX_COLUMNS);
                    row.cells.push(cell);
                }
                "sdt" | "sdtContent" | "customXml" | "ins" | "moveTo" => {
                    self.cells(xml, depth + 1, row, deleted, column)?;
                }
                _ => xml.skip()?,
            }
        }
        Ok(())
    }

    fn cell(&mut self, xml: &mut Xml<'_>, depth: u8, column: usize) -> Result<Cell, Error> {
        let mut cell = Cell {
            column,
            span: 1,
            ..Cell::default()
        };
        let mut content = Vec::new();
        while let Some(element) = xml.child()? {
            if name(&element) != "tcPr" {
                self.block(xml, &element, depth, &mut content)?;
                continue;
            }
            while let Some(property) = xml.child()? {
                match name(&property) {
                    "gridSpan" => {
                        cell.span = count(val(&property)).unwrap_or(1).max(1);
                    }
                    "vMerge" => cell.continues = val(&property).as_deref() != Some("restart"),
                    _ => {}
                }
                xml.skip()?;
            }
        }
        flatten(content, &mut cell.paragraphs);
        // Word acaba cada celda con un párrafo, aunque no lleve nada.
        while cell
            .paragraphs
            .last()
            .is_some_and(|last| last.runs.is_empty() && last.images == 0 && last.marker.is_empty())
        {
            cell.paragraphs.pop();
        }
        Ok(cell)
    }
}

/// Un número de columnas, sin pasar de las que puede haber.
fn count(value: Option<String>) -> Option<usize> {
    value?
        .parse::<usize>()
        .ok()
        .map(|number| number.min(MAX_COLUMNS))
}

/// Dentro de una celda, una tabla se lee como sus párrafos, uno detrás de otro.
fn flatten(blocks: Vec<Block>, out: &mut Vec<Paragraph>) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => out.push(paragraph),
            Block::Table(table) => {
                for cell in table.rows.into_iter().flat_map(|row| row.cells) {
                    out.extend(cell.paragraphs);
                }
            }
        }
    }
}

/// Las letras de una ecuación, sin su forma.
fn math(xml: &mut Xml<'_>, depth: u8, out: &mut String) -> Result<(), Error> {
    while let Some(element) = xml.child()? {
        if name(&element) == "t" {
            xml.content(out)?;
        } else if depth < MAX_DEPTH {
            math(xml, depth + 1, out)?;
        } else {
            xml.skip()?;
        }
    }
    Ok(())
}

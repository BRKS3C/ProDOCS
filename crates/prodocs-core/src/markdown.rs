//! Lee un Markdown (CommonMark con tablas, tachado, tareas, notas al pie y cabecera de
//! metadatos) y lo convierte en un documento con formato. No cambia el archivo: para editarlo está
//! su texto.

use std::borrow::Cow;

use pulldown_cmark::{Alignment, BlockQuoteKind, Event, Options, Parser, Tag, TagEnd};

use crate::rich::{Align, Block, Cell, Paragraph, RichDoc, Role, Run, Table, TableRow};

/// Lo más grande que se enseña con formato; por encima, se ve como texto.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Letras como mucho en una pieza: lo más largo se parte, para no congelar la pantalla.
const PIECE: usize = 4_000;

/// Columnas como mucho de una tabla: una más ancha se ve línea a línea.
const COLUMNS: usize = 32;

/// Las letras que se cuentan, como poco y como mucho, para repartir el ancho de una columna.
const NARROW: usize = 3;
const WIDE: usize = 30;

/// Lo más largo que puede ser una etiqueta de HTML.
const TAG: usize = 2_048;

/// El nombre o el tipo dicen que es un Markdown.
pub fn suggested(name: &str, mime: Option<&str>) -> bool {
    let by_name = name.rsplit_once('.').is_some_and(|(_, extension)| {
        ["md", "markdown", "mdown", "mkd", "mkdn"]
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    });
    by_name
        || mime.is_some_and(|mime| {
            let mime = mime.split(';').next().unwrap_or_default().trim();
            mime.eq_ignore_ascii_case("text/markdown")
                || mime.eq_ignore_ascii_case("text/x-markdown")
        })
}

/// El documento que dice `text`.
pub fn read(text: &str) -> RichDoc {
    let text = unix_lines(text);
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_GFM;
    let mut reader = Reader::default();
    for event in Parser::new_ext(&text, options) {
        reader.event(event);
    }
    reader.flush();
    RichDoc::new(reader.blocks)
}

/// Cuántas marcas de cada aspecto hay abiertas.
#[derive(Default)]
struct Look {
    bold: u32,
    italic: u32,
    code: u32,
    strike: u32,
    link: u32,
}

struct Grid {
    aligns: Vec<Alignment>,
    rows: Vec<TableRow>,
    cells: Vec<Cell>,
}

#[derive(Default)]
struct Reader {
    blocks: Vec<Block>,
    /// Lo que se va leyendo del párrafo, y el papel que hace.
    runs: Vec<Run>,
    role: Role,
    /// El aspecto que ponen las marcas y el que ponen las etiquetas de HTML.
    look: Look,
    html_look: Look,
    quote: usize,
    /// Las listas abiertas: el número del siguiente elemento, si van numeradas.
    lists: Vec<Option<u64>>,
    /// La viñeta que aún no se ha puesto.
    marker: Option<String>,
    /// Las imágenes abiertas y el texto que las describe.
    images: u32,
    alt: String,
    /// Lo que va de un bloque de código o de la cabecera de metadatos.
    code: Option<String>,
    /// Lo que va de un bloque de HTML.
    html: Option<String>,
    table: Option<Grid>,
}

impl Reader {
    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => match &mut self.code {
                Some(code) => code.push_str(&text),
                None => self.text(&text),
            },
            Event::Code(text) => {
                self.look.code += 1;
                self.text(&text);
                self.look.code -= 1;
            }
            Event::Html(html) => match &mut self.html {
                Some(block) => block.push_str(&html),
                None => self.markup(&html),
            },
            Event::InlineHtml(html) => self.markup(&html),
            Event::InlineMath(text) | Event::DisplayMath(text) => self.text(&text),
            Event::FootnoteReference(label) => self.text(&format!("[{label}]")),
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => self.text("\n"),
            Event::Rule => {
                self.flush();
                let rule = self.paragraph(Role::Rule);
                self.push(rule);
            }
            Event::TaskListMarker(done) => {
                self.marker = Some(if done { "☑" } else { "☐" }.to_owned());
            }
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Heading { level, .. } => {
                self.flush();
                self.role = Role::Heading(level as u8);
            }
            Tag::BlockQuote(kind) => {
                self.lone_marker();
                self.flush();
                self.quote += 1;
                if let Some(kind) = kind {
                    self.look.bold += 1;
                    self.text(match kind {
                        BlockQuoteKind::Note => "Nota",
                        BlockQuoteKind::Tip => "Consejo",
                        BlockQuoteKind::Important => "Importante",
                        BlockQuoteKind::Warning => "Aviso",
                        BlockQuoteKind::Caution => "Precaución",
                    });
                    self.look.bold -= 1;
                    self.flush();
                }
            }
            Tag::CodeBlock(_) | Tag::MetadataBlock(_) => {
                self.lone_marker();
                self.flush();
                self.code = Some(String::new());
            }
            Tag::HtmlBlock => {
                self.flush();
                self.html = Some(String::new());
            }
            Tag::List(first) => {
                self.lone_marker();
                self.flush();
                self.lists.push(first);
            }
            Tag::Item => {
                self.flush();
                let depth = self.lists.len();
                self.marker = Some(match self.lists.last_mut() {
                    Some(Some(number)) => {
                        let marker = format!("{number}.");
                        *number = number.saturating_add(1);
                        marker
                    }
                    _ => match depth {
                        0 | 1 => "•",
                        2 => "◦",
                        _ => "▪",
                    }
                    .to_owned(),
                });
            }
            Tag::FootnoteDefinition(label) => {
                self.flush();
                self.marker = Some(format!("[{label}]"));
            }
            Tag::Table(aligns) => {
                self.lone_marker();
                self.flush();
                self.table = Some(Grid {
                    aligns,
                    rows: Vec::new(),
                    cells: Vec::new(),
                });
            }
            Tag::Emphasis => self.look.italic += 1,
            Tag::Strong => self.look.bold += 1,
            Tag::Strikethrough => self.look.strike += 1,
            Tag::Link { .. } => self.look.link += 1,
            Tag::Image { .. } => self.images += 1,
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        let less = |count: &mut u32| *count = count.saturating_sub(1);
        match tag {
            TagEnd::Paragraph | TagEnd::Heading(_) => self.flush(),
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quote = self.quote.saturating_sub(1);
            }
            TagEnd::CodeBlock | TagEnd::MetadataBlock(_) => self.code_block(),
            TagEnd::HtmlBlock => {
                if let Some(html) = self.html.take() {
                    self.markup(&html);
                    self.flush();
                }
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
            }
            TagEnd::Item => {
                self.flush();
                self.lone_marker();
            }
            TagEnd::FootnoteDefinition => {
                self.flush();
                self.marker = None;
            }
            TagEnd::TableCell => self.cell(),
            // La cabecera no lleva una fila dentro: es ella la fila.
            TagEnd::TableHead => self.row(true),
            TagEnd::TableRow => self.row(false),
            TagEnd::Table => self.end_table(),
            TagEnd::Emphasis => less(&mut self.look.italic),
            TagEnd::Strong => less(&mut self.look.bold),
            TagEnd::Strikethrough => less(&mut self.look.strike),
            TagEnd::Link => less(&mut self.look.link),
            TagEnd::Image => {
                self.images = self.images.saturating_sub(1);
                if self.images == 0 {
                    let alt = std::mem::take(&mut self.alt);
                    self.image(&alt);
                }
            }
            _ => {}
        }
    }

    /// Añade texto al párrafo, con el aspecto que haya puesto.
    fn text(&mut self, text: &str) {
        if self.images > 0 {
            self.alt.push_str(text);
            return;
        }
        if text.is_empty() {
            return;
        }
        let (marks, tags) = (&self.look, &self.html_look);
        let run = Run {
            text: String::new(),
            bold: marks.bold + tags.bold > 0,
            italic: marks.italic + tags.italic > 0,
            code: marks.code + tags.code > 0,
            strike: marks.strike + tags.strike > 0,
            link: marks.link + tags.link > 0,
        };
        match self.runs.last_mut() {
            Some(last)
                if (last.bold, last.italic, last.code, last.strike, last.link)
                    == (run.bold, run.italic, run.code, run.strike, run.link) =>
            {
                last.text.push_str(text);
            }
            _ => self.runs.push(Run {
                text: text.to_owned(),
                ..run
            }),
        }
    }

    /// Una imagen no se enseña: se dice dónde hay una y qué es.
    fn image(&mut self, alt: &str) {
        let alt = alt.trim();
        self.html_look.italic += 1;
        if alt.is_empty() {
            self.text("[Imagen]");
        } else {
            self.text(&format!("[Imagen: {alt}]"));
        }
        self.html_look.italic -= 1;
    }

    /// Un párrafo vacío donde toca: con su lista y sus citas.
    fn paragraph(&self, role: Role) -> Paragraph {
        Paragraph {
            role,
            indent: depth(self.lists.len()),
            quote: depth(self.quote),
            ..Paragraph::default()
        }
    }

    fn push(&mut self, paragraph: Paragraph) {
        self.blocks.push(Block::Paragraph(paragraph));
    }

    /// Cierra el párrafo que se estaba leyendo, si dice algo.
    fn flush(&mut self) {
        if self.table.is_some() {
            return;
        }
        let role = std::mem::take(&mut self.role);
        let runs = trimmed(std::mem::take(&mut self.runs));
        self.html_look = Look::default();
        if runs.is_empty() {
            return;
        }
        // Lo que sigue dentro de un elemento de lista se queda a la altura de su texto.
        let rest = if self.lists.is_empty() { "" } else { "\u{a0}" };
        let mut marker = self.marker.take().unwrap_or_else(|| rest.to_owned());
        for (number, runs) in split(runs).into_iter().enumerate() {
            let paragraph = Paragraph {
                marker: std::mem::replace(&mut marker, rest.to_owned()),
                runs,
                continues: number > 0,
                ..self.paragraph(role)
            };
            self.push(paragraph);
        }
    }

    /// Pone sola la viñeta de un elemento que no empieza por texto.
    fn lone_marker(&mut self) {
        if self.table.is_none()
            && self.runs.is_empty()
            && let Some(marker) = self.marker.take()
        {
            let paragraph = Paragraph {
                marker,
                ..self.paragraph(Role::Body)
            };
            self.push(paragraph);
        }
    }

    /// El bloque de código, una pieza por línea.
    fn code_block(&mut self) {
        let Some(code) = self.code.take() else {
            return;
        };
        let code = code.strip_suffix('\n').unwrap_or(&code);
        let mut continues = false;
        for line in code.split('\n') {
            let line = untabbed(line);
            let mut rest = line.as_ref();
            loop {
                let (piece, tail) = cut(rest, PIECE);
                let paragraph = Paragraph {
                    runs: vec![Run {
                        text: piece.to_owned(),
                        code: true,
                        ..Run::default()
                    }],
                    continues,
                    ..self.paragraph(Role::Code)
                };
                self.push(paragraph);
                continues = true;
                if tail.is_empty() {
                    break;
                }
                rest = tail;
            }
        }
    }

    fn cell(&mut self) {
        let runs = trimmed(std::mem::take(&mut self.runs));
        let Some(table) = &mut self.table else {
            return;
        };
        let column = table.cells.len();
        let align = match table.aligns.get(column) {
            Some(Alignment::Center) => Align::Center,
            Some(Alignment::Right) => Align::Right,
            _ => Align::Left,
        };
        let paragraphs = if runs.is_empty() {
            Vec::new()
        } else {
            vec![Paragraph {
                align,
                runs,
                ..Paragraph::default()
            }]
        };
        table.cells.push(Cell {
            column,
            span: 1,
            continues: false,
            paragraphs,
        });
    }

    fn row(&mut self, header: bool) {
        if let Some(table) = &mut self.table {
            let cells = std::mem::take(&mut table.cells);
            table.rows.push(TableRow { header, cells });
        }
    }

    fn end_table(&mut self) {
        let Some(table) = self.table.take() else {
            return;
        };
        let columns = table.aligns.len();
        let letters = |cell: &Cell| cell.text().chars().count();
        let huge = table
            .rows
            .iter()
            .any(|row| row.cells.iter().any(|cell| letters(cell) > PIECE));
        if columns > COLUMNS || huge {
            for row in &table.rows {
                let cells: Vec<String> = row.cells.iter().map(Cell::text).collect();
                self.text(&cells.join(" | "));
                self.flush();
            }
            return;
        }
        // Cada columna, tan ancha como su texto más largo, dentro de unos límites.
        let mut widths = vec![NARROW; columns];
        for cell in table.rows.iter().flat_map(|row| &row.cells) {
            if let Some(width) = widths.get_mut(cell.column) {
                *width = (*width).max(letters(cell).min(WIDE));
            }
        }
        let total: usize = widths.iter().sum();
        self.blocks.push(Block::Table(Table {
            columns: widths
                .into_iter()
                .map(|width| width as f32 / total as f32)
                .collect(),
            rows: table.rows,
        }));
    }

    /// El HTML que vaya dentro: los comentarios no se ven, de las etiquetas conocidas queda su
    /// efecto y lo que no se reconoce se ve tal cual.
    fn markup(&mut self, html: &str) {
        let mut rest = html;
        while !rest.is_empty() {
            if let Some(comment) = rest.strip_prefix("<!--") {
                rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            } else if let Some(element) = element(rest)
                && self.element(&element)
            {
                rest = &rest[element.length..];
            } else {
                let first = rest.chars().next().map_or(0, char::len_utf8);
                let end = rest[first..].find('<').map_or(rest.len(), |at| at + first);
                self.html_text(&rest[..end]);
                rest = &rest[end..];
            }
        }
    }

    /// El texto de un bloque de HTML: los blancos seguidos son uno solo.
    fn html_text(&mut self, text: &str) {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            if !c.is_ascii_whitespace() {
                out.push(c);
            } else if !out.ends_with(' ') {
                out.push(' ');
            }
        }
        let after_space = self
            .runs
            .last()
            .is_none_or(|run| run.text.ends_with([' ', '\n']));
        let out = if after_space {
            out.trim_start_matches(' ')
        } else {
            &out
        };
        self.text(&unescaped(out));
    }

    /// Hace lo que dice una etiqueta. `false` si no se conoce.
    fn element(&mut self, element: &Element<'_>) -> bool {
        let closing = element.closing;
        let step = |count: &mut u32| {
            *count = if closing {
                count.saturating_sub(1)
            } else {
                count.saturating_add(1)
            };
        };
        match element.name.as_str() {
            "br" => self.text("\n"),
            "b" | "strong" => step(&mut self.html_look.bold),
            "i" | "em" => step(&mut self.html_look.italic),
            "s" | "del" | "strike" => step(&mut self.html_look.strike),
            "code" | "kbd" | "tt" => step(&mut self.html_look.code),
            "a" => step(&mut self.html_look.link),
            "img" => {
                if !closing {
                    let alt = attribute(element.attributes, "alt");
                    self.image(&unescaped(&alt));
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.flush();
                if !closing {
                    self.role = Role::Heading(element.name.as_bytes()[1] - b'0');
                }
            }
            "td" | "th" => self.text(" "),
            "p" | "div" | "li" | "ul" | "ol" | "tr" | "table" | "thead" | "tbody"
            | "blockquote" | "pre" | "hr" | "center" | "details" | "summary" | "section"
            | "article" | "header" | "footer" | "nav" | "figure" | "figcaption" => self.flush(),
            "span" | "sub" | "sup" | "u" | "ins" | "font" | "picture" | "source" | "small"
            | "big" | "mark" | "video" | "iframe" => {}
            _ => return false,
        }
        true
    }
}

/// Una etiqueta de HTML.
struct Element<'a> {
    name: String,
    closing: bool,
    attributes: &'a str,
    /// Cuánto ocupa, con sus ángulos.
    length: usize,
}

/// La etiqueta por la que empieza `html`, si empieza por una.
fn element(html: &str) -> Option<Element<'_>> {
    let inside = html.strip_prefix('<')?;
    let (closing, inside) = match inside.strip_prefix('/') {
        Some(inside) => (true, inside),
        None => (false, inside),
    };
    let name = inside
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(inside.len());
    let (name, after) = inside.split_at(name);
    if !name.starts_with(|c: char| c.is_ascii_alphabetic())
        || !after.starts_with(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
    {
        return None;
    }
    // El `>` que la cierra no es uno de los que van entre comillas.
    let mut quoted = None;
    let end = after.bytes().take(TAG).position(|byte| {
        match quoted {
            Some(quote) if byte == quote => quoted = None,
            Some(_) => {}
            None if byte == b'"' || byte == b'\'' => quoted = Some(byte),
            None => return byte == b'>',
        }
        false
    })?;
    Some(Element {
        name: name.to_ascii_lowercase(),
        closing,
        attributes: &after[..end],
        length: html.len() - after.len() + end + 1,
    })
}

/// El valor del atributo `wanted`; vacío si no lo lleva.
fn attribute(attributes: &str, wanted: &str) -> String {
    let mut rest = attributes;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        if rest.is_empty() {
            return String::new();
        }
        let end = rest
            .find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '/')
            .unwrap_or(rest.len());
        let (name, after) = rest.split_at(end.max(1).min(rest.len()));
        let mut value = "";
        rest = after.trim_start();
        if let Some(given) = rest.strip_prefix('=') {
            let given = given.trim_start();
            (value, rest) = match given.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    given[1..].split_once(quote).unwrap_or((&given[1..], ""))
                }
                _ => given.split_at(
                    given
                        .find(|c: char| c.is_ascii_whitespace())
                        .unwrap_or(given.len()),
                ),
            };
        }
        if name.eq_ignore_ascii_case(wanted) {
            return value.to_owned();
        }
    }
}

/// Las referencias de HTML más corrientes, ya puestas.
fn unescaped(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let found = rest
            .bytes()
            .take(12)
            .position(|byte| byte == b';')
            .and_then(|end| Some((entity(&rest[1..end])?, end)));
        match found {
            Some((letter, end)) => {
                out.push(letter);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "copy" => '©',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    })
}

/// Una profundidad de lista o de cita, sin desbordar.
fn depth(count: usize) -> u8 {
    u8::try_from(count).unwrap_or(u8::MAX)
}

/// Con los finales de línea de Windows y de Mac antiguo como los demás.
fn unix_lines(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

/// Las tabulaciones, como espacios hasta la siguiente columna múltiplo de 4.
fn untabbed(line: &str) -> Cow<'_, str> {
    if !line.contains('\t') {
        return Cow::Borrowed(line);
    }
    let mut out = String::new();
    let mut column = 0;
    for c in line.chars() {
        let width = if c == '\t' { 4 - column % 4 } else { 1 };
        if c == '\t' {
            out.extend(std::iter::repeat_n(' ', width));
        } else {
            out.push(c);
        }
        column += width;
    }
    Cow::Owned(out)
}

/// Sin blancos al principio ni al final del párrafo, y sin trozos vacíos.
fn trimmed(mut runs: Vec<Run>) -> Vec<Run> {
    let blank = |c: char| matches!(c, ' ' | '\n' | '\t');
    while let Some(last) = runs.last_mut() {
        let length = last.text.trim_end_matches(blank).len();
        last.text.truncate(length);
        if length > 0 {
            break;
        }
        runs.pop();
    }
    let mut empty = 0;
    for run in &mut runs {
        let length = run.text.trim_start_matches(blank).len();
        run.text.drain(..run.text.len() - length);
        if length > 0 {
            break;
        }
        empty += 1;
    }
    runs.drain(..empty);
    runs
}

/// Las primeras letras de `text`, como mucho `most`, y el resto. Si hay que cortar, entre
/// palabras cuando las hay.
fn cut(text: &str, most: usize) -> (&str, &str) {
    let Some((end, _)) = text.char_indices().nth(most) else {
        return (text, "");
    };
    let after_blank = text[..end].rfind([' ', '\n']).map(|at| at + 1);
    text.split_at(after_blank.unwrap_or(end))
}

/// Parte un párrafo demasiado largo en trozos de como mucho `PIECE` letras.
fn split(runs: Vec<Run>) -> Vec<Vec<Run>> {
    // Con tan pocos bytes no puede tener más letras.
    if runs.iter().map(|run| run.text.len()).sum::<usize>() <= PIECE {
        return vec![runs];
    }
    let mut pieces = vec![Vec::new()];
    let mut room = PIECE;
    for run in runs {
        let mut rest = run.text.as_str();
        while !rest.is_empty() {
            let (head, tail) = cut(rest, room);
            // Una palabra que no cabe en lo que queda empieza en la pieza siguiente.
            let breaks_word =
                !tail.is_empty() && !head.ends_with([' ', '\n']) && !tail.starts_with([' ', '\n']);
            if room < PIECE && (head.is_empty() || breaks_word) {
                pieces.push(Vec::new());
                room = PIECE;
                continue;
            }
            if let Some(piece) = pieces.last_mut() {
                piece.push(Run {
                    text: head.to_owned(),
                    ..run.clone()
                });
            }
            room -= head.chars().count();
            rest = tail;
            if room == 0 || !rest.is_empty() {
                pieces.push(Vec::new());
                room = PIECE;
            }
        }
    }
    pieces
        .into_iter()
        .map(trimmed)
        .filter(|runs| !runs.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich::{Align, Block, Paragraph, RichDoc, Role, Run};

    fn paragraphs(doc: &RichDoc) -> Vec<&Paragraph> {
        doc.blocks()
            .iter()
            .filter_map(|block| match block {
                Block::Paragraph(paragraph) => Some(paragraph),
                Block::Table(_) => None,
            })
            .collect()
    }

    fn texts(text: &str) -> Vec<String> {
        paragraphs(&read(text))
            .iter()
            .map(|paragraph| paragraph.text())
            .collect()
    }

    fn roles(text: &str) -> Vec<Role> {
        paragraphs(&read(text))
            .iter()
            .map(|paragraph| paragraph.role)
            .collect()
    }

    /// (viñeta, nivel, texto) de cada párrafo.
    fn listed(text: &str) -> Vec<(String, u8, String)> {
        paragraphs(&read(text))
            .iter()
            .map(|p| (p.marker.clone(), p.indent, p.text()))
            .collect()
    }

    fn entry(marker: &str, indent: u8, text: &str) -> (String, u8, String) {
        (marker.to_owned(), indent, text.to_owned())
    }

    /// El trozo que dice `text`.
    fn run_of(doc: &RichDoc, text: &str) -> Run {
        paragraphs(doc)
            .iter()
            .flat_map(|paragraph| &paragraph.runs)
            .find(|run| run.text == text)
            .unwrap_or_else(|| panic!("no hay trozo «{text}»"))
            .clone()
    }

    #[test]
    fn los_titulos_llevan_su_nivel_sin_almohadillas() {
        let text = "# Uno\n\n## Dos\n\nTexto\n\nSubrayado\n---\n\n###### Seis\n";
        assert_eq!(texts(text), ["Uno", "Dos", "Texto", "Subrayado", "Seis"]);
        assert_eq!(
            roles(text),
            [
                Role::Heading(1),
                Role::Heading(2),
                Role::Body,
                Role::Heading(2),
                Role::Heading(6)
            ]
        );
    }

    #[test]
    fn negrita_cursiva_tachado_codigo_y_enlaces_se_ven_sin_sus_marcas() {
        let doc = read("Un **a** *b* ~~c~~ `d*e` y [un enlace](https://ejemplo.invalid/x).");
        assert_eq!(paragraphs(&doc)[0].text(), "Un a b c d*e y un enlace.");
        assert!(run_of(&doc, "a").bold && !run_of(&doc, "a").italic);
        assert!(run_of(&doc, "b").italic && !run_of(&doc, "b").bold);
        assert!(run_of(&doc, "c").strike);
        assert!(run_of(&doc, "d*e").code);
        assert!(run_of(&doc, "un enlace").link);
    }

    #[test]
    fn un_enlace_suelto_se_ve_con_su_direccion() {
        let doc = read("<https://ejemplo.invalid/a>");
        assert!(run_of(&doc, "https://ejemplo.invalid/a").link);
    }

    #[test]
    fn los_saltos_de_linea_de_un_parrafo_son_espacios_salvo_los_forzados() {
        assert_eq!(
            texts("uno\ndos\n\ntres  \ncuatro"),
            ["uno dos", "tres\ncuatro"]
        );
    }

    #[test]
    fn las_listas_llevan_vinetas_numeros_y_niveles() {
        assert_eq!(
            listed("- uno\n  - dentro\n    - más\n- dos\n\nfin\n\n3. tres\n4. cuatro\n"),
            [
                entry("•", 1, "uno"),
                entry("◦", 2, "dentro"),
                entry("▪", 3, "más"),
                entry("•", 1, "dos"),
                entry("", 0, "fin"),
                entry("3.", 1, "tres"),
                entry("4.", 1, "cuatro"),
            ]
        );
    }

    #[test]
    fn las_tareas_dicen_si_estan_hechas() {
        assert_eq!(
            listed("- [x] hecho\n- [ ] pendiente\n"),
            [entry("☑", 1, "hecho"), entry("☐", 1, "pendiente")]
        );
    }

    #[test]
    fn un_elemento_con_varios_parrafos_solo_lleva_la_vineta_en_el_primero() {
        assert_eq!(
            listed("- uno\n\n  más\n- dos\n"),
            [
                entry("•", 1, "uno"),
                entry("\u{a0}", 1, "más"),
                entry("•", 1, "dos"),
            ]
        );
    }

    #[test]
    fn las_citas_dicen_lo_hondo_que_estan() {
        let doc = read("> a\n>\n> > b\n\nc");
        let quotes: Vec<(String, u8)> = paragraphs(&doc)
            .iter()
            .map(|p| (p.text(), p.quote))
            .collect();
        assert_eq!(quotes, [("a".into(), 1), ("b".into(), 2), ("c".into(), 0)]);
    }

    #[test]
    fn el_codigo_va_linea_a_linea_tal_cual() {
        let text = "```rust\nfn x() {\n    **no**\n\n\tfin\n}\n```\n";
        assert_eq!(texts(text), ["fn x() {", "    **no**", "", "    fin", "}"]);
        assert_eq!(roles(text), [Role::Code; 5]);
        let doc = read(text);
        let continues: Vec<bool> = paragraphs(&doc).iter().map(|p| p.continues).collect();
        assert_eq!(continues, [false, true, true, true, true]);
        assert!(paragraphs(&doc)[1].runs.iter().all(|run| run.code));
        // El sangrado también, el otro tipo de bloque.
        assert_eq!(texts("    a\n      b\n"), ["a", "  b"]);
        // Dos bloques seguidos no se juntan.
        let two = read("```\na\n```\n\n```\nb\n```\n");
        let continues: Vec<bool> = paragraphs(&two).iter().map(|p| p.continues).collect();
        assert_eq!(continues, [false, false]);
    }

    #[test]
    fn una_linea_horizontal_es_una_raya() {
        assert_eq!(roles("a\n\n---\n\nb"), [Role::Body, Role::Rule, Role::Body]);
    }

    #[test]
    fn las_imagenes_dicen_donde_estan() {
        assert_eq!(
            texts("Antes ![un gato](gato.png) después\n\n![](x.png)"),
            ["Antes [Imagen: un gato] después", "[Imagen]"]
        );
    }

    #[test]
    fn las_tablas_tienen_cabecera_columnas_y_alineacion() {
        let doc = read("| Nombre | Turno |\n|:--|--:|\n| Ana **Gil** | Noche |\n");
        let Block::Table(table) = &doc.blocks()[0] else {
            panic!("no es una tabla");
        };
        let total: f32 = table.columns.iter().sum();
        assert_eq!(table.columns.len(), 2);
        assert!((total - 1.0).abs() < 0.001, "{total}");
        assert!(table.rows[0].header && !table.rows[1].header);
        assert_eq!(table.rows[1].cells[0].text(), "Ana Gil");
        assert_eq!(table.rows[1].cells[0].column, 0);
        assert_eq!(table.rows[1].cells[1].column, 1);
        assert_eq!(table.rows[1].cells[1].paragraphs[0].align, Align::Right);
        assert!(table.rows[1].cells[0].paragraphs[0].runs[1].bold);
        // La columna con más texto, más ancha.
        assert!(table.columns[0] > table.columns[1]);
    }

    #[test]
    fn una_tabla_demasiado_ancha_se_ve_linea_a_linea() {
        let header = "|".to_owned() + &"a|".repeat(40);
        let rule = "|".to_owned() + &"-|".repeat(40);
        let row = "|".to_owned() + &"b|".repeat(40);
        let doc = read(&format!("{header}\n{rule}\n{row}\n"));
        assert!(
            doc.blocks()
                .iter()
                .all(|b| matches!(b, Block::Paragraph(_)))
        );
        assert_eq!(doc.len(), 2);
        assert!(paragraphs(&doc)[1].text().contains("b | b"));
    }

    #[test]
    fn el_html_no_se_ve_como_codigo_y_los_comentarios_no_se_ven() {
        let text = "<!-- secreto -->\n\n<p align=\"center\">\n  Hola <b>mundo</b><br>adiós &amp; fin\n</p>\n\nusa <nombre> aquí <!-- otro --> ya";
        assert_eq!(
            texts(text),
            ["Hola mundo\nadiós & fin", "usa <nombre> aquí  ya"]
        );
        let doc = read(text);
        assert!(run_of(&doc, "mundo").bold);
    }

    #[test]
    fn las_imagenes_en_html_tambien_dicen_donde_estan() {
        assert_eq!(
            texts("<img src=\"a.png\" alt=\"logo\" width=\"10\">"),
            ["[Imagen: logo]"]
        );
    }

    #[test]
    fn la_cabecera_de_metadatos_se_ve_como_codigo() {
        let text = "---\ntitulo: Acta\n---\n\ntexto";
        assert_eq!(texts(text), ["titulo: Acta", "texto"]);
        assert_eq!(roles(text), [Role::Code, Role::Body]);
    }

    #[test]
    fn las_notas_al_pie_se_ven() {
        let text = "Texto[^1].\n\n[^1]: La nota.\n";
        assert_eq!(
            listed(text),
            [entry("", 0, "Texto[1]."), entry("[1]", 0, "La nota.")]
        );
    }

    #[test]
    fn lo_que_no_dice_nada_no_tiene_piezas() {
        for text in ["", "\n\n  \n", "<!-- solo un comentario -->\n"] {
            assert!(read(text).is_empty(), "{text:?}");
        }
    }

    #[test]
    fn los_finales_de_linea_de_windows_y_de_mac_no_se_ven() {
        for text in ["# A\r\n\r\nb\r\nc\r\n", "# A\r\rb\rc\r"] {
            assert_eq!(texts(text), ["A", "b c"], "{text:?}");
        }
    }

    #[test]
    fn un_parrafo_enorme_se_parte_entre_palabras() {
        let text = "palabra ".repeat(5_000);
        let doc = read(&text);
        let pieces = paragraphs(&doc);
        assert!(pieces.len() > 1);
        assert!(pieces.iter().all(|p| p.text().chars().count() <= PIECE));
        assert!(pieces.iter().skip(1).all(|p| p.continues));
        let joined: Vec<String> = pieces.iter().map(|p| p.text().trim().to_owned()).collect();
        assert_eq!(joined.join(" "), text.trim());
        // Sin espacios, se parte igual.
        let long = read(&"a".repeat(10_000));
        assert!(paragraphs(&long).len() >= 3);
        // Una línea de código enorme, lo mismo.
        let code = read(&format!("```\n{}\n```", "x".repeat(10_000)));
        assert!(paragraphs(&code).iter().all(|p| p.text().len() <= PIECE));
    }

    #[test]
    fn lo_muy_anidado_o_raro_no_rompe_nada() {
        for text in [
            ">".repeat(100_000) + " x",
            "- ".repeat(10_000) + "x",
            "[".repeat(100_000),
            "*a ".repeat(50_000),
            "<".repeat(100_000),
            "<a ".repeat(50_000),
        ] {
            read(&text);
        }
    }
}

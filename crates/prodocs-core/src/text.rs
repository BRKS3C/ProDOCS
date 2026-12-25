//! La vista de texto: el archivo partido en filas que caben a lo ancho de la pantalla.
//!
//! No guarda el texto: solo dónde empieza cada fila y cada línea dentro de los bytes del archivo,
//! que se descifran al mostrarlas.

use std::borrow::Cow;
use std::ops::Range;

use crate::detect::Encoding;
use crate::edit::Fragment;
use crate::search::{SearchIndex, fold_into, needle};

/// Líneas que se ven antes y después de cada línea que coincide con la búsqueda.
const CONTEXT: usize = 2;
/// Una línea que ocupa más filas que estas no se muestra entera al buscar: solo las filas de
/// alrededor de lo encontrado.
const LONG_LINE: usize = 12;
/// Una línea de más bytes que estos no se edita entera: solo las filas de alrededor.
const EDIT_LIMIT: usize = 4 * 1024;
/// Filas que se editan antes y después de la tocada en una línea así.
const EDIT_ROWS: usize = 6;

/// Dónde está lo que se va a editar.
pub(crate) struct Place {
    pub fragment: Fragment,
    /// Con qué se parten las líneas nuevas: como la que se edita.
    pub line_end: &'static str,
    /// La línea entera, con su fin.
    pub full_line: Range<usize>,
}

pub struct TextLayout {
    encoding: Encoding,
    /// Dónde empieza el texto, tras la marca de orden.
    start: usize,
    /// Dónde empieza cada fila, en bytes del archivo.
    rows: Vec<usize>,
    /// Qué fila es la primera de cada línea.
    lines: Vec<usize>,
    /// Se prepara con la primera búsqueda: abrir sin buscar no lo paga.
    index: Option<SearchIndex>,
}

impl TextLayout {
    /// Parte en filas de `columns` caracteres el texto que empieza en `bytes[start..]`.
    pub fn new(bytes: &[u8], encoding: Encoding, start: usize, columns: usize) -> Self {
        let mut layout = TextLayout {
            encoding,
            start: start.min(bytes.len()),
            rows: Vec::new(),
            lines: Vec::new(),
            index: None,
        };
        layout.rewrap(bytes, columns);
        layout
    }

    /// Vuelve a partir las líneas para otro ancho. Lo preparado para buscar sigue sirviendo.
    pub fn rewrap(&mut self, bytes: &[u8], columns: usize) {
        self.rows.clear();
        self.lines.clear();
        let mut at = self.start;
        while at < bytes.len() {
            self.lines.push(self.rows.len());
            self.rows.push(at);
            at = wrap_line(bytes, self.encoding, at, columns.max(1), &mut self.rows);
        }
    }

    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    pub fn lines(&self) -> usize {
        self.lines.len()
    }

    /// El texto de una fila, listo para pintar: sin el fin de línea, con los tabuladores
    /// convertidos en espacios y lo que no se ve, en un punto.
    pub fn text(&self, bytes: &[u8], row: usize) -> String {
        let mut out = String::new();
        let mut column = 0;
        for c in self.letters(bytes, row) {
            let width = width_of(c, column);
            match c {
                '\t' => out.extend(std::iter::repeat_n(' ', width)),
                c if c.is_control() => out.push('·'),
                c => out.push(c),
            }
            column += width;
        }
        out
    }

    /// El número de línea (desde 1), si la fila es la primera de su línea.
    pub fn line_number(&self, row: usize) -> Option<usize> {
        let before = self.lines.partition_point(|&first| first <= row);
        (before > 0 && self.lines[before - 1] == row).then_some(before)
    }

    /// Dónde empieza una fila, en bytes del archivo.
    pub fn row_start(&self, row: usize) -> usize {
        self.rows.get(row).copied().unwrap_or(usize::MAX)
    }

    /// La fila en la que cae el byte `offset`.
    pub fn row_at(&self, offset: usize) -> usize {
        self.rows
            .partition_point(|&start| start <= offset)
            .saturating_sub(1)
    }

    /// Las filas (en orden) que se ven al buscar `query`: las líneas que la contienen, con su
    /// contexto. `None` si no se busca nada.
    pub fn matching_rows(&mut self, bytes: &[u8], query: &str) -> Option<Vec<usize>> {
        let needle = needle(query)?;
        let (encoding, rows, lines) = (self.encoding, &self.rows, &self.lines);
        let index = self.index.get_or_insert_with(|| {
            SearchIndex::from_lines((0..lines.len()).map(|line| {
                let start = rows[lines[line]];
                let end = lines.get(line + 1).map_or(bytes.len(), |&row| rows[row]);
                line_text(&bytes[start..end], encoding)
            }))
        });
        let matched = index.matching_rows(query)?;

        let mut shown = Vec::new();
        let mut next_line = 0;
        for &line in &matched {
            let from = line.saturating_sub(CONTEXT).max(next_line);
            let to = self.lines().min(line + CONTEXT + 1);
            for line in from..to {
                self.show_line(bytes, line, &matched, &needle, &mut shown);
            }
            next_line = next_line.max(to);
        }
        Some(shown)
    }

    /// Lo que se edita al tocar la fila `row`. Un archivo vacío tiene una línea vacía.
    pub(crate) fn place(&self, bytes: &[u8], row: usize) -> Option<Place> {
        if self.rows.is_empty() {
            let start = bytes.len();
            return (row == 0).then(|| Place {
                fragment: Fragment {
                    text: String::new(),
                    line: 1,
                    whole: true,
                    range: start..start,
                },
                line_end: "\n",
                full_line: start..start,
            });
        }
        if row >= self.rows.len() {
            return None;
        }
        let line = self.lines.partition_point(|&first| first <= row) - 1;
        let rows = self.line_rows(line);
        let full_line = self.line_bytes(bytes, line);
        let (content_end, mut line_end) = self.content_end(bytes, full_line.clone());
        // La última línea no tiene fin: las nuevas van como la anterior.
        if line_end.is_none() && line > 0 {
            line_end = self.content_end(bytes, self.line_bytes(bytes, line - 1)).1;
        }

        let whole = content_end - full_line.start <= EDIT_LIMIT;
        let range = if whole {
            full_line.start..content_end
        } else {
            let first = row.saturating_sub(EDIT_ROWS).max(rows.start);
            let last = (row + EDIT_ROWS + 1).min(rows.end);
            let end = if last < rows.end {
                self.rows[last]
            } else {
                content_end
            };
            self.rows[first].min(content_end)..end.min(content_end)
        };
        let mut text = String::new();
        let mut at = range.start;
        while at < range.end {
            let (c, length) = decode(&bytes[..range.end], at, self.encoding);
            text.push(c);
            at += length;
        }
        Some(Place {
            fragment: Fragment {
                text,
                line: line + 1,
                whole,
                range,
            },
            line_end: line_end.unwrap_or("\n"),
            full_line,
        })
    }

    /// Los bytes de una línea, con su fin.
    fn line_bytes(&self, bytes: &[u8], line: usize) -> Range<usize> {
        let end = self
            .lines
            .get(line + 1)
            .map_or(bytes.len(), |&row| self.rows[row]);
        self.rows[self.lines[line]]..end
    }

    /// Dónde acaba lo escrito en una línea y con qué fin, si lo tiene.
    fn content_end(&self, bytes: &[u8], line: Range<usize>) -> (usize, Option<&'static str>) {
        let mut at = line.start;
        while at < line.end {
            let (c, length) = decode(bytes, at, self.encoding);
            match c {
                '\n' => return (at, Some("\n")),
                '\r' => {
                    let next = at + length;
                    let crlf = next < line.end && decode(bytes, next, self.encoding).0 == '\n';
                    return (at, Some(if crlf { "\r\n" } else { "\r" }));
                }
                _ => at += length,
            }
        }
        (line.end, None)
    }

    /// Vuelve a partir lo que ha cambiado: `changed` eran los bytes de antes y ahora en su sitio
    /// hay `length`. `bytes` es el archivo ya cambiado.
    pub fn splice(&mut self, bytes: &[u8], changed: Range<usize>, length: usize, columns: usize) {
        // Desde la línea anterior a la tocada: su «\r» puede juntarse ahora con un «\n».
        let first = self
            .lines
            .partition_point(|&row| self.rows[row] <= changed.start)
            .saturating_sub(2);
        let first_row = self.lines.get(first).copied().unwrap_or(0);
        let mut at = self.rows.get(first_row).copied().unwrap_or(self.start);
        let mut rows = Vec::new();
        let mut lines = Vec::new();
        // La primera línea de antes que sigue igual, desde la que ya no hace falta partir.
        let mut same = None;
        while at < bytes.len() {
            if at >= changed.start + length {
                let before = at - length + changed.len();
                let found = self
                    .lines
                    .binary_search_by_key(&before, |&row| self.rows[row]);
                if let Ok(line) = found {
                    same = Some(line);
                    break;
                }
            }
            lines.push(first_row + rows.len());
            rows.push(at);
            at = wrap_line(bytes, self.encoding, at, columns.max(1), &mut rows);
        }
        let tail_line = same.unwrap_or(self.lines.len());
        let tail_row = same.map_or(self.rows.len(), |line| self.lines[line]);
        for offset in &mut self.rows[tail_row..] {
            *offset = *offset - changed.len() + length;
        }
        for row in &mut self.lines[tail_line..] {
            *row = *row - tail_row + first_row + rows.len();
        }
        self.rows.splice(first_row..tail_row, rows);
        self.lines.splice(first..tail_line, lines);
        self.index = None;
    }

    /// Las letras de una fila, sin el fin de línea.
    fn letters<'a>(&self, bytes: &'a [u8], row: usize) -> impl Iterator<Item = char> + use<'a> {
        let mut at = self.rows.get(row).copied().unwrap_or(bytes.len());
        let end = self.rows.get(row + 1).copied().unwrap_or(bytes.len());
        let encoding = self.encoding;
        std::iter::from_fn(move || {
            (at < end).then(|| {
                let (c, length) = decode(bytes, at, encoding);
                at += length;
                c
            })
        })
        .take_while(|&c| c != '\n' && c != '\r')
    }

    fn line_rows(&self, line: usize) -> Range<usize> {
        let end = self.lines.get(line + 1).copied().unwrap_or(self.rows.len());
        self.lines[line]..end
    }

    /// Añade a `shown` lo que se ve de una línea cercana a una coincidencia, o que la tiene.
    fn show_line(
        &self,
        bytes: &[u8],
        line: usize,
        matched: &[usize],
        needle: &str,
        shown: &mut Vec<usize>,
    ) {
        let rows = self.line_rows(line);
        let long = rows.len() > LONG_LINE;
        let is_match = |line: usize| matched.binary_search(&line).is_ok();
        let mut next_row = rows.start;
        let mut add = |from: usize, to: usize| {
            shown.extend(from.max(next_row)..to.min(rows.end));
            next_row = next_row.max(to);
        };
        if is_match(line) {
            if !long {
                add(rows.start, rows.end);
                return;
            }
            for (first, last) in self.occurrences(bytes, line, needle) {
                add(first.saturating_sub(CONTEXT), last + CONTEXT + 1);
            }
            return;
        }
        // Es contexto de una coincidencia de más abajo, de más arriba o de las dos.
        let after_one = (line.saturating_sub(CONTEXT)..line)
            .any(|near| is_match(near) && self.reaches_its_end(bytes, near, needle));
        let before_one = (line + 1..=line + CONTEXT)
            .any(|near| is_match(near) && self.reaches_its_start(bytes, near, needle));
        if !long {
            if after_one || before_one {
                add(rows.start, rows.end);
            }
            return;
        }
        if after_one {
            add(rows.start, rows.start + CONTEXT);
        }
        if before_one {
            add(rows.end - CONTEXT, rows.end);
        }
    }

    /// Lo encontrado está tan cerca del principio de la línea que su contexto sigue arriba.
    fn reaches_its_start(&self, bytes: &[u8], line: usize, needle: &str) -> bool {
        let rows = self.line_rows(line);
        rows.len() <= LONG_LINE
            || self
                .occurrences(bytes, line, needle)
                .first()
                .is_some_and(|&(first, _)| first < rows.start + CONTEXT)
    }

    fn reaches_its_end(&self, bytes: &[u8], line: usize, needle: &str) -> bool {
        let rows = self.line_rows(line);
        rows.len() <= LONG_LINE
            || self
                .occurrences(bytes, line, needle)
                .last()
                .is_some_and(|&(_, last)| last + CONTEXT >= rows.end)
    }

    /// En qué filas empieza y acaba cada coincidencia de una línea. Se recorre fila a fila,
    /// guardando solo el final de la anterior: una línea puede ocupar todo el archivo.
    fn occurrences(&self, bytes: &[u8], line: usize, needle: &str) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        let mut window = String::new();
        // La fila de cada byte de `window`.
        let mut rows = Vec::new();
        let mut text = String::new();
        for row in self.line_rows(line) {
            text.clear();
            text.extend(self.letters(bytes, row));
            fold_into(&text, &mut window);
            rows.resize(window.len(), row);
            let mut from = 0;
            while let Some(at) = window[from..].find(needle).map(|at| from + at) {
                from = at + needle.len();
                found.push((rows[at], rows[from - 1]));
            }
            let mut keep = (window.len() + 1).saturating_sub(needle.len()).max(from);
            while !window.is_char_boundary(keep) {
                keep -= 1;
            }
            window.drain(..keep);
            rows.drain(..keep);
        }
        found
    }
}

/// Recorre la línea que empieza en `at`, apunta en `rows` dónde empieza cada fila que sigue a la
/// primera y devuelve dónde empieza la línea siguiente.
fn wrap_line(
    bytes: &[u8],
    encoding: Encoding,
    mut at: usize,
    columns: usize,
    rows: &mut Vec<usize>,
) -> usize {
    let mut column = 0;
    // Dónde se puede partir: tras el último hueco, y en qué columna queda.
    let mut gap: Option<(usize, usize)> = None;
    while at < bytes.len() {
        let (c, length) = decode(bytes, at, encoding);
        if c == '\n' {
            return at + length;
        }
        if c == '\r' {
            let next = at + length;
            if next < bytes.len() {
                let (after, length) = decode(bytes, next, encoding);
                if after == '\n' {
                    return next + length;
                }
            }
            return next;
        }
        let blank = c == ' ' || c == '\t';
        // Un hueco que ya no cabe se queda al final de la fila.
        let hangs = blank && column == columns;
        if column > 0 && column + width_of(c, column) > columns && !hangs {
            match gap.take() {
                Some((offset, start)) => {
                    rows.push(offset);
                    column -= start;
                }
                None => {
                    rows.push(at);
                    column = 0;
                }
            }
            // Lo que pasa a la fila nueva puede seguir sin dejar sitio para esta letra.
            if column > 0 && column + width_of(c, column) > columns {
                rows.push(at);
                column = 0;
            }
        }
        column += width_of(c, column);
        at += length;
        if blank {
            gap = Some((at, column));
        }
    }
    at
}

/// Las columnas que ocupa una letra en una pantalla de ancho fijo.
fn width_of(c: char, column: usize) -> usize {
    match c {
        '\t' => 4 - column % 4,
        // Tildes sueltas y marcas que no se ven.
        '\u{300}'..='\u{36F}' | '\u{200B}'..='\u{200F}' | '\u{FE00}'..='\u{FE0F}' => 0,
        // Escrituras de Asia oriental y emojis: el doble de anchas.
        '\u{1100}'..='\u{115F}'
        | '\u{2E80}'..='\u{A4CF}'
        | '\u{AC00}'..='\u{D7A3}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FE30}'..='\u{FE4F}'
        | '\u{FF00}'..='\u{FF60}'
        | '\u{FFE0}'..='\u{FFE6}'
        | '\u{1F300}'..='\u{1F64F}'
        | '\u{1F900}'..='\u{1F9FF}'
        | '\u{20000}'..='\u{3FFFD}' => 2,
        _ => 1,
    }
}

/// Una línea entera, para buscar en ella.
fn line_text(line: &[u8], encoding: Encoding) -> Cow<'_, str> {
    if encoding == Encoding::Utf8 {
        let end = line
            .iter()
            .rposition(|&byte| byte != b'\n' && byte != b'\r');
        return String::from_utf8_lossy(&line[..end.map_or(0, |last| last + 1)]);
    }
    let mut out = String::new();
    let mut at = 0;
    while at < line.len() {
        let (c, length) = decode(line, at, encoding);
        if c == '\n' || c == '\r' {
            break;
        }
        out.push(c);
        at += length;
    }
    Cow::Owned(out)
}

/// Escribe `letter` en `out`. `false` si la codificación no la tiene.
pub(crate) fn encode(letter: char, encoding: Encoding, out: &mut Vec<u8>) -> bool {
    match encoding {
        Encoding::Utf8 => out.extend_from_slice(letter.encode_utf8(&mut [0; 4]).as_bytes()),
        Encoding::Utf16Le | Encoding::Utf16Be => {
            for &unit in letter.encode_utf16(&mut [0; 2]).iter() {
                out.extend(if encoding == Encoding::Utf16Be {
                    unit.to_be_bytes()
                } else {
                    unit.to_le_bytes()
                });
            }
        }
        Encoding::Windows1252 => {
            let byte = (letter != '\u{FFFD}')
                .then(|| (0..=u8::MAX).find(|&byte| windows_1252(byte) == letter))
                .flatten();
            match byte {
                Some(byte) => out.push(byte),
                None => return false,
            }
        }
    }
    true
}

/// La letra que empieza en `bytes[at]` y cuántos bytes ocupa. Lo que no se entiende es «�».
pub(crate) fn decode(bytes: &[u8], at: usize, encoding: Encoding) -> (char, usize) {
    const UNKNOWN: char = '\u{FFFD}';
    let first = bytes[at];
    match encoding {
        Encoding::Utf8 => {
            let length = match first {
                0x00..=0x7F => return (char::from(first), 1),
                0xC2..=0xDF => 2,
                0xE0..=0xEF => 3,
                0xF0..=0xF4 => 4,
                _ => return (UNKNOWN, 1),
            };
            bytes
                .get(at..at + length)
                .and_then(|letter| std::str::from_utf8(letter).ok())
                .and_then(|letter| letter.chars().next())
                .map_or((UNKNOWN, 1), |c| (c, length))
        }
        Encoding::Utf16Le | Encoding::Utf16Be => {
            let unit = |at: usize| {
                let pair = [*bytes.get(at)?, *bytes.get(at + 1)?];
                Some(if encoding == Encoding::Utf16Be {
                    u16::from_be_bytes(pair)
                } else {
                    u16::from_le_bytes(pair)
                })
            };
            let Some(high) = unit(at) else {
                return (UNKNOWN, 1);
            };
            // Las letras fuera de la tabla básica van en dos mitades.
            if let Some(low) = unit(at + 2)
                && let Some(Ok(c)) = char::decode_utf16([high, low]).next()
                && c.len_utf16() == 2
            {
                return (c, 4);
            }
            (char::from_u32(high.into()).unwrap_or(UNKNOWN), 2)
        }
        Encoding::Windows1252 => (windows_1252(first), 1),
    }
}

/// Windows-1252 es Latin-1 salvo de 0x80 a 0x9F, donde tiene signos propios.
fn windows_1252(byte: u8) -> char {
    const SIGNS: &str = "€\u{FFFD}‚ƒ„…†‡ˆ‰Š‹Œ\u{FFFD}Ž\u{FFFD}\u{FFFD}‘’“”•–—˜™š›œ\u{FFFD}žŸ";
    match byte {
        0x80..=0x9F => SIGNS
            .chars()
            .nth(usize::from(byte - 0x80))
            .unwrap_or('\u{FFFD}'),
        _ => char::from(byte),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(text: &str, columns: usize) -> TextLayout {
        TextLayout::new(text.as_bytes(), Encoding::Utf8, 0, columns)
    }

    fn all_rows(bytes: &[u8], layout: &TextLayout) -> Vec<String> {
        (0..layout.rows())
            .map(|row| layout.text(bytes, row))
            .collect()
    }

    fn rows_of(text: &str, columns: usize) -> Vec<String> {
        all_rows(text.as_bytes(), &layout(text, columns))
    }

    fn numbers(layout: &TextLayout) -> Vec<Option<usize>> {
        (0..layout.rows())
            .map(|row| layout.line_number(row))
            .collect()
    }

    /// Los textos de las filas que deja la búsqueda.
    fn found(text: &str, columns: usize, query: &str) -> Vec<String> {
        let mut layout = layout(text, columns);
        let rows = layout
            .matching_rows(text.as_bytes(), query)
            .expect("se busca algo");
        rows.iter()
            .map(|&row| layout.text(text.as_bytes(), row))
            .collect()
    }

    /// «línea 1», «línea 2»…
    fn numbered(count: usize) -> String {
        (1..=count).map(|n| format!("línea {n}\n")).collect()
    }

    #[test]
    fn every_kind_of_line_end_splits_and_is_not_shown() {
        for text in ["a\nb\nc", "a\r\nb\r\nc\r\n", "a\rb\rc", "a\nb\nc\n"] {
            assert_eq!(rows_of(text, 40), ["a", "b", "c"], "{text:?}");
        }
        assert_eq!(rows_of("a\n\nb\n\n", 40), ["a", "", "b", ""]);
        assert_eq!(rows_of("a\r\r\nb", 40), ["a", "", "b"]);
        assert_eq!(layout("", 40).rows(), 0);
        assert_eq!(layout("\n", 40).rows(), 1);
    }

    #[test]
    fn a_long_line_is_wrapped_between_words_without_losing_anything() {
        let text = "uno dos tres cuatro cinco\nseis";
        let rows = rows_of(text, 10);
        assert_eq!(rows, ["uno dos ", "tres ", "cuatro ", "cinco", "seis"]);
        assert_eq!(
            numbers(&layout(text, 10)),
            [Some(1), None, None, None, Some(2)],
            "solo la primera fila de cada línea lleva número"
        );
        assert_eq!(layout(text, 10).lines(), 2);
    }

    #[test]
    fn the_space_that_does_not_fit_stays_at_the_end_of_its_row() {
        assert_eq!(rows_of("abcd efgh ij", 4), ["abcd ", "efgh ", "ij"]);
    }

    #[test]
    fn a_word_wider_than_the_screen_is_cut() {
        assert_eq!(rows_of("abcdefghij kl", 4), ["abcd", "efgh", "ij ", "kl"]);
        assert_eq!(rows_of("ñandúñandú", 5), ["ñandú", "ñandú"]);
    }

    #[test]
    fn no_row_is_ever_wider_than_the_screen_even_with_lots_of_spaces() {
        let text = " ".repeat(1_000);
        for row in rows_of(&text, 10) {
            assert!(row.chars().count() <= 11, "{}", row.len());
        }
        let text = format!("a{}b", " ".repeat(500));
        assert_eq!(rows_of(&text, 10).concat(), text);
    }

    #[test]
    fn wide_letters_count_double_and_accents_apart_count_nothing() {
        assert_eq!(rows_of("日本語中文字", 4), ["日本", "語中", "文字"]);
        assert_eq!(rows_of("🎵🎵🎵", 4), ["🎵🎵", "🎵"]);
        // «á» como «a» más la tilde suelta ocupa una columna.
        assert_eq!(
            rows_of("a\u{301}a\u{301}a\u{301}a\u{301}", 4),
            ["a\u{301}a\u{301}a\u{301}a\u{301}"]
        );
    }

    #[test]
    fn a_screen_of_one_column_does_not_hang_or_lose_letters() {
        assert_eq!(rows_of("a日b", 1), ["a", "日", "b"]);
        assert_eq!(rows_of("ab", 0), ["a", "b"]);
    }

    #[test]
    fn tabs_become_spaces_and_controls_become_dots() {
        assert_eq!(rows_of("a\tb\tcccc\td", 40), ["a   b   cccc    d"]);
        assert_eq!(rows_of("x\x1by\x07", 40), ["x·y·"]);
    }

    #[test]
    fn every_letter_of_windows_1252_is_written_back_to_its_byte() {
        for byte in 0..=u8::MAX {
            let letter = windows_1252(byte);
            let mut out = Vec::new();
            if letter == '\u{FFFD}' {
                assert!(!encode(letter, Encoding::Windows1252, &mut out));
            } else {
                assert!(encode(letter, Encoding::Windows1252, &mut out), "{byte:#x}");
                assert_eq!(out, [byte]);
            }
        }
    }

    #[test]
    fn utf16_is_read_in_both_orders_without_its_mark() {
        let text = "Año\r\n🎵 señal\n";
        for big_endian in [false, true] {
            let mut bytes = Vec::new();
            for unit in std::iter::once(0xFEFF).chain(text.encode_utf16()) {
                bytes.extend(if big_endian {
                    u16::to_be_bytes(unit)
                } else {
                    u16::to_le_bytes(unit)
                });
            }
            let encoding = if big_endian {
                Encoding::Utf16Be
            } else {
                Encoding::Utf16Le
            };
            let layout = TextLayout::new(&bytes, encoding, 2, 40);
            assert_eq!(
                all_rows(&bytes, &layout),
                ["Año", "🎵 señal"],
                "{big_endian}"
            );
            // Un emoji son dos unidades: no se parte por la mitad.
            let narrow = TextLayout::new(&bytes, encoding, 2, 1);
            assert!(all_rows(&bytes, &narrow).contains(&"🎵".to_string()));
        }
    }

    #[test]
    fn windows_1252_shows_its_own_signs() {
        let bytes = b"A\xF1o \x96 \x93s\xED\x94 5 \x80";
        let layout = TextLayout::new(bytes, Encoding::Windows1252, 0, 40);
        assert_eq!(all_rows(bytes, &layout), ["Año – “sí” 5 €"]);
    }

    #[test]
    fn broken_bytes_show_as_an_unknown_sign() {
        let bytes = b"a\xE9b\n\xC3";
        let layout = TextLayout::new(bytes, Encoding::Utf8, 0, 40);
        assert_eq!(all_rows(bytes, &layout), ["a\u{FFFD}b", "\u{FFFD}"]);
        let odd = b"a\0b";
        let layout = TextLayout::new(odd, Encoding::Utf16Le, 0, 40);
        assert_eq!(all_rows(odd, &layout), ["a\u{FFFD}"]);
    }

    #[test]
    fn the_mark_of_utf8_is_not_shown() {
        let bytes = "\u{FEFF}hola".as_bytes();
        let layout = TextLayout::new(bytes, Encoding::Utf8, 3, 40);
        assert_eq!(all_rows(bytes, &layout), ["hola"]);
    }

    #[test]
    fn a_byte_offset_leads_back_to_its_row() {
        let text = numbered(100);
        let narrow = layout(&text, 5);
        let wide = layout(&text, 80);
        for row in 0..wide.rows() {
            let in_narrow = narrow.row_at(wide.row_start(row));
            assert_eq!(narrow.line_number(in_narrow), Some(row + 1));
        }
        assert_eq!(layout("", 5).row_at(0), 0);
    }

    #[test]
    fn a_search_leaves_each_line_with_two_lines_of_context() {
        let text = numbered(20).replace("línea 8\n", "aquí ESTÁ\n");
        let expected = ["línea 6", "línea 7", "aquí ESTÁ", "línea 9", "línea 10"];
        assert_eq!(found(&text, 40, "esta"), expected);
        assert_eq!(found(&text, 40, "  Aquí es "), expected);
    }

    #[test]
    fn the_context_of_near_matches_is_not_repeated() {
        let text = numbered(30);
        // «línea 1» está en las líneas 1 y de la 10 a la 19.
        let rows = found(&text, 40, "línea 1");
        let expected: Vec<String> = (1..=3)
            .chain(8..=21)
            .map(|n| format!("línea {n}"))
            .collect();
        assert_eq!(rows, expected);
    }

    #[test]
    fn a_search_at_the_edges_does_not_go_past_them() {
        let text = numbered(3);
        assert_eq!(
            found(&text, 40, "línea 1"),
            ["línea 1", "línea 2", "línea 3"]
        );
        assert_eq!(
            found(&text, 40, "línea 3"),
            ["línea 1", "línea 2", "línea 3"]
        );
    }

    #[test]
    fn a_search_without_results_leaves_nothing_and_an_empty_one_is_not_a_search() {
        let text = numbered(5);
        assert!(found(&text, 40, "zzz").is_empty());
        let mut layout = layout(&text, 40);
        for query in ["", "   "] {
            assert_eq!(layout.matching_rows(text.as_bytes(), query), None);
        }
        assert_eq!(found("", 40, "a"), Vec::<String>::new());
    }

    #[test]
    fn a_match_cannot_start_in_one_line_and_end_in_the_next() {
        assert!(found("ab\ncd\n", 40, "bc").is_empty());
        assert!(found("ab\ncd\n", 40, "b c").is_empty());
    }

    #[test]
    fn a_wrapped_line_is_shown_whole() {
        let text = "uno dos tres cuatro cinco\nfin";
        assert_eq!(
            found(text, 10, "tres"),
            ["uno dos ", "tres ", "cuatro ", "cinco", "fin"]
        );
    }

    // Un archivo de una sola línea enorme: enseñarla entera no enfocaría nada.
    #[test]
    fn of_a_huge_line_only_the_rows_around_the_match_are_shown() {
        let words: Vec<String> = (0..2_000).map(|n| format!("p{n:04}")).collect();
        let text = format!("antes\n{}\ndespués", words.join(" "));
        // Cada fila tiene una palabra.
        let rows = found(&text, 6, "p1000");
        assert_eq!(rows, ["p0998 ", "p0999 ", "p1000 ", "p1001 ", "p1002 "]);
        // Y dos veces en la misma línea.
        assert_eq!(found(&text, 6, "p0500").len(), 5);
        assert_eq!(found(&text, 6, "p050").len(), 14, "de p0498 a p0511");
    }

    #[test]
    fn next_to_a_match_a_huge_line_only_shows_its_nearest_rows() {
        let words: Vec<String> = (0..100).map(|n| format!("p{n:02}")).collect();
        let long = words.join(" ");
        let text = format!("{long}\naquí\n{long}\n");
        assert_eq!(
            found(&text, 4, "aquí"),
            ["p98 ", "p99", "aquí", "p00 ", "p01 "]
        );
    }

    #[test]
    fn a_match_split_by_the_wrap_is_shown_with_both_rows() {
        let text = format!("{}ESTE FINAL {}", "x ".repeat(100), "y ".repeat(100));
        let rows = found(&text, 6, "este final");
        assert!(rows.iter().any(|row| row.contains("ESTE")), "{rows:?}");
        assert!(rows.iter().any(|row| row.contains("FINAL")), "{rows:?}");
    }
}

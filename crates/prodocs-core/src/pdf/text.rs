//! El texto de una página ordenado para buscar en él: en líneas, como se leen, y en bloques
//! (párrafos, tablas), y qué franjas de la página se dejan a la vista con lo buscado.
//!
//! Un PDF no dice qué es un párrafo ni una fila: se deduce de dónde está cada letra.

use std::collections::BTreeSet;

use hayro::kurbo::Rect;

use super::letters::Letter;
use crate::search::{fold_into, needle};

/// Las medidas de aquí abajo van en veces el tamaño de la letra.
/// Separación a partir de la cual dos letras son de palabras distintas.
const SPACE: f64 = 0.16;
/// Separación a partir de la cual ya no es la misma frase sino otra columna o celda.
const CELL: f64 = 2.0;
/// Diferencia de altura con la que dos trozos siguen siendo la misma línea.
const SAME_LINE: f64 = 0.4;
/// Hueco con el que la línea siguiente sigue siendo del mismo bloque.
const SAME_BLOCK: f64 = 0.6;
/// Con letras de tamaños más distintos que esto son bloques distintos.
const BLOCK_SIZES: f64 = 1.3;
/// Un título de sección lleva la letra al menos así de grande respecto a lo que encabeza.
const HEADING: f64 = 1.25;

/// De un bloque con más líneas que estas solo se ven las de alrededor de lo encontrado.
const LONG_BLOCK: usize = 8;
const AROUND: usize = 2;
/// En una tabla, la primera fila (la cabecera) se ve siempre: filas con estas celdas o más.
const TABLE_CELLS: usize = 3;
/// Aire por encima y por debajo de cada franja, y hueco con el que dos se unen, en puntos.
const PADDING: f64 = 3.0;
const JOIN: f64 = 6.0;

/// Una franja de la página, a todo lo ancho: en puntos desde arriba, tal como se ve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub top: f32,
    pub bottom: f32,
}

/// El texto de una página.
#[derive(Default)]
pub struct PageText {
    height: f64,
    /// De arriba abajo.
    lines: Vec<Line>,
    blocks: Vec<Block>,
}

struct Line {
    top: f64,
    bottom: f64,
    size: f64,
    /// Se lee en horizontal; lo girado va aparte.
    level: bool,
    cells: Vec<Cell>,
}

struct Cell {
    left: f64,
    right: f64,
    text: String,
}

/// Un párrafo o una tabla: las líneas que lo forman, de arriba abajo.
struct Block {
    lines: Vec<usize>,
    columns: Vec<Column>,
}

/// Lo que se lee seguido dentro de un bloque: las celdas de debajo unas de otras, ya sin
/// mayúsculas ni acentos.
struct Column {
    text: String,
    /// Dónde empieza en `text` lo de cada línea, y qué línea del bloque es.
    starts: Vec<(usize, usize)>,
}

/// Unas letras seguidas: una palabra o unas cuantas.
struct Piece {
    letters: Letter,
}

impl Piece {
    /// Añade `next` si sigue a lo que hay; si no, la devuelve.
    fn take(&mut self, next: Letter) -> Result<(), Letter> {
        let last = &mut self.letters;
        let size = last.size.min(next.size);
        let step = next.start - last.end;
        let gap = step.dot(last.along);
        let follows = last.along.dot(next.along) > 0.98
            && last.size.max(next.size) <= size * 1.15
            && last.along.cross(step).abs() < 0.25 * size
            && gap > -0.5 * size
            && gap < CELL * size;
        if !follows {
            return Err(next);
        }
        if gap > SPACE * size {
            last.text.push(' ');
        }
        last.text.push_str(&next.text);
        last.end = next.end;
        last.bounds = last.bounds.union(next.bounds);
        Ok(())
    }

    fn level(&self) -> bool {
        self.letters.along.x > 0.98
    }
}

impl PageText {
    /// Ordena las letras de una página de `height` puntos de alto.
    pub(super) fn new(letters: Vec<Letter>, height: f32) -> PageText {
        let mut pieces: Vec<Piece> = Vec::new();
        for letter in letters {
            let letter = match pieces.last_mut() {
                Some(piece) => match piece.take(letter) {
                    Ok(()) => continue,
                    Err(letter) => letter,
                },
                None => letter,
            };
            pieces.push(Piece { letters: letter });
        }
        let lines = lines(pieces);
        let blocks = blocks(&lines);
        PageText {
            height: f64::from(height),
            lines,
            blocks,
        }
    }

    /// No hay ninguna letra: es un escaneo o un dibujo.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Cada línea de la página, con sus celdas separadas por un espacio.
    pub fn lines(&self) -> Vec<String> {
        self.lines
            .iter()
            .map(|line| {
                let cells: Vec<&str> = line.cells.iter().map(|cell| cell.text.as_str()).collect();
                cells.join(" ")
            })
            .collect()
    }

    /// Las franjas que se dejan a la vista al buscar `query`, de arriba abajo: cada párrafo con
    /// una coincidencia (de uno largo o de una tabla, las líneas de alrededor) y el título de su
    /// sección. Ninguna si no hay nada que buscar o no está.
    pub fn focus(&self, query: &str) -> Vec<Band> {
        let Some(needle) = needle(query) else {
            return Vec::new();
        };
        let mut found: Vec<(f64, f64)> = Vec::new();
        for block in &self.blocks {
            // Primera y última línea del bloque que ocupa cada coincidencia.
            let mut matches = BTreeSet::new();
            for column in &block.columns {
                for (at, word) in column.text.match_indices(&needle) {
                    matches.insert((column.line_at(at), column.line_at(at + word.len() - 1)));
                }
            }
            let Some(&(first, _)) = matches.first() else {
                continue;
            };
            if block.lines.len() <= LONG_BLOCK {
                found.push(self.span(&block.lines));
            } else {
                for &(first, last) in &matches {
                    let from = first.saturating_sub(AROUND);
                    let to = (last + AROUND + 1).min(block.lines.len());
                    found.push(self.span(&block.lines[from..to]));
                    let tabular =
                        |at: usize| self.lines[block.lines[at]].cells.len() >= TABLE_CELLS;
                    if from > 0 && tabular(0) && tabular(first) {
                        found.push(self.span(&block.lines[..1]));
                    }
                }
            }
            if let Some(heading) = self.heading(block.lines[0], block.lines[first]) {
                found.push(self.span(&[heading]));
            }
        }
        self.bands(found)
    }

    /// El título que encabeza el bloque que empieza en la línea `top`: la primera línea de encima
    /// con la letra bastante más grande que la de `matched`.
    fn heading(&self, top: usize, matched: usize) -> Option<usize> {
        let size = self.lines[matched].size;
        (0..top)
            .rev()
            .find(|&line| self.lines[line].level && self.lines[line].size >= size * HEADING)
    }

    /// De dónde a dónde van esas líneas.
    fn span(&self, lines: &[usize]) -> (f64, f64) {
        lines
            .iter()
            .fold((f64::MAX, f64::MIN), |(top, bottom), &at| {
                let line = &self.lines[at];
                (top.min(line.top), bottom.max(line.bottom))
            })
    }

    /// Con aire alrededor, dentro del papel, en orden y unidas las que se tocan.
    fn bands(&self, mut spans: Vec<(f64, f64)>) -> Vec<Band> {
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut joined: Vec<(f64, f64)> = Vec::new();
        for (top, bottom) in spans {
            let top = (top - PADDING).max(0.0);
            let bottom = (bottom + PADDING).min(self.height);
            if bottom <= top {
                continue;
            }
            match joined.last_mut() {
                Some(last) if top <= last.1 + JOIN => last.1 = last.1.max(bottom),
                _ => joined.push((top, bottom)),
            }
        }
        joined
            .into_iter()
            .map(|(top, bottom)| Band {
                top: top as f32,
                bottom: bottom as f32,
            })
            .collect()
    }
}

impl Column {
    /// La línea del bloque a la que pertenece el byte `at` de `text`.
    fn line_at(&self, at: usize) -> usize {
        let after = self.starts.partition_point(|&(start, _)| start <= at);
        self.starts[after.saturating_sub(1)].1
    }
}

/// Junta los trozos de la misma altura en líneas y, en cada una, los cercanos en una celda.
fn lines(pieces: Vec<Piece>) -> Vec<Line> {
    let (mut level, turned): (Vec<Piece>, Vec<Piece>) = pieces.into_iter().partition(Piece::level);
    level.sort_by(|a, b| a.letters.start.y.total_cmp(&b.letters.start.y));
    let mut rows: Vec<Vec<Piece>> = Vec::new();
    for piece in level {
        match rows.last_mut() {
            Some(row)
                if (piece.letters.start.y - row[0].letters.start.y).abs()
                    < SAME_LINE * piece.letters.size.min(row[0].letters.size) =>
            {
                row.push(piece);
            }
            _ => rows.push(vec![piece]),
        }
    }
    let turned = turned.into_iter().map(|piece| vec![piece]);
    let mut lines: Vec<Line> = rows.into_iter().chain(turned).filter_map(line).collect();
    lines.sort_by(|a, b| a.top.total_cmp(&b.top));
    lines
}

/// Una línea con esos trozos, o ninguna si solo son espacios.
fn line(mut pieces: Vec<Piece>) -> Option<Line> {
    let level = pieces.first()?.level();
    pieces.sort_by(|a, b| a.letters.start.x.total_cmp(&b.letters.start.x));
    let mut joined: Vec<Letter> = Vec::new();
    let mut bounds: Option<Rect> = None;
    let mut size: f64 = 0.0;
    for piece in pieces {
        let next = piece.letters;
        if next.text.trim().is_empty() {
            continue;
        }
        bounds = Some(bounds.map_or(next.bounds, |all| all.union(next.bounds)));
        size = size.max(next.size);
        match joined.last_mut() {
            Some(last) if next.start.x - last.end.x < CELL * last.size.min(next.size) => {
                if next.start.x - last.end.x > SPACE * last.size.min(next.size) {
                    last.text.push(' ');
                }
                last.text.push_str(&next.text);
                last.end = next.end;
                last.bounds = last.bounds.union(next.bounds);
            }
            _ => joined.push(next),
        }
    }
    let bounds = bounds?;
    Some(Line {
        top: bounds.y0,
        bottom: bounds.y1,
        size,
        level,
        cells: joined
            .into_iter()
            .map(|cell| Cell {
                left: cell.bounds.x0,
                right: cell.bounds.x1,
                text: cell.text.split_whitespace().collect::<Vec<_>>().join(" "),
            })
            .collect(),
    })
}

/// Agrupa las líneas seguidas y de letra parecida.
fn blocks(lines: &[Line]) -> Vec<Block> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut open: Option<usize> = None;
    for (at, line) in lines.iter().enumerate() {
        if !line.level {
            groups.push(vec![at]);
            continue;
        }
        let follows = open.filter(|&group| {
            let last = &lines[*groups[group].last().expect("tiene líneas")];
            let size = last.size.min(line.size);
            line.top - last.bottom < SAME_BLOCK * size
                && last.size.max(line.size) <= size * BLOCK_SIZES
        });
        match follows {
            Some(group) => groups[group].push(at),
            None => {
                open = Some(groups.len());
                groups.push(vec![at]);
            }
        }
    }
    groups
        .into_iter()
        .map(|group| Block {
            columns: columns(lines, &group),
            lines: group,
        })
        .collect()
}

/// Enlaza cada celda con la de encima que la pisa a lo ancho: así se sigue leyendo cada columna.
fn columns(lines: &[Line], block: &[usize]) -> Vec<Column> {
    struct Open<'a> {
        last: usize,
        cell: &'a Cell,
        column: Column,
    }
    let mut columns: Vec<Open> = Vec::new();
    for (position, &at) in block.iter().enumerate() {
        for cell in &lines[at].cells {
            let above = columns.iter_mut().find(|open| {
                open.last + 1 == position
                    && cell.left < open.cell.right
                    && cell.right > open.cell.left
            });
            let open = match above {
                Some(open) => {
                    open.column.text.push(' ');
                    open
                }
                None => {
                    columns.push(Open {
                        last: position,
                        cell,
                        column: Column {
                            text: String::new(),
                            starts: Vec::new(),
                        },
                    });
                    columns.last_mut().expect("recién puesta")
                }
            };
            open.column.starts.push((open.column.text.len(), position));
            fold_into(&cell.text, &mut open.column.text);
            open.last = position;
            open.cell = cell;
        }
    }
    columns.into_iter().map(|open| open.column).collect()
}

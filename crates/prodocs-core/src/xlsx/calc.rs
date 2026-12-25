//! Poner al día las fórmulas que dependen de la celda que cambia: cuáles son, en qué orden van y
//! qué dan. Lo que no se sabe calcular se deja como estaba y se dice cuál es; los textos tampoco
//! se calculan: lo que se pone al día son números, sí/no y errores.

use std::cmp::Ordering;
use std::collections::HashMap;

use super::formula::{self, Expr, Operator, Parsed};
use super::input::{self, NewValue};
use super::{CellRange, CellRef, EditError, Formula, Value, Workbook};

/// Lo más que se siguen dependencias; con más, se da todo por no calculado.
const MAX_LINKS: usize = 5_000_000;

/// Lo que hay que cambiar además de la celda escrita.
#[derive(Default)]
pub(super) struct Recalculation {
    /// El resultado nuevo de cada fórmula que cambia, con el número de su hoja.
    pub values: Vec<(usize, CellRef, Outcome)>,
    /// Las que pueden haber quedado atrasadas, en orden.
    pub stale: Vec<(usize, CellRef)>,
    /// Lo escrito es una hora guardada como texto que entra en una suma.
    pub uncounted: bool,
}

/// Un [`Value`] con su texto.
pub(super) enum Owned {
    Empty,
    Number(f64),
    Text(String),
    Bool(bool),
    Error(String),
}

impl Owned {
    pub fn value(&self) -> Value<'_> {
        match self {
            Owned::Empty => Value::Empty,
            Owned::Number(number) => Value::Number(*number),
            Owned::Text(text) => Value::Text(text),
            Owned::Bool(value) => Value::Bool(*value),
            Owned::Error(error) => Value::Error(error),
        }
    }
}

impl From<Value<'_>> for Owned {
    fn from(value: Value<'_>) -> Owned {
        match value {
            Value::Empty => Owned::Empty,
            Value::Number(number) => Owned::Number(number),
            Value::Text(text) => Owned::Text(text.to_owned()),
            Value::Bool(value) => Owned::Bool(value),
            Value::Error(error) => Owned::Error(error.to_owned()),
        }
    }
}

/// El resultado nuevo de una fórmula.
pub(super) enum Outcome {
    Number(f64),
    Bool(bool),
    Error(String),
}

impl Outcome {
    /// `None` si es un texto. Una fórmula que apunta a una celda vacía da cero.
    fn of(value: Value<'_>) -> Option<Outcome> {
        match value {
            Value::Empty => Some(Outcome::Number(0.0)),
            Value::Number(number) => Some(Outcome::Number(number)),
            Value::Bool(value) => Some(Outcome::Bool(value)),
            Value::Error(error) => Some(Outcome::Error(error.to_owned())),
            Value::Text(_) => None,
        }
    }

    pub fn value(&self) -> Value<'_> {
        match self {
            Outcome::Number(number) => Value::Number(*number),
            Outcome::Bool(value) => Value::Bool(*value),
            Outcome::Error(error) => Value::Error(error),
        }
    }
}

/// Una fórmula del libro.
struct Node {
    sheet: usize,
    /// Su celda o, en una de matriz o una tabla de datos, las que ocupa.
    area: CellRange,
    /// Su texto entendido (el número en la lista) y lo que está desplazada si es compartida.
    formula: Option<(usize, isize, isize)>,
    /// De matriz: se calcula de otra manera.
    array: bool,
    /// A qué apunta: hoja y rango de cada referencia.
    inputs: Vec<(usize, CellRange)>,
    /// Puede depender de cualquier celda.
    hidden: bool,
}

/// Las fórmulas del libro y quién lee cada celda.
#[derive(Default)]
struct Graph {
    parsed: Vec<Parsed>,
    nodes: Vec<Node>,
    /// Las que leen una celda suelta.
    cells: HashMap<(usize, CellRef), Vec<usize>>,
    /// Las que leen un rango, por hoja.
    ranges: Vec<Vec<(CellRange, usize)>>,
}

fn single(cell: CellRef) -> CellRange {
    CellRange {
        first: cell,
        last: cell,
    }
}

fn intersect(a: CellRange, b: CellRange) -> bool {
    a.first.row <= b.last.row
        && b.first.row <= a.last.row
        && a.first.column <= b.last.column
        && b.first.column <= a.last.column
}

impl Graph {
    fn new(book: &Workbook) -> Graph {
        let mut graph = Graph {
            ranges: vec![Vec::new(); book.sheets.len()],
            ..Graph::default()
        };
        let names: Vec<String> = book
            .sheets
            .iter()
            .map(|sheet| sheet.name.to_lowercase())
            .collect();
        // Las compartidas se entienden una vez.
        let mut shared: HashMap<(usize, CellRef), usize> = HashMap::new();
        for (number, sheet) in book.sheets.iter().enumerate() {
            let arrays: Vec<CellRange> = sheet
                .locks
                .iter()
                .filter(|(_, why)| *why == EditError::ArrayFormula)
                .map(|&(range, _)| range)
                .collect();
            for (at, cell) in sheet.cells() {
                let (parsed, from) = match cell.formula {
                    None => continue,
                    Some(Formula::Own(text)) => {
                        let parsed = *shared.entry((number, at)).or_insert_with(|| {
                            graph.parsed.push(formula::parse(text));
                            graph.parsed.len() - 1
                        });
                        (parsed, at)
                    }
                    Some(Formula::Shared(master)) => {
                        let Some(Formula::Own(text)) =
                            sheet.cell(master.row, master.column).formula
                        else {
                            continue;
                        };
                        let parsed = *shared.entry((number, master)).or_insert_with(|| {
                            graph.parsed.push(formula::parse(text));
                            graph.parsed.len() - 1
                        });
                        (parsed, master)
                    }
                };
                let area = arrays.iter().find(|range| range.first == at);
                let offset = (
                    at.row as isize - from.row as isize,
                    at.column as isize - from.column as isize,
                );
                graph.add(
                    &names,
                    Node {
                        sheet: number,
                        area: area.copied().unwrap_or(single(at)),
                        formula: Some((parsed, offset.0, offset.1)),
                        array: area.is_some(),
                        inputs: Vec::new(),
                        hidden: false,
                    },
                );
            }
            // Una tabla de datos no lleva texto: no se sabe de qué depende.
            for &area in &arrays {
                if sheet
                    .cell(area.first.row, area.first.column)
                    .formula
                    .is_none()
                {
                    graph.add(
                        &names,
                        Node {
                            sheet: number,
                            area,
                            formula: None,
                            array: true,
                            inputs: Vec::new(),
                            hidden: true,
                        },
                    );
                }
            }
        }
        graph
    }

    /// Apunta una fórmula y lo que lee.
    fn add(&mut self, names: &[String], mut node: Node) {
        if let Some((parsed, rows, columns)) = node.formula {
            let parsed = &self.parsed[parsed];
            node.hidden = parsed.hidden;
            for reference in &parsed.references {
                let sheet = match &reference.sheet {
                    Some(name) => {
                        let name = name.to_lowercase();
                        names.iter().position(|other| *other == name)
                    }
                    None => Some(node.sheet),
                };
                match (sheet, reference.range(rows, columns)) {
                    (Some(sheet), Some(range)) => node.inputs.push((sheet, range)),
                    _ => node.hidden = true,
                }
            }
        }
        // De las que pueden depender de cualquier celda no hace falta saber qué leen.
        if !node.hidden {
            let index = self.nodes.len();
            for &(sheet, range) in &node.inputs {
                if range.first == range.last {
                    let readers = self.cells.entry((sheet, range.first)).or_default();
                    readers.push(index);
                } else {
                    self.ranges[sheet].push((range, index));
                }
            }
        }
        self.nodes.push(node);
    }

    /// Las fórmulas que leen algo de `area`.
    fn readers(&self, sheet: usize, area: CellRange) -> Vec<usize> {
        let mut readers: Vec<usize> = self.ranges[sheet]
            .iter()
            .filter(|(range, _)| intersect(*range, area))
            .map(|&(_, node)| node)
            .collect();
        if area.first == area.last {
            readers.extend(self.cells.get(&(sheet, area.first)).into_iter().flatten());
        } else {
            for (&(of, cell), nodes) in &self.cells {
                if of == sheet && area.contains(cell) {
                    readers.extend(nodes);
                }
            }
        }
        readers
    }
}

/// Los valores del libro con lo que ya ha cambiado.
struct Sheets<'a> {
    book: &'a Workbook,
    changed: HashMap<(usize, CellRef), Owned>,
    /// La celda escrita, si antes no estaba.
    new_cell: Option<(usize, CellRef)>,
}

impl Sheets<'_> {
    fn get(&self, sheet: usize, at: CellRef) -> Value<'_> {
        self.changed.get(&(sheet, at)).map_or_else(
            || self.book.sheets[sheet].cell(at.row, at.column).value,
            Owned::value,
        )
    }

    /// Las celdas escritas de un rango.
    fn range(&self, sheet: usize, range: CellRange) -> impl Iterator<Item = Value<'_>> {
        let new = self
            .new_cell
            .filter(|&(of, at)| of == sheet && range.contains(at))
            .map(|(_, at)| self.get(sheet, at));
        self.book.sheets[sheet]
            .within(range)
            .map(move |(at, value)| self.changed.get(&(sheet, at)).map_or(value, Owned::value))
            .chain(new)
    }

    /// Lo que da una fórmula; `None` si no se sabe.
    fn evaluate<'a>(
        &'a self,
        expression: &'a Expr,
        inputs: &[(usize, CellRange)],
    ) -> Option<Value<'a>> {
        Some(match expression {
            Expr::Number(number) => Value::Number(*number),
            Expr::Text(text) => Value::Text(text),
            Expr::Bool(value) => Value::Bool(*value),
            Expr::Error(error) => Value::Error(error),
            Expr::Missing => Value::Empty,
            Expr::Reference(index) => {
                let (sheet, range) = inputs[*index];
                // Un rango donde se espera un valor depende de dónde esté la fórmula.
                if range.first != range.last {
                    return None;
                }
                self.get(sheet, range.first)
            }
            Expr::Negate(inside) => match as_number(self.evaluate(inside, inputs)?)? {
                Ok(number) => Value::Number(-number),
                Err(error) => Value::Error(error),
            },
            Expr::Chain(first, rest) => {
                let mut value = self.evaluate(first, inputs)?;
                for (operator, next) in rest {
                    value = apply(*operator, value, self.evaluate(next, inputs)?)?;
                }
                value
            }
            Expr::Sum(arguments) => {
                let mut total = 0.0;
                for argument in arguments {
                    if let Expr::Reference(index) = argument {
                        // De un rango solo cuentan los números.
                        let (sheet, range) = inputs[*index];
                        for value in self.range(sheet, range) {
                            match value {
                                Value::Number(number) => total += number,
                                Value::Error(error) => return Some(Value::Error(error)),
                                _ => {}
                            }
                        }
                    } else {
                        match as_number(self.evaluate(argument, inputs)?)? {
                            Ok(number) => total += number,
                            Err(error) => return Some(Value::Error(error)),
                        }
                    }
                }
                finite(total)
            }
            Expr::CountIf(index, criterion) => {
                let criterion = Criterion::new(self.evaluate(criterion, inputs)?)?;
                let (sheet, range) = inputs[*index];
                let size = (range.last.row - range.first.row + 1) as u64
                    * (range.last.column - range.first.column + 1) as u64;
                let (mut written, mut count) = (0, 0);
                for value in self.range(sheet, range) {
                    written += 1;
                    count += u64::from(criterion.matches(value)?);
                }
                if criterion.matches(Value::Empty)? {
                    count += size.saturating_sub(written);
                }
                Value::Number(count as f64)
            }
        })
    }
}

fn finite(number: f64) -> Value<'static> {
    if number.is_finite() {
        Value::Number(number)
    } else {
        Value::Error("#NUM!")
    }
}

/// Un texto que es el mismo número en cualquier idioma: un entero o una hora.
fn text_number(text: &str) -> Option<f64> {
    let text = text.trim();
    let digits = text.strip_prefix('-').unwrap_or(text);
    if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return text.parse().ok();
    }
    input::time(text)
}

/// Si `text` puede ser un número o una fecha según el idioma.
fn ambiguous(text: &str) -> bool {
    text.bytes().any(|byte| byte.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || " .,:/-+%$€eE".contains(c))
}

/// El número con el que se opera: `Err` si es un error y `None` si no se sabe.
fn as_number(value: Value<'_>) -> Option<Result<f64, &str>> {
    Some(match value {
        Value::Empty => Ok(0.0),
        Value::Number(number) => Ok(number),
        Value::Bool(value) => Ok(f64::from(u8::from(value))),
        Value::Error(error) => Err(error),
        Value::Text(text) => match text_number(text) {
            Some(number) => Ok(number),
            // Sin cifras, seguro que no es un número.
            None if !text.bytes().any(|byte| byte.is_ascii_digit()) => Err("#VALUE!"),
            None => return None,
        },
    })
}

/// Dos números que Excel, con sus quince cifras, da por iguales.
fn equal(a: f64, b: f64) -> bool {
    (a - b).abs() <= a.abs().max(b.abs()) * 1e-14
}

fn compare(a: f64, b: f64) -> Ordering {
    if equal(a, b) {
        Ordering::Equal
    } else {
        a.total_cmp(&b)
    }
}

/// Cómo queda `left` respecto a `right`; `None` si son dos textos distintos, porque su orden
/// depende del idioma. Los números van antes que los textos, y estos antes que los sí/no.
fn order(left: Value<'_>, right: Value<'_>) -> Option<Ordering> {
    let blank = |other| match other {
        Value::Text(_) => Value::Text(""),
        Value::Bool(_) => Value::Bool(false),
        _ => Value::Number(0.0),
    };
    let left = if left == Value::Empty {
        blank(right)
    } else {
        left
    };
    let right = if right == Value::Empty {
        blank(left)
    } else {
        right
    };
    let rank = |value| match value {
        Value::Text(_) => 1,
        Value::Bool(_) => 2,
        _ => 0,
    };
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => Some(compare(a, b)),
        (Value::Text(a), Value::Text(b)) => {
            (a.to_lowercase() == b.to_lowercase()).then_some(Ordering::Equal)
        }
        (Value::Bool(a), Value::Bool(b)) => Some(a.cmp(&b)),
        _ => Some(rank(left).cmp(&rank(right))),
    }
}

/// Si el orden de dos valores cumple una comparación.
fn holds(operator: Operator, order: Ordering) -> bool {
    match operator {
        Operator::Equal => order.is_eq(),
        Operator::NotEqual => order.is_ne(),
        Operator::Less => order.is_lt(),
        Operator::Greater => order.is_gt(),
        Operator::LessOrEqual => order.is_le(),
        Operator::GreaterOrEqual => order.is_ge(),
        _ => false,
    }
}

fn apply<'a>(operator: Operator, left: Value<'a>, right: Value<'a>) -> Option<Value<'a>> {
    let arithmetic = matches!(
        operator,
        Operator::Add | Operator::Subtract | Operator::Multiply | Operator::Divide
    );
    if !arithmetic {
        if let Value::Error(error) = left {
            return Some(Value::Error(error));
        }
        if let Value::Error(error) = right {
            return Some(Value::Error(error));
        }
        let found = match order(left, right) {
            Some(order) => holds(operator, order),
            None => match operator {
                Operator::Equal => false,
                Operator::NotEqual => true,
                _ => return None,
            },
        };
        return Some(Value::Bool(found));
    }
    let a = match as_number(left)? {
        Ok(number) => number,
        Err(error) => return Some(Value::Error(error)),
    };
    let b = match as_number(right)? {
        Ok(number) => number,
        Err(error) => return Some(Value::Error(error)),
    };
    // Como Excel, una resta que solo deja el error del redondeo es cero.
    let settle = |result: f64| {
        if result.abs() <= a.abs().max(b.abs()) * 1e-15 {
            0.0
        } else {
            result
        }
    };
    Some(finite(match operator {
        Operator::Add => settle(a + b),
        Operator::Subtract => settle(a - b),
        Operator::Multiply => a * b,
        _ if b == 0.0 => return Some(Value::Error("#DIV/0!")),
        _ => a / b,
    }))
}

/// Un trozo de un criterio con comodines.
enum Wild {
    /// `*`
    Any,
    /// `?`
    One,
    Is(char),
}

/// Los comodines de Excel; con `~` delante, son la propia letra.
fn wildcards(pattern: &str) -> Vec<Wild> {
    let lowered = pattern.to_lowercase();
    let mut characters = lowered.chars();
    let mut found = Vec::new();
    while let Some(character) = characters.next() {
        found.push(match character {
            '*' => Wild::Any,
            '?' => Wild::One,
            '~' => Wild::Is(characters.next().unwrap_or('~')),
            other => Wild::Is(other),
        });
    }
    found
}

fn fits(pattern: &[Wild], text: &str) -> bool {
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let (mut at, mut from) = (0, 0);
    // El último `*` y hasta dónde se le ha dejado llegar.
    let mut star = None;
    while from < text.len() {
        match pattern.get(at) {
            Some(Wild::Any) => {
                star = Some((at, from));
                at += 1;
            }
            Some(Wild::One) => (at, from) = (at + 1, from + 1),
            Some(Wild::Is(character)) if *character == text[from] => {
                (at, from) = (at + 1, from + 1);
            }
            _ => match star {
                Some((back, reached)) => {
                    star = Some((back, reached + 1));
                    (at, from) = (back + 1, reached + 1);
                }
                None => return false,
            },
        }
    }
    pattern[at..].iter().all(|wild| matches!(wild, Wild::Any))
}

/// Lo que pide el segundo argumento de `COUNTIF`.
enum Criterion {
    Number(Operator, f64),
    Bool(bool),
    Error(String),
    /// Con los comodines; `false`, las que no encajan.
    Text(Vec<Wild>, bool),
    /// `"="`: sin nada.
    Blank,
    /// `"<>"`: con algo.
    Filled,
    /// `""`: sin nada o con un texto vacío.
    Empty,
}

impl Criterion {
    fn new(value: Value<'_>) -> Option<Criterion> {
        let text = match value {
            Value::Number(number) => return Some(Criterion::Number(Operator::Equal, number)),
            // Una celda vacía de criterio vale por un cero.
            Value::Empty => return Some(Criterion::Number(Operator::Equal, 0.0)),
            Value::Bool(value) => return Some(Criterion::Bool(value)),
            Value::Error(error) => return Some(Criterion::Error(error.to_owned())),
            Value::Text(text) => text,
        };
        let (operator, rest) = [
            ("<=", Operator::LessOrEqual),
            (">=", Operator::GreaterOrEqual),
            ("<>", Operator::NotEqual),
            ("<", Operator::Less),
            (">", Operator::Greater),
            ("=", Operator::Equal),
        ]
        .into_iter()
        .find_map(|(sign, operator)| Some((Some(operator), text.strip_prefix(sign)?)))
        .unwrap_or((None, text));
        if rest.is_empty() {
            return match operator {
                None => Some(Criterion::Empty),
                Some(Operator::Equal) => Some(Criterion::Blank),
                Some(Operator::NotEqual) => Some(Criterion::Filled),
                Some(_) => None,
            };
        }
        let operator = operator.unwrap_or(Operator::Equal);
        if let Some(number) = text_number(rest) {
            return Some(Criterion::Number(operator, number));
        }
        // Lo que depende del idioma no se adivina.
        let word = ["TRUE", "FALSE", "VERDADERO", "FALSO"]
            .iter()
            .any(|word| rest.eq_ignore_ascii_case(word));
        if word || rest.starts_with('#') || ambiguous(rest) {
            return None;
        }
        matches!(operator, Operator::Equal | Operator::NotEqual)
            .then(|| Criterion::Text(wildcards(rest), operator == Operator::Equal))
    }

    /// Si la celda cuenta; `None` si no se sabe.
    fn matches(&self, value: Value<'_>) -> Option<bool> {
        Some(match self {
            Criterion::Number(operator, wanted) => {
                let same = matches!(operator, Operator::Equal | Operator::NotEqual);
                let number = match value {
                    Value::Number(number) => Some(number),
                    // Para saber si es igual, Excel cuenta también los números escritos como texto.
                    Value::Text(text) if same => {
                        let found = text_number(text);
                        if found.is_none() && ambiguous(text) {
                            return None;
                        }
                        found
                    }
                    _ => None,
                };
                match number {
                    Some(number) => holds(*operator, compare(number, *wanted)),
                    None => *operator == Operator::NotEqual,
                }
            }
            Criterion::Bool(wanted) => value == Value::Bool(*wanted),
            Criterion::Error(wanted) => value == Value::Error(wanted),
            Criterion::Text(pattern, wanted) => {
                matches!(value, Value::Text(text) if fits(pattern, text)) == *wanted
            }
            Criterion::Blank => value == Value::Empty,
            Criterion::Filled => value != Value::Empty,
            Criterion::Empty => matches!(value, Value::Empty | Value::Text("")),
        })
    }
}

/// Si el resultado nuevo dice lo mismo que el guardado.
fn same(old: Value<'_>, new: Value<'_>) -> bool {
    match (old, new) {
        (Value::Number(old), Value::Number(new)) => (old - new).abs() <= old.abs() * 1e-12,
        _ => old == new,
    }
}

/// Si alguna suma de la fórmula lee con `SUM` la referencia que cumple `wanted`.
fn sums(expression: &Expr, wanted: &impl Fn(usize) -> bool) -> bool {
    match expression {
        Expr::Sum(arguments) => arguments.iter().any(|argument| match argument {
            Expr::Reference(index) => wanted(*index),
            other => sums(other, wanted),
        }),
        Expr::Chain(first, rest) => {
            sums(first, wanted) || rest.iter().any(|(_, next)| sums(next, wanted))
        }
        Expr::Negate(inside) | Expr::CountIf(_, inside) => sums(inside, wanted),
        _ => false,
    }
}

/// Cómo ha quedado una fórmula.
enum State {
    Clean,
    Changed(Outcome),
    Stale,
}

/// Lo que cambia en las fórmulas del libro al escribir `value` en la celda `at` de la hoja `sheet`.
pub(super) fn recalculate(
    book: &Workbook,
    sheet: usize,
    at: CellRef,
    value: NewValue<'_>,
) -> Recalculation {
    let graph = Graph::new(book);
    let mut found = Recalculation::default();
    let written = match value {
        NewValue::Empty => Owned::Empty,
        NewValue::Number(number) => Owned::Number(number),
        NewValue::Text(text) => Owned::Text(text.to_owned()),
        NewValue::Bool(value) => Owned::Bool(value),
    };
    let readers = graph.readers(sheet, single(at));
    if let NewValue::Text(text) = value
        && input::is_time(text)
    {
        found.uncounted = readers.iter().any(|&index| {
            let node = &graph.nodes[index];
            let Some((parsed, ..)) = node.formula else {
                return false;
            };
            graph.parsed[parsed]
                .expression
                .as_ref()
                .is_some_and(|expression| {
                    sums(expression, &|reference| {
                        let (of, range) = node.inputs[reference];
                        of == sheet && range.contains(at)
                    })
                })
        });
    }

    // Las fórmulas a las que puede llegar el cambio, y cuántas de ellas lee cada una.
    let count = graph.nodes.len();
    let mut reached = vec![false; count];
    let mut dirty = vec![false; count];
    let mut waiting = vec![0_usize; count];
    let mut next = vec![Vec::new(); count];
    let mut queue: Vec<usize> = (0..count).filter(|&n| graph.nodes[n].hidden).collect();
    for &index in &queue {
        reached[index] = true;
    }
    for index in readers {
        dirty[index] = true;
        if !reached[index] {
            reached[index] = true;
            queue.push(index);
        }
    }
    let mut links = 0;
    let mut visited = 0;
    while let Some(&index) = queue.get(visited) {
        visited += 1;
        let node = &graph.nodes[index];
        for reader in graph.readers(node.sheet, node.area) {
            links += 1;
            next[index].push(reader);
            waiting[reader] += 1;
            if !reached[reader] {
                reached[reader] = true;
                queue.push(reader);
            }
        }
        if links > MAX_LINKS {
            found.stale = graph
                .nodes
                .iter()
                .map(|node| (node.sheet, node.area.first))
                .collect();
            return found;
        }
    }

    // Cada una, cuando ya están las que lee.
    let mut sheets = Sheets {
        book,
        changed: HashMap::new(),
        new_cell: book.sheets[sheet]
            .stored(at.row, at.column)
            .is_none()
            .then_some((sheet, at)),
    };
    sheets.changed.insert((sheet, at), written);
    let mut stale_input = vec![false; count];
    let mut done = vec![false; count];
    let mut ready: Vec<usize> = queue.iter().copied().filter(|&n| waiting[n] == 0).collect();
    while let Some(index) = ready.pop() {
        done[index] = true;
        let node = &graph.nodes[index];
        let old = sheets.get(node.sheet, node.area.first);
        let state = if node.hidden || stale_input[index] {
            State::Stale
        } else if !dirty[index] {
            State::Clean
        } else {
            node.formula
                .filter(|_| !node.array)
                .and_then(|(parsed, ..)| graph.parsed[parsed].expression.as_ref())
                .and_then(|expression| sheets.evaluate(expression, &node.inputs))
                .and_then(Outcome::of)
                .map_or(State::Stale, |result| {
                    if same(old, result.value()) {
                        State::Clean
                    } else {
                        State::Changed(result)
                    }
                })
        };
        for &reader in &next[index] {
            match state {
                State::Stale => stale_input[reader] = true,
                State::Changed(_) => dirty[reader] = true,
                State::Clean => {}
            }
            waiting[reader] -= 1;
            if waiting[reader] == 0 {
                ready.push(reader);
            }
        }
        match state {
            State::Stale => found.stale.push((node.sheet, node.area.first)),
            State::Changed(result) => {
                let cell = (node.sheet, node.area.first);
                sheets.changed.insert(cell, result.value().into());
                found.values.push((cell.0, cell.1, result));
            }
            State::Clean => {}
        }
    }
    // Las que se leen entre sí en círculo no llegan a estar listas.
    found.stale.extend(
        queue
            .iter()
            .filter(|&&index| !done[index])
            .map(|&index| (graph.nodes[index].sheet, graph.nodes[index].area.first)),
    );
    found
        .stale
        .sort_unstable_by_key(|&(sheet, cell)| (sheet, cell.row, cell.column));
    found
}

#[cfg(test)]
mod tests {
    use crate::xlsx::read::Package;
    use crate::xlsx::testing::book_of;
    use crate::xlsx::{self, CellRef, Change, Value};

    fn at(name: &str) -> CellRef {
        CellRef::parse(name).expect("una referencia")
    }

    fn xml(text: &str) -> String {
        text.replace('&', "&amp;").replace('<', "&lt;")
    }

    /// El `<sheetData>` con esas celdas. Lo que empieza por `=` es una fórmula, con el número que
    /// tiene guardado detrás de `|` (si no, 0); lo que empieza por `'`, un texto; lo demás, un
    /// número o un texto.
    fn data(cells: &[(&str, &str)]) -> String {
        let mut cells: Vec<(CellRef, &str)> = cells
            .iter()
            .map(|&(name, content)| (at(name), content))
            .collect();
        cells.sort_by_key(|&(at, _)| (at.row, at.column));
        let mut out = String::from("<sheetData>");
        for row in cells.chunk_by(|a, b| a.0.row == b.0.row) {
            out.push_str(&format!("<row r=\"{}\">", row[0].0.row + 1));
            for &(at, content) in row {
                let text = |text: &str| {
                    format!(
                        "<c r=\"{at}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
                        xml(text)
                    )
                };
                out.push_str(&match content.split_at_checked(1) {
                    Some(("=", formula)) => {
                        let (formula, saved) = formula.rsplit_once('|').unwrap_or((formula, "0"));
                        format!("<c r=\"{at}\"><f>{}</f><v>{saved}</v></c>", xml(formula))
                    }
                    Some(("'", written)) => text(written),
                    _ if content.parse::<f64>().is_ok() => {
                        format!("<c r=\"{at}\"><v>{content}</v></c>")
                    }
                    _ => text(content),
                });
            }
            out.push_str("</row>");
        }
        out.push_str("</sheetData>");
        out
    }

    fn one_sheet(cells: &[(&str, &str)]) -> Vec<u8> {
        book_of(&[("Uno", "", &data(cells))])
    }

    /// Un libro de una hoja con este `<sheetData>` escrito a mano.
    fn raw(body: &str) -> Vec<u8> {
        book_of(&[("Uno", "", body)])
    }

    #[track_caller]
    fn change(bytes: &[u8], sheet: usize, cell: &str, typed: &str) -> Change {
        xlsx::read(bytes)
            .expect("se lee")
            .change(bytes, sheet, at(cell), typed)
            .expect("se puede")
            .expect("cambia")
    }

    /// Lo que hay en esas celdas: el número, el texto entre comillas, el sí/no o el error.
    fn values(bytes: &[u8], sheet: usize, cells: &[&str]) -> Vec<String> {
        let book = xlsx::read(bytes).expect("se lee");
        let sheet = &book.sheets()[sheet];
        cells
            .iter()
            .map(|name| {
                let at = at(name);
                match sheet.cell(at.row, at.column).value {
                    Value::Empty => String::new(),
                    Value::Number(number) => number.to_string(),
                    Value::Text(text) => format!("'{text}'"),
                    Value::Bool(value) => value.to_string(),
                    Value::Error(error) => error.to_owned(),
                }
            })
            .collect()
    }

    fn stale(change: &Change) -> Vec<String> {
        change
            .stale
            .iter()
            .map(|&(sheet, cell)| match sheet {
                0 => cell.to_string(),
                _ => format!("{sheet}!{cell}"),
            })
            .collect()
    }

    fn part(bytes: &[u8], name: &str) -> String {
        let mut package = Package::open(bytes).expect("un ZIP");
        String::from_utf8(package.bytes(name).expect("se lee").expect("está").1).expect("UTF-8")
    }

    #[test]
    fn las_sumas_de_rangos_y_de_celdas_sueltas() {
        let book = one_sheet(&[
            ("A1", "1"),
            ("A2", "2"),
            ("A3", "=SUM(A1:A2)|3"),
            ("B1", "10"),
            ("B2", "=SUM(A1,B1,5)|16"),
            ("B3", "=SUM(A1:A2,B1)|13"),
            ("B4", "=SUM($A$1:$A$2)|3"),
            ("B5", "=SUM((A1),\"3\",TRUE)|5"),
            ("B6", "=SUM(A2:A1, A1 , )|4"),
        ]);
        let change = change(&book, 0, "A1", "4");
        assert_eq!(
            values(&change.bytes, 0, &["A3", "B2", "B3", "B4", "B5", "B6"]),
            ["6", "19", "16", "6", "8", "10"]
        );
        assert_eq!(stale(&change), [""; 0]);
    }

    #[test]
    fn las_cuentas_con_operadores_y_parentesis() {
        let book = one_sheet(&[
            ("A1", "10"),
            ("B1", "4"),
            ("C1", "=A1+B1|14"),
            ("C2", "=(A1-B1)*2/4|3"),
            ("C3", "=-A1|-10"),
            // Así está escrita alguna suma de los cuadrantes.
            ("C4", "=A1++B1|14"),
            ("C5", "=A1*24|240"),
            ("C6", "=2+3*A1|32"),
            ("C7", "=1.5E1+A1-.5|24.5"),
            ("D1", "=A1>B1|1"),
            ("D2", "=A1<=B1|0"),
            ("D3", "=A1<>20|1"),
            ("D4", "=A1=20|0"),
            ("D5", "=A1>=20|0"),
            ("D6", "=A1<B1|0"),
        ]);
        let change = change(&book, 0, "A1", "20");
        assert_eq!(
            values(
                &change.bytes,
                0,
                &["C1", "C2", "C3", "C4", "C5", "C6", "C7"]
            ),
            ["24", "8", "-20", "24", "480", "62", "34.5"]
        );
        assert_eq!(
            values(&change.bytes, 0, &["D1", "D2", "D3", "D4", "D5", "D6"]),
            ["true", "false", "false", "true", "true", "false"]
        );
        assert_eq!(stale(&change), [""; 0]);
    }

    #[test]
    fn los_totales_de_totales_salen_en_su_orden() {
        let book = one_sheet(&[
            ("A1", "1"),
            ("B1", "2"),
            ("A2", "3"),
            ("B2", "4"),
            // Las que dependen de otras van escritas antes que ellas.
            ("C1", "=D1+D2|10"),
            ("E1", "=SUM(C1:C1)*2|20"),
            ("D1", "=SUM(A1:B1)|3"),
            ("D2", "=SUM(A2:B2)|7"),
        ]);
        let change = change(&book, 0, "A2", "13");
        assert_eq!(
            values(&change.bytes, 0, &["D1", "D2", "C1", "E1"]),
            ["3", "17", "20", "40"]
        );
        assert_eq!(stale(&change), [""; 0]);
    }

    #[test]
    fn una_cadena_muy_larga_se_recalcula_entera() {
        let names: Vec<(String, String)> = (1..=5000)
            .map(|row| {
                let content = match row {
                    1 => "1".to_owned(),
                    _ => format!("=A{}+1|{row}", row - 1),
                };
                (format!("A{row}"), content)
            })
            .collect();
        let cells: Vec<(&str, &str)> = names
            .iter()
            .map(|(name, content)| (name.as_str(), content.as_str()))
            .collect();
        let change = change(&one_sheet(&cells), 0, "A1", "2");
        assert_eq!(values(&change.bytes, 0, &["A2", "A5000"]), ["3", "5001"]);
        assert_eq!(stale(&change), [""; 0]);
    }

    #[test]
    fn las_formulas_compartidas_se_desplazan_menos_lo_fijado_con_dolar() {
        let book = raw(concat!(
            r#"<sheetData><row r="1"><c r="A1"><v>1</v></c>"#,
            r#"<c r="B1"><f t="shared" ref="B1:B3" si="0">A1*$A$1+A$1</f><v>2</v></c></row>"#,
            r#"<row r="2"><c r="A2"><v>2</v></c><c r="B2"><f t="shared" si="0"/><v>3</v></c></row>"#,
            r#"<row r="3"><c r="A3"><v>3</v></c><c r="B3"><f t="shared" si="0"/><v>4</v></c></row>"#,
            "</sheetData>",
        ));
        let third = change(&book, 0, "A3", "10");
        assert_eq!(
            values(&third.bytes, 0, &["B1", "B2", "B3"]),
            ["2", "3", "11"]
        );
        // La celda que hereda la fórmula la sigue heredando.
        assert!(
            part(&third.bytes, "xl/hoja0.xml")
                .contains(r#"<c r="B3"><f t="shared" si="0"/><v>11</v></c>"#)
        );
        let first = change(&book, 0, "A1", "5");
        assert_eq!(
            values(&first.bytes, 0, &["B1", "B2", "B3"]),
            ["30", "15", "20"]
        );
        assert_eq!(stale(&first), [""; 0]);
    }

    #[test]
    fn countif_cuenta_como_excel() {
        let formulas = [
            ("COUNTIF(A1:A7,\"V\")", "3"),
            ("COUNTIF(A1:A7,\"v*\")", "4"),
            ("COUNTIF(A1:A7,\"?AC\")", "1"),
            ("COUNTIF(A1:A7,\"<>V\")", "4"),
            ("COUNTIF(A1:A7,5)", "2"),
            ("COUNTIF(A1:A7,\"5\")", "2"),
            ("COUNTIF(A1:A7,\">4\")", "1"),
            ("COUNTIF(A1:A7,\"=\")", "1"),
            ("COUNTIF(A1:A7,\"<>\")", "6"),
            ("COUNTIF(A1:A7,C1)", "1"),
            ("COUNTIF($A$1:$A$7,\"=V\")", "3"),
            ("COUNTIF(A:A,\"V\")", "3"),
            ("COUNTIF(A1:A7,\"~*\")", "0"),
        ];
        let names: Vec<(String, String)> = formulas
            .iter()
            .enumerate()
            .map(|(row, (formula, _))| (format!("B{}", row + 1), format!("={formula}|99")))
            .collect();
        let mut cells = vec![
            ("A1", "V"),
            ("A2", "v"),
            ("A3", "VAC"),
            ("A4", "5"),
            ("A5", "'5"),
            ("A7", "B"),
            ("C1", "vac"),
        ];
        cells.extend(names.iter().map(|(n, c)| (n.as_str(), c.as_str())));
        let change = change(&one_sheet(&cells), 0, "A7", "V");
        for ((name, _), (formula, expected)) in names.iter().zip(formulas) {
            assert_eq!(values(&change.bytes, 0, &[name]), [expected], "{formula}");
        }
        assert_eq!(stale(&change), [""; 0]);
    }

    #[test]
    fn las_referencias_a_otras_hojas() {
        let second = data(&[
            ("B1", "=SUM(Uno!A1:A3)|3"),
            ("C1", "='Hoja dos'!B1+Uno!A1|4"),
            ("D1", "=SUM(uno!$A$1)|1"),
        ]);
        let book = book_of(&[
            ("Uno", "", &data(&[("A1", "1"), ("A2", "2")])),
            ("Hoja dos", "", &second),
        ]);
        let change = change(&book, 0, "A1", "5");
        assert_eq!(
            values(&change.bytes, 1, &["B1", "C1", "D1"]),
            ["7", "12", "5"]
        );
        assert_eq!(stale(&change), [""; 0]);
    }

    #[test]
    fn las_columnas_y_filas_enteras() {
        let book = one_sheet(&[
            ("A1", "1"),
            ("A2", "2"),
            ("B1", "=SUM(A:A)|3"),
            ("C3", "=SUM(2:2)|2"),
            ("D1", "=SUM($A:$A)*2|6"),
        ]);
        let second = change(&book, 0, "A2", "5");
        assert_eq!(
            values(&second.bytes, 0, &["B1", "C3", "D1"]),
            ["6", "5", "12"]
        );
        // Una celda que no estaba escrita también cuenta.
        let new = change(&book, 0, "A4", "4");
        assert_eq!(values(&new.bytes, 0, &["B1", "C3", "D1"]), ["7", "2", "14"]);
    }

    #[test]
    fn lo_que_no_se_sabe_calcular_conserva_su_valor_y_se_dice() {
        let deep = format!("={}A1{}|1", "(".repeat(5000), ")".repeat(5000));
        let book = one_sheet(&[
            ("A1", "1"),
            ("C1", "100"),
            ("B1", "=VLOOKUP(A1,A1:A1,1)|7"),
            // Depende de la anterior, así que tampoco se puede dar por buena.
            ("B2", "=B1+1|8"),
            ("B3", "=SUM(A1)|1"),
            // Estas no dicen de qué celdas dependen.
            ("B4", "=INDIRECT(\"C1\")|100"),
            ("B5", "=MiNombre*2|9"),
            ("B6", "=A1&\"x\"|5"),
            // No depende de A1: lo que tiene guardado sigue valiendo.
            ("B7", "=VLOOKUP(C1,C1:C1,1)|100"),
            ("B8", "=A1^2|1"),
            ("B9", "=[1]Otro!A1|3"),
            ("B10", "=NoEsta!A1|3"),
            ("B11", "=\"abc|3"),
            ("B12", &deep),
        ]);
        let changed = change(&book, 0, "A1", "2");
        assert_eq!(
            stale(&changed),
            [
                "B1", "B2", "B4", "B5", "B6", "B8", "B9", "B10", "B11", "B12"
            ]
        );
        assert_eq!(
            values(
                &changed.bytes,
                0,
                &["B1", "B2", "B3", "B4", "B5", "B6", "B7"]
            ),
            ["7", "8", "2", "100", "9", "5", "100"]
        );
        // Con cualquier cambio, lo que no se sabe de qué depende queda en duda.
        let other = change(&book, 0, "Z9", "1");
        assert_eq!(stale(&other), ["B4", "B5", "B9", "B10", "B11"]);
    }

    #[test]
    fn las_formulas_de_matriz_y_las_tablas_de_datos_no_se_calculan() {
        let book = raw(concat!(
            r#"<sheetData><row r="1"><c r="A1"><v>1</v></c>"#,
            r#"<c r="B1"><f t="array" ref="B1:B2">A1:A2*2</f><v>2</v></c>"#,
            r#"<c r="C1"><f>SUM(B1:B2)</f><v>6</v></c></row>"#,
            r#"<row r="2"><c r="A2"><v>2</v></c><c r="B2"><v>4</v></c>"#,
            r#"<c r="C2"><f>B2+1</f><v>5</v></c></row>"#,
            r#"<row r="3"><c r="D3"><f t="dataTable" ref="D3:D4" r1="Z1"/><v>3</v></c></row>"#,
            r#"<row r="4"><c r="D4"><v>3</v></c></row>"#,
            r#"<row r="5"><c r="E5"><f>D4*2</f><v>6</v></c></row></sheetData>"#,
        ));
        let change = change(&book, 0, "A1", "5");
        assert_eq!(stale(&change), ["B1", "C1", "C2", "D3", "E5"]);
        assert_eq!(
            values(&change.bytes, 0, &["B1", "B2", "C1", "C2", "E5"]),
            ["2", "4", "6", "5", "6"]
        );
    }

    #[test]
    fn las_referencias_circulares_no_cuelgan_y_se_avisa() {
        let book = one_sheet(&[
            ("A1", "1"),
            ("A2", "=A1+A3|7"),
            ("A3", "=A2|7"),
            ("B1", "=A3+1|8"),
            // Esta también da vueltas, pero no tiene que ver con lo que cambia.
            ("C1", "=SUM(C1)|3"),
        ]);
        let change = change(&book, 0, "A1", "2");
        assert_eq!(stale(&change), ["B1", "A2", "A3"]);
        assert_eq!(
            values(&change.bytes, 0, &["A2", "A3", "B1"]),
            ["7", "7", "8"]
        );
    }

    #[test]
    fn lo_que_sale_igual_no_se_toca() {
        let body = concat!(
            r#"<sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>B</t></is></c>"#,
            r#"<c r="B1"><f>COUNTIF(A1:A2,"V")</f><v>0.0</v></c>"#,
            r#"<c r="C1"><f>B1&amp;"x"</f><v>9</v></c></row></sheetData>"#,
        );
        let change = change(&raw(body), 0, "A1", "CUR");
        assert_eq!(stale(&change), [""; 0]);
        assert_eq!(
            part(&change.bytes, "xl/hoja0.xml"),
            format!(
                "<worksheet>{}</worksheet>",
                body.replace("<t>B</t>", r#"<t xml:space="preserve">CUR</t>"#)
            )
        );
    }

    #[test]
    fn una_hora_que_queda_como_texto_dentro_de_una_suma_se_avisa() {
        let book = one_sheet(&[("A1", "1"), ("A3", "=SUM(A1:A2)|1"), ("B3", "=B1+1|1")]);
        let lost = change(&book, 0, "A2", "8:00");
        assert!(lost.uncounted);
        assert_eq!(values(&lost.bytes, 0, &["A2", "A3"]), ["'8:00'", "1"]);
        // Con «+», Excel sí la cuenta.
        let added = change(&book, 0, "B1", "6:00");
        assert!(!added.uncounted);
        assert_eq!(values(&added.bytes, 0, &["B3"]), ["1.25"]);
        for (cell, typed) in [("C1", "8:00"), ("A2", "V"), ("A2", "8")] {
            assert!(!change(&book, 0, cell, typed).uncounted, "{cell} «{typed}»");
        }
    }

    #[test]
    fn los_errores_se_propagan_como_en_excel() {
        let book = one_sheet(&[
            ("A1", "2"),
            ("B1", "=1/A1|0.5"),
            ("B2", "=A1+1|3"),
            ("B3", "=SUM(A1:A1)|2"),
            ("B4", "=SUM(B1:B2)|3.5"),
            ("B5", "=SUM(A1,\"x\")|0"),
        ]);
        let zero = change(&book, 0, "A1", "0");
        assert_eq!(
            values(&zero.bytes, 0, &["B1", "B2", "B3", "B4", "B5"]),
            ["#DIV/0!", "1", "0", "#DIV/0!", "#VALUE!"]
        );
        assert!(
            part(&zero.bytes, "xl/hoja0.xml")
                .contains(r#"<c r="B1" t="e"><f>1/A1</f><v>#DIV/0!</v></c>"#)
        );
        // Un texto no se puede sumar con «+», pero SUM lo salta.
        let text = change(&book, 0, "A1", "x");
        assert_eq!(
            values(&text.bytes, 0, &["B1", "B2", "B3", "B4"]),
            ["#VALUE!", "#VALUE!", "0", "#VALUE!"]
        );
        let back = change(&zero.bytes, 0, "A1", "4");
        assert!(
            part(&back.bytes, "xl/hoja0.xml").contains(r#"<c r="B1"><f>1/A1</f><v>0.25</v></c>"#)
        );
        assert_eq!(stale(&back), [""; 0]);
    }

    #[test]
    fn los_textos_no_se_calculan_y_lo_que_los_copia_se_avisa() {
        let book = one_sheet(&[("A1", "1"), ("B1", "=A1|1"), ("C1", "=B1+1|2")]);
        let text = change(&book, 0, "A1", "hola");
        assert_eq!(values(&text.bytes, 0, &["B1", "C1"]), ["1", "2"]);
        assert_eq!(stale(&text), ["B1", "C1"]);
        // Copiando un número o una celda vacía, sí.
        let number = change(&book, 0, "A1", "5");
        assert_eq!(values(&number.bytes, 0, &["B1", "C1"]), ["5", "6"]);
        let empty = change(&book, 0, "A1", "");
        assert_eq!(values(&empty.bytes, 0, &["B1", "C1"]), ["0", "1"]);
        assert_eq!(stale(&empty), [""; 0]);
    }

    #[test]
    fn un_resultado_que_era_un_texto_y_pasa_a_numero_deja_de_serlo() {
        let book = raw(concat!(
            r#"<sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>x</t></is></c>"#,
            r#"<c r="B1" t="str"><f>A1</f><v>x</v></c></row></sheetData>"#,
        ));
        let change = change(&book, 0, "A1", "2");
        assert!(part(&change.bytes, "xl/hoja0.xml").contains(r#"<c r="B1"><f>A1</f><v>2</v></c>"#));
    }

    #[test]
    fn la_celda_recalculada_conserva_lo_demas() {
        let book = raw(concat!(
            r#"<sheetData><row r="1"><c r="A1"><v>1</v></c>"#,
            r#"<c r="B1" s="0" cm="1" vm="2"><f>A1*2</f><v>2</v><extLst><ext uri="u"/></extLst></c>"#,
            r#"<c r="C1"><f aca="false">A1*3</f></c></row></sheetData>"#,
        ));
        let change = change(&book, 0, "A1", "5");
        let xml = part(&change.bytes, "xl/hoja0.xml");
        assert!(
            xml.contains(
                r#"<c r="B1" s="0" cm="1"><f>A1*2</f><v>10</v><extLst><ext uri="u"/></extLst></c>"#
            ),
            "{xml}"
        );
        // Sin resultado guardado, se le pone.
        assert!(
            xml.contains(r#"<c r="C1"><f aca="false">A1*3</f><v>15</v></c>"#),
            "{xml}"
        );
    }
}

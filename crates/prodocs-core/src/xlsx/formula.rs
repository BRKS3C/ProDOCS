//! Lo que se entiende de una fórmula: de qué celdas depende y, si solo usa lo que aquí se sabe
//! calcular (sumas, cuentas, comparaciones, `SUM` y `COUNTIF`), cómo se calcula.

use super::{CellRange, CellRef, MAX_COLUMNS, MAX_ROWS};

/// Lo más que se anidan paréntesis, funciones o signos (lo que admite Excel).
const MAX_DEPTH: usize = 64;

/// Los errores que puede llevar escritos una fórmula.
const ERRORS: [&str; 7] = [
    "#NULL!", "#DIV/0!", "#VALUE!", "#REF!", "#NAME?", "#NUM!", "#N/A",
];

/// Una esquina de una referencia; lo que no lleva `$` se desplaza en las fórmulas compartidas.
#[derive(Debug, Clone, Copy)]
struct Corner {
    row: usize,
    column: usize,
    fixed_row: bool,
    fixed_column: bool,
}

#[derive(Debug)]
pub(super) struct Reference {
    /// La hoja, si la nombra.
    pub sheet: Option<String>,
    first: Corner,
    last: Corner,
}

impl Reference {
    /// El rango al que apunta desde una celda que está `rows` filas y `columns` columnas más allá
    /// de la que tiene escrita la fórmula; `None` si se sale de la hoja.
    pub fn range(&self, rows: isize, columns: isize) -> Option<CellRange> {
        let shift = |from: usize, fixed: bool, by: isize, limit: usize| {
            let to = if fixed {
                Some(from)
            } else {
                from.checked_add_signed(by)
            };
            to.filter(|&to| to < limit)
        };
        let corner = |corner: Corner| {
            Some(CellRef {
                row: shift(corner.row, corner.fixed_row, rows, MAX_ROWS)?,
                column: shift(corner.column, corner.fixed_column, columns, MAX_COLUMNS)?,
            })
        };
        let (first, last) = (corner(self.first)?, corner(self.last)?);
        Some(CellRange {
            first: CellRef {
                row: first.row.min(last.row),
                column: first.column.min(last.column),
            },
            last: CellRef {
                row: first.row.max(last.row),
                column: first.column.max(last.column),
            },
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Equal,
    NotEqual,
    Less,
    Greater,
    LessOrEqual,
    GreaterOrEqual,
}

impl Operator {
    /// Cuanto más alto, antes se hace.
    fn level(self) -> u8 {
        match self {
            Operator::Multiply | Operator::Divide => 2,
            Operator::Add | Operator::Subtract => 1,
            _ => 0,
        }
    }
}

#[derive(Debug)]
pub(super) enum Expr {
    Number(f64),
    Text(String),
    Bool(bool),
    Error(&'static str),
    /// Un argumento que no está: `SUM(A1,)`.
    Missing,
    /// Su número en [`Parsed::references`].
    Reference(usize),
    Negate(Box<Expr>),
    /// Operaciones del mismo nivel, de izquierda a derecha.
    Chain(Box<Expr>, Vec<(Operator, Expr)>),
    Sum(Vec<Expr>),
    /// La referencia en la que se cuenta y el criterio.
    CountIf(usize, Box<Expr>),
}

#[derive(Debug)]
pub(super) struct Parsed {
    pub references: Vec<Reference>,
    /// Puede depender de celdas que no nombra (un nombre, `INDIRECT`, otro libro…).
    pub hidden: bool,
    /// Cómo se calcula, si se sabe.
    pub expression: Option<Expr>,
}

/// Entiende el texto de una fórmula, sin su `=`.
pub(super) fn parse(text: &str) -> Parsed {
    let Some((tokens, references)) = lex(text) else {
        return Parsed {
            references: Vec::new(),
            hidden: true,
            expression: None,
        };
    };
    let mut parser = Parser {
        tokens: tokens.into_iter().peekable(),
        depth: 0,
    };
    let expression = parser
        .operation(0)
        .filter(|_| parser.tokens.next().is_none());
    Parsed {
        references,
        hidden: false,
        expression,
    }
}

enum Token {
    Number(f64),
    Text(String),
    Bool(bool),
    Error(&'static str),
    Reference(usize),
    /// El nombre de una función, ya sin su `(`.
    Function(String),
    Open,
    Close,
    Comma,
    Operator(Operator),
    /// Algo que no se calcula aquí, pero no esconde de qué depende.
    Other,
}

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '.' | '$' | '\\' | '?')
}

/// La palabra con la que empieza `text` y lo que sigue.
fn word(text: &str) -> (&str, &str) {
    text.split_at(text.find(|c| !is_word(c)).unwrap_or(text.len()))
}

/// Lo que hay entre las comillas con las que empieza `text` y lo que sigue. Dos seguidas son una.
fn quoted(text: &str, quote: char) -> Option<(String, &str)> {
    let mut rest = text.strip_prefix(quote)?;
    let mut inside = String::new();
    loop {
        let (before, after) = rest.split_once(quote)?;
        inside.push_str(before);
        match after.strip_prefix(quote) {
            Some(more) => {
                inside.push(quote);
                rest = more;
            }
            None => return Some((inside, after)),
        }
    }
}

/// Un lado de una referencia: su columna y su fila, cada una con su `$` o sin él.
type Side = (Option<(usize, bool)>, Option<(usize, bool)>);

fn side(word: &str) -> Option<Side> {
    let dollar = |text| match str::strip_prefix(text, '$') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (mut fixed, mut rest) = dollar(word);
    let mut column = None;
    let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    if letters > 0 {
        let number = rest[..letters].bytes().try_fold(0, |number, letter| {
            let number = number * 26 + usize::from(letter.to_ascii_uppercase() - b'A') + 1;
            (number <= MAX_COLUMNS).then_some(number)
        })?;
        column = Some((number - 1, fixed));
        (fixed, rest) = dollar(&rest[letters..]);
    }
    let row = if rest.is_empty() {
        if fixed {
            return None;
        }
        None
    } else {
        if !rest.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let number = rest.parse().ok().filter(|n| (1..=MAX_ROWS).contains(n))?;
        Some((number - 1, fixed))
    };
    (column.is_some() || row.is_some()).then_some((column, row))
}

/// La referencia con la que empieza `text` (una celda, un rango, columnas o filas enteras) y lo
/// que sigue.
fn reference(text: &str) -> Option<(Corner, Corner, &str)> {
    let (first, mut rest) = word(text);
    let first = side(first)?;
    let mut last = first;
    match rest.strip_prefix(':') {
        Some(after) => {
            let (second, after) = word(after);
            last = side(second)?;
            rest = after;
        }
        // Una columna o una fila sola no es una referencia.
        None if first.0.is_none() || first.1.is_none() => return None,
        None => {}
    }
    // Los dos lados tienen que ser de la misma clase.
    if first.0.is_some() != last.0.is_some() || first.1.is_some() != last.1.is_some() {
        return None;
    }
    let corner = |(column, row): Side, end: bool| {
        let (column, fixed_column) =
            column.unwrap_or((if end { MAX_COLUMNS - 1 } else { 0 }, true));
        let (row, fixed_row) = row.unwrap_or((if end { MAX_ROWS - 1 } else { 0 }, true));
        Corner {
            row,
            column,
            fixed_row,
            fixed_column,
        }
    };
    Some((corner(first, false), corner(last, true), rest))
}

/// El número con el que empieza `text` y lo que sigue.
fn number(text: &str) -> Option<(f64, &str)> {
    let digits = |from: &str| from.bytes().take_while(u8::is_ascii_digit).count();
    let mut end = digits(text);
    if text[end..].starts_with('.') {
        end += 1 + digits(&text[end + 1..]);
    }
    if let Some(exponent) = text[end..].strip_prefix(['e', 'E']) {
        let sign = usize::from(exponent.starts_with(['+', '-']));
        let length = digits(&exponent[sign..]);
        if length > 0 {
            end += 1 + sign + length;
        }
    }
    let (number, rest) = text.split_at(end);
    Some((number.parse().ok()?, rest))
}

/// Las piezas de una fórmula y las referencias que nombra. `None` si hay algo que puede esconder
/// de qué celdas depende.
fn lex(text: &str) -> Option<(Vec<Token>, Vec<Reference>)> {
    let mut tokens = Vec::new();
    let mut references: Vec<Reference> = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        let mut add_reference = |sheet, text| {
            let (first, last, after) = reference(text)?;
            references.push(Reference { sheet, first, last });
            Some((Token::Reference(references.len() - 1), after))
        };
        let one = |token| (token, &rest[first.len_utf8()..]);
        let two = |token| (token, &rest[2..]);
        let (token, after) = match first {
            '"' => {
                let (inside, after) = quoted(rest, '"')?;
                (Token::Text(inside), after)
            }
            '\'' => {
                let (sheet, after) = quoted(rest, '\'')?;
                // Otro libro, o varias hojas a la vez.
                if sheet.contains(['[', ':']) {
                    return None;
                }
                add_reference(Some(sheet), after.strip_prefix('!')?)?
            }
            '#' => {
                let error = ERRORS.into_iter().find(|error| rest.starts_with(error))?;
                (Token::Error(error), &rest[error.len()..])
            }
            '(' => one(Token::Open),
            ')' => one(Token::Close),
            ',' => one(Token::Comma),
            '+' => one(Token::Operator(Operator::Add)),
            '-' => one(Token::Operator(Operator::Subtract)),
            '*' => one(Token::Operator(Operator::Multiply)),
            '/' => one(Token::Operator(Operator::Divide)),
            '=' => one(Token::Operator(Operator::Equal)),
            '<' if rest.starts_with("<=") => two(Token::Operator(Operator::LessOrEqual)),
            '<' if rest.starts_with("<>") => two(Token::Operator(Operator::NotEqual)),
            '<' => one(Token::Operator(Operator::Less)),
            '>' if rest.starts_with(">=") => two(Token::Operator(Operator::GreaterOrEqual)),
            '>' => one(Token::Operator(Operator::Greater)),
            '^' | '&' | '%' | '@' => one(Token::Other),
            // Una matriz escrita: no nombra ninguna celda.
            '{' => (Token::Other, rest.split_once('}')?.1),
            '0'..='9' | '.' => match reference(rest) {
                // Filas enteras: `3:5`.
                Some(_) => add_reference(None, rest)?,
                None => {
                    let (number, after) = number(rest)?;
                    (Token::Number(number), after)
                }
            },
            _ if is_word(first) => {
                let (name, after) = word(rest);
                if let Some(after) = after.strip_prefix('(') {
                    let name = name.to_ascii_uppercase();
                    if matches!(name.as_str(), "INDIRECT" | "OFFSET") {
                        return None;
                    }
                    (Token::Function(name), after)
                } else if let Some(after) = after.strip_prefix('!') {
                    add_reference(Some(name.to_owned()), after)?
                } else if let Some(found) = add_reference(None, rest) {
                    found
                } else if name.eq_ignore_ascii_case("TRUE") {
                    (Token::Bool(true), after)
                } else if name.eq_ignore_ascii_case("FALSE") {
                    (Token::Bool(false), after)
                } else {
                    // Un nombre definido: no se sabe a qué celdas apunta.
                    return None;
                }
            }
            // `[`, `:`, `!` y lo demás.
            _ => return None,
        };
        tokens.push(token);
        rest = after.trim_start();
    }
    Some((tokens, references))
}

struct Parser {
    tokens: std::iter::Peekable<std::vec::IntoIter<Token>>,
    depth: usize,
}

impl Parser {
    /// Las operaciones de un nivel y de los de por encima.
    fn operation(&mut self, level: u8) -> Option<Expr> {
        if level > 2 {
            return self.signed();
        }
        let first = self.operation(level + 1)?;
        let mut rest = Vec::new();
        while let Some(&Token::Operator(operator)) = self.tokens.peek()
            && operator.level() == level
        {
            self.tokens.next();
            rest.push((operator, self.operation(level + 1)?));
        }
        Some(if rest.is_empty() {
            first
        } else {
            Expr::Chain(Box::new(first), rest)
        })
    }

    fn signed(&mut self) -> Option<Expr> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let found = match self.tokens.next()? {
            Token::Operator(Operator::Subtract) => Expr::Negate(Box::new(self.signed()?)),
            // Un `+` delante no cambia nada, ni siquiera a un texto.
            Token::Operator(Operator::Add) => self.signed()?,
            Token::Number(number) => Expr::Number(number),
            Token::Text(text) => Expr::Text(text),
            Token::Bool(value) => Expr::Bool(value),
            Token::Error(error) => Expr::Error(error),
            Token::Reference(index) => Expr::Reference(index),
            Token::Open => {
                let inside = self.operation(0)?;
                matches!(self.tokens.next()?, Token::Close).then_some(inside)?
            }
            Token::Function(name) => self.function(&name)?,
            _ => return None,
        };
        self.depth -= 1;
        Some(found)
    }

    fn function(&mut self, name: &str) -> Option<Expr> {
        let mut arguments = Vec::new();
        if matches!(self.tokens.peek(), Some(Token::Close)) {
            self.tokens.next();
        } else {
            loop {
                arguments.push(match self.tokens.peek()? {
                    Token::Comma | Token::Close => Expr::Missing,
                    _ => self.operation(0)?,
                });
                match self.tokens.next()? {
                    Token::Comma => {}
                    Token::Close => break,
                    _ => return None,
                }
            }
        }
        match name {
            "SUM" => Some(Expr::Sum(arguments)),
            "COUNTIF" => match <[Expr; 2]>::try_from(arguments) {
                Ok([Expr::Reference(range), criterion]) => {
                    Some(Expr::CountIf(range, Box::new(criterion)))
                }
                _ => None,
            },
            _ => None,
        }
    }
}

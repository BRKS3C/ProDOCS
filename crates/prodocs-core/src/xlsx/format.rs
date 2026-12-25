//! Los formatos de número de Excel (`formatCode`), escritos como los enseña un Excel en
//! español: coma decimal, punto de millares y los meses y días en español.

use std::borrow::Cow;

use super::Color;

/// Las fechas acaban el 31 de diciembre de 9999.
const LAST_DAY: i64 = 2_958_465;
/// Los días que van del principio de la cuenta de 1900 al de la de 1904.
const DAYS_TO_1904: i64 = 1_462;

const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
/// Empieza en domingo.
const WEEKDAYS: [&str; 7] = [
    "domingo",
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Unit {
    Hour,
    Minute,
    Second,
}

/// Un trozo de fecha u hora, con las veces que se repite su letra.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Year(usize),
    Month(usize),
    Day(usize),
    Hour(usize),
    Minute(usize),
    Second(usize),
    /// Las cifras tras los segundos.
    Fraction(usize),
    /// `AM/PM` o, corto, `A/P`.
    AmPm(bool),
    /// `[h]`, `[m]` o `[s]`: todo el tiempo pasado, sin volver a empezar.
    Elapsed(Unit, usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token {
    Literal(char),
    /// Un hueco del ancho de un carácter (`_x`); en los bordes no se ve.
    Pad,
    /// `0`, `#` o `?`.
    Digit(char),
    Point,
    Comma,
    Percent,
    Slash,
    /// `@`: el texto de la celda.
    Text,
    General,
    Date(Part),
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    Number,
    Date,
    Text,
    General,
    /// Notación científica, fracciones, condiciones…: se enseña el valor.
    Unknown,
}

/// Una de las partes de un formato, separadas por `;`.
#[derive(Debug, Clone, Default)]
struct Section {
    tokens: Vec<Token>,
    color: Option<Color>,
    kind: Kind,
}

/// Qué se espera que se escriba en una celda con este formato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Entry {
    /// `@`: todo es texto.
    Text,
    /// Solo horas; con `hours`, enseña las horas y un número suelto son horas.
    Time {
        hours: bool,
    },
    /// Fechas; con `time`, enseña también la hora.
    Date {
        time: bool,
    },
    Percent,
    /// «General» y los demás números.
    Other,
}

/// Un `formatCode` ya entendido.
#[derive(Debug, Clone, Default)]
pub(super) struct NumberFormat {
    /// Positivos, negativos, cero y texto.
    sections: Vec<Section>,
    /// Tiene una condición como `[>100]`, que cambia qué sección toca.
    conditional: bool,
}

impl NumberFormat {
    pub fn parse(code: &str) -> NumberFormat {
        let mut sections = vec![Section::default()];
        let mut conditional = false;
        // Lo que obliga a la sección en curso a enseñar el valor sin más.
        let mut unknown = false;
        // `[$-F800]` y `[$-F400]`: la fecha larga y la hora del sistema.
        let mut system = None;
        let mut rest = code;
        while let Some(character) = rest.chars().next() {
            let mut after = &rest[character.len_utf8()..];
            let section = sections.last_mut().expect("siempre hay una sección");
            let tokens = &mut section.tokens;
            let word = |word: &str| {
                rest.get(..word.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(word))
            };
            match character {
                ';' => {
                    finish_section(section, unknown, system);
                    (unknown, system) = (false, None);
                    sections.push(Section::default());
                }
                '"' => {
                    let (literal, tail) = after.split_once('"').unwrap_or((after, ""));
                    tokens.extend(literal.chars().map(Token::Literal));
                    after = tail;
                }
                '\\' | '!' => {
                    let mut chars = after.chars();
                    tokens.extend(chars.next().map(Token::Literal));
                    after = chars.as_str();
                }
                // `_x` deja el hueco de la x; `*x` la repite hasta llenar la celda.
                '_' | '*' => {
                    let mut chars = after.chars();
                    if chars.next().is_some() && character == '_' {
                        tokens.push(Token::Pad);
                    }
                    after = chars.as_str();
                }
                '[' => {
                    let (inside, tail) = after.split_once(']').unwrap_or((after, ""));
                    after = tail;
                    if inside.starts_with(['<', '>', '=']) {
                        conditional = true;
                    } else if let Some(currency) = inside.strip_prefix('$') {
                        let (symbol, locale) = currency.split_once('-').unwrap_or((currency, ""));
                        tokens.extend(symbol.chars().map(Token::Literal));
                        if locale.eq_ignore_ascii_case("F800") {
                            system = Some(r#"dddd", "d" de "mmmm" de "yyyy"#);
                        } else if locale.eq_ignore_ascii_case("F400") {
                            system = Some("h:mm:ss");
                        }
                    } else if let Some(part) = elapsed(inside) {
                        tokens.push(Token::Date(part));
                    } else if let Some(color) = color(inside) {
                        section.color = Some(color);
                    }
                }
                '0' | '#' | '?' => tokens.push(Token::Digit(character)),
                '.' => {
                    let zeros = after.bytes().take_while(|&byte| byte == b'0').count();
                    let seconds = tokens.iter().rev().find_map(|token| match token {
                        Token::Date(part) => Some(*part),
                        _ => None,
                    });
                    if zeros > 0
                        && matches!(
                            seconds,
                            Some(Part::Second(_) | Part::Elapsed(Unit::Second, _))
                        )
                    {
                        tokens.push(Token::Date(Part::Fraction(zeros.min(3))));
                        after = &after[zeros..];
                    } else {
                        tokens.push(Token::Point);
                    }
                }
                ',' => tokens.push(Token::Comma),
                '%' => tokens.push(Token::Percent),
                '@' => tokens.push(Token::Text),
                '/' => tokens.push(Token::Slash),
                _ if word("general") => {
                    tokens.push(Token::General);
                    after = &rest["general".len()..];
                }
                _ if word("am/pm") => {
                    tokens.push(Token::Date(Part::AmPm(false)));
                    after = &rest["am/pm".len()..];
                }
                _ if word("a/p") => {
                    tokens.push(Token::Date(Part::AmPm(true)));
                    after = &rest["a/p".len()..];
                }
                'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' => {
                    let letter = character.to_ascii_lowercase();
                    let count = rest
                        .chars()
                        .take_while(|c| c.to_ascii_lowercase() == letter)
                        .count();
                    tokens.push(Token::Date(match letter {
                        'y' => Part::Year(count),
                        'm' => Part::Month(count),
                        'd' => Part::Day(count),
                        'h' => Part::Hour(count),
                        _ => Part::Second(count),
                    }));
                    after = &rest[count..];
                }
                // La notación científica y los años por eras.
                'E' | 'e' | 'g' | 'G' | 'b' | 'B' => unknown = true,
                other => tokens.push(Token::Literal(other)),
            }
            rest = after;
        }
        let last = sections.last_mut().expect("siempre hay una sección");
        finish_section(last, unknown, system);
        // Un código vacío no dice que se oculte nada.
        if code.is_empty() {
            sections[0].kind = Kind::Unknown;
        }
        NumberFormat {
            sections,
            conditional,
        }
    }

    /// Qué se escribe en una celda así, según lo que enseña de un número positivo.
    pub fn entry(&self) -> Entry {
        let Some(section) = self.sections.first() else {
            return Entry::Other;
        };
        let has = |wanted: fn(Part) -> bool| {
            section
                .tokens
                .iter()
                .any(|token| matches!(*token, Token::Date(part) if wanted(part)))
        };
        let hours = || has(|part| matches!(part, Part::Hour(_) | Part::Elapsed(Unit::Hour, _)));
        match section.kind {
            Kind::Text => Entry::Text,
            Kind::Date => {
                if has(|part| matches!(part, Part::Year(_) | Part::Month(_) | Part::Day(_))) {
                    Entry::Date { time: hours() }
                } else {
                    Entry::Time { hours: hours() }
                }
            }
            _ if section.tokens.contains(&Token::Percent) => Entry::Percent,
            _ => Entry::Other,
        }
    }

    /// La sección de un número y si hay que ponerle el signo menos.
    fn section_for(&self, value: f64) -> Option<(&Section, bool)> {
        if self.conditional {
            return None;
        }
        let numeric = &self.sections[..self.sections.len().min(3)];
        Some(match numeric {
            [] => return None,
            [only] => (only, value < 0.0),
            [_, negative, ..] if value < 0.0 => (negative, false),
            [_, _, zero] if value == 0.0 => (zero, false),
            [positive, ..] => (positive, false),
        })
    }

    /// El texto de un número. Si no se sabe aplicar el formato, el número tal cual.
    pub fn number(&self, value: f64, date_1904: bool) -> String {
        if !value.is_finite() {
            return value.to_string();
        }
        let Some((section, minus)) = self.section_for(value) else {
            return general(value);
        };
        let shown = match section.kind {
            Kind::Number => number(&section.tokens, value.abs()),
            Kind::General => Some(literals(&section.tokens, &general(value.abs()))),
            Kind::Date => {
                return date(&section.tokens, value, date_1904).unwrap_or_else(|| general(value));
            }
            // Un número con formato de texto es un número.
            Kind::Text | Kind::Unknown => None,
        };
        match shown {
            Some(shown) if minus => format!("-{shown}"),
            Some(shown) => shown,
            None => general(value),
        }
    }

    /// La sección que da forma a un texto, si la hay.
    fn text_section(&self) -> Option<&Section> {
        match self.sections.as_slice() {
            [_, _, _, text] => Some(text),
            [only] if only.kind == Kind::Text => Some(only),
            _ => None,
        }
    }

    pub fn text<'a>(&self, text: &'a str) -> Cow<'a, str> {
        match self.text_section() {
            Some(section) if section.tokens != [Token::Text] => {
                Cow::Owned(literals(&section.tokens, text))
            }
            _ => Cow::Borrowed(text),
        }
    }

    /// El color que pide el formato para un número o, sin él, para un texto.
    pub fn color(&self, value: Option<f64>) -> Option<Color> {
        match value {
            Some(value) => self.section_for(value)?.0.color,
            None => self.text_section()?.color,
        }
    }
}

/// Decide de qué clase es una sección una vez leída entera.
fn finish_section(section: &mut Section, unknown: bool, system: Option<&str>) {
    if let Some(code) = system {
        let color = section.color;
        *section = NumberFormat::parse(code).sections.swap_remove(0);
        section.color = color;
        return;
    }
    let tokens = &mut section.tokens;
    // Una `m` son minutos si va tras las horas o antes de los segundos; si no, el mes.
    let dates: Vec<usize> = (0..tokens.len())
        .filter(|&i| matches!(tokens[i], Token::Date(_)))
        .collect();
    for (n, &i) in dates.iter().enumerate() {
        let Token::Date(Part::Month(count @ (1 | 2))) = tokens[i] else {
            continue;
        };
        let before = n.checked_sub(1).map(|n| tokens[dates[n]]);
        let after = dates.get(n + 1).map(|&i| tokens[i]);
        if matches!(
            before,
            Some(Token::Date(Part::Hour(_) | Part::Elapsed(Unit::Hour, _)))
        ) || matches!(after, Some(Token::Date(Part::Second(_))))
        {
            tokens[i] = Token::Date(Part::Minute(count));
        }
    }

    let has = |wanted: fn(&Token) -> bool| tokens.iter().any(wanted);
    let digits = has(|token| matches!(token, Token::Digit(_)));
    section.kind = if unknown {
        Kind::Unknown
    } else if !dates.is_empty() {
        if digits { Kind::Unknown } else { Kind::Date }
    } else if has(|token| *token == Token::General) {
        Kind::General
    } else if has(|token| *token == Token::Text) {
        Kind::Text
    } else if digits && has(|token| *token == Token::Slash) {
        Kind::Unknown
    } else {
        Kind::Number
    };
}

/// `[h]`, `[mm]`…
fn elapsed(inside: &str) -> Option<Part> {
    let first = inside.chars().next()?.to_ascii_lowercase();
    let unit = match first {
        'h' => Unit::Hour,
        'm' => Unit::Minute,
        's' => Unit::Second,
        _ => return None,
    };
    inside
        .chars()
        .all(|c| c.to_ascii_lowercase() == first)
        .then_some(Part::Elapsed(unit, inside.len()))
}

/// `[Red]`, `[Color10]`…
fn color(name: &str) -> Option<Color> {
    let name = name.to_ascii_lowercase();
    let rgb = match name.as_str() {
        "black" => 0x000000,
        "white" => 0xFFFFFF,
        "red" => 0xFF0000,
        "green" => 0x00FF00,
        "blue" => 0x0000FF,
        "yellow" => 0xFFFF00,
        "magenta" => 0xFF00FF,
        "cyan" => 0x00FFFF,
        // Del 1 al 56, los de la paleta a partir del octavo.
        _ => {
            let number: usize = name.strip_prefix("color")?.parse().ok()?;
            let index = (1..=56).contains(&number).then(|| number + 7)?;
            return super::styles::indexed(index);
        }
    };
    Some(Color::rgb(rgb))
}

/// Una sección sin cifras ni fechas, con `value` donde vaya el valor. Los huecos de los bordes
/// no se ven.
fn literals(tokens: &[Token], value: &str) -> String {
    let mut out = String::new();
    for (i, token) in tokens.iter().enumerate() {
        match *token {
            Token::Literal(c) => out.push(c),
            Token::Pad if i > 0 && i + 1 < tokens.len() => out.push(' '),
            Token::Text | Token::General => out.push_str(value),
            Token::Point => out.push('.'),
            Token::Comma => out.push(','),
            Token::Percent => out.push('%'),
            Token::Slash => out.push('/'),
            _ => {}
        }
    }
    out
}

/// Las cifras de un número no negativo redondeado: las de delante de la coma (ninguna si es
/// cero) y las `decimals` de detrás. Como Excel, redondea la mitad hacia arriba sobre las 15
/// cifras que se ven: 2,675 con dos decimales es 2,68.
fn round(value: f64, decimals: usize) -> (Vec<u8>, Vec<u8>) {
    let scientific = format!("{:.14e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').expect("notación científica");
    let exponent: i32 = exponent.parse().expect("un exponente");
    let mut digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).collect();
    // Cuántas cifras van delante de la coma.
    let mut point = match usize::try_from(exponent + 1) {
        Ok(point) => point,
        Err(_) => {
            let zeros = (exponent + 1).unsigned_abs() as usize;
            digits.splice(0..0, std::iter::repeat_n(b'0', zeros));
            0
        }
    };
    let keep = point + decimals;
    let up = digits.get(keep).is_some_and(|&digit| digit >= b'5');
    digits.resize(keep, b'0');
    if up {
        match digits.iter().rposition(|&digit| digit != b'9') {
            Some(last) => {
                digits[last] += 1;
                digits[last + 1..].fill(b'0');
            }
            None => {
                digits.fill(b'0');
                digits.insert(0, b'1');
                point += 1;
            }
        }
    }
    let fraction = digits.split_off(point);
    let start = digits.iter().take_while(|&&digit| digit == b'0').count();
    digits.drain(..start);
    (digits, fraction)
}

/// Una sección con cifras (o solo texto fijo) aplicada a un número no negativo. `None` si al
/// aplicar sus porcentajes el número deja de caber.
fn number(tokens: &[Token], value: f64) -> Option<String> {
    let point = tokens.iter().position(|&token| token == Token::Point);
    let (whole, fraction) = tokens.split_at(point.unwrap_or(tokens.len()));
    let is_digit = |token: &Token| matches!(token, Token::Digit(_));
    let placeholders = whole.iter().filter(|token| is_digit(token)).count();
    let decimals = fraction.iter().filter(|token| is_digit(token)).count();

    // Cada `%` multiplica por cien; cada coma tras la última cifra divide entre mil.
    let commas = |tokens: &[Token]| {
        tokens.iter().rposition(is_digit).map_or(0, |last| {
            tokens[last + 1..]
                .iter()
                .take_while(|&&token| token == Token::Comma)
                .count()
        })
    };
    let percents = tokens.iter().filter(|&&token| token == Token::Percent);
    let scale = percents.count() as i32 * 2 - (commas(whole) + commas(fraction)) as i32 * 3;
    let scaled = value * 10f64.powi(scale);
    if !scaled.is_finite() {
        return None;
    }
    let (integer, decimal) = round(scaled, decimals);
    // Una coma entre cifras separa los millares.
    let grouped = whole.iter().position(is_digit).is_some_and(|first| {
        let last = whole.iter().rposition(is_digit).unwrap_or(first);
        whole[first..last].contains(&Token::Comma)
    });

    // La parte entera se escribe de derecha a izquierda.
    let mut backwards = Vec::new();
    let mut written = 0;
    let mut put = |out: &mut Vec<char>, digit: char| {
        if grouped && written > 0 && written % 3 == 0 {
            out.push('.');
        }
        out.push(digit);
        written += 1;
    };
    let mut digits = integer.iter().rev().map(|&digit| char::from(digit));
    // `.00` escribe las cifras enteras aunque no tenga hueco para ellas.
    if placeholders == 0 && decimals > 0 {
        digits.by_ref().for_each(|digit| put(&mut backwards, digit));
    }
    let mut left = placeholders;
    for (i, token) in whole.iter().enumerate().rev() {
        match *token {
            Token::Digit(kind) => {
                left -= 1;
                match digits.next() {
                    Some(digit) => put(&mut backwards, digit),
                    None if kind == '0' => put(&mut backwards, '0'),
                    None if kind == '?' => backwards.push(' '),
                    None => {}
                }
                // En el primer hueco caben todas las que queden.
                if left == 0 {
                    digits.by_ref().for_each(|digit| put(&mut backwards, digit));
                }
            }
            Token::Literal(c) => backwards.push(c),
            Token::Pad if i > 0 && i + 1 < tokens.len() => backwards.push(' '),
            Token::Percent => backwards.push('%'),
            Token::Slash => backwards.push('/'),
            _ => {}
        }
    }
    let mut out: String = backwards.iter().rev().collect();

    let offset = whole.len();
    let mut place = 0;
    for (i, token) in fraction.iter().enumerate() {
        match *token {
            Token::Point if i == 0 => out.push(','),
            Token::Digit(kind) => {
                let rest = decimal.get(place..).unwrap_or_default();
                let significant = rest.iter().any(|&digit| digit != b'0');
                match kind {
                    '#' if !significant => {}
                    '?' if !significant => out.push(' '),
                    _ => out.extend(rest.first().map(|&digit| char::from(digit))),
                }
                place += 1;
            }
            Token::Literal(c) => out.push(c),
            Token::Pad if offset + i + 1 < tokens.len() => out.push(' '),
            Token::Percent => out.push('%'),
            Token::Slash => out.push('/'),
            _ => {}
        }
    }
    Some(out)
}

/// El formato «General»: hasta once cifras y, si no caben, notación científica.
fn general(value: f64) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    let size = value.abs();
    if size == 0.0 {
        return "0".to_owned();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    if size < 1e11 {
        // Once caracteres: las cifras enteras, la coma y los decimales que quepan.
        let whole = if size < 10.0 {
            1
        } else {
            size.log10() as usize + 1
        };
        let fixed = format!("{size:.*}", 10usize.saturating_sub(whole));
        // Si un número muy pequeño pierde cifras así, va en notación científica.
        if size >= 1e-4 || fixed.parse() == Ok(size) {
            let fixed = trim_zeros(&fixed);
            return format!("{sign}{}", fixed.replace('.', ","));
        }
    }
    let scientific = format!("{size:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').expect("notación científica");
    let exponent: i32 = exponent.parse().expect("un exponente");
    let mantissa = trim_zeros(mantissa).replace('.', ",");
    format!("{sign}{mantissa}E{exponent:+03}")
}

/// Quita los ceros que sobran tras la coma.
fn trim_zeros(number: &str) -> &str {
    match number.contains('.') {
        true => number.trim_end_matches('0').trim_end_matches('.'),
        false => number,
    }
}

/// El año, el mes, el día y el día de la semana (0, domingo) de un día de la cuenta de Excel.
fn calendar(day: i64, date_1904: bool) -> (i64, i64, i64, usize) {
    // La cuenta de 1904 es la de 1900 empezada más tarde.
    let day = if date_1904 { day + DAYS_TO_1904 } else { day };
    let weekday = ((day + 6) % 7) as usize;
    // Excel cree que 1900 fue bisiesto: antes del día 60 va uno desplazado, y el 0 es el «0 de
    // enero».
    match day {
        0 => return (1900, 1, 0, weekday),
        60 => return (1900, 2, 29, weekday),
        _ => {}
    }
    // Días desde el 1 de enero de 1970.
    let since_1970 = day - if day < 60 { 25_568 } else { 25_569 };
    // El algoritmo de `civil_from_days` de Howard Hinnant.
    let z = since_1970 + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day, weekday)
}

/// Una sección de fecha u hora aplicada a un número. `None` si ese número no es una fecha.
fn date(tokens: &[Token], value: f64, date_1904: bool) -> Option<String> {
    let parts = || {
        tokens.iter().filter_map(|token| match token {
            Token::Date(part) => Some(*part),
            _ => None,
        })
    };
    let calendar_needed =
        parts().any(|part| matches!(part, Part::Year(_) | Part::Month(_) | Part::Day(_)));
    let limit = match calendar_needed && date_1904 {
        true => LAST_DAY - DAYS_TO_1904,
        false => LAST_DAY,
    };
    if value < 0.0 || value >= (limit + 1) as f64 {
        return None;
    }
    let digits = parts()
        .find_map(|part| match part {
            Part::Fraction(digits) => Some(digits),
            _ => None,
        })
        .unwrap_or(0);
    // Se redondea a lo más fino que se enseña (como poco, el segundo) y lo demás se corta.
    // En microsegundos enteros, para que el error de la coma flotante no cambie el redondeo.
    let micros = (value * 86_400e6).round() as i64;
    let per_second = 10i64.pow(digits as u32);
    let step = 1_000_000 / per_second;
    let units = (micros + step / 2) / step;
    let seconds = units / per_second;
    let (day, time) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day_of_month, weekday) = if calendar_needed {
        calendar(day, date_1904)
    } else {
        (0, 0, 0, 0)
    };
    let twelve = parts().any(|part| matches!(part, Part::AmPm(_)));

    let mut out = String::new();
    let month_name = || MONTHS[(month - 1).clamp(0, 11) as usize];
    let pad = |out: &mut String, number: i64, width: usize| {
        out.push_str(&format!("{number:0width$}", width = width.min(2)));
    };
    for (i, token) in tokens.iter().enumerate() {
        match *token {
            Token::Literal(c) => out.push(c),
            Token::Pad if i > 0 && i + 1 < tokens.len() => out.push(' '),
            Token::Point => out.push('.'),
            Token::Comma => out.push(','),
            Token::Percent => out.push('%'),
            Token::Slash => out.push('/'),
            Token::Date(part) => match part {
                Part::Year(1 | 2) => pad(&mut out, year % 100, 2),
                Part::Year(_) => out.push_str(&format!("{year:04}")),
                Part::Month(n @ (1 | 2)) => pad(&mut out, month, n),
                Part::Month(3) => out.extend(month_name().chars().take(3)),
                Part::Month(4) => out.push_str(month_name()),
                Part::Month(_) => out.extend(month_name().chars().take(1)),
                Part::Day(n @ (1 | 2)) => pad(&mut out, day_of_month, n),
                Part::Day(3) => out.extend(WEEKDAYS[weekday].chars().take(3)),
                Part::Day(_) => out.push_str(WEEKDAYS[weekday]),
                Part::Hour(n) => {
                    let hour = time / 3600;
                    let hour = match twelve {
                        true => (hour + 11) % 12 + 1,
                        false => hour,
                    };
                    pad(&mut out, hour, n);
                }
                Part::Minute(n) => pad(&mut out, time / 60 % 60, n),
                Part::Second(n) => pad(&mut out, time % 60, n),
                Part::Fraction(width) => {
                    out.push_str(&format!(",{:0width$}", units % per_second));
                }
                Part::AmPm(short) => out.push_str(match (time < 43_200, short) {
                    (true, false) => "AM",
                    (false, false) => "PM",
                    (true, true) => "A",
                    (false, true) => "P",
                }),
                Part::Elapsed(unit, width) => {
                    let total = match unit {
                        Unit::Hour => seconds / 3600,
                        Unit::Minute => seconds / 60,
                        Unit::Second => seconds,
                    };
                    out.push_str(&format!("{total:0width$}", width = width.min(8)));
                }
            },
            Token::Digit(_) | Token::Text | Token::General | Token::Pad => {}
        }
    }
    Some(out)
}

/// El formato de los que Excel trae de serie y no escribe en el archivo. Los de fecha cambian
/// con el idioma: estos son los de un Excel en español.
pub(super) fn builtin(id: u32) -> &'static str {
    match id {
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        // Los de moneda no dicen cuál: se ven sin ella.
        5 | 6 => "#,##0;-#,##0",
        7 | 8 => "#,##0.00;-#,##0.00",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 => "# ?/?",
        13 => "# ??/??",
        14 | 27..=31 | 36 | 50..=54 | 57 | 58 => "dd/mm/yyyy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "dd/mm/yyyy h:mm",
        37 => "#,##0 ;(#,##0)",
        38 => "#,##0 ;[Red](#,##0)",
        39 => "#,##0.00;(#,##0.00)",
        40 => "#,##0.00;[Red](#,##0.00)",
        41 | 42 => "#,##0;-#,##0;\"-\";@",
        43 | 44 => "#,##0.00;-#,##0.00;\"-\";@",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mm:ss.0",
        48 => "##0.0E+0",
        49 => "@",
        _ => "General",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 de diciembre de 2026, martes.
    const DECEMBER: f64 = 46357.0;

    #[track_caller]
    fn check(code: &str, cases: &[(f64, &str)]) {
        let format = NumberFormat::parse(code);
        for &(value, expected) in cases {
            assert_eq!(format.number(value, false), expected, "{code} con {value}");
        }
    }

    /// Segundos como fracción de día.
    fn seconds(seconds: f64) -> f64 {
        seconds / 86400.0
    }

    #[test]
    fn el_formato_general_ensena_hasta_once_cifras() {
        check(
            "General",
            &[
                (0.0, "0"),
                (7.0, "7"),
                (-3.5, "-3,5"),
                (0.1 + 0.2, "0,3"),
                (1.0 / 3.0, "0,333333333"),
                (100.0 / 3.0, "33,33333333"),
                (12_345_678_901.0, "12345678901"),
                (123_456_789_012.0, "1,23457E+11"),
                (-1e11, "-1E+11"),
                (0.00001, "0,00001"),
                (1.23456e-10, "1,23456E-10"),
            ],
        );
    }

    #[test]
    fn enteros_y_decimales_redondean_la_mitad_hacia_arriba() {
        check("0", &[(2.5, "3"), (-2.5, "-3"), (160.0, "160"), (0.0, "0")]);
        check(
            "0.00",
            &[
                (7.5, "7,50"),
                // En binario son algo menos que la mitad; Excel redondea lo que se ve.
                (2.675, "2,68"),
                (1.005, "1,01"),
                (0.004, "0,00"),
                (9.999, "10,00"),
            ],
        );
        check(
            "#,##0",
            &[(1_234_567.0, "1.234.567"), (999.5, "1.000"), (0.0, "0")],
        );
        check("#,##0.00", &[(-1234.5, "-1.234,50"), (12.0, "12,00")]);
        check("00000", &[(42.0, "00042")]);
        check("0.0#", &[(1.5, "1,5"), (1.25, "1,25"), (1.0, "1,0")]);
        check("#.##", &[(0.5, ",5"), (7.0, "7,")]);
        check(".00", &[(5.5, "5,50")]);
        check("000-000", &[(123_456.0, "123-456")]);
    }

    #[test]
    fn porcentajes_y_miles() {
        check("0%", &[(0.125, "13%"), (1.0, "100%")]);
        check("0.00%", &[(0.125, "12,50%")]);
        check("#,##0,", &[(1_234_567.0, "1.235")]);
        check("0.0,,\" M\"", &[(1_234_567.0, "1,2 M")]);
    }

    #[test]
    fn importes_con_su_moneda_y_sus_huecos() {
        check("#,##0.00\\ \"€\"", &[(12.0, "12,00 €")]);
        check("[$€-C0A] #,##0", &[(1000.0, "€ 1.000")]);
        // El formato de contabilidad: los huecos de los bordes no se ven.
        check(
            "_-* #,##0.00\\ \"€\"_-;\\-* #,##0.00\\ \"€\"_-;_-* \"-\"??\\ \"€\"_-;_-@_-",
            &[(12.0, "12,00 €"), (-12.0, "-12,00 €"), (0.0, "-   €")],
        );
    }

    #[test]
    fn las_secciones_separan_positivos_negativos_y_cero() {
        check("0;(0)", &[(5.0, "5"), (-5.0, "(5)"), (0.0, "0")]);
        check("0;-0;\"—\"", &[(5.0, "5"), (-5.0, "-5"), (0.0, "—")]);
        // Ocultar a propósito sí deja la celda vacía.
        check("0;-0;;@", &[(5.0, "5"), (0.0, "")]);
        check(";;;", &[(5.0, ""), (0.0, "")]);
        assert_eq!(NumberFormat::parse(";;;").text("V"), "");
        assert_eq!(NumberFormat::parse("0;-0;;@").text("V"), "V");
    }

    #[test]
    fn el_texto_se_ve_como_esta_salvo_que_el_formato_diga_otra_cosa() {
        for code in ["General", "h:mm", "0.00", "dd/mm/yyyy", "@"] {
            assert_eq!(
                NumberFormat::parse(code).text("23:00:00"),
                "23:00:00",
                "{code}"
            );
        }
        assert_eq!(NumberFormat::parse("\"Sr. \"@").text("López"), "Sr. López");
        // Un número con formato de texto es un número.
        check("@", &[(5.0, "5"), (-0.5, "-0,5")]);
        check("General\" h\"", &[(8.0, "8 h"), (-8.0, "-8 h")]);
        check("[$-C0A]General", &[(1.5, "1,5")]);
    }

    #[test]
    fn horas_del_dia() {
        check(
            "h:mm",
            &[
                (7.0 / 24.0, "7:00"),
                (0.0, "0:00"),
                (0.291_666_666_666, "7:00"),
                (1.0, "0:00"),
                (DECEMBER + 0.5, "12:00"),
                // Se cortan los segundos, pero antes se redondea al segundo.
                (seconds(6.0 * 3600.0 + 59.0 * 60.0 + 59.0), "6:59"),
                (seconds(6.0 * 3600.0 + 59.0 * 60.0 + 59.6), "7:00"),
            ],
        );
        check("hh:mm", &[(7.0 / 24.0, "07:00")]);
        check("[$-C0A]h\\:mm", &[(15.5 / 24.0, "15:30")]);
        check("h:mm:ss", &[(seconds(3723.0), "1:02:03")]);
        check("h:mm AM/PM", &[(13.5 / 24.0, "1:30 PM"), (0.0, "12:00 AM")]);
        check("mm:ss", &[(seconds(90.0), "01:30")]);
        check("mm:ss.0", &[(seconds(90.25), "01:30,3")]);
    }

    #[test]
    fn los_totales_de_horas_pasan_de_24() {
        check(
            "[h]:mm",
            &[
                (160.0 / 24.0, "160:00"),
                (0.0, "0:00"),
                (25.5 / 24.0, "25:30"),
            ],
        );
        check("[mm]:ss", &[(1.5 / 24.0, "90:00")]);
        check("[hh]:mm", &[(5.0 / 24.0, "05:00")]);
    }

    #[test]
    fn fechas_en_espanol() {
        for (code, expected) in [
            ("dd/mm/yyyy", "01/12/2026"),
            ("d/m/yy", "1/12/26"),
            ("d-mmm-yy", "1-dic-26"),
            ("[$-C0A]mmm\\-yy", "dic-26"),
            ("mmmm yyyy", "diciembre 2026"),
            ("mmmmm", "d"),
            ("ddd d", "mar 1"),
            ("dddd d \"de\" mmmm", "martes 1 de diciembre"),
            // La fecha larga del sistema: el resto del código no cuenta.
            (
                "[$-F800]dddd\\,\\ mmmm\\ dd\\,\\ yyyy",
                "martes, 1 de diciembre de 2026",
            ),
        ] {
            check(code, &[(DECEMBER, expected)]);
        }
        check("dd/mm/yyyy h:mm", &[(DECEMBER + 0.5, "01/12/2026 12:00")]);
    }

    #[test]
    fn el_calendario_de_excel_tiene_un_29_de_febrero_de_1900() {
        check(
            "dd/mm/yyyy",
            &[
                (0.0, "00/01/1900"),
                (1.0, "01/01/1900"),
                (59.0, "28/02/1900"),
                (60.0, "29/02/1900"),
                (61.0, "01/03/1900"),
                (2_958_465.0, "31/12/9999"),
            ],
        );
        let format = NumberFormat::parse("dd/mm/yyyy");
        assert_eq!(format.number(0.0, true), "01/01/1904");
        assert_eq!(format.number(DECEMBER - 1462.0, true), "01/12/2026");
    }

    #[test]
    fn lo_que_no_se_puede_formatear_se_ve_con_su_valor() {
        // Fechas y horas que no existen.
        check("h:mm", &[(-0.25, "-0,25")]);
        check("dd/mm/yyyy", &[(-1.0, "-1"), (3e6, "3000000")]);
        // Notación científica, fracciones y condiciones.
        check("0.00E+00", &[(1234.5, "1234,5")]);
        check("# ?/?", &[(0.5, "0,5")]);
        check("[>100]0;0.00", &[(1.5, "1,5"), (-1.5, "-1,5")]);
        check("", &[(1.5, "1,5")]);
        check("[h]:mm", &[(1e300, "1E+300")]);
        check("0.00", &[(f64::INFINITY, "inf")]);
        // Al multiplicar por cien se sale de lo que cabe en un número.
        check("0%", &[(1e308, "1E+308")]);
    }

    #[test]
    fn el_color_de_la_seccion_que_toca() {
        let format = NumberFormat::parse("[Blue]0;[Red]-0;[Color10]0;[Green]@");
        for (value, rgb) in [
            (Some(1.0), 0x0000FF),
            (Some(-1.0), 0xFF0000),
            (Some(0.0), 0x008000),
            (None, 0x00FF00),
        ] {
            assert_eq!(format.color(value), Some(Color::rgb(rgb)), "{value:?}");
        }
        assert_eq!(NumberFormat::parse("0.00").color(Some(-1.0)), None);
    }

    #[test]
    fn los_formatos_de_serie() {
        for (id, value, expected) in [
            (0, 1.5, "1,5"),
            (1, 1.5, "2"),
            (2, 1.5, "1,50"),
            (3, 1234.0, "1.234"),
            (4, 1234.0, "1.234,00"),
            (9, 0.5, "50%"),
            (10, 0.5, "50,00%"),
            (14, DECEMBER, "01/12/2026"),
            (15, DECEMBER, "1-dic-26"),
            (16, DECEMBER, "1-dic"),
            (17, DECEMBER, "dic-26"),
            (18, 0.75, "6:00 PM"),
            (20, 0.75, "18:00"),
            (21, 0.75, "18:00:00"),
            (22, DECEMBER + 0.75, "01/12/2026 18:00"),
            (37, -2.0, "(2)"),
            (46, 2.0, "48:00:00"),
            (49, 2.0, "2"),
            (200, 2.5, "2,5"),
        ] {
            let format = NumberFormat::parse(builtin(id));
            assert_eq!(format.number(value, false), expected, "formato {id}");
        }
    }

    #[test]
    fn un_codigo_roto_no_para_nada() {
        for code in [
            "\"", "\\", "[", "_", "*", ";;;;;;", "[$", "h:mm\"", "0.0.0", "ññ",
        ] {
            let format = NumberFormat::parse(code);
            let _ = format.number(1.5, false);
            let _ = format.text("x");
            let _ = format.color(Some(1.5));
        }
    }
}

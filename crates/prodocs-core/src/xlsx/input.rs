//! Lo que se teclea en una celda: qué valor es, según el formato de la celda y lo que ya había,
//! y qué se ofrece para editar lo que tiene. Como un Excel en español, pero sin cambiar formatos:
//! lo que la celda no sabría enseñar como se ha escrito se guarda como texto.

use super::Value;
use super::format::{Entry, NumberFormat};

/// Las fechas acaban el 31 de diciembre de 9999.
const LAST_DAY: f64 = 2_958_465.0;
/// Los días que van del principio de la cuenta de 1900 al de la de 1904.
const DAYS_TO_1904: i64 = 1_462;
/// El día 1 de enero de 1970 en la cuenta de Excel.
const EPOCH: i64 = 25_569;
const DAY_MILLIS: f64 = 86_400_000.0;
/// Las cifras que Excel guarda de un número.
const DIGITS: usize = 15;

/// Lo que se va a guardar en una celda.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum NewValue<'a> {
    Empty,
    Number(f64),
    Text(&'a str),
    Bool(bool),
}

/// Dónde se escribe.
#[derive(Debug, Clone, Copy)]
pub(super) struct Target<'a> {
    pub entry: Entry,
    /// Lo que hay en la celda.
    pub current: Value<'a>,
    /// La hoja guarda las horas como texto.
    pub times_as_text: bool,
    pub date_1904: bool,
}

/// Lo que parece un texto tecleado.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Read {
    Time(f64),
    Date(f64),
    Number(f64),
    /// Tal como se ha escrito: «12» de «12%».
    Percent(f64),
    Bool(bool),
}

impl Read {
    fn same_kind(self, other: Read) -> bool {
        use Read::{Number, Percent};
        matches!(
            (self, other),
            (Number(_) | Percent(_), Number(_) | Percent(_))
        ) || std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

/// Qué se guarda al escribir `typed`.
pub(super) fn understand<'a>(typed: &'a str, target: &Target<'_>) -> NewValue<'a> {
    if typed.is_empty() {
        return NewValue::Empty;
    }
    let text = NewValue::Text(typed);
    if target.entry == Entry::Text {
        return text;
    }
    let Some(read) = parse(typed.trim(), target.date_1904) else {
        return text;
    };
    // Lo que ya estaba guardado como texto sigue siéndolo.
    if let Value::Text(old) = target.current
        && parse(old.trim(), target.date_1904).is_some_and(|old| old.same_kind(read))
    {
        return text;
    }
    // En una celda sin número, vale la costumbre de la hoja.
    let time_is_text = target.times_as_text && !matches!(target.current, Value::Number(_));
    let number = match (read, target.entry) {
        (Read::Bool(value), _) => return NewValue::Bool(value),
        (Read::Time(time), Entry::Time { .. } | Entry::Date { time: true }) => {
            (!time_is_text).then_some(time)
        }
        (Read::Date(day), Entry::Date { .. }) => Some(day),
        // En una celda de horas, un número suelto son horas: 8 es «8:00» y no ocho días.
        (Read::Number(hours), Entry::Time { hours: true }) if hours >= 0.0 => {
            (!time_is_text).then_some(hours / 24.0)
        }
        (Read::Number(number) | Read::Percent(number), Entry::Percent) => Some(number / 100.0),
        (Read::Number(number), _) => Some(number),
        _ => None,
    };
    number.map_or(text, NewValue::Number)
}

/// Si `text` es una hora.
pub(super) fn is_time(text: &str) -> bool {
    time(text.trim()).is_some()
}

fn parse(text: &str, date_1904: bool) -> Option<Read> {
    if text.eq_ignore_ascii_case("VERDADERO") {
        return Some(Read::Bool(true));
    }
    if text.eq_ignore_ascii_case("FALSO") {
        return Some(Read::Bool(false));
    }
    if let Some(percent) = text.strip_suffix('%') {
        return decimal(percent.trim_end()).map(Read::Percent);
    }
    if let Some(number) = decimal(text) {
        return Some(Read::Number(number));
    }
    if let Some(time) = time(text) {
        return Some(Read::Time(time));
    }
    // Una fecha, sola o con su hora.
    match text.split_once(' ') {
        None => date(text, date_1904).map(Read::Date),
        Some((day, clock)) => {
            let clock = time(clock.trim_start()).filter(|&clock| clock < 1.0)?;
            Some(Read::Date(date(day, date_1904)? + clock))
        }
    }
}

fn digits(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Un número escrito en español: «-1.234,5». `None` si al guardarlo como número se perdería algo
/// de lo escrito (ceros delante o más cifras de las que caben).
fn decimal(text: &str) -> Option<f64> {
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, fraction) = unsigned.split_once(',').unwrap_or((unsigned, ""));
    // Los puntos separan millares: grupos de tres cifras tras el primero.
    let mut groups = whole.split('.');
    let first = groups.next()?;
    let mut grouped = false;
    for group in groups {
        grouped = true;
        if group.len() != 3 || !digits(group) {
            return None;
        }
    }
    if !digits(first) || !digits(fraction) || (grouped && !(1..=3).contains(&first.len())) {
        return None;
    }
    if first.starts_with('0') && (first.len() > 1 || grouped) {
        return None;
    }
    let whole = whole.replace('.', "");
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    let all = format!("{whole}{fraction}");
    if all.trim_matches('0').len() > DIGITS {
        return None;
    }
    let value: f64 = format!("{whole}.{fraction}").parse().ok()?;
    let value = if negative { -value } else { value };
    value.is_finite().then_some(value)
}

/// Una hora como «7:00», «160:30:15» o «3:00 PM», en días.
pub(super) fn time(text: &str) -> Option<f64> {
    let (clock, afternoon) = match text.find(|c: char| c.is_ascii_alphabetic()) {
        None => (text, None),
        Some(at) => {
            let half: String = text[at..]
                .chars()
                .filter(|&c| c != '.' && c != ' ')
                .collect();
            let afternoon = match half.to_ascii_lowercase().as_str() {
                "am" => false,
                "pm" => true,
                _ => return None,
            };
            (text[..at].trim_end(), Some(afternoon))
        }
    };
    let number = |text: &str, longest: usize| {
        ((1..=longest).contains(&text.len()) && digits(text))
            .then(|| text.parse::<u64>().ok())
            .flatten()
    };
    let mut parts = clock.split(':');
    let mut hours = number(parts.next()?, 6)?;
    let minutes = number(parts.next()?, 2).filter(|&minutes| minutes < 60)?;
    let mut millis = 0;
    if let Some(seconds) = parts.next() {
        let (seconds, fraction) = seconds.split_once(',').unwrap_or((seconds, "0"));
        let seconds = number(seconds, 2).filter(|&seconds| seconds < 60)?;
        number(fraction, 3)?;
        millis = seconds * 1000 + format!("{fraction:0<3}").parse::<u64>().ok()?;
    }
    if parts.next().is_some() {
        return None;
    }
    if let Some(afternoon) = afternoon {
        if hours > 12 {
            return None;
        }
        hours = hours % 12 + if afternoon { 12 } else { 0 };
    }
    Some((hours * 3_600_000 + minutes * 60_000 + millis) as f64 / DAY_MILLIS)
}

/// Una fecha como «24/12/2026» o «1-2-27», en la cuenta de Excel.
fn date(text: &str, date_1904: bool) -> Option<f64> {
    let separator = if text.contains('/') { '/' } else { '-' };
    let mut parts = text.split(separator);
    let number = |text: &str, lengths: &[usize]| {
        (lengths.contains(&text.len()) && digits(text))
            .then(|| text.parse::<i64>().ok())
            .flatten()
    };
    let day = number(parts.next()?, &[1, 2])?;
    let month = number(parts.next()?, &[1, 2])?;
    let year = parts.next()?;
    let year = match number(year, &[2, 4])? {
        // Como Excel: dos cifras hasta 29 son de este siglo.
        short if year.len() == 2 => short + if short < 30 { 2000 } else { 1900 },
        long => long,
    };
    if parts.next().is_some() {
        return None;
    }
    serial(year, month, day, date_1904).map(|day| day as f64)
}

/// El número de serie de un día, con el 29 de febrero de 1900 que Excel se inventa.
fn serial(year: i64, month: i64, day: i64, date_1904: bool) -> Option<i64> {
    if !(1900..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) || year == 1900;
    let february = if leap { 29 } else { 28 };
    let days = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=days[month as usize - 1]).contains(&day) {
        return None;
    }
    let serial = if (year, month, day) == (1900, 2, 29) {
        60
    } else {
        // El algoritmo de `days_from_civil` de Howard Hinnant.
        let shifted = if month <= 2 { year - 1 } else { year };
        let era = shifted.div_euclid(400);
        let year_of_era = shifted - era * 400;
        let march = if month > 2 { month - 3 } else { month + 9 };
        let day_of_year = (153 * march + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        let since_1970 = era * 146_097 + day_of_era - 719_468;
        // Antes del 1 de marzo de 1900 va un día desplazado.
        let before_march = year == 1900 && month <= 2;
        since_1970 + EPOCH - i64::from(before_march)
    };
    let serial = serial - if date_1904 { DAYS_TO_1904 } else { 0 };
    (serial >= 0).then_some(serial)
}

/// Lo que se ofrece para editar un número: escrito de forma que se vuelva a entender igual.
pub(super) fn number_input(value: f64, entry: Entry, date_1904: bool) -> String {
    match entry {
        Entry::Time { .. } if (0.0..=LAST_DAY).contains(&value) => clock(value),
        Entry::Date { time } if (0.0..=LAST_DAY).contains(&value) => {
            // En la cuenta de 1900, menos de un día no es una fecha: es solo una hora.
            if value < 1.0 && !date_1904 {
                return if time { clock(value) } else { plain(value) };
            }
            let millis = (value * DAY_MILLIS).round();
            let day = (millis / DAY_MILLIS).floor();
            let date = NumberFormat::parse("dd/mm/yyyy").number(day, date_1904);
            match millis - day * DAY_MILLIS {
                0.0 => date,
                rest => format!("{date} {}", clock(rest / DAY_MILLIS)),
            }
        }
        Entry::Percent if (value * 100.0).is_finite() => format!("{}%", plain(value * 100.0)),
        _ => plain(value),
    }
}

/// El número con las cifras que guarda Excel, sin puntos de millares.
fn plain(value: f64) -> String {
    let short: f64 = format!("{value:.*e}", DIGITS - 1).parse().unwrap_or(value);
    // `+ 0.0` quita el signo al cero negativo.
    (short + 0.0).to_string().replace('.', ",")
}

fn clock(days: f64) -> String {
    let millis = (days * DAY_MILLIS).round() as u64;
    let (hours, minutes) = (millis / 3_600_000, millis / 60_000 % 60);
    let (seconds, millis) = (millis / 1000 % 60, millis % 1000);
    match (seconds, millis) {
        (0, 0) => format!("{hours}:{minutes:02}"),
        (_, 0) => format!("{hours}:{minutes:02}:{seconds:02}"),
        _ => format!("{hours}:{minutes:02}:{seconds:02},{millis:03}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(entry: Entry) -> Target<'static> {
        Target {
            entry,
            current: Value::Empty,
            times_as_text: false,
            date_1904: false,
        }
    }

    const HOURS: Entry = Entry::Time { hours: true };
    const DATE: Entry = Entry::Date { time: false };
    const DATE_TIME: Entry = Entry::Date { time: true };

    #[track_caller]
    fn number(entry: Entry, typed: &str) -> f64 {
        match understand(typed, &target(entry)) {
            NewValue::Number(number) => number,
            other => panic!("«{typed}» es {other:?}"),
        }
    }

    #[track_caller]
    fn kept(entry: Entry, typed: &str) {
        assert_eq!(understand(typed, &target(entry)), NewValue::Text(typed));
    }

    #[test]
    fn los_numeros_en_espanol() {
        for (typed, value) in [
            ("0", 0.0),
            ("0,5", 0.5),
            (",5", 0.5),
            ("7,", 7.0),
            ("+3", 3.0),
            ("-1.234,50", -1234.5),
            ("1.000.000", 1e6),
            ("100000000000000000", 1e17),
            ("0,00", 0.0),
        ] {
            assert_eq!(number(Entry::Other, typed), value, "{typed}");
        }
        for typed in [
            "-", ",", ".", "1.2", "1.23456", "1234.567", "00", "01", "0.500", "1,2,3", "1 000",
            "1e5", "inf", "NaN", "0x1F", "1,5 €",
        ] {
            kept(Entry::Other, typed);
        }
    }

    #[test]
    fn las_horas_con_sus_formas() {
        for (typed, hours) in [
            ("0:00", 0.0),
            ("7:5", 7.0 + 5.0 / 60.0),
            ("25:30", 25.5),
            ("7:00 PM", 19.0),
            ("12:00 a. m.", 0.0),
            ("12:30 pm", 12.5),
            ("0:00:30", 30.0 / 3600.0),
        ] {
            assert!(
                (number(HOURS, typed) - hours / 24.0).abs() < 1e-12,
                "{typed}"
            );
        }
        for typed in [":", "7:", ":30", "7:60", "7:00:60", "13:00 PM", "7:00 h"] {
            kept(HOURS, typed);
        }
        // En minutos y segundos un número suelto no son horas.
        assert_eq!(number(Entry::Time { hours: false }, "7"), 7.0);
        assert_eq!(number(HOURS, "-0,25"), -0.25);
    }

    #[test]
    fn las_fechas_y_la_cuenta_de_excel() {
        for (typed, day) in [
            ("1/12/2026", 46357.0),
            ("01-12-26", 46357.0),
            ("1/1/1900", 1.0),
            ("28/2/1900", 59.0),
            ("29/2/1900", 60.0),
            ("1/3/1900", 61.0),
            ("31/12/9999", 2_958_465.0),
            ("1/12/2026 12:00", 46357.5),
        ] {
            assert_eq!(number(DATE, typed), day, "{typed}");
        }
        for typed in [
            "29/2/2026",
            "31/4/2026",
            "1/13/2026",
            "31/12/1899",
            "1/12",
            "1/12/126",
            "1/12/2026 25:00",
            "1/12-2026",
        ] {
            kept(DATE, typed);
        }
        // Una hora sola solo cabe donde la celda enseña la hora.
        kept(DATE, "7:00");
        assert_eq!(number(DATE_TIME, "12:00"), 0.5);
        let target = Target {
            date_1904: true,
            ..target(DATE)
        };
        assert_eq!(understand("1/1/1904", &target), NewValue::Number(0.0));
        assert_eq!(
            understand("31/12/1903", &target),
            NewValue::Text("31/12/1903")
        );
    }

    #[test]
    fn lo_guardado_como_texto_sigue_siendo_texto() {
        let target = Target {
            current: Value::Text("0012"),
            ..target(Entry::Other)
        };
        // «0012» no es un número (perdería los ceros), así que no marca la celda.
        assert_eq!(understand("13", &target), NewValue::Number(13.0));
        let target = Target {
            current: Value::Text("12"),
            ..target
        };
        assert_eq!(understand("13", &target), NewValue::Text("13"));
        assert_eq!(understand("x", &target), NewValue::Text("x"));
        // Una celda de texto lo es para todo.
        kept(Entry::Text, "7");
        kept(Entry::Text, "VERDADERO");
    }

    #[test]
    fn lo_ofrecido_para_editar_se_entiende_igual() {
        for (value, entry, shown) in [
            (7.0 / 24.0, HOURS, "7:00"),
            (160.0 / 24.0, HOURS, "160:00"),
            (3723.5 / 86_400.0, HOURS, "1:02:03,500"),
            (-0.25, HOURS, "-0,25"),
            (46357.0, DATE, "01/12/2026"),
            (46357.75, DATE_TIME, "01/12/2026 18:00"),
            (0.5, DATE_TIME, "12:00"),
            (0.5, DATE, "0,5"),
            (60.0, DATE, "29/02/1900"),
            (0.07, Entry::Percent, "7%"),
            (1234.5, Entry::Other, "1234,5"),
            (0.1 + 0.2, Entry::Other, "0,3"),
            (1e-10, Entry::Other, "0,0000000001"),
            (-0.0, Entry::Other, "0"),
        ] {
            assert_eq!(number_input(value, entry, false), shown, "{value}");
            let found = number(entry, shown);
            assert!((found - value).abs() <= value.abs() * 1e-12, "{shown}");
        }
    }
}

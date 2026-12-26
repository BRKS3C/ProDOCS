//! Genera los XLSX sintéticos de `fixtures/data/xlsx` y los mismos libros como Excel antiguo en
//! `fixtures/data/xls` (ver `xlsx_fixtures/xls.rs`). Todos los nombres y turnos son
//! inventados; solo la estructura imita la de un cuadrante de trabajo (`PLANS.md`, «Caso real
//! que lo motiva»).
//!
//! `cargo run -p prodocs-tests --example xlsx_fixtures`
//!
//! Con `-- medir` no escribe nada: mide lo que tarda leer una hoja de 10.000 × 30 (con
//! `--release`). Con `-- grande <archivo>` la escribe ahí, para medir en Android. Con
//! `-- cambiar <origen> <destino> B3=9:30 …` cambia celdas de la primera hoja con la lógica de la
//! app: es lo que las pruebas en Android esperan encontrar guardado. Con
//! `-- comprobar <origen> <esperado> <guardado>` mira que lo guardado en el móvil lo sea.
//!
//! Los tests describen lo que hay en estos archivos: si cambia el contenido, cambian los tests.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::time::Instant;

use prodocs_core::xlsx;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[path = "xlsx_fixtures/xls.rs"]
mod xls;

// Índices en `cellXfs` de `styles.xml`.
const PLAIN: u32 = 0;
const HEADER: u32 = 1;
const TIME: u32 = 2;
const TOTAL_TIME: u32 = 3;
const NAME: u32 = 4;
const VACATION: u32 = 5;
const SICK: u32 = 6;
const COURSE: u32 = 7;
const PARKING: u32 = 8;
const WHOLE: u32 = 9;

/// Diciembre de 2026: el día 1 es martes.
const DAYS: u32 = 31;
const WEEKDAYS: [&str; 7] = ["M", "X", "J", "V", "S", "D", "L"];
/// La columna AH, donde va el total del mes.
const TOTAL: u32 = 33;

enum Content {
    Empty,
    Text(String),
    Number(f64),
    /// Fórmula propia y su resultado guardado.
    Formula(String, Result_),
    /// La que define una fórmula compartida: rango, número y texto.
    Master(String, u32, String, f64),
    /// Las que la heredan.
    Follower(u32, f64),
}

enum Result_ {
    Number(f64),
    Text(String),
    Bool(bool),
    Error(&'static str),
}

/// Una hoja: las celdas por (fila, columna), contando las filas desde 1 y las columnas desde
/// 0 (A).
#[derive(Default)]
struct Sheet {
    name: &'static str,
    cells: BTreeMap<(u32, u32), (u32, Content)>,
    merges: Vec<String>,
    /// Lo que no es como en un cuadrante: la vista, la altura por defecto, las columnas y los
    /// atributos de las filas (que han de tener alguna celda).
    view: Option<&'static str>,
    format: Option<&'static str>,
    cols: Option<&'static str>,
    rows: BTreeMap<u32, &'static str>,
}

impl Sheet {
    fn new(name: &'static str) -> Self {
        Sheet {
            name,
            ..Sheet::default()
        }
    }

    fn set(&mut self, row: u32, column: u32, style: u32, content: Content) {
        self.cells.insert((row, column), (style, content));
    }

    fn text(&mut self, row: u32, column: u32, style: u32, text: &str) {
        self.set(row, column, style, Content::Text(text.to_owned()));
    }

    /// Las dos filas de cabecera: días del mes e iniciales.
    fn days(&mut self, row: u32) {
        self.text(row, 0, HEADER, "DICIEMBRE");
        self.text(row + 1, 0, HEADER, "NOMBRE");
        for day in 1..=DAYS {
            self.set(row, day, HEADER, Content::Number(day.into()));
            self.text(row + 1, day, HEADER, weekday(day));
        }
        self.text(row, TOTAL, HEADER, "TOTAL");
    }
}

fn weekday(day: u32) -> &'static str {
    WEEKDAYS[(day as usize - 1) % 7]
}

fn weekend(day: u32) -> bool {
    matches!(weekday(day), "S" | "D")
}

/// Lo que hace una persona un día.
#[derive(Clone, Copy)]
enum Shift {
    Free,
    /// Horas de entrada y de salida.
    Work(u32, u32),
    /// Un código en la celda de entrada.
    Code(&'static str, u32),
    /// Un texto partido entre la entrada y la salida.
    Split(&'static str, &'static str),
}

struct Person {
    name: &'static str,
    plan: fn(u32) -> Shift,
}

const ADRIAN: Person = Person {
    name: "1001 ADRIÁN QUIÑONES VEGA",
    plan: |day| match day {
        21..=23 => Shift::Code("V", VACATION),
        _ if weekend(day) => Shift::Free,
        _ => Shift::Work(7, 15),
    },
};

const ESTEFANIA: Person = Person {
    name: "1002 ESTEFANÍA MUÑOZ LARRAÑAGA",
    plan: |day| match day {
        10 => Shift::Code("CUR", COURSE),
        15 => Shift::Split("ASUNTOS", "PROPIOS"),
        _ if weekend(day) => Shift::Free,
        _ => Shift::Work(15, 23),
    },
};

/// La misma persona, en otro servicio: solo los fines de semana.
const ESTEFANIA_WEEKENDS: Person = Person {
    name: "1002 ESTEFANÍA MUÑOZ LARRAÑAGA",
    plan: |day| match day {
        _ if weekend(day) => Shift::Work(8, 14),
        _ => Shift::Free,
    },
};

/// Sin número de empleado delante.
const BEGONA: Person = Person {
    name: "BEGOÑA IRIARTE SOLÍS",
    plan: |day| match day {
        1..=4 => Shift::Code("B", SICK),
        _ if weekend(day) => Shift::Free,
        _ => Shift::Work(7, 15),
    },
};

const HECTOR: Person = Person {
    name: "1004 HÉCTOR BARRENECHEA ROS",
    plan: |day| match day {
        8 => Shift::Code("PK", PARKING),
        _ if weekend(day) => Shift::Free,
        _ => Shift::Work(7, 15),
    },
};

const RUBEN: Person = Person {
    name: "1005 RUBÉN ECHEVARRÍA PONS",
    plan: |day| match day {
        _ if weekend(day) => Shift::Free,
        _ => Shift::Work(9, 17),
    },
};

const NOEMI: Person = Person {
    name: "NOEMÍ ZABALA CRUZ",
    plan: |day| match day {
        28..=31 => Shift::Code("V", VACATION),
        _ if weekend(day) => Shift::Free,
        _ => Shift::Work(14, 22),
    },
};

/// Turno de noche: la salida es «antes» que la entrada.
const ALVARO: Person = Person {
    name: "1007 ÁLVARO DÍEZ MARTÍ",
    plan: |day| match day % 4 {
        1 | 2 => Shift::Work(22, 6),
        _ => Shift::Free,
    },
};

fn day_fraction(hours: u32) -> f64 {
    f64::from(hours) / 24.0
}

fn worked(shift: Shift) -> u32 {
    match shift {
        Shift::Work(from, to) => (to + 24 - from) % 24,
        _ => 0,
    }
}

/// Un cuadrante: cabecera, un bloque de 3 filas por persona, totales, la cabecera repetida y
/// la leyenda de colores.
fn roster(name: &'static str, people: &[Person]) -> Sheet {
    let mut sheet = Sheet::new(name);
    sheet.days(1);
    let mut row = 3;
    for person in people {
        sheet.text(row, 0, NAME, person.name);
        sheet.merges.push(format!("A{row}:A{}", row + 2));
        let mut hours = 0;
        for day in 1..=DAYS {
            let shift = (person.plan)(day);
            hours += worked(shift);
            match shift {
                Shift::Free => {
                    for line in 0..3 {
                        sheet.set(row + line, day, TIME, Content::Empty);
                    }
                }
                Shift::Work(from, to) => {
                    for (line, value) in [from, to, worked(shift)].into_iter().enumerate() {
                        let value = Content::Number(day_fraction(value));
                        sheet.set(row + line as u32, day, TIME, value);
                    }
                }
                Shift::Code(code, style) => {
                    sheet.text(row, day, style, code);
                    sheet.set(row + 1, day, style, Content::Empty);
                    sheet.set(row + 2, day, TIME, Content::Empty);
                }
                Shift::Split(first, second) => {
                    sheet.text(row, day, PLAIN, first);
                    sheet.text(row + 1, day, PLAIN, second);
                    sheet.set(row + 2, day, TIME, Content::Empty);
                }
            }
        }
        let last = row + 2;
        let formula = format!("SUM(B{last}:AG{last})");
        let total = Result_::Number(day_fraction(hours));
        sheet.set(last, TOTAL, TOTAL_TIME, Content::Formula(formula, total));
        row += 3;
    }

    totals(&mut sheet, row, people);

    let header = row + 4;
    sheet.days(header);
    for (line, (style, label)) in [
        (VACATION, "VACACIONES"),
        (SICK, "BAJA"),
        (COURSE, "CURSO"),
        (PARKING, "PARKING"),
    ]
    .into_iter()
    .enumerate()
    {
        let row = header + 2 + line as u32;
        sheet.set(row, 1, style, Content::Empty);
        sheet.text(row, 2, PLAIN, label);
        for column in 3..=6 {
            sheet.set(row, column, PLAIN, Content::Empty);
        }
        sheet.merges.push(format!("C{row}:G{row}"));
    }
    sheet
}

/// Tres filas de totales a partir de `row`, con fórmulas compartidas.
fn totals(sheet: &mut Sheet, row: u32, people: &[Person]) {
    let last_block = row - 1;
    sheet.text(row, 0, HEADER, "TOTAL HORAS");
    sheet.text(row + 1, 0, HEADER, "DE VACACIONES");
    let sum: Vec<String> = (0..people.len())
        .map(|n| format!("B{}", 5 + 3 * n))
        .collect();
    let mut month = 0;
    for day in 1..=DAYS {
        let shifts = || people.iter().map(|person| (person.plan)(day));
        let hours: u32 = shifts().map(worked).sum();
        month += hours;
        let away = shifts()
            .filter(|shift| matches!(shift, Shift::Code("V", _)))
            .count() as f64;
        let (hours_cell, away_cell) = if day == 1 {
            (
                Content::Master(
                    format!("B{row}:AF{row}"),
                    0,
                    sum.join("+"),
                    day_fraction(hours),
                ),
                Content::Master(
                    format!("B{0}:AF{0}", row + 1),
                    1,
                    format!("COUNTIF(B3:B{last_block},\"V\")"),
                    away,
                ),
            )
        } else {
            (
                Content::Follower(0, day_fraction(hours)),
                Content::Follower(1, away),
            )
        };
        sheet.set(row, day, TOTAL_TIME, hours_cell);
        sheet.set(row + 1, day, PLAIN, away_cell);
    }
    let formula: Vec<String> = (0..people.len())
        .map(|n| format!("AH{}", 5 + 3 * n))
        .collect();
    sheet.set(
        row,
        TOTAL,
        TOTAL_TIME,
        Content::Formula(formula.join("+"), Result_::Number(day_fraction(month))),
    );
    // Los otros tipos de resultado que puede guardar una fórmula.
    sheet.set(
        row + 2,
        0,
        HEADER,
        Content::Formula(
            "CONCATENATE(\"TOTAL \",A1)".to_owned(),
            Result_::Text("TOTAL DICIEMBRE".to_owned()),
        ),
    );
    sheet.set(
        row + 2,
        34,
        PLAIN,
        Content::Formula(format!("AH{row}>0"), Result_::Bool(month > 0)),
    );
    sheet.set(
        row + 2,
        35,
        PLAIN,
        Content::Formula("1/0".to_owned(), Result_::Error("#DIV/0!")),
    );
}

/// La exportación de una sola persona: las horas van como texto y el total, como número.
fn text_hours() -> Sheet {
    let mut sheet = Sheet::new("Cuadrante");
    sheet.days(1);
    sheet.text(3, 0, NAME, ESTEFANIA.name);
    sheet.merges.push("A3:A5".to_owned());
    let mut hours = 0;
    for day in 1..=DAYS {
        let lines = match day {
            21..=23 => ["V", "", ""],
            _ if weekend(day) => ["", "", ""],
            _ => ["23:00:00", "07:00:00", "08:00:00"],
        };
        if lines[2] == "08:00:00" {
            hours += 8;
        }
        for (line, text) in lines.into_iter().enumerate() {
            let row = 3 + line as u32;
            if text.is_empty() {
                sheet.set(row, day, PLAIN, Content::Empty);
            } else {
                sheet.text(row, day, PLAIN, text);
            }
        }
    }
    sheet.set(5, TOTAL, WHOLE, Content::Number(hours.into()));
    sheet
}

fn column_name(column: u32) -> String {
    let letter = |n: u32| char::from(b'A' + n as u8);
    match column {
        0..26 => letter(column).to_string(),
        _ => format!("{}{}", letter(column / 26 - 1), letter(column % 26)),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// La vista, las filas y las columnas de un cuadrante.
const ROSTER_VIEW: &str = "<sheetViews><sheetView workbookViewId=\"0\">\
    <pane ySplit=\"2\" topLeftCell=\"A3\" activePane=\"bottomLeft\" state=\"frozen\"/>\
    </sheetView></sheetViews>";
const ROSTER_FORMAT: &str = "<sheetFormatPr defaultRowHeight=\"15\"/>";
const ROSTER_COLS: &str = "<cols><col min=\"1\" max=\"1\" width=\"36\" customWidth=\"1\"/>\
    <col min=\"2\" max=\"33\" width=\"9.5\" customWidth=\"1\"/>\
    <col min=\"34\" max=\"34\" width=\"11.5\" customWidth=\"1\"/></cols>";

/// El 1 de diciembre de 2026 como número de serie.
const DECEMBER_FIRST: f64 = 46357.0;

/// Un caso por fila: qué es en la columna A y el valor, con su formato, en la B. Los índices de
/// estilo son los de `formats_styles`.
fn formats() -> Sheet {
    let mut sheet = Sheet::new("FORMATOS");
    sheet.view = Some(
        "<sheetViews><sheetView workbookViewId=\"0\"><pane xSplit=\"1\" ySplit=\"1\" \
         topLeftCell=\"B2\" activePane=\"bottomRight\" state=\"frozen\"/></sheetView></sheetViews>",
    );
    sheet.format = Some("<sheetFormatPr defaultColWidth=\"11\" defaultRowHeight=\"15\"/>");
    sheet.cols = Some(
        "<cols><col min=\"1\" max=\"1\" width=\"24\" customWidth=\"1\"/>\
         <col min=\"2\" max=\"2\" width=\"14.5\" customWidth=\"1\"/>\
         <col min=\"3\" max=\"3\" width=\"9\" hidden=\"1\" customWidth=\"1\"/>\
         <col min=\"4\" max=\"5\" width=\"6\" style=\"14\" customWidth=\"1\"/></cols>",
    );
    for (column, title) in ["CASO", "VALOR", "OCULTA"].into_iter().enumerate() {
        sheet.text(1, column as u32, 1, title);
    }
    let text = |text: &str| Content::Text(text.to_owned());
    let cases = [
        ("hora", 2, Content::Number(day_fraction(7))),
        ("hora con cero", 3, Content::Number(day_fraction(7))),
        ("total de horas", 4, Content::Number(day_fraction(160))),
        ("hora de aquí", 5, Content::Number(15.5 / 24.0)),
        ("fecha", 6, Content::Number(DECEMBER_FIRST)),
        ("mes", 7, Content::Number(DECEMBER_FIRST)),
        ("fecha larga", 8, Content::Number(DECEMBER_FIRST)),
        ("entero", 9, Content::Number(1_234_567.0)),
        ("decimal", 10, Content::Number(7.5)),
        ("importe", 11, Content::Number(-1234.5)),
        ("porcentaje", 12, Content::Number(0.125)),
        ("sin formato", PLAIN, Content::Number(0.1 + 0.2)),
        ("formato que no se sabe", 13, Content::Number(1234.5)),
        ("hora escrita como texto", 2, text("23:00:00")),
        ("vacía con color", 14, Content::Empty),
        ("fila oculta", PLAIN, Content::Number(1.0)),
        ("color de toda la fila", 16, Content::Empty),
        ("cero que no se ve", 17, Content::Number(0.0)),
        ("centrada", 18, text("V")),
        ("color", 15, text("B")),
        (
            "sí o no",
            PLAIN,
            Content::Formula("1=1".to_owned(), Result_::Bool(true)),
        ),
    ];
    for (row, (case, style, content)) in (2..).zip(cases) {
        let label = if row == 18 { style } else { PLAIN };
        sheet.text(row, 0, label, case);
        // La fila 18 solo tiene la etiqueta: su color es el de la fila.
        if row != 18 {
            sheet.set(row, 1, style, content);
        }
    }
    sheet.rows.insert(17, " hidden=\"1\"");
    sheet.rows.insert(18, " s=\"16\" customFormat=\"1\"");
    sheet
}

/// Los estilos de `formats`: colores de tema (con matiz), de la paleta y directos.
fn formats_styles() -> String {
    let formats: String = [
        (164, "hh:mm"),
        (165, "[h]:mm"),
        (166, r"[$-C0A]h\:mm"),
        (167, r"[$-C0A]mmm\-yy"),
        (168, r"[$-F800]dddd\,\ mmmm\ dd\,\ yyyy"),
        (169, "#,##0.00\\ \"€\";[Red]\\-#,##0.00\\ \"€\""),
        (170, "0;-0;;@"),
    ]
    .iter()
    .map(|(id, code)| {
        format!(
            "<numFmt numFmtId=\"{id}\" formatCode=\"{}\"/>",
            escape(code)
        )
    })
    .collect();
    let font = |bold: &str, color: &str| {
        format!("<font>{bold}<sz val=\"11\"/><color {color}/><name val=\"Calibri\"/></font>")
    };
    let fonts = [
        font("", "theme=\"1\""),
        font("<b/>", "theme=\"0\""),
        font("<b val=\"0\"/>", "indexed=\"12\""),
    ];
    let fill = |color: &str| {
        format!(
            "<fill><patternFill patternType=\"solid\"><fgColor {color}/>\
             <bgColor indexed=\"64\"/></patternFill></fill>"
        )
    };
    let fills = [
        "<fill><patternFill patternType=\"none\"/></fill>".to_owned(),
        "<fill><patternFill patternType=\"gray125\"/></fill>".to_owned(),
        fill("theme=\"4\""),
        fill("theme=\"4\" tint=\"0.7999816888943144\""),
        fill("indexed=\"13\""),
        fill("theme=\"0\" tint=\"-0.1499984740745262\""),
    ];
    // Formato, fuente, relleno y alineación, en el orden de los índices.
    let xfs: String = [
        (0, 0, 0, ""),
        (0, 1, 2, "center"),
        (20, 0, 0, ""),
        (164, 0, 0, ""),
        (165, 0, 0, ""),
        (166, 0, 0, ""),
        (14, 0, 0, ""),
        (167, 0, 0, ""),
        (168, 0, 0, ""),
        (3, 0, 0, ""),
        (2, 0, 0, ""),
        (169, 0, 0, ""),
        (10, 0, 0, ""),
        (11, 0, 0, ""),
        (20, 0, 3, ""),
        (0, 2, 4, ""),
        (0, 0, 5, ""),
        (170, 0, 0, ""),
        (0, 0, 0, "center"),
    ]
    .iter()
    .map(|&(format, font, fill, align)| {
        let start = format!(
            "<xf numFmtId=\"{format}\" fontId=\"{font}\" fillId=\"{fill}\" borderId=\"0\" \
             xfId=\"0\""
        );
        match align {
            "" => format!("{start}/>"),
            _ => format!("{start}><alignment horizontal=\"{align}\"/></xf>"),
        }
    })
    .collect();
    format!(
        "{XML}<styleSheet xmlns=\"{MAIN}\"><numFmts>{formats}</numFmts>\
         <fonts>{}</fonts><fills>{}</fills>\
         <borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\
         <cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/>\
         </cellStyleXfs><cellXfs>{xfs}</cellXfs>\
         <cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/>\
         </cellStyles></styleSheet>",
        fonts.concat(),
        fills.concat()
    )
}

/// Un tema con un primer color de énfasis propio, para que se note si no se lee.
fn theme_xml() -> String {
    let colors: String = [
        ("dk2", "44546A"),
        ("lt2", "E7E6E6"),
        ("accent1", "336699"),
        ("accent2", "ED7D31"),
        ("accent3", "A5A5A5"),
        ("accent4", "FFC000"),
        ("accent5", "5B9BD5"),
        ("accent6", "70AD47"),
        ("hlink", "0563C1"),
        ("folHlink", "954F72"),
    ]
    .iter()
    .map(|(name, rgb)| format!("<a:{name}><a:srgbClr val=\"{rgb}\"/></a:{name}>"))
    .collect();
    format!(
        "{XML}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
         name=\"Propio\"><a:themeElements><a:clrScheme name=\"Propio\">\
         <a:dk1><a:sysClr val=\"windowText\" lastClr=\"000000\"/></a:dk1>\
         <a:lt1><a:sysClr val=\"window\" lastClr=\"FFFFFF\"/></a:lt1>{colors}\
         </a:clrScheme></a:themeElements></a:theme>"
    )
}

const XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";

/// El XML de una hoja. Con `shared`, los textos van a la tabla común; sin ella, en la celda.
fn sheet_xml(sheet: &Sheet, mut shared: Option<&mut Vec<String>>) -> String {
    let rows = sheet.cells.keys().map(|&(row, _)| row).max().unwrap_or(1);
    let columns = sheet.cells.keys().map(|&(_, column)| column).max();
    let mut xml = format!(
        "{XML}<worksheet xmlns=\"{MAIN}\" xmlns:r=\"{RELS}\">\
         <dimension ref=\"A1:{}{rows}\"/>{}{}{}<sheetData>",
        column_name(columns.unwrap_or(0)),
        sheet.view.unwrap_or(ROSTER_VIEW),
        sheet.format.unwrap_or(ROSTER_FORMAT),
        sheet.cols.unwrap_or(ROSTER_COLS),
    );
    let mut open = None;
    for (&(row, column), (style, content)) in &sheet.cells {
        if open != Some(row) {
            if open.is_some() {
                xml.push_str("</row>");
            }
            let attributes = sheet.rows.get(&row).copied().unwrap_or_default();
            xml.push_str(&format!("<row r=\"{row}\"{attributes}>"));
            open = Some(row);
        }
        let start = format!("<c r=\"{}{row}\" s=\"{style}\"", column_name(column));
        let cell = match content {
            Content::Empty => format!("{start}/>"),
            Content::Text(text) => match shared.as_deref_mut() {
                Some(shared) => {
                    let index = shared.iter().position(|t| t == text).unwrap_or_else(|| {
                        shared.push(text.clone());
                        shared.len() - 1
                    });
                    format!("{start} t=\"s\"><v>{index}</v></c>")
                }
                None => format!(
                    "{start} t=\"inlineStr\"><is><t>{}</t></is></c>",
                    escape(text)
                ),
            },
            Content::Number(number) => format!("{start}><v>{number}</v></c>"),
            Content::Formula(formula, result) => {
                let formula = escape(formula);
                let (kind, value) = match result {
                    Result_::Number(number) => ("", number.to_string()),
                    Result_::Text(text) => (" t=\"str\"", escape(text)),
                    Result_::Bool(value) => (" t=\"b\"", u8::from(*value).to_string()),
                    Result_::Error(error) => (" t=\"e\"", escape(error)),
                };
                format!("{start}{kind}><f>{formula}</f><v>{value}</v></c>")
            }
            Content::Master(range, index, formula, value) => format!(
                "{start}><f t=\"shared\" ref=\"{range}\" si=\"{index}\">{}</f><v>{value}</v></c>",
                escape(formula)
            ),
            Content::Follower(index, value) => {
                format!("{start}><f t=\"shared\" si=\"{index}\"/><v>{value}</v></c>")
            }
        };
        xml.push_str(&cell);
    }
    if open.is_some() {
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData>");
    if !sheet.merges.is_empty() {
        xml.push_str(&format!("<mergeCells count=\"{}\">", sheet.merges.len()));
        for range in &sheet.merges {
            xml.push_str(&format!("<mergeCell ref=\"{range}\"/>"));
        }
        xml.push_str("</mergeCells>");
    }
    xml.push_str("</worksheet>");
    xml
}

fn styles_xml() -> String {
    let fill = |color: &str| {
        format!(
            "<fill><patternFill patternType=\"solid\"><fgColor rgb=\"{color}\"/>\
             </patternFill></fill>"
        )
    };
    let fills: String = ["FFD9D9D9", "FFFFFF00", "FFFF0000", "FF00B0F0", "FF92D050"]
        .map(fill)
        .concat();
    let xf = |format: u32, font: u32, fill: u32| {
        format!(
            "<xf numFmtId=\"{format}\" fontId=\"{font}\" fillId=\"{fill}\" borderId=\"0\" \
             xfId=\"0\"/>"
        )
    };
    // En el orden de las constantes `PLAIN`…`WHOLE`.
    let xfs = [
        xf(0, 0, 0),
        xf(0, 1, 2),
        xf(164, 0, 0),
        xf(165, 1, 0),
        xf(0, 1, 0),
        xf(0, 0, 3),
        xf(0, 0, 4),
        xf(0, 0, 5),
        xf(0, 0, 6),
        xf(1, 0, 0),
    ];
    format!(
        "{XML}<styleSheet xmlns=\"{MAIN}\">\
         <numFmts count=\"2\"><numFmt numFmtId=\"164\" formatCode=\"h:mm\"/>\
         <numFmt numFmtId=\"165\" formatCode=\"[h]:mm\"/></numFmts>\
         <fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font>\
         <font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts>\
         <fills count=\"7\"><fill><patternFill patternType=\"none\"/></fill>\
         <fill><patternFill patternType=\"gray125\"/></fill>{fills}</fills>\
         <borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\
         <cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/>\
         </cellStyleXfs><cellXfs count=\"{}\">{}</cellXfs>\
         <cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/>\
         </cellStyles></styleSheet>",
        xfs.len(),
        xfs.concat()
    )
}

/// El libro entero, como lo escribiría una hoja de cálculo.
fn workbook(
    sheets: &[Sheet],
    shared_strings: bool,
    styles: String,
    theme: Option<String>,
) -> Vec<u8> {
    let mut shared = Vec::new();
    let mut parts = Vec::new();
    for (n, sheet) in sheets.iter().enumerate() {
        let xml = sheet_xml(sheet, shared_strings.then_some(&mut shared));
        parts.push((format!("xl/worksheets/sheet{}.xml", n + 1), xml));
    }

    let mut types = format!(
        "{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" \
         ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/xl/workbook.xml\" ContentType=\"{TYPES}.sheet.main+xml\"/>\
         <Override PartName=\"/xl/styles.xml\" ContentType=\"{TYPES}.styles+xml\"/>"
    );
    let mut book = format!("{XML}<workbook xmlns=\"{MAIN}\" xmlns:r=\"{RELS}\"><sheets>");
    let mut links = format!("{XML}<Relationships xmlns=\"{PACKAGE}\">");
    for (n, sheet) in sheets.iter().enumerate() {
        let n = n + 1;
        types.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{n}.xml\" \
             ContentType=\"{TYPES}.worksheet+xml\"/>"
        ));
        book.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>",
            escape(sheet.name)
        ));
        links.push_str(&format!(
            "<Relationship Id=\"rId{n}\" Type=\"{RELS}/worksheet\" \
             Target=\"worksheets/sheet{n}.xml\"/>"
        ));
    }
    book.push_str("</sheets></workbook>");
    let next = sheets.len() + 1;
    links.push_str(&format!(
        "<Relationship Id=\"rId{next}\" Type=\"{RELS}/styles\" Target=\"styles.xml\"/>"
    ));
    if shared_strings {
        types.push_str(&format!(
            "<Override PartName=\"/xl/sharedStrings.xml\" \
             ContentType=\"{TYPES}.sharedStrings+xml\"/>"
        ));
        links.push_str(&format!(
            "<Relationship Id=\"rId{}\" Type=\"{RELS}/sharedStrings\" \
             Target=\"sharedStrings.xml\"/>",
            next + 1
        ));
        let items: String = shared
            .iter()
            .map(|text| format!("<si><t>{}</t></si>", escape(text)))
            .collect();
        parts.push((
            "xl/sharedStrings.xml".to_owned(),
            format!(
                "{XML}<sst xmlns=\"{MAIN}\" uniqueCount=\"{}\">{items}</sst>",
                shared.len()
            ),
        ));
    }
    if let Some(theme) = theme {
        types.push_str(
            "<Override PartName=\"/xl/theme/theme1.xml\" \
             ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>",
        );
        links.push_str(&format!(
            "<Relationship Id=\"rId{}\" Type=\"{RELS}/theme\" Target=\"theme/theme1.xml\"/>",
            next + 2
        ));
        parts.push(("xl/theme/theme1.xml".to_owned(), theme));
    }
    types.push_str("</Types>");
    links.push_str("</Relationships>");

    let root = format!(
        "{XML}<Relationships xmlns=\"{PACKAGE}\"><Relationship Id=\"rId1\" \
         Type=\"{RELS}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"
    );
    let mut all = vec![
        ("[Content_Types].xml".to_owned(), types),
        ("_rels/.rels".to_owned(), root),
        ("xl/workbook.xml".to_owned(), book),
        ("xl/_rels/workbook.xml.rels".to_owned(), links),
        ("xl/styles.xml".to_owned(), styles),
    ];
    all.append(&mut parts);
    zip(&all)
}

fn zip(parts: &[(String, String)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, content) in parts {
        zip.start_file(name.as_str(), options).expect("entrada");
        zip.write_all(content.as_bytes()).expect("escribir");
    }
    zip.finish().expect("cerrar").into_inner()
}

const LARGE_ROWS: u32 = 10_000;
const LARGE_COLUMNS: u32 = 30;

/// Una hoja de 10.000 × 30: nombres, horas, códigos, huecos y un total por fila. Con
/// `as_text`, todo como texto, que es como sale la exportación de una persona.
fn large(as_text: bool) -> Sheet {
    let mut sheet = Sheet::new("Grande");
    for row in 1..=LARGE_ROWS {
        sheet.text(row, 0, NAME, &format!("PERSONA INVENTADA {}", row % 500));
        for column in 1..LARGE_COLUMNS - 1 {
            match (row + column) % 7 {
                0 => sheet.set(row, column, TIME, Content::Empty),
                1 => sheet.text(row, column, VACATION, "V"),
                n if as_text => sheet.text(row, column, TIME, &format!("{:02}:00:00", n + 5)),
                n => sheet.set(row, column, TIME, Content::Number(day_fraction(n + 5))),
            }
        }
        let total = Content::Formula(format!("SUM(B{row}:AC{row})"), Result_::Number(7.5));
        sheet.set(row, LARGE_COLUMNS - 1, TOTAL_TIME, total);
    }
    sheet
}

/// La mediana de 5 lecturas de cada una de las dos variantes.
fn measure() {
    for (label, as_text) in [
        ("números y textos compartidos", false),
        ("todo en línea", true),
    ] {
        let bytes = workbook(&[large(as_text)], !as_text, styles_xml(), None);
        let (mut reading, mut showing): (Vec<f64>, Vec<f64>) = (0..5)
            .map(|_| {
                let start = Instant::now();
                let book = xlsx::read(&bytes).expect("es un XLSX");
                let read = start.elapsed().as_secs_f64() * 1000.0;
                let cells = book.sheets()[0].cells().count();
                assert_eq!(cells, (LARGE_ROWS * LARGE_COLUMNS) as usize);
                let start = Instant::now();
                let table = book.sheets()[0].table().expect("cabe");
                let shown = start.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(table.rows(), LARGE_ROWS as usize);
                (read, shown)
            })
            .unzip();
        reading.sort_by(f64::total_cmp);
        showing.sort_by(f64::total_cmp);
        println!(
            "{label}: leer {:.0} ms (de {:.0} a {:.0}), dar formato {:.0} ms (de {:.0} a {:.0}), \
             archivo de {} kB",
            reading[2],
            reading[0],
            reading[4],
            showing[2],
            showing[0],
            showing[4],
            bytes.len() / 1024
        );
    }
}

/// Cambia celdas de la primera hoja, una detrás de otra, como lo hace la app.
fn change_cells(source: &str, target: &str, changes: impl Iterator<Item = String>) {
    let mut bytes = std::fs::read(source).expect("leer el origen");
    for change in changes {
        let (cell, typed) = change.split_once('=').expect("CELDA=texto");
        let at = xlsx::CellRef::parse(cell).expect("una celda");
        bytes = xlsx::read(&bytes)
            .expect("es un XLSX")
            .edit(&bytes, 0, at, typed)
            .expect("se puede cambiar")
            .expect("cambia");
    }
    std::fs::write(target, &bytes).expect("escribir el destino");
}

/// Una entrada de un ZIP: su nombre, su contenido y sus bytes comprimidos.
struct Entry {
    name: String,
    content: Vec<u8>,
    compressed: Vec<u8>,
}

fn entries(path: &str) -> Vec<Entry> {
    let bytes = std::fs::read(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("es un ZIP");
    (0..zip.len())
        .map(|index| {
            let mut compressed = Vec::new();
            let mut raw = zip.by_index_raw(index).expect("entrada");
            raw.read_to_end(&mut compressed).expect("leer");
            drop(raw);
            let mut content = Vec::new();
            let mut file = zip.by_index(index).expect("entrada");
            let name = file.name().expect("nombre").into_owned();
            file.read_to_end(&mut content).expect("descomprimir");
            Entry {
                name,
                content,
                compressed,
            }
        })
        .collect()
}

/// Si `saved` es lo que da la lógica: las mismas entradas y en el mismo orden que `expected`, con
/// el mismo contenido, y las que no cambian, con los bytes comprimidos de `original`. Lo que se
/// vuelve a comprimir puede salir distinto según el procesador.
fn check(original: &str, expected: &str, saved: &str) -> Result<usize, String> {
    let (original, expected, saved) = (entries(original), entries(expected), entries(saved));
    let names = |all: &[Entry]| all.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    if names(&saved) != names(&expected) || names(&saved) != names(&original) {
        return Err("no tiene las mismas partes".into());
    }
    let mut untouched = 0;
    for ((before, wanted), found) in original.iter().zip(&expected).zip(&saved) {
        if found.content != wanted.content {
            return Err(format!("{} no dice lo que debe", found.name));
        }
        if wanted.content == before.content {
            if found.compressed != before.compressed {
                return Err(format!("{} no se ha copiado tal cual", found.name));
            }
            untouched += 1;
        }
    }
    Ok(untouched)
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("medir") => return measure(),
        Some("cambiar") => {
            let mut args = std::env::args().skip(2);
            let source = args.next().expect("de dónde");
            let target = args.next().expect("a dónde");
            return change_cells(&source, &target, args);
        }
        Some("comprobar") => {
            let paths: Vec<String> = std::env::args().skip(2).collect();
            let [original, expected, saved] = paths.as_slice() else {
                panic!("el origen, lo esperado y lo guardado");
            };
            match check(original, expected, saved) {
                Ok(untouched) => println!("{untouched} partes copiadas tal cual"),
                Err(why) => {
                    println!("{why}");
                    std::process::exit(1);
                }
            }
            return;
        }
        Some("grande") => {
            let path = std::env::args().nth(2).expect("dónde escribirla");
            let bytes = workbook(&[large(false)], true, styles_xml(), None);
            std::fs::write(&path, &bytes).expect("escribir la hoja grande");
            return println!("{path}: {} bytes", bytes.len());
        }
        _ => {}
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/data/xlsx");
    std::fs::create_dir_all(&folder).expect("la carpeta");
    let rosters = [
        roster("RECEPCIÓN", &[ADRIAN, ESTEFANIA, BEGONA, HECTOR]),
        roster("ALMACÉN", &[ESTEFANIA_WEEKENDS, RUBEN, NOEMI]),
        roster("NOCHES", &[ALVARO, BEGONA]),
    ];
    for (name, bytes) in [
        (
            "cuadrante-sintetico.xlsx",
            workbook(&rosters, true, styles_xml(), None),
        ),
        (
            "cuadrante-horas-texto.xlsx",
            workbook(&[text_hours()], false, styles_xml(), None),
        ),
        (
            "formatos.xlsx",
            workbook(&[formats()], true, formats_styles(), Some(theme_xml())),
        ),
    ] {
        std::fs::write(folder.join(name), &bytes).expect("escribir el fixture");
        println!("{name}: {} bytes", bytes.len());
    }
    let folder = folder.with_file_name("xls");
    std::fs::create_dir_all(&folder).expect("la carpeta");
    for (name, bytes) in [
        ("cuadrante-sintetico.xls", xls::roster(&rosters, true)),
        (
            "cuadrante-horas-texto.xls",
            xls::roster(&[text_hours()], false),
        ),
        ("formatos.xls", xls::formats(formats())),
    ] {
        std::fs::write(folder.join(name), &bytes).expect("escribir el fixture");
        println!("{name}: {} bytes", bytes.len());
    }
}

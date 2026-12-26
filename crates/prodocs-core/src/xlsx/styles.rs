//! `styles.xml` y el tema del libro: qué formato, color, negrita y alineación tiene cada estilo.

use std::collections::HashMap;
use std::sync::Arc;

use super::format::{NumberFormat, builtin};
use super::xml::{Element, Xml, attribute, name};
use super::{Align, Color, Error};

/// La paleta de Excel, que los estilos usan por su número.
const PALETTE: [u32; 64] = [
    0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, //
    0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, //
    0x800000, 0x008000, 0x000080, 0x808000, 0x800080, 0x008080, 0xC0C0C0, 0x808080, //
    0x9999FF, 0x993366, 0xFFFFCC, 0xCCFFFF, 0x660066, 0xFF8080, 0x0066CC, 0xCCCCFF, //
    0x000080, 0xFF00FF, 0xFFFF00, 0x00FFFF, 0x800080, 0x800000, 0x008080, 0x0000FF, //
    0x00CCFF, 0xCCFFFF, 0xCCFFCC, 0xFFFF99, 0x99CCFF, 0xFF99CC, 0xCC99FF, 0xFFCC99, //
    0x3366FF, 0x33CCCC, 0x99CC00, 0xFFCC00, 0xFF9900, 0xFF6600, 0x666699, 0x969696, //
    0x003366, 0x339966, 0x003300, 0x333300, 0x993300, 0x993366, 0x333399, 0x333333,
];

/// El color de la paleta de Excel; el 64 y el 65 son los del sistema (letra y fondo).
pub(super) fn indexed(index: usize) -> Option<Color> {
    match index {
        64 => Some(Color::rgb(0x000000)),
        65 => Some(Color::rgb(0xFFFFFF)),
        _ => PALETTE.get(index).map(|&rgb| Color::rgb(rgb)),
    }
}

/// Lo que dice un estilo de celda (una entrada de `cellXfs`).
#[derive(Debug, Clone, Default)]
pub(super) struct Style {
    pub format: Arc<NumberFormat>,
    pub fill: Option<Color>,
    pub color: Option<Color>,
    pub bold: bool,
    /// `None`: la que toque según el valor.
    pub align: Option<Align>,
}

/// Los estilos de un libro.
#[derive(Debug, Default)]
pub(super) struct Styles {
    cells: Vec<Style>,
    plain: Style,
}

impl Styles {
    /// Los de un libro que no los lleva en XML.
    pub fn new(cells: Vec<Style>) -> Styles {
        Styles {
            cells,
            ..Styles::default()
        }
    }

    /// El estilo de un índice; el de una celda sin formato si no existe.
    pub fn get(&self, index: u32) -> &Style {
        self.cells.get(index as usize).unwrap_or(&self.plain)
    }
}

/// Los colores de un tema, en el orden en que los numeran los estilos: fondo 1, texto 1,
/// fondo 2, texto 2, los seis de énfasis y los dos de enlace.
pub(super) type Theme = [Color; 12];

/// El tema de Office, para los libros que no traen el suyo.
pub(super) const OFFICE_THEME: Theme = [
    Color::rgb(0xFFFFFF),
    Color::rgb(0x000000),
    Color::rgb(0xE7E6E6),
    Color::rgb(0x44546A),
    Color::rgb(0x4472C4),
    Color::rgb(0xED7D31),
    Color::rgb(0xA5A5A5),
    Color::rgb(0xFFC000),
    Color::rgb(0x5B9BD5),
    Color::rgb(0x70AD47),
    Color::rgb(0x0563C1),
    Color::rgb(0x954F72),
];

/// Los últimos seis dígitos de un color como `FF4472C4`.
fn hex(text: &str) -> Option<Color> {
    let digits = text.get(text.len().checked_sub(6)?..)?;
    let hex = digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    hex.then(|| u32::from_str_radix(digits, 16).ok())
        .flatten()
        .map(Color::rgb)
}

/// Los colores de `xl/theme/theme1.xml`.
pub(super) fn theme(text: &str, part: &str) -> Result<Theme, Error> {
    let mut xml = Xml::new(text, part);
    xml.root()?;
    let mut theme = OFFICE_THEME;
    while let Some(element) = xml.child()? {
        if name(&element) != "themeElements" {
            xml.skip()?;
            continue;
        }
        while let Some(element) = xml.child()? {
            if name(&element) != "clrScheme" {
                xml.skip()?;
                continue;
            }
            // Van texto 1, fondo 1, texto 2 y fondo 2, pero se numeran primero los fondos.
            for place in [1, 0, 3, 2, 4, 5, 6, 7, 8, 9, 10, 11] {
                if xml.child()?.is_none() {
                    return Ok(theme);
                }
                while let Some(color) = xml.child()? {
                    let value = match name(&color) {
                        "srgbClr" => attribute(&color, "val"),
                        "sysClr" => attribute(&color, "lastClr"),
                        _ => None,
                    };
                    if let Some(value) = value.as_deref().and_then(hex) {
                        theme[place] = value;
                    }
                    xml.skip()?;
                }
            }
            return Ok(theme);
        }
    }
    Ok(theme)
}

/// Aclara (matiz positivo) u oscurece (negativo) un color cambiando su luminosidad.
fn tint(color: Color, tint: f64) -> Color {
    let channels = [color.red, color.green, color.blue].map(|c| f64::from(c) / 255.0);
    let high = channels.into_iter().fold(0.0, f64::max);
    let low = channels.into_iter().fold(1.0, f64::min);
    let light = (high + low) / 2.0;
    let new = if tint < 0.0 {
        light * (1.0 + tint.max(-1.0))
    } else {
        light + (1.0 - light) * tint.min(1.0)
    };
    // Con el mismo tono y saturación, la distancia de cada canal a la luminosidad es
    // proporcional a lo que la saturación deja a esa luminosidad.
    let room = 1.0 - (2.0 * light - 1.0).abs();
    let ratio = match room > 0.0 {
        true => (1.0 - (2.0 * new - 1.0).abs()) / room,
        false => 0.0,
    };
    let [red, green, blue] = channels.map(|c| {
        ((new + (c - light) * ratio) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8
    });
    Color { red, green, blue }
}

/// Un color como lo escriben los estilos, antes de saber la paleta.
#[derive(Debug, Clone, Copy, Default)]
enum Source {
    #[default]
    Automatic,
    Rgb(Color),
    Theme(usize),
    Indexed(usize),
}

#[derive(Debug, Clone, Copy, Default)]
struct Spec {
    source: Source,
    tint: f64,
}

impl Spec {
    fn read(element: &Element<'_>) -> Spec {
        let number = |key| attribute(element, key)?.parse::<usize>().ok();
        let source = if let Some(color) = attribute(element, "rgb").as_deref().and_then(hex) {
            Source::Rgb(color)
        } else if let Some(index) = number("theme") {
            Source::Theme(index)
        } else if let Some(index) = number("indexed") {
            Source::Indexed(index)
        } else {
            Source::Automatic
        };
        let tint = attribute(element, "tint")
            .and_then(|tint| tint.parse().ok())
            .unwrap_or(0.0);
        Spec { source, tint }
    }

    fn resolve(self, theme: &Theme, palette: &[Color]) -> Option<Color> {
        let color = match self.source {
            Source::Automatic => None,
            Source::Rgb(color) => Some(color),
            Source::Theme(index) => theme.get(index).copied(),
            Source::Indexed(index) => palette.get(index).copied().or_else(|| indexed(index)),
        }?;
        Some(match self.tint == 0.0 {
            true => color,
            false => tint(color, self.tint),
        })
    }
}

#[derive(Default)]
struct Font {
    bold: bool,
    color: Spec,
}

/// Una entrada de `cellXfs`, antes de resolver sus índices.
struct Xf {
    format: u32,
    font: usize,
    fill: usize,
    align: Option<Align>,
}

/// Recorre los hijos `wanted` del elemento en curso; a `read` le toca consumirlos.
fn each<'a>(
    xml: &mut Xml<'a>,
    wanted: &str,
    mut read: impl FnMut(&mut Xml<'a>, Element<'a>) -> Result<(), Error>,
) -> Result<(), Error> {
    while let Some(element) = xml.child()? {
        if name(&element) == wanted {
            read(xml, element)?;
        } else {
            xml.skip()?;
        }
    }
    Ok(())
}

fn font(xml: &mut Xml<'_>) -> Result<Font, Error> {
    let mut font = Font::default();
    while let Some(element) = xml.child()? {
        match name(&element) {
            // `<b/>` es negrita; `<b val="0"/>`, no.
            "b" => {
                font.bold = !matches!(attribute(&element, "val").as_deref(), Some("0" | "false"));
            }
            "color" => font.color = Spec::read(&element),
            _ => {}
        }
        xml.skip()?;
    }
    Ok(font)
}

/// El color de un relleno sólido; los tramados y degradados no se pintan.
fn fill(xml: &mut Xml<'_>) -> Result<Spec, Error> {
    let mut color = Spec::default();
    each(xml, "patternFill", |xml, pattern| {
        let solid = attribute(&pattern, "patternType").as_deref() == Some("solid");
        while let Some(element) = xml.child()? {
            if solid && name(&element) == "fgColor" {
                color = Spec::read(&element);
            }
            xml.skip()?;
        }
        Ok(())
    })?;
    Ok(color)
}

fn xf(xml: &mut Xml<'_>, element: &Element<'_>) -> Result<Xf, Error> {
    let number = |key| {
        attribute(element, key)
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0)
    };
    let mut xf = Xf {
        format: number("numFmtId"),
        font: number("fontId") as usize,
        fill: number("fillId") as usize,
        align: None,
    };
    each(xml, "alignment", |xml, alignment| {
        xf.align = match attribute(&alignment, "horizontal").as_deref() {
            Some("left" | "justify") => Some(Align::Left),
            Some("center" | "centerContinuous" | "distributed") => Some(Align::Center),
            Some("right") => Some(Align::Right),
            _ => None,
        };
        xml.skip()
    })?;
    Ok(xf)
}

/// Lee `xl/styles.xml`.
pub(super) fn read(text: &str, part: &str, theme: &Theme) -> Result<Styles, Error> {
    let mut xml = Xml::new(text, part);
    xml.root()?;
    let mut codes = HashMap::new();
    let mut fonts = Vec::new();
    let mut fills = Vec::new();
    let mut xfs = Vec::new();
    let mut palette = Vec::new();
    while let Some(element) = xml.child()? {
        match name(&element) {
            "numFmts" => each(&mut xml, "numFmt", |xml, format| {
                let id = attribute(&format, "numFmtId").and_then(|id| id.parse::<u32>().ok());
                if let (Some(id), Some(code)) = (id, attribute(&format, "formatCode")) {
                    codes.insert(id, code.into_owned());
                }
                xml.skip()
            })?,
            "fonts" => each(&mut xml, "font", |xml, _| {
                fonts.push(font(xml)?);
                Ok(())
            })?,
            "fills" => each(&mut xml, "fill", |xml, _| {
                fills.push(fill(xml)?);
                Ok(())
            })?,
            "cellXfs" => each(&mut xml, "xf", |xml, element| {
                xfs.push(xf(xml, &element)?);
                Ok(())
            })?,
            "colors" => each(&mut xml, "indexedColors", |xml, _| {
                each(xml, "rgbColor", |xml, color| {
                    let color = attribute(&color, "rgb").as_deref().and_then(hex);
                    palette.push(color.unwrap_or_default());
                    xml.skip()
                })
            })?,
            _ => xml.skip()?,
        }
    }
    xml.finish()?;

    // La paleta propia va al final del archivo: los colores se resuelven ahora.
    let mut formats = HashMap::new();
    let cells = xfs
        .into_iter()
        .map(|xf| {
            let format = formats.entry(xf.format).or_insert_with(|| {
                let code = codes.get(&xf.format).map(String::as_str);
                Arc::new(NumberFormat::parse(
                    code.unwrap_or_else(|| builtin(xf.format)),
                ))
            });
            let font = fonts.get(xf.font);
            Style {
                format: Arc::clone(format),
                fill: fills
                    .get(xf.fill)
                    .and_then(|fill| fill.resolve(theme, &palette)),
                color: font.and_then(|font| font.color.resolve(theme, &palette)),
                bold: font.is_some_and(|font| font.bold),
                align: xf.align,
            }
        })
        .collect();
    Ok(Styles {
        cells,
        ..Styles::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_with(body: &str) -> Styles {
        let text = format!("<styleSheet>{body}</styleSheet>");
        read(&text, "xl/styles.xml", &OFFICE_THEME).expect("se lee")
    }

    /// Un estilo por cada color de relleno.
    fn fills(colors: &[&str]) -> Vec<Color> {
        let fills: String = colors
            .iter()
            .map(|color| {
                format!(
                    "<fill><patternFill patternType=\"solid\"><fgColor {color}/>\
                     </patternFill></fill>"
                )
            })
            .collect();
        let xfs: String = (0..colors.len())
            .map(|n| format!("<xf fillId=\"{n}\"/>"))
            .collect();
        let styles = read_with(&format!("<fills>{fills}</fills><cellXfs>{xfs}</cellXfs>"));
        (0..colors.len())
            .map(|n| styles.get(n as u32).fill.expect("relleno"))
            .collect()
    }

    /// Los canales difieren como mucho en 2: Excel redondea por el camino.
    #[track_caller]
    fn close(color: Color, rgb: u32) {
        let expected = Color::rgb(rgb);
        for (a, b) in [
            (color.red, expected.red),
            (color.green, expected.green),
            (color.blue, expected.blue),
        ] {
            assert!(a.abs_diff(b) <= 2, "{color:?} no es {expected:?}");
        }
    }

    #[test]
    fn los_matices_de_un_tema_salen_como_en_excel() {
        // Los colores que Excel da a estas casillas de su paleta de Office.
        for (color, expected) in fills(&[
            "theme=\"4\" tint=\"0.7999816888943144\"",
            "theme=\"4\" tint=\"0.5999938962981048\"",
            "theme=\"4\" tint=\"0.3999755851924192\"",
            "theme=\"4\" tint=\"-0.249977111117893\"",
            "theme=\"4\" tint=\"-0.499984740745262\"",
            "theme=\"0\" tint=\"-0.1499984740745262\"",
            "theme=\"1\" tint=\"0.499984740745262\"",
            "theme=\"9\"",
        ])
        .into_iter()
        .zip([
            0xD9E1F2, 0xB4C6E7, 0x8EA9DB, 0x305496, 0x203764, 0xD9D9D9, 0x808080, 0x70AD47,
        ]) {
            close(color, expected);
        }
    }

    #[test]
    fn colores_directos_de_la_paleta_y_de_una_paleta_propia() {
        assert_eq!(
            fills(&[
                "rgb=\"FF123456\"",
                "indexed=\"10\"",
                "indexed=\"41\"",
                "indexed=\"65\""
            ]),
            [0x123456, 0xFF0000, 0xCCFFFF, 0xFFFFFF].map(Color::rgb)
        );
        let styles = read_with(concat!(
            r#"<fills><fill><patternFill patternType="solid"><fgColor indexed="1"/>"#,
            r#"</patternFill></fill></fills><cellXfs><xf fillId="0"/></cellXfs>"#,
            r#"<colors><indexedColors><rgbColor rgb="00000000"/><rgbColor rgb="00ABCDEF"/>"#,
            r#"</indexedColors></colors>"#,
        ));
        assert_eq!(styles.get(0).fill, Some(Color::rgb(0xABCDEF)));
    }

    #[test]
    fn sin_relleno_solido_no_hay_color_de_fondo() {
        let styles = read_with(concat!(
            r#"<fills><fill><patternFill patternType="none"/></fill>"#,
            r#"<fill><patternFill patternType="gray125"/></fill>"#,
            r#"<fill/></fills>"#,
            r#"<cellXfs><xf fillId="0"/><xf fillId="1"/><xf fillId="2"/><xf fillId="9"/></cellXfs>"#,
        ));
        for n in 0..5 {
            assert_eq!(styles.get(n).fill, None, "{n}");
        }
    }

    #[test]
    fn negrita_alineacion_y_formato_de_cada_estilo() {
        let styles = read_with(concat!(
            r#"<numFmts><numFmt numFmtId="164" formatCode="hh:mm"/></numFmts>"#,
            r#"<fonts><font/><font><b/></font><font><b val="0"/></font></fonts>"#,
            r#"<cellStyleXfs><xf numFmtId="14" fontId="1"/></cellStyleXfs>"#,
            r#"<cellXfs><xf/><xf numFmtId="164" fontId="1"><alignment horizontal="center"/>"#,
            r#"</xf><xf numFmtId="20" fontId="2"><alignment horizontal="general"/></xf>"#,
            r#"<xf><alignment horizontal="right" vertical="top"/></xf></cellXfs>"#,
            r#"<dxfs><dxf><font><b/></font></dxf></dxfs>"#,
        ));
        let look = |n| {
            let style = styles.get(n);
            (style.bold, style.align, style.format.number(0.25, false))
        };
        assert_eq!(look(0), (false, None, "0,25".into()));
        assert_eq!(look(1), (true, Some(Align::Center), "06:00".into()));
        assert_eq!(look(2), (false, None, "6:00".into()));
        assert_eq!(look(3).1, Some(Align::Right));
        assert_eq!(look(99), look(0));
    }

    #[test]
    fn el_tema_se_lee_en_el_orden_de_los_estilos() {
        let colors: String = (1..=10)
            .map(|n| format!("<a:c{n}><a:srgbClr val=\"0000{:02X}\"/></a:c{n}>", n + 2))
            .collect();
        let text = format!(
            "<a:theme xmlns:a=\"a\"><a:themeElements><a:clrScheme>\
             <a:dk1><a:sysClr val=\"windowText\" lastClr=\"000001\"/></a:dk1>\
             <a:lt1><a:sysClr val=\"window\" lastClr=\"000002\"/></a:lt1>{colors}\
             </a:clrScheme></a:themeElements></a:theme>"
        );
        let theme = theme(&text, "xl/theme/theme1.xml").expect("se lee");
        let blues: Vec<u8> = theme.iter().map(|color| color.blue).collect();
        // El XML va texto 1, fondo 1, texto 2, fondo 2; los estilos numeran primero los fondos.
        assert_eq!(blues, [2, 1, 4, 3, 5, 6, 7, 8, 9, 10, 11, 12]);
    }
}

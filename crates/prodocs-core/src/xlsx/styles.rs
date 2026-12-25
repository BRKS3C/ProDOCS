//! `styles.xml` y el tema del libro: qué formato, color, negrita y alineación tiene cada estilo.

use std::sync::Arc;

use super::format::NumberFormat;
use super::{Align, Color, Error};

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

#[derive(Debug, Default)]
pub(super) struct Styles;

/// Los colores de un tema, en el orden en que los numeran los estilos: fondo 1, texto 1,
/// fondo 2, texto 2, los seis de énfasis y los dos de enlace.
pub(super) type Theme = [Color; 12];

pub(super) const OFFICE_THEME: Theme = [Color::rgb(0); 12];

pub(super) fn theme(_text: &str, _part: &str) -> Result<Theme, Error> {
    todo!()
}

pub(super) fn read(_text: &str, _part: &str, _theme: &Theme) -> Result<Styles, Error> {
    todo!()
}

impl Styles {
    /// El estilo de un índice; el de una celda sin formato si no existe.
    pub fn get(&self, _index: u32) -> &Style {
        todo!()
    }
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
            fills(&["rgb=\"FF123456\"", "indexed=\"10\"", "indexed=\"41\"", "indexed=\"65\""]),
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

//! Los formatos de número de Excel (`formatCode`), escritos como los enseña un Excel en
//! español: coma decimal, punto de millares y los meses y días en español.

use std::borrow::Cow;

use super::Color;

#[derive(Debug, Clone, Default)]
pub(super) struct NumberFormat;

impl NumberFormat {
    pub fn parse(_code: &str) -> NumberFormat {
        todo!()
    }

    pub fn number(&self, _value: f64, _date_1904: bool) -> String {
        todo!()
    }

    pub fn text<'a>(&self, _text: &'a str) -> Cow<'a, str> {
        todo!()
    }

    pub fn color(&self, _value: Option<f64>) -> Option<Color> {
        todo!()
    }
}

/// El formato de los que Excel trae de serie y no escribe en el archivo.
pub(super) fn builtin(_id: u32) -> &'static str {
    todo!()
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
        check("#,##0", &[(1_234_567.0, "1.234.567"), (999.5, "1.000"), (0.0, "0")]);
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
            assert_eq!(NumberFormat::parse(code).text("23:00:00"), "23:00:00", "{code}");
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
            &[(160.0 / 24.0, "160:00"), (0.0, "0:00"), (25.5 / 24.0, "25:30")],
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
        for code in ["\"", "\\", "[", "_", "*", ";;;;;;", "[$", "h:mm\"", "0.0.0", "ññ"] {
            let format = NumberFormat::parse(code);
            let _ = format.number(1.5, false);
            let _ = format.text("x");
            let _ = format.color(Some(1.5));
        }
    }
}

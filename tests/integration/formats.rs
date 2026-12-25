//! Lo que enseña cada celda de un XLSX, como lo haría un Excel en español: su texto, su aspecto
//! y la forma de la hoja (anchos, ocultas e inmovilizadas).

use std::io::{Cursor, Write};
use std::path::Path;

use prodocs_core::xlsx::{self, Align, CellRef, Color, Frozen, Look, Sheet, Workbook};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const BLACK: Color = Color::rgb(0x000000);

fn open(name: &str) -> Workbook {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/data/xlsx")
        .join(format!("{name}.xlsx"));
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    xlsx::read(&bytes).expect("es un XLSX")
}

fn at(name: &str) -> CellRef {
    CellRef::parse(name).expect("una referencia")
}

fn text(sheet: &Sheet, name: &str) -> String {
    let cell = at(name);
    sheet.text(cell.row, cell.column).into_owned()
}

fn look(sheet: &Sheet, name: &str) -> Look {
    let cell = at(name);
    sheet.look(cell.row, cell.column)
}

/// Sin color, sin negrita y alineada según su valor.
fn plain(align: Align) -> Look {
    Look {
        fill: None,
        color: None,
        bold: false,
        align,
    }
}

/// Un relleno con la letra negra, que es la de Excel si no se dice otra.
fn filled(rgb: u32, align: Align) -> Look {
    Look {
        fill: Some(Color::rgb(rgb)),
        color: Some(BLACK),
        bold: false,
        align,
    }
}

#[test]
fn las_horas_y_los_totales_de_un_cuadrante_se_leen_como_en_excel() {
    let book = open("cuadrante-sintetico");
    let sheet = &book.sheets()[0];
    for (name, expected) in [
        ("B3", "7:00"),
        ("B4", "15:00"),
        ("B5", "8:00"),
        // Más de 24 horas: no se vuelve a empezar.
        ("AH5", "160:00"),
        ("B15", "24:00"),
        ("A3", "1001 ADRIÁN QUIÑONES VEGA"),
        ("V3", "V"),
        ("K6", "CUR"),
        ("B1", "1"),
        ("B2", "M"),
        ("V16", "1"),
        ("A17", "TOTAL DICIEMBRE"),
        ("AI17", "VERDADERO"),
        ("AJ17", "#¡DIV/0!"),
        ("F3", ""),
        ("A4", ""),
        ("ZZ9000", ""),
    ] {
        assert_eq!(text(sheet, name), expected, "{name}");
    }
    let nights = &book.sheets()[2];
    assert_eq!(text(nights, "B3"), "22:00");
    assert_eq!(text(nights, "B4"), "6:00");
}

#[test]
fn las_horas_guardadas_como_texto_se_ven_como_estan_escritas() {
    let book = open("cuadrante-horas-texto");
    let sheet = &book.sheets()[0];
    assert_eq!(text(sheet, "B3"), "23:00:00");
    assert_eq!(text(sheet, "B4"), "07:00:00");
    assert_eq!(text(sheet, "B5"), "08:00:00");
    assert_eq!(text(sheet, "V3"), "V");
    assert_eq!(text(sheet, "AH5"), "160");
}

#[test]
fn los_colores_la_negrita_y_la_alineacion_de_un_cuadrante() {
    let book = open("cuadrante-sintetico");
    let sheet = &book.sheets()[0];
    let header = Look {
        bold: true,
        ..filled(0xD9D9D9, Align::Right)
    };
    assert_eq!(look(sheet, "B1"), header);
    assert_eq!(
        look(sheet, "A1"),
        Look {
            align: Align::Left,
            ..header
        }
    );
    assert_eq!(
        look(sheet, "A3"),
        Look {
            bold: true,
            ..plain(Align::Left)
        }
    );
    assert_eq!(look(sheet, "B3"), plain(Align::Right));
    assert_eq!(look(sheet, "AI17"), plain(Align::Center));
    assert_eq!(look(sheet, "V3"), filled(0xFFFF00, Align::Left));
    // La leyenda: celdas sin nada más que el color.
    for (name, rgb) in [
        ("B21", 0xFFFF00),
        ("B22", 0xFF0000),
        ("B23", 0x00B0F0),
        ("B24", 0x92D050),
    ] {
        assert_eq!(look(sheet, name), filled(rgb, Align::Left), "{name}");
    }
    assert_eq!(look(sheet, "ZZ9000"), plain(Align::Left));
}

#[test]
fn los_anchos_y_las_filas_de_cabecera_inmovilizadas() {
    let book = open("cuadrante-sintetico");
    let sheet = &book.sheets()[0];
    assert_eq!(sheet.column_width(0), 36.0);
    assert_eq!(sheet.column_width(1), 9.5);
    assert_eq!(sheet.column_width(32), 9.5);
    assert_eq!(sheet.column_width(33), 11.5);
    // Sin ancho propio, el de Excel.
    assert_eq!(sheet.column_width(34), 9.140625);
    assert_eq!(
        sheet.frozen(),
        Frozen {
            rows: 2,
            columns: 0
        }
    );
    assert!((0..sheet.rows()).all(|row| !sheet.row_hidden(row)));
    assert!((0..sheet.columns()).all(|column| !sheet.column_hidden(column)));
}

#[test]
fn una_hoja_se_puede_dar_a_la_rejilla() {
    let book = open("cuadrante-sintetico");
    let table = book.sheets()[0].table().expect("cabe");
    assert_eq!((table.rows(), table.columns()), (24, 36));
    assert_eq!(table.header(0), "A");
    assert_eq!(table.header(33), "AH");
    assert_eq!(table.cell(2, 1), "7:00");
    assert_eq!(table.cell(4, 33), "160:00");
    assert_eq!(table.cell(20, 2), "VACACIONES");
    assert_eq!(table.cell(3, 0), "");
    let sheet = &book.sheets()[0];
    for row in 0..table.rows() {
        for column in 0..table.columns() {
            assert_eq!(table.cell(row, column), sheet.text(row, column));
        }
    }
}

#[test]
fn cada_formato_de_numero_se_ve_como_en_excel() {
    let book = open("formatos");
    let sheet = &book.sheets()[0];
    for (row, expected) in [
        (2, "7:00"),
        (3, "07:00"),
        (4, "160:00"),
        (5, "15:30"),
        (6, "01/12/2026"),
        (7, "dic-26"),
        (8, "martes, 1 de diciembre de 2026"),
        (9, "1.234.567"),
        (10, "7,50"),
        (11, "-1.234,50 €"),
        (12, "12,50%"),
        (13, "0,3"),
        // Lo que no se sabe formatear se ve con su valor, nunca vacío.
        (14, "1234,5"),
        (15, "23:00:00"),
        (16, ""),
        (17, "1"),
        (18, ""),
        // `0;-0;;@` oculta los ceros a propósito.
        (19, ""),
        (20, "V"),
        (21, "B"),
        (22, "VERDADERO"),
    ] {
        assert_eq!(text(sheet, &format!("B{row}")), expected, "fila {row}");
    }
}

#[test]
fn los_colores_del_tema_de_la_paleta_y_del_formato() {
    let book = open("formatos");
    let sheet = &book.sheets()[0];
    // Énfasis 1 del tema del libro, con la letra blanca del tema.
    assert_eq!(
        look(sheet, "A1"),
        Look {
            fill: Some(Color::rgb(0x336699)),
            color: Some(Color::rgb(0xFFFFFF)),
            bold: true,
            align: Align::Center,
        }
    );
    // El mismo, aclarado un 80 %.
    assert_eq!(look(sheet, "B16"), filled(0xD1E0F0, Align::Left));
    // De la paleta: amarillo de fondo y letra azul, que no es negrita.
    assert_eq!(
        look(sheet, "B21"),
        Look {
            color: Some(Color::rgb(0x0000FF)),
            ..filled(0xFFFF00, Align::Left)
        }
    );
    // El `[Red]` de su formato, solo en los negativos.
    assert_eq!(
        look(sheet, "B11"),
        Look {
            color: Some(Color::rgb(0xFF0000)),
            ..plain(Align::Right)
        }
    );
    assert_eq!(look(sheet, "B20"), plain(Align::Center));
}

#[test]
fn el_color_de_una_fila_o_columna_entera_llega_a_las_celdas_sin_escribir() {
    let book = open("formatos");
    let sheet = &book.sheets()[0];
    // Toda la fila 18 en gris (blanco del tema oscurecido un 15 %).
    assert_eq!(look(sheet, "B18"), filled(0xD9D9D9, Align::Left));
    assert_eq!(look(sheet, "Z18"), filled(0xD9D9D9, Align::Left));
    // Las columnas D y E, con su color; en la fila 18 manda el de la fila.
    assert_eq!(look(sheet, "D2"), filled(0xD1E0F0, Align::Left));
    assert_eq!(look(sheet, "E300"), filled(0xD1E0F0, Align::Left));
    assert_eq!(look(sheet, "D18"), filled(0xD9D9D9, Align::Left));
    assert_eq!(look(sheet, "F2"), plain(Align::Left));
}

#[test]
fn filas_y_columnas_ocultas_anchos_y_paneles() {
    let book = open("formatos");
    let sheet = &book.sheets()[0];
    assert!(sheet.row_hidden(16));
    assert!(!sheet.row_hidden(15) && !sheet.row_hidden(17));
    assert!(sheet.column_hidden(2));
    assert!(!sheet.column_hidden(1) && !sheet.column_hidden(3));
    assert_eq!(sheet.column_width(0), 24.0);
    assert_eq!(sheet.column_width(1), 14.5);
    assert_eq!(sheet.column_width(4), 6.0);
    assert_eq!(sheet.column_width(5), 11.0);
    assert_eq!(
        sheet.frozen(),
        Frozen {
            rows: 1,
            columns: 1
        }
    );
    // Las ocultas siguen en la tabla: ocultarlas es cosa de la vista.
    let table = sheet.table().expect("cabe");
    assert_eq!(table.cell(16, 1), "1");
    assert_eq!(table.cell(0, 2), "OCULTA");
}

/// Un libro de una hoja con `body` dentro de `<worksheet>`, `book` dentro de `<workbook>` y,
/// si se dan, los estilos.
fn small(book: &str, body: &str, styles: Option<&str>) -> Workbook {
    let workbook = format!(
        "<workbook xmlns:r=\"r\">{book}<sheets>\
         <sheet name=\"Uno\" sheetId=\"1\" r:id=\"a\"/></sheets></workbook>"
    );
    let mut links =
        "<Relationships><Relationship Id=\"a\" Type=\"x/worksheet\" Target=\"hoja.xml\"/>"
            .to_owned();
    if styles.is_some() {
        links.push_str("<Relationship Id=\"b\" Type=\"x/styles\" Target=\"styles.xml\"/>");
    }
    links.push_str("</Relationships>");
    let sheet = format!("<worksheet>{body}</worksheet>");
    let mut parts = vec![
        ("xl/workbook.xml", workbook.as_str()),
        ("xl/_rels/workbook.xml.rels", links.as_str()),
        ("xl/hoja.xml", sheet.as_str()),
    ];
    if let Some(styles) = styles {
        parts.push(("xl/styles.xml", styles));
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(name, SimpleFileOptions::default())
            .expect("entrada");
        zip.write_all(content.as_bytes()).expect("escribir");
    }
    xlsx::read(&zip.finish().expect("cerrar").into_inner()).expect("se lee")
}

const DATE_STYLE: &str = "<styleSheet><cellXfs><xf numFmtId=\"0\"/><xf numFmtId=\"14\"/>\
                          </cellXfs></styleSheet>";
const DATED: &str = "<sheetData><row><c s=\"1\"><v>1</v></c></row></sheetData>";

#[test]
fn las_fechas_de_un_libro_que_cuenta_desde_1904() {
    let book = small("<workbookPr date1904=\"1\"/>", DATED, Some(DATE_STYLE));
    assert_eq!(text(&book.sheets()[0], "A1"), "02/01/1904");
    let book = small("", DATED, Some(DATE_STYLE));
    assert_eq!(text(&book.sheets()[0], "A1"), "01/01/1900");
}

#[test]
fn sin_estilos_o_con_ellos_rotos_el_libro_se_abre_con_los_valores() {
    for styles in [None, Some("<styleSheet><cellXfs>")] {
        let book = small("", DATED, styles);
        let sheet = &book.sheets()[0];
        assert_eq!(text(sheet, "A1"), "1", "{styles:?}");
        assert_eq!(look(sheet, "A1"), plain(Align::Right));
    }
}

#[test]
fn los_paneles_inmovilizados_no_dependen_de_por_donde_va_la_vista() {
    let frozen = |view: &str| {
        let body = format!("<sheetViews>{view}</sheetViews><sheetData/>");
        small("", &body, None).sheets()[0].frozen()
    };
    let first_row = Frozen {
        rows: 1,
        columns: 0,
    };
    // La esquina del panel es por dónde va el desplazamiento, no dónde acaba lo inmovilizado.
    assert_eq!(
        frozen(
            "<sheetView><pane ySplit=\"1\" topLeftCell=\"A51\" state=\"frozen\"/></sheetView>"
        ),
        first_row
    );
    assert_eq!(
        frozen("<sheetView><pane ySplit=\"1\" state=\"frozenSplit\"/></sheetView>"),
        first_row
    );
    // Una división que se puede mover no inmoviliza nada.
    assert_eq!(
        frozen("<sheetView><pane ySplit=\"1800\" xSplit=\"900\"/></sheetView>"),
        Frozen::default()
    );
    assert_eq!(frozen("<sheetView/>"), Frozen::default());
}

#[test]
fn una_hoja_con_formato_hasta_el_final_no_da_una_tabla_interminable() {
    // Excel escribe celdas sin valor ni color hasta la última fila si se les tocó el formato.
    let body = "<sheetData><row r=\"1\"><c r=\"A1\"><v>1</v></c></row>\
                <row r=\"1048576\"><c r=\"XFD1048576\" s=\"1\"/></row></sheetData>";
    let book = small("", body, Some(DATE_STYLE));
    let sheet = &book.sheets()[0];
    let table = sheet.table().expect("cabe");
    assert_eq!((table.rows(), table.columns()), (1, 1));
}

#[test]
fn una_hoja_que_no_cabe_en_la_rejilla_se_dice() {
    let body = "<sheetData><row r=\"1048576\"><c r=\"XFD1048576\"><v>1</v></c></row>\
                </sheetData>";
    let book = small("", body, None);
    assert_eq!(book.sheets()[0].table(), Err(xlsx::Error::TooLarge));
}

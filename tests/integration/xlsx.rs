//! Leer un XLSX: hojas, valores, fórmulas y celdas combinadas, sobre los dos cuadrantes
//! sintéticos que genera `examples/xlsx_fixtures.rs`.

use std::io::{Cursor, Write};
use std::path::Path;

use prodocs_core::book::Book;
use prodocs_core::document::Document;
use prodocs_core::xlsx::{self, CellRange, CellRef, Error, Formula, Sheet, Value, Workbook};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn open(name: &str) -> Workbook {
    let bytes = fixture(&format!("data/xlsx/{name}.xlsx"));
    xlsx::read(&bytes).expect("es un XLSX")
}

fn roster() -> Workbook {
    open("cuadrante-sintetico")
}

/// La celda `name` («B3») de una hoja.
fn at(name: &str) -> CellRef {
    CellRef::parse(name).expect("una referencia")
}

fn value<'a>(sheet: &'a Sheet, name: &str) -> Value<'a> {
    let cell = at(name);
    sheet.cell(cell.row, cell.column).value
}

fn formula<'a>(sheet: &'a Sheet, name: &str) -> Option<Formula<'a>> {
    let cell = at(name);
    sheet.cell(cell.row, cell.column).formula
}

fn style(sheet: &Sheet, name: &str) -> u32 {
    let cell = at(name);
    sheet.cell(cell.row, cell.column).style
}

fn hours(hours: u32) -> Value<'static> {
    Value::Number(f64::from(hours) / 24.0)
}

fn merges(sheet: &Sheet) -> Vec<String> {
    let mut merges: Vec<String> = sheet.merges().iter().map(CellRange::to_string).collect();
    merges.sort();
    merges
}

#[test]
fn las_hojas_salen_con_su_nombre_y_en_orden() {
    let book = roster();
    let names: Vec<&str> = book.sheets().iter().map(Sheet::name).collect();
    assert_eq!(names, ["RECEPCIÓN", "ALMACÉN", "NOCHES"]);
    assert!(book.sheets().iter().all(|sheet| !sheet.hidden()));
    assert!(!book.date_1904());
}

#[test]
fn cada_hoja_llega_hasta_su_ultima_celda() {
    let book = roster();
    let sheet = &book.sheets()[0];
    // Hasta la fila 24 (la leyenda) y la columna AJ.
    assert_eq!((sheet.rows(), sheet.columns()), (24, 36));
}

#[test]
fn los_dias_estan_arriba_y_repetidos_antes_de_la_leyenda() {
    let book = roster();
    let sheet = &book.sheets()[0];
    for row in [1, 19] {
        let next = row + 1;
        assert_eq!(value(sheet, &format!("A{row}")), Value::Text("DICIEMBRE"));
        assert_eq!(value(sheet, &format!("B{row}")), Value::Number(1.0));
        assert_eq!(value(sheet, &format!("AF{row}")), Value::Number(31.0));
        assert_eq!(value(sheet, &format!("AH{row}")), Value::Text("TOTAL"));
        // El 1 de diciembre de 2026 es martes.
        assert_eq!(value(sheet, &format!("B{next}")), Value::Text("M"));
        assert_eq!(value(sheet, &format!("F{next}")), Value::Text("S"));
    }
}

#[test]
fn las_horas_son_fracciones_de_dia() {
    let book = roster();
    let sheet = &book.sheets()[0];
    assert_eq!(value(sheet, "B3"), hours(7));
    assert_eq!(value(sheet, "B4"), hours(15));
    assert_eq!(value(sheet, "B5"), hours(8));
    // En el turno de noche se sale a las 6.
    let nights = &book.sheets()[2];
    assert_eq!(value(nights, "B3"), hours(22));
    assert_eq!(value(nights, "B4"), hours(6));
    assert_eq!(value(nights, "B5"), hours(8));
}

#[test]
fn los_nombres_y_los_codigos_son_texto() {
    let book = roster();
    let sheet = &book.sheets()[0];
    assert_eq!(value(sheet, "A3"), Value::Text("1001 ADRIÁN QUIÑONES VEGA"));
    assert_eq!(
        value(sheet, "A6"),
        Value::Text("1002 ESTEFANÍA MUÑOZ LARRAÑAGA")
    );
    assert_eq!(value(sheet, "A9"), Value::Text("BEGOÑA IRIARTE SOLÍS"));
    assert_eq!(value(sheet, "V3"), Value::Text("V"));
    assert_eq!(value(sheet, "K6"), Value::Text("CUR"));
    assert_eq!(value(sheet, "B9"), Value::Text("B"));
    assert_eq!(value(sheet, "I12"), Value::Text("PK"));
    // Un texto partido entre la entrada y la salida.
    assert_eq!(value(sheet, "P6"), Value::Text("ASUNTOS"));
    assert_eq!(value(sheet, "P7"), Value::Text("PROPIOS"));
}

#[test]
fn una_celda_vacia_conserva_su_formato() {
    let book = roster();
    let sheet = &book.sheets()[0];
    // Sábado: la celda está escrita, sin valor, con formato de hora.
    assert_eq!(value(sheet, "F3"), Value::Empty);
    assert_eq!(style(sheet, "F3"), style(sheet, "B3"));
    assert_ne!(style(sheet, "F3"), 0);
    // AG no está escrita, y tampoco nada fuera de la hoja.
    assert_eq!(value(sheet, "AG3"), Value::Empty);
    assert_eq!(style(sheet, "AG3"), 0);
    assert_eq!(value(sheet, "ZZ9000"), Value::Empty);
    assert_eq!(formula(sheet, "ZZ9000"), None);
    // Las celdas de la leyenda solo tienen color.
    assert_ne!(style(sheet, "B21"), 0);
    assert_ne!(style(sheet, "B21"), style(sheet, "B22"));
}

#[test]
fn las_celdas_combinadas_y_su_texto_en_la_primera() {
    let book = roster();
    let sheet = &book.sheets()[0];
    assert_eq!(
        merges(sheet),
        [
            "A12:A14", "A3:A5", "A6:A8", "A9:A11", "C21:G21", "C22:G22", "C23:G23", "C24:G24"
        ]
    );
    assert_eq!(value(sheet, "C21"), Value::Text("VACACIONES"));
    assert_eq!(value(sheet, "A4"), Value::Empty);
    let block = sheet
        .merges()
        .iter()
        .find(|range| range.contains(at("A7")))
        .expect("A7 está en un bloque");
    assert_eq!((block.first, block.last), (at("A6"), at("A8")));
    assert!(!block.contains(at("B7")));
    assert_eq!(merges(&book.sheets()[2]).len(), 2 + 4);
}

#[test]
fn una_formula_trae_su_texto_y_el_valor_guardado() {
    let book = roster();
    let sheet = &book.sheets()[0];
    // Adrián: 20 días de 8 horas (23 laborables menos 3 de vacaciones).
    assert_eq!(value(sheet, "AH5"), hours(160));
    assert_eq!(formula(sheet, "AH5"), Some(Formula::Own("SUM(B5:AG5)")));
    assert_eq!(formula(sheet, "B5"), None);
}

#[test]
fn las_formulas_compartidas_senalan_a_la_que_las_define() {
    let book = roster();
    let sheet = &book.sheets()[0];
    assert_eq!(formula(sheet, "B15"), Some(Formula::Own("B5+B8+B11+B14")));
    assert_eq!(formula(sheet, "C15"), Some(Formula::Shared(at("B15"))));
    assert_eq!(formula(sheet, "AF15"), Some(Formula::Shared(at("B15"))));
    // El día 1 trabajan tres (Begoña está de baja).
    assert_eq!(value(sheet, "B15"), hours(24));
    assert_eq!(value(sheet, "C15"), hours(24));
    assert_eq!(
        formula(sheet, "B16"),
        Some(Formula::Own("COUNTIF(B3:B14,\"V\")"))
    );
    assert_eq!(formula(sheet, "V16"), Some(Formula::Shared(at("B16"))));
    assert_eq!(value(sheet, "V16"), Value::Number(1.0));
}

#[test]
fn una_formula_puede_guardar_texto_si_o_no_y_errores() {
    let book = roster();
    let sheet = &book.sheets()[0];
    assert_eq!(value(sheet, "A17"), Value::Text("TOTAL DICIEMBRE"));
    assert_eq!(
        formula(sheet, "A17"),
        Some(Formula::Own("CONCATENATE(\"TOTAL \",A1)"))
    );
    assert_eq!(value(sheet, "AI17"), Value::Bool(true));
    assert_eq!(formula(sheet, "AI17"), Some(Formula::Own("AH15>0")));
    assert_eq!(value(sheet, "AJ17"), Value::Error("#DIV/0!"));
}

#[test]
fn las_celdas_escritas_salen_en_orden_de_lectura() {
    let book = roster();
    let sheet = &book.sheets()[0];
    let cells: Vec<CellRef> = sheet.cells().map(|(at, _)| at).collect();
    assert_eq!(cells.first(), Some(&at("A1")));
    assert_eq!(cells.last(), Some(&at("G24")));
    assert!(
        cells
            .windows(2)
            .all(|pair| (pair[0].row, pair[0].column) < (pair[1].row, pair[1].column))
    );
    for (position, cell) in sheet.cells() {
        assert_eq!(cell, sheet.cell(position.row, position.column));
    }
}

#[test]
fn textos_en_linea_y_horas_como_texto() {
    let book = open("cuadrante-horas-texto");
    assert_eq!(book.sheets().len(), 1);
    let sheet = &book.sheets()[0];
    assert_eq!(sheet.name(), "Cuadrante");
    assert_eq!(merges(sheet), ["A3:A5"]);
    assert_eq!(
        value(sheet, "A3"),
        Value::Text("1002 ESTEFANÍA MUÑOZ LARRAÑAGA")
    );
    assert_eq!(value(sheet, "B1"), Value::Number(1.0));
    assert_eq!(value(sheet, "B3"), Value::Text("23:00:00"));
    assert_eq!(value(sheet, "B4"), Value::Text("07:00:00"));
    assert_eq!(value(sheet, "B5"), Value::Text("08:00:00"));
    assert_eq!(value(sheet, "V3"), Value::Text("V"));
    assert_eq!(value(sheet, "AH5"), Value::Number(160.0));
    assert_eq!(formula(sheet, "AH5"), None);
}

#[test]
fn leer_un_archivo_abierto_no_cambia_sus_bytes() {
    let original = fixture("data/xlsx/cuadrante-sintetico.xlsx");
    let document = Document::read(
        "cuadrante.xlsx".into(),
        original.as_slice(),
        &std::env::temp_dir(),
    )
    .expect("se puede leer");
    xlsx::read(&document.bytes).expect("es un XLSX");
    assert_eq!(*document.bytes, *original);
}

/// El error que da leer `bytes`, comprobando que además se puede explicar.
fn refused(bytes: &[u8]) -> Error {
    let error = xlsx::read(bytes).expect_err("no es un XLSX que se pueda leer");
    assert!(!error.to_string().is_empty());
    error
}

fn zip(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(*name, SimpleFileOptions::default())
            .expect("entrada");
        zip.write_all(content.as_bytes()).expect("escribir");
    }
    zip.finish().expect("cerrar").into_inner()
}

#[test]
fn lo_que_no_es_un_zip_se_dice() {
    assert_eq!(refused(b""), Error::NotZip);
    assert_eq!(refused(b"Nombre;Turno\r\n"), Error::NotZip);
    assert_eq!(
        refused(&fixture("other/bin/todos-los-bytes.bin")),
        Error::NotZip
    );
}

#[test]
fn un_libro_cortado_se_dice() {
    let whole = fixture("data/xlsx/cuadrante-sintetico.xlsx");
    assert_eq!(refused(&whole[..whole.len() / 2]), Error::NotZip);
}

#[test]
fn un_xls_antiguo_o_con_contrasena_se_distingue() {
    // La marca de los contenedores de Office antiguos, que también envuelven los cifrados.
    let mut bytes = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    bytes.resize(1024, 0);
    assert_eq!(refused(&bytes), Error::OldOrProtected);
    assert!(refused(&bytes).to_string().contains("contraseña"));
}

#[test]
fn un_zip_sin_libro_dentro_se_dice() {
    assert_eq!(refused(&zip(&[("leeme.txt", "hola")])), Error::NotWorkbook);
    let rels = concat!(
        r#"<?xml version="1.0"?><Relationships "#,
        r#"xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/"#,
        r#"2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
    );
    let docx = zip(&[("_rels/.rels", rels), ("word/document.xml", "<document/>")]);
    assert_eq!(refused(&docx), Error::NotWorkbook);
}

#[test]
fn una_hoja_que_no_se_puede_leer_se_nombra() {
    let workbook = concat!(
        r#"<workbook xmlns:r="r"><sheets>"#,
        r#"<sheet name="Hoja1" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
    );
    let rels = concat!(
        r#"<Relationships><Relationship Id="rId1" Type="x/worksheet" "#,
        r#"Target="worksheets/sheet1.xml"/></Relationships>"#,
    );
    let broken = zip(&[
        ("xl/workbook.xml", workbook),
        ("xl/_rels/workbook.xml.rels", rels),
        ("xl/worksheets/sheet1.xml", "<worksheet><sheetData><row>"),
    ]);
    let error = refused(&broken);
    assert_eq!(error, Error::Damaged("xl/worksheets/sheet1.xml".into()));
    assert!(error.to_string().contains("xl/worksheets/sheet1.xml"));
    // Y la que falta del ZIP, también.
    let missing = zip(&[
        ("xl/workbook.xml", workbook),
        ("xl/_rels/workbook.xml.rels", rels),
    ]);
    assert_eq!(
        refused(&missing),
        Error::Damaged("xl/worksheets/sheet1.xml".into())
    );
}

#[test]
fn un_excel_binario_no_se_da_por_danado() {
    let rels = concat!(
        r#"<?xml version="1.0"?><Relationships "#,
        r#"xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/"#,
        r#"2006/relationships/officeDocument" Target="xl/workbook.bin"/></Relationships>"#,
    );
    let xlsb = zip(&[
        ("_rels/.rels", rels),
        ("xl/workbook.bin", "\u{83}\u{1}\u{0}"),
    ]);
    assert_eq!(refused(&xlsb), Error::Binary);
    assert!(refused(&xlsb).to_string().contains(".xlsb"));
}

/// Las filas (por su número en la hoja) que quedan a la vista en cada pestaña al buscar, y
/// cuántas coincidencias tiene cada una.
fn focused(book: &Book, query: &str) -> Vec<(Vec<usize>, usize)> {
    (0..book.tabs().count())
        .map(|tab| {
            let found = book.index(tab).search(query).expect("se busca algo");
            let grid = book.focused(tab, &found);
            let rows = (0..grid.rows()).filter_map(|row| grid.row_number(row));
            (rows.collect(), found.matches())
        })
        .collect()
}

/// Lo que se lee en la columna `column` (por sus letras) de la fila `number` al buscar.
fn shown_text(book: &Book, tab: usize, query: &str, column: &str, number: usize) -> String {
    let found = book.index(tab).search(query).expect("se busca algo");
    let grid = book.focused(tab, &found);
    let row = (0..grid.rows())
        .find(|&row| grid.row_number(row) == Some(number))
        .expect("la fila se ve");
    let column = (0..grid.columns())
        .find(|&at| grid.column_label(at) == column)
        .expect("la columna se ve");
    book.cell(&grid, row, column).text
}

fn roster_book(name: &str) -> Book {
    Book::new("cuadrante.xlsx".into(), 1, open(name))
}

#[test]
fn buscar_a_una_persona_deja_en_cada_hoja_las_cabeceras_y_su_bloque_con_su_total() {
    let book = roster_book("cuadrante-sintetico");
    assert_eq!(
        focused(&book, "estefania"),
        [
            (vec![1, 2, 6, 7, 8], 1),
            (vec![1, 2, 3, 4, 5], 1),
            (vec![], 0),
        ]
    );
    assert_eq!(shown_text(&book, 0, "estefania", "AH", 8), "168:00");
    assert_eq!(shown_text(&book, 1, "estefania", "AH", 5), "48:00");
    // La segunda persona de ALMACÉN, con su bloque de la 6 a la 8.
    assert_eq!(
        focused(&book, "rubén"),
        [(vec![], 0), (vec![1, 2, 6, 7, 8], 1), (vec![], 0)]
    );
    assert_eq!(
        focused(&book, "begoña"),
        [
            (vec![1, 2, 9, 10, 11], 1),
            (vec![], 0),
            (vec![1, 2, 6, 7, 8], 1),
        ]
    );
}

#[test]
fn las_filas_sueltas_de_abajo_se_buscan_por_filas() {
    let book = roster_book("cuadrante-sintetico");
    assert_eq!(focused(&book, "vacaciones")[0], (vec![1, 2, 16, 21], 2));
    assert_eq!(focused(&book, "diciembre")[0], (vec![1, 2, 17, 19], 3));
}

#[test]
fn las_horas_guardadas_como_texto_tambien_se_encuentran() {
    let book = roster_book("cuadrante-horas-texto");
    assert_eq!(focused(&book, "23:00"), [(vec![1, 2, 3, 4, 5], 1)]);
}

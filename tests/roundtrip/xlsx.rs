//! Cambiar una celda de un XLSX: se vuelve a leer lo escrito, entendido según el formato de la
//! celda, y del archivo solo cambia lo imprescindible (`PLANS.md`, «Editar celdas de Excel»).

use std::io::{Cursor, Read};
use std::path::Path;

use prodocs_core::xlsx::{self, CellRef, EditError, Sheet, Value, Workbook};
use zip::ZipArchive;

use crate::assert_same;

const ROSTER: &str = "cuadrante-sintetico";
const TEXT_HOURS: &str = "cuadrante-horas-texto";
const FORMATS: &str = "formatos";

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/data/xlsx")
        .join(format!("{name}.xlsx"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn open(bytes: &[u8]) -> Workbook {
    xlsx::read(bytes).expect("es un XLSX")
}

fn at(name: &str) -> CellRef {
    CellRef::parse(name).expect("una referencia")
}

/// El archivo tras escribir `typed` en una celda de la hoja `sheet`.
#[track_caller]
fn typed(bytes: &[u8], sheet: usize, cell: &str, typed: &str) -> Vec<u8> {
    open(bytes)
        .edit(bytes, sheet, at(cell), typed)
        .unwrap_or_else(|error| panic!("{cell} «{typed}»: {error}"))
        .unwrap_or_else(|| panic!("{cell} «{typed}»: no cambia nada"))
}

fn value<'a>(sheet: &'a Sheet, name: &str) -> Value<'a> {
    let at = at(name);
    sheet.cell(at.row, at.column).value
}

fn style(sheet: &Sheet, name: &str) -> u32 {
    let at = at(name);
    sheet.cell(at.row, at.column).style
}

fn shown(sheet: &Sheet, name: &str) -> String {
    let at = at(name);
    sheet.text(at.row, at.column).into_owned()
}

fn input(sheet: &Sheet, name: &str) -> String {
    let at = at(name);
    sheet.input(at.row, at.column)
}

fn time(hours: u32, minutes: u32) -> Value<'static> {
    Value::Number(f64::from(hours * 60 + minutes) / 1440.0)
}

/// Las partes del ZIP en su orden: nombre, bytes comprimidos y contenido.
fn parts(bytes: &[u8]) -> Vec<(String, Vec<u8>, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("un ZIP");
    (0..zip.len())
        .map(|index| {
            let mut raw = Vec::new();
            let mut file = zip.by_index_raw(index).expect("la parte");
            let name = file.name().expect("su nombre").into_owned();
            file.read_to_end(&mut raw).expect("sus bytes");
            drop(file);
            let mut content = Vec::new();
            zip.by_index(index)
                .expect("la parte")
                .read_to_end(&mut content)
                .expect("se descomprime");
            (name, raw, content)
        })
        .collect()
}

fn part(bytes: &[u8], name: &str) -> String {
    let (_, _, content) = parts(bytes)
        .into_iter()
        .find(|(part, _, _)| part == name)
        .unwrap_or_else(|| panic!("no está {name}"));
    String::from_utf8(content).expect("UTF-8")
}

/// Las partes que no tienen los mismos bytes comprimidos, comprobando que siguen las mismas y en
/// el mismo orden.
#[track_caller]
fn changed_parts(before: &[u8], after: &[u8]) -> Vec<String> {
    let (before, after) = (parts(before), parts(after));
    let names = |parts: &[(String, Vec<u8>, Vec<u8>)]| {
        parts
            .iter()
            .map(|(name, _, _)| name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&before), names(&after));
    before
        .into_iter()
        .zip(after)
        .filter(|(before, after)| before.1 != after.1)
        .map(|(before, _)| before.0)
        .collect()
}

/// `after` es `before` con el elemento `<c r="cell" …>` cambiado y nada más. Devuelve el nuevo.
#[track_caller]
fn replaced_cell(before: &str, after: &str, cell: &str) -> String {
    let start = before
        .find(&format!("<c r=\"{cell}\""))
        .expect("la celda estaba");
    let tag = before[start..].find('>').expect("se cierra") + start;
    let end = match before[..tag].ends_with('/') {
        true => tag + 1,
        false => tag + before[tag..].find("</c>").expect("se cierra") + 4,
    };
    let (head, tail) = (&before[..start], &before[end..]);
    assert!(after.starts_with(head), "cambia algo antes de {cell}");
    assert!(after.ends_with(tail), "cambia algo después de {cell}");
    after[head.len()..after.len() - tail.len()].to_owned()
}

/// Comprueba que todas las celdas de todas las hojas menos `except` (hoja, celda) siguen igual.
#[track_caller]
fn same_cells_except(before: &[u8], after: &[u8], except: (usize, &str)) {
    let (before, after) = (open(before), open(after));
    assert_eq!(before.sheets().len(), after.sheets().len());
    for (number, (old, new)) in before.sheets().iter().zip(after.sheets()).enumerate() {
        assert_eq!(old.name(), new.name());
        assert_eq!(old.merges(), new.merges());
        let rows = old.rows().max(new.rows()) + 1;
        let columns = old.columns().max(new.columns()) + 1;
        for row in 0..rows {
            for column in 0..columns {
                if number == except.0 && at(except.1) == (CellRef { row, column }) {
                    continue;
                }
                assert_eq!(
                    old.cell(row, column),
                    new.cell(row, column),
                    "hoja {number}, {}",
                    CellRef { row, column }
                );
            }
        }
    }
}

#[test]
fn aceptar_lo_que_ya_habia_no_cambia_ni_un_byte() {
    for name in [ROSTER, TEXT_HOURS, FORMATS] {
        let bytes = fixture(name);
        let book = open(&bytes);
        for (number, sheet) in book.sheets().iter().enumerate() {
            for row in 0..sheet.rows() + 2 {
                for column in 0..sheet.columns() + 2 {
                    if sheet.locked(row, column).is_some() {
                        continue;
                    }
                    let cell = CellRef { row, column };
                    let text = sheet.input(row, column);
                    assert_eq!(
                        book.edit(&bytes, number, cell, &text),
                        Ok(None),
                        "{name}, hoja {number}, {cell} «{text}»"
                    );
                }
            }
        }
    }
    // Lo mismo escrito de otra manera tampoco es un cambio.
    let bytes = fixture(ROSTER);
    let book = open(&bytes);
    for text in ["7:00", "07:00", "7:00:00"] {
        assert_eq!(book.edit(&bytes, 0, at("B3"), text), Ok(None), "{text}");
    }
}

#[test]
fn lo_que_se_ofrece_para_editar_es_lo_que_hay() {
    let book = open(&fixture(ROSTER));
    let sheet = &book.sheets()[0];
    assert_eq!(input(sheet, "B3"), "7:00");
    assert_eq!(input(sheet, "A3"), "1001 ADRIÁN QUIÑONES VEGA");
    assert_eq!(input(sheet, "B1"), "1");
    assert_eq!(input(sheet, "F3"), "");

    let book = open(&fixture(TEXT_HOURS));
    assert_eq!(input(&book.sheets()[0], "B3"), "23:00:00");

    let book = open(&fixture(FORMATS));
    let sheet = &book.sheets()[0];
    assert_eq!(input(sheet, "B4"), "160:00");
    // Una fecha, aunque se vea solo el mes o con letra.
    assert_eq!(input(sheet, "B7"), "01/12/2026");
    assert_eq!(input(sheet, "B8"), "01/12/2026");
    // Los números, sin puntos de millares ni decimales de relleno.
    assert_eq!(input(sheet, "B9"), "1234567");
    assert_eq!(input(sheet, "B10"), "7,5");
    assert_eq!(input(sheet, "B11"), "-1234,5");
    assert_eq!(input(sheet, "B12"), "12,5%");
    assert_eq!(input(sheet, "B22"), "VERDADERO");
}

#[test]
fn en_una_celda_de_horas_se_escriben_horas() {
    let bytes = fixture(ROSTER);
    for (text, expected, seen) in [
        ("23:00", time(23, 0), "23:00"),
        ("6:45", time(6, 45), "6:45"),
        // Con los espacios que deja el teclado.
        (" 15:30 ", time(15, 30), "15:30"),
        // Un número suelto en una celda de horas son horas, no días.
        ("8", time(8, 0), "8:00"),
        ("7,5", time(7, 30), "7:30"),
        // Lo que no es una hora, se queda como texto.
        ("V", Value::Text("V"), "V"),
        ("7-15", Value::Text("7-15"), "7-15"),
        ("25:99", Value::Text("25:99"), "25:99"),
    ] {
        let edited = typed(&bytes, 0, "B3", text);
        let book = open(&edited);
        let sheet = &book.sheets()[0];
        assert_eq!(value(sheet, "B3"), expected, "«{text}»");
        assert_eq!(shown(sheet, "B3"), seen, "«{text}»");
        assert_eq!(style(sheet, "B3"), 2, "«{text}»");
    }
}

#[test]
fn donde_no_hay_formato_de_hora_una_hora_es_texto_y_un_numero_es_un_numero() {
    let bytes = fixture(ROSTER);
    for (cell, text, expected) in [
        // La «V» de vacaciones está en una celda sin formato de número.
        ("V3", "7:00", Value::Text("7:00")),
        ("V3", "12", Value::Number(12.0)),
        ("B1", "7,5", Value::Number(7.5)),
        ("B1", "-1.234,5", Value::Number(-1234.5)),
        // Lo que perdería algo al volverlo número se queda como está escrito.
        ("B1", "007", Value::Text("007")),
        ("B1", "12345678901234567", Value::Text("12345678901234567")),
        ("B1", "7.5", Value::Text("7.5")),
        ("B1", "12/05/2026", Value::Text("12/05/2026")),
        ("B1", "  ", Value::Text("  ")),
    ] {
        let edited = typed(&bytes, 0, cell, text);
        let book = open(&edited);
        assert_eq!(value(&book.sheets()[0], cell), expected, "{cell} «{text}»");
    }
}

#[test]
fn en_un_libro_con_las_horas_como_texto_las_horas_siguen_siendo_texto() {
    let bytes = fixture(TEXT_HOURS);
    // Donde había una hora y en una celda vacía de un sábado.
    for cell in ["B3", "F3"] {
        for text in ["22:00", "22:00:00"] {
            let edited = typed(&bytes, 0, cell, text);
            let book = open(&edited);
            assert_eq!(value(&book.sheets()[0], cell), Value::Text(text), "{cell}");
        }
    }
    // El total del mes es un número y lo sigue siendo.
    let edited = typed(&bytes, 0, "AH5", "168");
    let book = open(&edited);
    assert_eq!(value(&book.sheets()[0], "AH5"), Value::Number(168.0));

    // Y en una celda de horas que guarda la hora como texto, sigue siendo texto.
    let edited = typed(&fixture(FORMATS), 0, "B15", "22:00");
    let book = open(&edited);
    assert_eq!(value(&book.sheets()[0], "B15"), Value::Text("22:00"));
}

#[test]
fn fechas_porcentajes_y_numeros_segun_su_celda() {
    let bytes = fixture(FORMATS);
    for (cell, text, expected, seen) in [
        ("B2", "23:00", time(23, 0), "23:00"),
        ("B3", "7:05", time(7, 5), "07:05"),
        ("B4", "160:30", time(160, 30), "160:30"),
        ("B6", "24/12/2026", Value::Number(46380.0), "24/12/2026"),
        ("B6", "5/1/27", Value::Number(46392.0), "05/01/2027"),
        ("B6", "31/02/2026", Value::Text("31/02/2026"), "31/02/2026"),
        ("B6", "7:00", Value::Text("7:00"), "7:00"),
        ("B7", "15/01/2027", Value::Number(46402.0), "ene-27"),
        ("B9", "2.500", Value::Number(2500.0), "2.500"),
        ("B10", "-4", Value::Number(-4.0), "-4,00"),
        ("B12", "7%", Value::Number(0.07), "7,00%"),
        ("B12", "50", Value::Number(0.5), "50,00%"),
        ("B13", "verdadero", Value::Bool(true), "VERDADERO"),
    ] {
        let edited = typed(&bytes, 0, cell, text);
        let book = open(&edited);
        let sheet = &book.sheets()[0];
        assert_eq!(value(sheet, cell), expected, "{cell} «{text}»");
        assert_eq!(shown(sheet, cell), seen, "{cell} «{text}»");
        same_cells_except(&bytes, &edited, (0, cell));
    }
}

#[test]
fn una_celda_vaciada_conserva_su_formato_y_admite_lo_que_tenia() {
    for name in [ROSTER, TEXT_HOURS, FORMATS] {
        let bytes = fixture(name);
        let book = open(&bytes);
        let sheet = &book.sheets()[0];
        for (cell, had) in sheet.cells() {
            if had.value == Value::Empty || sheet.locked(cell.row, cell.column).is_some() {
                continue;
            }
            // La hora guardada como texto en una celda de horas: una vez vacía, ya no hay nada
            // que diga que iba como texto, y manda el formato de la celda.
            if name == FORMATS && cell == at("B15") {
                continue;
            }
            let reference = cell.to_string();
            let text = sheet.input(cell.row, cell.column);
            let cleared = typed(&bytes, 0, &reference, "");
            let empty = open(&cleared);
            assert_eq!(value(&empty.sheets()[0], &reference), Value::Empty);
            assert_eq!(style(&empty.sheets()[0], &reference), had.style);
            let back = typed(&cleared, 0, &reference, &text);
            let again = open(&back);
            let found = again.sheets()[0].cell(cell.row, cell.column);
            match (had.value, found.value) {
                (Value::Number(old), Value::Number(new)) => assert!(
                    (old - new).abs() <= old.abs() * 1e-12,
                    "{name} {reference}: {new} en vez de {old}"
                ),
                (old, new) => assert_eq!(new, old, "{name} {reference} «{text}»"),
            }
            assert_eq!(found.style, had.style);
        }
    }
}

#[test]
fn solo_cambian_la_hoja_y_el_aviso_de_recalcular() {
    let original = fixture(ROSTER);
    let edited = typed(&original, 0, "B3", "8:30");
    assert_eq!(
        changed_parts(&original, &edited),
        ["xl/workbook.xml", "xl/worksheets/sheet1.xml"]
    );
    let cell = replaced_cell(
        &part(&original, "xl/worksheets/sheet1.xml"),
        &part(&edited, "xl/worksheets/sheet1.xml"),
        "B3",
    );
    assert!(cell.starts_with("<c r=\"B3\" s=\"2\">"), "{cell}");
    assert!(cell.ends_with("</v></c>"), "{cell}");
    same_cells_except(&original, &edited, (0, "B3"));

    // En el libro, lo único nuevo es que Excel tiene que recalcular al abrirlo.
    let before = part(&original, "xl/workbook.xml");
    let after = part(&edited, "xl/workbook.xml");
    assert_eq!(
        after,
        before.replace("</sheets>", "</sheets><calcPr fullCalcOnLoad=\"1\"/>")
    );
    // Y con otro cambio ya no hay que tocarlo más.
    let twice = typed(&edited, 0, "B4", "16:30");
    assert_eq!(changed_parts(&edited, &twice), ["xl/worksheets/sheet1.xml"]);
    // En otra hoja cambia esa hoja.
    let other = typed(&original, 2, "B3", "21:00");
    assert_eq!(
        changed_parts(&original, &other),
        ["xl/workbook.xml", "xl/worksheets/sheet3.xml"]
    );
    same_cells_except(&original, &other, (2, "B3"));
}

#[test]
fn sin_formulas_no_hay_nada_que_recalcular() {
    let original = fixture(TEXT_HOURS);
    let edited = typed(&original, 0, "B3", "22:00:00");
    assert_eq!(
        changed_parts(&original, &edited),
        ["xl/worksheets/sheet1.xml"]
    );
    let cell = replaced_cell(
        &part(&original, "xl/worksheets/sheet1.xml"),
        &part(&edited, "xl/worksheets/sheet1.xml"),
        "B3",
    );
    assert!(cell.contains("22:00:00"), "{cell}");
}

#[test]
fn el_texto_nuevo_va_en_la_celda_y_la_tabla_de_textos_no_se_toca() {
    let original = fixture(ROSTER);
    let name = "1009 ÍÑIGO D'ORS & «HIJOS» <2> _x000D_";
    let edited = typed(&original, 0, "A3", name);
    // Cambian la hoja y el libro (para recalcular); `sharedStrings.xml`, no.
    assert_eq!(
        changed_parts(&original, &edited),
        ["xl/workbook.xml", "xl/worksheets/sheet1.xml"]
    );
    let cell = replaced_cell(
        &part(&original, "xl/worksheets/sheet1.xml"),
        &part(&edited, "xl/worksheets/sheet1.xml"),
        "A3",
    );
    assert!(cell.contains("t=\"inlineStr\""), "{cell}");
    let book = open(&edited);
    assert_eq!(value(&book.sheets()[0], "A3"), Value::Text(name));
    // El mismo texto compartido sigue igual en las otras hojas.
    same_cells_except(&original, &edited, (0, "A3"));
}

#[test]
fn se_puede_escribir_donde_no_habia_ninguna_celda() {
    let original = fixture(ROSTER);
    // Entre dos celdas de una fila, al final de una fila y en una fila que no estaba.
    for cell in ["AG3", "AL3", "A18", "C30"] {
        let edited = typed(&original, 0, cell, "nueva");
        let book = open(&edited);
        assert_eq!(
            value(&book.sheets()[0], cell),
            Value::Text("nueva"),
            "{cell}"
        );
        same_cells_except(&original, &edited, (0, cell));
    }

    // Una celda nueva toma el formato de su fila o de su columna, como en Excel.
    let original = fixture(FORMATS);
    let edited = typed(&original, 0, "D5", "9:15");
    let book = open(&edited);
    let sheet = &book.sheets()[0];
    assert_eq!(value(sheet, "D5"), time(9, 15));
    assert_eq!(style(sheet, "D5"), 14);
    let edited = typed(&original, 0, "C18", "x");
    assert_eq!(style(&open(&edited).sheets()[0], "C18"), 16);
}

#[test]
fn en_un_bloque_combinado_se_escribe_en_su_primera_celda() {
    let original = fixture(ROSTER);
    let edited = typed(&original, 0, "A4", "OTRA PERSONA");
    let book = open(&edited);
    let sheet = &book.sheets()[0];
    assert_eq!(value(sheet, "A3"), Value::Text("OTRA PERSONA"));
    assert_eq!(value(sheet, "A4"), Value::Empty);
    assert_eq!(edited, typed(&original, 0, "A3", "OTRA PERSONA"));
}

#[test]
fn una_celda_con_formula_no_se_cambia_y_se_dice_por_que() {
    let bytes = fixture(ROSTER);
    let book = open(&bytes);
    let sheet = &book.sheets()[0];
    // Una propia, la que define una compartida, una que la hereda y una que da texto.
    for cell in ["AH5", "B15", "C15", "A17"] {
        let reference = at(cell);
        assert_eq!(
            sheet.locked(reference.row, reference.column),
            Some(EditError::Formula),
            "{cell}"
        );
        for text in ["8", "", "x"] {
            let error = book
                .edit(&bytes, 0, reference, text)
                .expect_err("tiene una fórmula");
            assert_eq!(error, EditError::Formula);
            assert!(error.to_string().contains("fórmula"), "{error}");
        }
    }
    assert_eq!(sheet.locked(2, 1), None);
}

#[test]
fn una_copia_guardada_en_disco_se_abre_con_el_cambio() {
    let original = fixture(ROSTER);
    let edited = typed(&original, 0, "B3", "9:00");
    let copy = std::env::temp_dir().join(format!("prodocs-celda-{}.xlsx", std::process::id()));
    std::fs::write(&copy, &edited).expect("guardar");
    let found = std::fs::read(&copy).expect("leer");
    std::fs::remove_file(&copy).expect("borrar la copia");
    assert_same(&found, &edited);
    assert_eq!(value(&open(&found).sheets()[0], "B3"), time(9, 0));
    assert_eq!(fixture(ROSTER), original);
}

fn number(sheet: &Sheet, name: &str) -> f64 {
    match value(sheet, name) {
        Value::Number(number) => number,
        other => panic!("{name} es {other:?}"),
    }
}

/// La fila (contando desde 1) de los totales del cuadrante.
fn totals_row(sheet: &Sheet) -> usize {
    (0..sheet.rows())
        .find(|&row| sheet.cell(row, 0).value == Value::Text("TOTAL HORAS"))
        .expect("la fila de totales")
        + 1
}

/// Las celdas que no dicen lo mismo en los dos libros, con su número de hoja si no es la primera.
fn differences(before: &[u8], after: &[u8]) -> Vec<String> {
    let (before, after) = (open(before), open(after));
    let mut found = Vec::new();
    for (number, (old, new)) in before.sheets().iter().zip(after.sheets()).enumerate() {
        for row in 0..old.rows().max(new.rows()) {
            for column in 0..old.columns().max(new.columns()) {
                if old.cell(row, column) != new.cell(row, column) {
                    let cell = CellRef { row, column };
                    found.push(match number {
                        0 => cell.to_string(),
                        _ => format!("{number}!{cell}"),
                    });
                }
            }
        }
    }
    found
}

#[test]
fn los_totales_del_cuadrante_quedan_al_dia_y_solo_cambian_ellos() {
    let original = fixture(ROSTER);
    let book = open(&original);
    let sheet = &book.sheets()[0];
    let totals = totals_row(sheet);
    // B5: las horas que la primera persona trabaja el día 1. Suman en su total del mes (AH5), en
    // el total de ese día y en el total de todos.
    let change = book
        .change(&original, 0, at("B5"), "12")
        .expect("se puede")
        .expect("cambia");
    assert_eq!(change.stale, []);
    assert!(!change.uncounted);
    assert_eq!(
        changed_parts(&original, &change.bytes),
        ["xl/workbook.xml", "xl/worksheets/sheet1.xml"]
    );
    let after = open(&change.bytes);
    let after = &after.sheets()[0];
    let more = 0.5 - number(sheet, "B5");
    let sums = [
        "AH5".to_owned(),
        format!("B{totals}"),
        format!("AH{totals}"),
    ];
    for name in &sums {
        let expected = number(sheet, name) + more;
        let found = number(after, name);
        assert!(
            (found - expected).abs() < 1e-9,
            "{name}: {found} en vez de {expected}"
        );
    }
    let mut expected = vec!["B5".to_owned()];
    expected.extend(sums);
    assert_eq!(differences(&original, &change.bytes), expected);
}

#[test]
fn una_v_de_vacaciones_cuenta_en_el_total_de_su_dia() {
    let original = fixture(ROSTER);
    let book = open(&original);
    let sheet = &book.sheets()[0];
    let away = format!("B{}", totals_row(sheet) + 1);
    let change = book
        .change(&original, 0, at("B3"), "V")
        .expect("se puede")
        .expect("cambia");
    assert_eq!(change.stale, []);
    assert_eq!(
        number(&open(&change.bytes).sheets()[0], &away),
        number(sheet, &away) + 1.0
    );
    assert_eq!(
        differences(&original, &change.bytes),
        ["B3".to_owned(), away]
    );
}

#[test]
fn del_cuadrante_solo_queda_en_duda_lo_que_no_se_sabe_calcular() {
    let original = fixture(ROSTER);
    let book = open(&original);
    let below = at(&format!("A{}", totals_row(&book.sheets()[0]) + 2));
    // El letrero que junta «TOTAL » con lo que diga A1.
    let change = book
        .change(&original, 0, at("A1"), "ENERO")
        .expect("se puede")
        .expect("cambia");
    assert_eq!(change.stale, [(0, below)]);
    assert_eq!(differences(&original, &change.bytes), ["A1".to_owned()]);
}

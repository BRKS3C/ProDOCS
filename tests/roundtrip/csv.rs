//! Cambiar una celda de un CSV o un TSV: del archivo solo cambian los bytes de esa celda. Las
//! comillas que había se conservan y solo se ponen otras si hacen falta, y la codificación, la
//! marca de orden y los finales de línea se quedan como estaban (`PLANS.md`, «Editar celdas de
//! CSV y TSV»). Se escribieron antes que la edición.

use std::path::Path;

use prodocs_core::book::{Book, Target};
use prodocs_core::content::{Content, prepare};
use prodocs_core::document::{Document, MEMORY_LIMIT};
use prodocs_core::xlsx::{CellRef, EditError};

use crate::{Dice, assert_same, changed, utf16};

const PEOPLE: &str = "turnos-punto-y-coma-utf8-bom.csv";
const CITIES: &str = "ciudades-coma-utf8.csv";
const PRICES: &str = "precios-windows-1252.csv";
const STOCK: &str = "inventario-utf16le-bom.tsv";

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/data/csv")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn read(name: &str, bytes: &[u8]) -> Book {
    let document =
        Document::read(name.into(), bytes, &std::env::temp_dir()).expect("se puede leer");
    match prepare(document, 48) {
        Content::Book(book) => {
            assert!(book.is_table(), "{name}");
            book
        }
        Content::Rows(view) => panic!("{name} se ve como texto: {:?}", view.notice()),
        Content::Pdf(_) => panic!("{name} se ve como PDF"),
        Content::Rich(_) => panic!("{name} se ve como documento"),
        Content::Archive(_) => panic!("{name} se ve como ZIP"),
    }
}

/// Un archivo abierto en el que se puede escribir.
fn open(name: &str, bytes: &[u8]) -> Book {
    let mut book = read(name, bytes);
    book.allow_saving();
    book
}

/// Lo que se escribiría en el archivo al guardar.
fn saved(book: &Book) -> Vec<u8> {
    book.snapshot().expect("hay archivo").bytes.to_vec()
}

fn target_at(book: &Book, row: usize, column: usize) -> Result<Target, EditError> {
    book.target(&book.grid(0), row, column).expect("hay celda")
}

fn target(book: &Book, cell: &str) -> Target {
    let at = CellRef::parse(cell).expect("una referencia");
    target_at(book, at.row, at.column).expect("se puede cambiar")
}

/// Lo que se ofrece para cambiar una celda: lo que hay en ella.
fn value(book: &Book, cell: &str) -> String {
    target(book, cell).text
}

/// Todas las celdas, fila a fila, con lo que hay en cada una.
fn cells(book: &Book) -> Vec<Vec<String>> {
    let grid = book.grid(0);
    (0..grid.rows())
        .map(|row| {
            (0..grid.columns())
                .map(|column| target_at(book, row, column).expect("se puede cambiar").text)
                .collect()
        })
        .collect()
}

/// Escribe `typed` en una celda, que tiene que cambiar el archivo.
#[track_caller]
fn write(book: &mut Book, cell: &str, typed: &str) {
    let target = target(book, cell);
    let changed = book
        .change(&target, typed)
        .unwrap_or_else(|error| panic!("{cell} «{typed}»: {error}"));
    assert!(changed, "{cell} «{typed}»: no cambia nada");
}

/// El archivo tras cambiar una celda de `original`.
#[track_caller]
fn typed(name: &str, original: &[u8], cell: &str, text: &str) -> Vec<u8> {
    let mut book = open(name, original);
    write(&mut book, cell, text);
    saved(&book)
}

/// Lo guardado se vuelve a leer como lo que se ve.
#[track_caller]
fn assert_reopens(name: &str, book: &Book) {
    let fresh = open(name, &saved(book));
    assert_eq!(cells(book), cells(&fresh));
}

#[test]
fn abrir_y_aceptar_cada_celda_sin_cambiarla_no_cambia_ni_un_byte() {
    for name in [PEOPLE, CITIES, PRICES, STOCK] {
        let original = fixture(name);
        let mut book = open(name, &original);
        let grid = book.grid(0);
        for row in 0..grid.rows() {
            for column in 0..grid.columns() {
                let target = target_at(&book, row, column).expect("se puede cambiar");
                let text = target.text.clone();
                assert_eq!(
                    book.change(&target, &text),
                    Ok(false),
                    "{name} {row} {column}"
                );
            }
        }
        assert_same(&saved(&book), &original);
        assert!(!book.has_changes(), "{name}");
    }
}

#[test]
fn cambiar_una_celda_solo_cambia_sus_bytes() {
    let original = fixture(PEOPLE);
    let mut book = open(PEOPLE, &original);
    assert_eq!(value(&book, "C2"), "7,5");
    write(&mut book, "C2", "8,25");
    let expected = changed(&original, b";7,5;", b";8,25;");
    assert_same(&saved(&book), &expected);
    assert!(book.has_changes());
    // La primera celda va detrás de la marca de orden, que se queda.
    write(&mut book, "A1", "Persona");
    let expected = changed(&expected, b"\xEF\xBB\xBFNombre", b"\xEF\xBB\xBFPersona");
    assert_same(&saved(&book), &expected);
    // La última de la última fila.
    write(&mut book, "E6", "menos");
    let expected = changed(&expected, "más".as_bytes(), b"menos");
    assert_same(&saved(&book), &expected);
    assert_reopens(PEOPLE, &book);
}

#[test]
fn las_comillas_que_ya_habia_se_conservan() {
    let original = fixture(PEOPLE);
    let mut book = open(PEOPLE, &original);
    assert_eq!(value(&book, "D4"), "dijo \"vale\"");
    write(&mut book, "D4", "dijo \"no\"");
    let expected = changed(&original, b"\"dijo \"\"vale\"\"\"", b"\"dijo \"\"no\"\"\"");
    assert_same(&saved(&book), &expected);
    // Aunque ya no hagan falta.
    write(&mut book, "D4", "x");
    let expected = changed(&expected, b"\"dijo \"\"no\"\"\"", b"\"x\"");
    assert_same(&saved(&book), &expected);
    write(&mut book, "D4", "");
    let expected = changed(&expected, b"\"x\"", b"\"\"");
    assert_same(&saved(&book), &expected);
    assert_reopens(PEOPLE, &book);
}

#[test]
fn el_salto_de_linea_de_dentro_de_una_celda_se_queda_como_estaba() {
    let original = fixture(PEOPLE);
    let mut book = open(PEOPLE, &original);
    assert_eq!(value(&book, "D3"), "cambia; ver\nel cuadro");
    write(&mut book, "D3", "cambia; ver\nel cuadro nuevo");
    let expected = changed(&original, b"el cuadro\"", b"el cuadro nuevo\"");
    assert_same(&saved(&book), &expected);
    // Una línea más: como las de la celda.
    write(&mut book, "D3", "cambia; ver\nel cuadro nuevo\ny otro");
    let expected = changed(&expected, b"nuevo\"", b"nuevo\r\ny otro\"");
    assert_same(&saved(&book), &expected);
    assert_reopens(PEOPLE, &book);
}

#[test]
fn los_finales_de_linea_mezclados_se_quedan() {
    let original = b"a;b\r\n1;2\n3;4\r5;6";
    let after = typed("x.csv", original, "B2", "20");
    assert_same(&after, b"a;b\r\n1;20\n3;4\r5;6");
    let after = typed("x.csv", &after, "B4", "60");
    assert_same(&after, b"a;b\r\n1;20\n3;4\r5;60");
    // Los de dentro de una celda, también si no son iguales.
    let original = b"a;\"uno\r\ndos\ntres\"\n";
    let after = typed("x.csv", original, "B1", "uno\ndos\ntres\ncuatro");
    assert_eq!(&after[..15], b"a;\"uno\r\ndos\ntre");
}

#[test]
fn un_salto_nuevo_es_como_los_del_archivo() {
    let original = fixture(CITIES);
    let after = typed(CITIES, &original, "B2", "1\n2");
    assert_same(&after, &changed(&original, b",123\n", b",\"1\n2\"\n"));
    let original = fixture(PRICES);
    let after = typed(PRICES, &original, "A2", "Café\nsolo");
    assert_same(
        &after,
        &changed(&original, b"Caf\xE9;", b"\"Caf\xE9\r\nsolo\";"),
    );
}

#[test]
fn se_ponen_comillas_solo_si_hacen_falta() {
    let original = fixture(CITIES);
    for (text, written) in [
        ("León, capital", "\"León, capital\""),
        ("Vigo \"centro\"", "Vigo \"centro\""),
        ("\"Vigo\"", "\"\"\"Vigo\"\"\""),
        ("a;b", "a;b"),
        ("a\tb", "a\tb"),
        (" con espacios ", " con espacios "),
    ] {
        let mut book = open(CITIES, &original);
        write(&mut book, "A3", text);
        assert_same(
            &saved(&book),
            &changed(&original, b"Vigo", written.as_bytes()),
        );
        assert_eq!(value(&book, "A3"), text);
        assert_reopens(CITIES, &book);
    }
    // Con punto y coma, una coma no las pide.
    let original = fixture(PEOPLE);
    let after = typed(PEOPLE, &original, "C2", "7,25");
    assert_same(&after, &changed(&original, b";7,5;", b";7,25;"));
    let after = typed(PEOPLE, &original, "C2", "a;b");
    assert_same(&after, &changed(&original, b";7,5;", b";\"a;b\";"));
}

#[test]
fn si_sin_comillas_se_leeria_de_otra_forma_se_ponen() {
    for (original, text, expected) in [
        // Con tantas comas, parecería separado por comas.
        ("a;b\n", "x,y,z", "\"x,y,z\";b\n"),
        // Parecería una página web.
        ("a,b\n1,2\n", "<html>", "\"<html>\",b\n1,2\n"),
    ] {
        let mut book = open("x.csv", original.as_bytes());
        write(&mut book, "A1", text);
        assert_same(&saved(&book), expected.as_bytes());
        assert_eq!(value(&book, "A1"), text);
        assert_reopens("x.csv", &book);
    }
}

#[test]
fn la_codificacion_y_la_marca_se_quedan() {
    let original = fixture(PRICES);
    let after = typed(PRICES, &original, "B2", "1,35 € más");
    assert_same(
        &after,
        &changed(&original, b"1,20 \x80", b"1,35 \x80 m\xE1s"),
    );

    let original = fixture(STOCK);
    let mut book = open(STOCK, &original);
    assert_eq!(value(&book, "B2"), "añil, claro");
    write(&mut book, "B2", "añil, oscuro 🎵");
    let expected = changed(
        &original,
        &utf16("claro", false),
        &utf16("oscuro 🎵", false),
    );
    assert_same(&saved(&book), &expected);
    // El tabulador es el separador: pide comillas.
    write(&mut book, "B3", "mar\trón");
    let expected = changed(
        &expected,
        &utf16("marrón", false),
        &utf16("\"mar\trón\"", false),
    );
    assert_same(&saved(&book), &expected);
    assert_reopens(STOCK, &book);

    let original = [b"\xFE\xFF".to_vec(), utf16("a;b\r\ncañón;2\r\n", true)].concat();
    let after = typed("x.csv", &original, "A2", "cañones");
    assert_same(
        &after,
        &changed(&original, &utf16("cañón", true), &utf16("cañones", true)),
    );
}

#[test]
fn una_letra_que_la_codificacion_no_tiene_se_rechaza_y_se_dice() {
    let original = fixture(PRICES);
    let mut book = open(PRICES, &original);
    let target = target(&book, "B2");
    let error = book
        .change(&target, "1,20 € 日")
        .expect_err("Windows-1252 no tiene esa letra");
    let message = error.to_string();
    assert!(message.contains("Windows-1252"), "{message}");
    assert!(message.contains('日'), "{message}");
    assert_same(&saved(&book), &original);
    assert!(!book.has_changes());
}

#[test]
fn los_bytes_que_no_son_ninguna_letra_sobreviven() {
    let original = b"a\xC3\xB1o;b\xC3\xA9;c\xC3\xAD\n\xFFz;x\n";
    let mut book = open("x.csv", original);
    assert_eq!(value(&book, "A2"), "\u{FFFD}z");
    write(&mut book, "A2", "\u{FFFD}zz");
    assert_same(&saved(&book), &changed(original, b"\xFFz", b"\xFFzz"));
    write(&mut book, "A2", "\u{FFFD};");
    assert_same(&saved(&book), &changed(original, b"\xFFz", b"\"\xFF;\""));
}

#[test]
fn una_celda_que_la_fila_no_tiene_se_escribe_con_los_separadores_justos() {
    let original = fixture(PEOPLE);
    let row = "Peña;mañana".as_bytes();
    for (cell, text, written) in [
        ("C5", "8", "Peña;mañana;8"),
        ("D5", "x", "Peña;mañana;;x"),
        ("E5", "a;b", "Peña;mañana;;;\"a;b\""),
    ] {
        let mut book = open(PEOPLE, &original);
        assert_eq!(value(&book, cell), "");
        write(&mut book, cell, text);
        assert_same(&saved(&book), &changed(&original, row, written.as_bytes()));
        assert_eq!(value(&book, cell), text);
        assert_reopens(PEOPLE, &book);
    }
    // En UTF-16, los separadores también lo son.
    let original = [b"\xFF\xFE".to_vec(), utf16("a;b\r\nc\r\n", false)].concat();
    let after = typed("x.csv", &original, "B2", "d");
    assert_same(
        &after,
        &changed(&original, &utf16("c", false), &utf16("c;d", false)),
    );
}

#[test]
fn vaciar_una_celda_la_deja_sin_nada() {
    let original = fixture(CITIES);
    let after = typed(CITIES, &original, "B3", "");
    assert_same(&after, &changed(&original, b"Vigo,292", b"Vigo,"));
}

#[test]
fn vaciar_la_unica_celda_de_una_fila_no_hace_desaparecer_la_fila() {
    for (original, cell, expected) in [
        ("a\nb", "A2", "a\n\"\""),
        ("a\nb\n", "A2", "a\n\n"),
        // El retorno de antes y el salto de después se juntarían en un solo fin de línea.
        ("a\rb\n", "A2", "a\r\"\"\n"),
        ("a", "A1", "\"\""),
    ] {
        let mut book = open("x.csv", original.as_bytes());
        let rows = book.grid(0).rows();
        write(&mut book, cell, "");
        assert_same(&saved(&book), expected.as_bytes());
        assert_eq!(book.grid(0).rows(), rows);
        assert_eq!(open("x.csv", expected.as_bytes()).grid(0).rows(), rows);
    }
}

#[test]
fn sin_permiso_para_escribir_no_se_cambia() {
    let original = fixture(PEOPLE);
    let book = read(PEOPLE, &original);
    let error = target_at(&book, 1, 0).expect_err("es de solo lectura");
    assert!(error.to_string().contains("no deja escribir"), "{error}");
    assert_same(&saved(&book), &original);
}

#[test]
fn una_celda_demasiado_larga_no_se_cambia_y_se_dice() {
    let long = "x".repeat(40_000);
    let original = format!("a;b\n{long};1\n");
    let book = open("x.csv", original.as_bytes());
    let error = target_at(&book, 1, 0).expect_err("no cabe en el editor");
    assert!(error.to_string().contains("32.767"), "{error}");
    // Tampoco se deja escribir una así.
    let mut book = open("x.csv", original.as_bytes());
    let target = target(&book, "B2");
    let error = book.change(&target, &long).expect_err("demasiado larga");
    assert!(error.to_string().contains("32.767"), "{error}");
    assert_same(&saved(&book), original.as_bytes());
}

#[test]
fn una_fila_cortada_a_media_letra_no_se_toca() {
    // UTF-16 con un byte suelto al final.
    let original = [b"\xFF\xFE".to_vec(), utf16("a;b\nc", false), vec![b'd']].concat();
    let mut book = open("x.csv", &original);
    let at = target_at(&book, 1, 1);
    let outcome = at.and_then(|target| book.change(&target, "e"));
    assert!(outcome.is_err(), "{outcome:?}");
    assert_same(&saved(&book), &original);
}

/// Tras cada cambio se ve lo mismo que al abrir el archivo guardado.
#[test]
fn tras_cambiar_se_ve_lo_mismo_que_al_abrir_lo_guardado() {
    const PIECES: [&str; 11] = [
        "a", "ñ", " ", ",", ";", "\"", "\n", "", "12", "\t", "palabra",
    ];
    let mut text = String::from("id;nombre;nota;horas\r\n");
    for row in 1..=30 {
        let note = ["", "\"a;b\"", "\"uno\r\ndos\"", "sí"][row % 4];
        match row % 5 {
            0 => text.push_str(&format!("{row};persona {row}\r\n")),
            _ => text.push_str(&format!("{row};persona {row};{note};7,5\r\n")),
        }
    }
    let wide = [b"\xFF\xFE".to_vec(), utf16(&text, false)].concat();
    for (seed, original) in [(1, text.into_bytes()), (2, wide)] {
        let mut dice = Dice(seed);
        let mut book = open("x.csv", &original);
        for step in 0..300 {
            let grid = book.grid(0);
            let (row, column) = (dice.roll(grid.rows()), dice.roll(grid.columns()));
            let target = target_at(&book, row, column).expect("se puede cambiar");
            // Unas veces se sustituye y otras se añade a lo que había.
            let mut new = if dice.roll(2) == 0 {
                String::new()
            } else {
                target.text.clone()
            };
            for _ in 0..dice.roll(4) {
                new.push_str(PIECES[dice.roll(PIECES.len())]);
            }
            book.change(&target, &new).expect("se puede escribir");
            assert_eq!(
                target_at(&book, row, column).expect("sigue").text,
                new,
                "semilla {seed}, paso {step}"
            );
            let fresh = open("x.csv", &saved(&book));
            assert_eq!(cells(&book), cells(&fresh), "semilla {seed}, paso {step}");
        }
    }
}

#[test]
fn un_csv_grande_conserva_todo_lo_demas() {
    let mut original = b"id;texto\r\n".to_vec();
    let mut row = 0;
    while original.len() <= MEMORY_LIMIT + 1_000_000 {
        row += 1;
        original.extend(format!("{row:07};registro del año {row:07}\r\n").bytes());
    }
    let mut book = open("x.csv", &original);
    write(&mut book, "B200001", "cambiado; y más largo que antes");
    let expected = changed(
        &original,
        "registro del año 0200000".as_bytes(),
        "\"cambiado; y más largo que antes\"".as_bytes(),
    );
    assert_same(&saved(&book), &expected);
    // Las de después siguen en su sitio.
    assert_eq!(value(&book, "A200002"), "0200001");
    write(&mut book, "A200002", "x");
    let expected = changed(&expected, b"\r\n0200001;", b"\r\nx;");
    assert_same(&saved(&book), &expected);
}

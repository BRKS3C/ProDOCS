//! Abrir, editar y guardar: lo que el usuario no ha tocado conserva sus bytes, incluidas la
//! codificación, la marca de orden y los finales de línea (`CLAUDE.md`, «Fidelidad al guardar»).

mod csv;
mod xlsx;

use std::io;
use std::path::Path;

use prodocs_core::content::{Content, prepare};
use prodocs_core::document::{Document, MEMORY_LIMIT};
use prodocs_core::edit::Fragment;
use prodocs_core::save::replace_content;
use prodocs_core::view::View;

/// Caracteres de ancho: de sobra para que las líneas de los ejemplos no se partan.
const WIDE: usize = 200;

const TEXTS: [&str; 8] = [
    "txt/finales-mezclados-utf8-bom.txt",
    "txt/utf8-con-bytes-rotos.txt",
    "txt/utf16le-bom.txt",
    "txt/utf16be-bom.txt",
    "txt/utf16le-sin-bom.txt",
    "txt/windows-1252.txt",
    "txt/vacio.txt",
    "txt/solo-marca.txt",
];

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/other")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn view_of(bytes: &[u8], width: usize) -> View {
    let document =
        Document::read("prueba".into(), bytes, &std::env::temp_dir()).expect("se puede leer");
    View::new(document, width)
}

/// Un archivo abierto que se puede guardar.
fn open(bytes: &[u8]) -> View {
    let mut view = view_of(bytes, WIDE);
    view.allow_saving();
    view
}

/// Lo que se escribiría en el archivo al guardar.
fn saved(view: &View) -> Vec<u8> {
    view.snapshot().bytes.to_vec()
}

/// Lo que se edita al tocar la línea `line`.
fn line(view: &View, line: usize) -> Fragment {
    let label = line.to_string();
    let row = (0..view.rows())
        .find(|&row| view.row(row).label == label)
        .unwrap_or_else(|| panic!("no hay línea {line}"));
    view.fragment(row).expect("se puede editar")
}

/// Toca una línea y deja `text` en su lugar.
fn write(view: &mut View, number: usize, text: &str) {
    let fragment = line(view, number);
    view.replace(&fragment, text).expect("se puede escribir");
}

/// `original` con `old`, que está una sola vez, cambiado por `new`.
fn changed(original: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let at: Vec<usize> = original
        .windows(old.len())
        .enumerate()
        .filter_map(|(at, window)| (window == old).then_some(at))
        .collect();
    assert_eq!(at.len(), 1, "{old:?} tiene que estar una vez");
    [&original[..at[0]], new, &original[at[0] + old.len()..]].concat()
}

fn utf16(text: &str, big_endian: bool) -> Vec<u8> {
    text.encode_utf16()
        .flat_map(|unit| {
            if big_endian {
                unit.to_be_bytes()
            } else {
                unit.to_le_bytes()
            }
        })
        .collect()
}

#[track_caller]
fn assert_same(found: &[u8], expected: &[u8]) {
    if found != expected {
        let at = found
            .iter()
            .zip(expected)
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| found.len().min(expected.len()));
        let around = |bytes: &[u8]| {
            bytes[at.saturating_sub(16)..bytes.len().min(at + 16)]
                .escape_ascii()
                .to_string()
        };
        panic!(
            "difieren en el byte {at} ({} y {} bytes): «{}» en vez de «{}»",
            found.len(),
            expected.len(),
            around(found),
            around(expected)
        );
    }
}

#[test]
fn opening_and_saving_without_changes_keeps_every_byte() {
    for name in TEXTS.into_iter().chain(["bin/todos-los-bytes.bin"]) {
        let original = fixture(name);
        for width in [20, WIDE] {
            let mut view = view_of(&original, width);
            view.allow_saving();
            assert_same(&saved(&view), &original);
            assert!(!view.has_changes(), "{name}");
        }
    }
}

#[test]
fn accepting_a_line_without_changing_it_changes_nothing() {
    for name in TEXTS {
        let original = fixture(name);
        let mut view = open(&original);
        for row in 0..view.rows() {
            let fragment = view.fragment(row).expect("se puede editar");
            let text = fragment.text.clone();
            view.replace(&fragment, &text).expect("se puede escribir");
        }
        assert_same(&saved(&view), &original);
        assert!(!view.has_changes(), "{name}");
    }
}

#[test]
fn editing_a_line_keeps_the_mark_the_line_ends_and_the_other_lines() {
    let original = fixture("txt/finales-mezclados-utf8-bom.txt");
    let mut view = open(&original);
    assert_eq!(line(&view, 1).text, "Año señalado");
    assert_eq!(line(&view, 3).text, "tercera");
    write(&mut view, 3, "TERCERA línea, cambiada");
    let expected = changed(&original, b"tercera", "TERCERA línea, cambiada".as_bytes());
    assert_same(&saved(&view), &expected);
    assert!(view.has_changes());
    write(&mut view, 1, "Año nuevo");
    let expected = changed(&expected, "Año señalado".as_bytes(), "Año nuevo".as_bytes());
    assert_same(&saved(&view), &expected);
    // Una línea vacía y la última, que no tiene salto.
    write(&mut view, 5, "ya no está vacía");
    write(&mut view, 6, "");
    let expected = changed(
        &expected,
        b"\r\n\r\nsin fin",
        "\r\nya no está vacía\r\n".as_bytes(),
    );
    assert_same(&saved(&view), &expected);
}

#[test]
fn every_kind_of_utf16_is_written_back_the_same_way() {
    for (name, big_endian, note) in [
        ("txt/utf16le-bom.txt", false, "🎵"),
        ("txt/utf16be-bom.txt", true, "🎵"),
        ("txt/utf16le-sin-bom.txt", false, "x"),
    ] {
        let original = fixture(name);
        let mut view = open(&original);
        assert_eq!(line(&view, 2).text, "Iñaki Peña;2026", "{name}");
        write(&mut view, 2, "Iñaki Peña;2027 €");
        let expected = changed(
            &original,
            &utf16("2026", big_endian),
            &utf16("2027 €", big_endian),
        );
        assert_same(&saved(&view), &expected);
        let old = format!("Zoë {note};1999");
        let new = format!("Zoë {note}{note};1999");
        write(&mut view, 3, &new);
        let expected = changed(
            &expected,
            &utf16(&old, big_endian),
            &utf16(&new, big_endian),
        );
        assert_same(&saved(&view), &expected);
    }
}

#[test]
fn windows_1252_is_written_in_windows_1252() {
    let original = fixture("txt/windows-1252.txt");
    let mut view = open(&original);
    assert_eq!(line(&view, 1).text, "Año señalado – “comillas” 5 €");
    write(&mut view, 1, "Año señalado – “citas” 9 € más");
    let expected = changed(
        &original,
        b"comillas\x94 5 \x80",
        b"citas\x94 9 \x80 m\xe1s",
    );
    assert_same(&saved(&view), &expected);
}

#[test]
fn bytes_that_are_not_a_letter_survive_an_edit_of_their_line() {
    let original = fixture("txt/utf8-con-bytes-rotos.txt");
    let mut view = open(&original);
    assert_eq!(
        line(&view, 2).text,
        "antes \u{FFFD}\u{FFFD} medio \u{FFFD} final"
    );
    write(
        &mut view,
        2,
        "ANTES \u{FFFD}\u{FFFD} en medio \u{FFFD} FINAL",
    );
    let expected = changed(
        &original,
        b"antes \xe9\xff medio \x80 final",
        b"ANTES \xe9\xff en medio \x80 FINAL",
    );
    assert_same(&saved(&view), &expected);
    // Si se borra uno de esos signos, los demás siguen siendo los que eran.
    write(&mut view, 2, "ANTES \u{FFFD}\u{FFFD} en medio FINAL");
    let expected = changed(&expected, b"medio \x80 FINAL", b"medio FINAL");
    assert_same(&saved(&view), &expected);

    let original = fixture("txt/windows-1252.txt");
    let mut view = open(&original);
    write(&mut view, 2, "muy roto \u{FFFD} fin!");
    let expected = changed(&original, b"roto \x81 fin", b"muy roto \x81 fin!");
    assert_same(&saved(&view), &expected);

    // Media pareja de UTF-16, sin la otra mitad.
    let original = b"\xFF\xFEa\0\x00\xD8b\0\n\0";
    let mut view = open(original);
    write(&mut view, 1, "A\u{FFFD}B");
    assert_same(&saved(&view), b"\xFF\xFEA\0\x00\xD8B\0\n\0");
}

#[test]
fn new_lines_are_ended_like_the_line_they_come_from() {
    let original = fixture("txt/finales-mezclados-utf8-bom.txt");
    for (number, old, new) in [
        (1, "Año señalado\r\n", "uno\r\ndos\r\n"),
        (2, "segunda línea\n", "uno\ndos\n"),
        (3, "tercera\r", "uno\rdos\r"),
        // La última no tiene salto: como la anterior.
        (6, "sin fin", "uno\r\ndos"),
    ] {
        let mut view = open(&original);
        write(&mut view, number, "uno\ndos");
        let expected = changed(&original, old.as_bytes(), new.as_bytes());
        assert_same(&saved(&view), &expected);
    }
    let mut view = open(b"solo");
    write(&mut view, 1, "solo\r\notra");
    assert_same(&saved(&view), b"solo\notra");
    let original = fixture("txt/utf16le-bom.txt");
    let mut view = open(&original);
    write(&mut view, 1, "uno\ndos");
    let expected = changed(
        &original,
        &utf16("Nombre;Año", false),
        &utf16("uno\r\ndos", false),
    );
    assert_same(&saved(&view), &expected);
}

#[test]
fn deleting_a_line_removes_it_and_its_end_and_nothing_else() {
    let original = fixture("txt/finales-mezclados-utf8-bom.txt");
    for (number, gone) in [
        (1, "Año señalado\r\n"),
        (2, "segunda línea\n"),
        (3, "tercera\r"),
        (6, "sin fin"),
    ] {
        let mut view = open(&original);
        let fragment = line(&view, number);
        view.delete_line(&fragment).expect("se puede borrar");
        assert_same(&saved(&view), &changed(&original, gone.as_bytes(), b""));
        assert!(view.has_changes());
    }
}

#[test]
fn a_letter_the_encoding_cannot_write_is_rejected_and_nothing_changes() {
    let original = fixture("txt/windows-1252.txt");
    let mut view = open(&original);
    let fragment = line(&view, 1);
    let error = view
        .replace(&fragment, "una canción 🎵")
        .expect_err("Windows-1252 no tiene emojis");
    let message = error.to_string();
    assert!(message.contains("Windows-1252"), "{message}");
    assert!(message.contains('🎵'), "{message}");
    assert_same(&saved(&view), &original);
    assert!(!view.has_changes());
}

#[test]
fn an_empty_file_can_be_written() {
    for (name, expected) in [
        ("txt/vacio.txt", &b"hola"[..]),
        ("txt/solo-marca.txt", b"\xEF\xBB\xBFhola"),
    ] {
        let mut view = open(&fixture(name));
        assert_eq!(view.rows(), 0);
        let fragment = view.fragment(0).expect("se puede escribir en él");
        assert_eq!(fragment.text, "");
        view.replace(&fragment, "hola").expect("se puede escribir");
        assert_same(&saved(&view), expected);
        assert_eq!(view.row(0).text, "hola");
    }
}

#[test]
fn without_being_able_to_save_nothing_can_be_edited() {
    let view = view_of(b"uno\ndos\n", WIDE);
    assert!(!view.is_editable());
    assert!(view.fragment(0).is_none());
    assert!(view.description().ends_with("Solo lectura"));

    // Un binario solo se puede ver, aunque se pueda escribir en él.
    let view = open(&fixture("bin/todos-los-bytes.bin"));
    assert!(!view.is_editable());
    assert!(view.fragment(0).is_none());
    assert!(view.description().ends_with("Solo lectura"));
}

#[test]
fn changes_stay_pending_until_those_very_changes_are_saved() {
    let mut view = open(b"uno\ndos\n");
    assert!(!view.has_changes());
    write(&mut view, 1, "1");
    assert!(view.has_changes());
    let snapshot = view.snapshot();
    view.mark_saved(&snapshot);
    assert!(!view.has_changes());

    write(&mut view, 2, "2");
    let snapshot = view.snapshot();
    // Se sigue editando mientras se guarda.
    write(&mut view, 1, "otro");
    assert_same(&snapshot.bytes, b"1\n2\n");
    view.mark_saved(&snapshot);
    assert!(view.has_changes(), "lo último aún no está en el archivo");
    assert_same(&view.saved_bytes(), b"1\n2\n");
}

#[test]
fn a_big_file_keeps_everything_else() {
    let mut original = Vec::with_capacity(MEMORY_LIMIT + 4_000_000);
    let mut number = 0;
    while original.len() <= MEMORY_LIMIT + 1_000_000 {
        number += 1;
        original.extend(format!("registro {number:07} del año\r\n").bytes());
    }
    let mut view = open(&original);
    write(&mut view, 500_000, "cambiado");
    let expected = changed(
        &original,
        "registro 0500000 del año".as_bytes(),
        b"cambiado",
    );
    assert_same(&saved(&view), &expected);
    // Y puede encoger hasta caber en memoria.
    let fragment = line(&view, 2);
    view.delete_line(&fragment).expect("se puede borrar");
    let expected = changed(&expected, "registro 0000002 del año\r\n".as_bytes(), b"");
    assert_same(&saved(&view), &expected);
}

#[test]
fn of_a_huge_line_only_a_piece_is_edited_and_the_rest_stays() {
    let long: String = (0..50_000).map(|n| format!("p{n:05} ")).collect();
    let original = format!("antes\n{long}\ndespués\n").into_bytes();
    let mut view = view_of(&original, 40);
    view.allow_saving();
    let fragment = view.fragment(1_000).expect("se puede editar");
    assert!(!fragment.whole);
    assert_eq!(fragment.line, 2);
    let shown = view.row(1_000).text;
    assert!(fragment.text.contains(&shown), "{shown:?}");
    assert!(
        (shown.len()..5_000).contains(&fragment.text.len()),
        "{}",
        fragment.text.len()
    );
    let new = fragment.text.to_uppercase();
    view.replace(&fragment, &new).expect("se puede escribir");
    let expected = changed(&original, fragment.text.as_bytes(), new.as_bytes());
    assert_same(&saved(&view), &expected);
}

/// Números sin orden, siempre los mismos.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) as usize % sides.max(1)
    }
}

/// Tras editar se ve lo mismo que al abrir el archivo guardado.
#[test]
fn after_editing_the_view_is_the_same_as_opening_the_saved_file() {
    const PIECES: [&str; 10] = [
        "a",
        "ñ",
        " ",
        "\n",
        "palabra ",
        "muy-larga-sin-huecos-ninguno",
        "\t",
        "日本",
        "🎵",
        "",
    ];
    let utf8 = "Año\r\nuno dos tres cuatro cinco seis siete\n\ntercera\rfin".repeat(4);
    let utf16 = [b"\xFF\xFE".to_vec(), utf16(&utf8, false)].concat();
    for (seed, original) in [(1, utf8.into_bytes()), (2, utf16)] {
        let mut dice = Dice(seed);
        let mut view = view_of(&original, 17);
        view.allow_saving();
        for step in 0..250 {
            let row = dice.roll(view.rows());
            let fragment = view.fragment(row).expect("se puede editar");
            if fragment.whole && dice.roll(8) == 0 {
                view.delete_line(&fragment).expect("se puede borrar");
            } else {
                // Unas veces se sustituye y otras se añade a lo que había.
                let mut text = if dice.roll(2) == 0 {
                    String::new()
                } else {
                    fragment.text.clone()
                };
                for _ in 0..dice.roll(6) {
                    text.push_str(PIECES[dice.roll(PIECES.len())]);
                }
                view.replace(&fragment, &text).expect("se puede escribir");
            }
            let fresh = view_of(&saved(&view), 17);
            assert_eq!(view.rows(), fresh.rows(), "semilla {seed}, paso {step}");
            assert_eq!(view.label_width(), fresh.label_width());
            for row in 0..view.rows() {
                assert_eq!(
                    (view.row(row), view.row_start(row)),
                    (fresh.row(row), fresh.row_start(row)),
                    "semilla {seed}, paso {step}, fila {row}"
                );
            }
        }
    }
}

#[test]
fn a_search_after_editing_looks_at_the_new_text() {
    let mut view = open(b"uno\ndos\ntres\ncuatro\ncinco\nseis\nsiete\n");
    assert_eq!(view.matching_rows("siete"), Some(vec![4, 5, 6]));
    write(&mut view, 7, "ocho");
    assert_eq!(view.matching_rows("siete"), Some(vec![]));
    assert_eq!(view.matching_rows("ocho"), Some(vec![4, 5, 6]));
}

#[test]
fn if_writing_fails_what_was_there_is_put_back() {
    let mut file = b"lo de antes".to_vec();
    replace_content(
        |content| {
            file = content.to_vec();
            Ok(())
        },
        b"lo nuevo",
        b"lo de antes",
    )
    .expect("se escribe");
    assert_same(&file, b"lo nuevo");

    let mut file = b"lo de antes".to_vec();
    let mut attempts = 0;
    let error = replace_content(
        |content| {
            attempts += 1;
            if attempts == 1 {
                // Se vacía, escribe la mitad y se queda sin sitio.
                file = content[..content.len() / 2].to_vec();
                return Err(io::ErrorKind::StorageFull.into());
            }
            file = content.to_vec();
            Ok(())
        },
        b"un contenido nuevo y largo",
        b"lo de antes",
    )
    .expect_err("no se ha guardado");
    assert_eq!(error.kind(), io::ErrorKind::StorageFull);
    assert_same(&file, b"lo de antes");
}

// R2: el enfoque es solo una vista: abrir un XLSX y buscar en él deja el archivo como estaba.
// Cambiar celdas se prueba en `xlsx.rs`.
#[test]
fn buscar_con_enfoque_en_un_xlsx_no_cambia_ni_un_byte() {
    let original = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/data/xlsx/cuadrante-sintetico.xlsx");
    let copy = std::env::temp_dir().join(format!("prodocs-enfoque-{}.xlsx", std::process::id()));
    std::fs::copy(&original, &copy).expect("copiar");

    let file = std::fs::File::open(&copy).expect("abrir");
    let document =
        Document::read("cuadrante.xlsx".into(), file, &std::env::temp_dir()).expect("se lee");
    let Content::Book(book) = prepare(document, WIDE) else {
        panic!("es un libro");
    };
    for tab in 0..book.tabs().count() {
        let index = book.index(tab);
        for query in ["estefania", "rubén", "zzz", "7", ""] {
            if let Some(found) = index.search(query) {
                let _ = book.focused(tab, &found);
            }
        }
    }

    let after = std::fs::read(&copy).expect("leer");
    let before = std::fs::read(&original).expect("leer");
    std::fs::remove_file(&copy).expect("borrar la copia");
    assert_eq!(after, before);
}

//! Ver un Excel antiguo (`.xls`): cada libro de prueba se ve, se recorre y se busca en él igual
//! que su versión `.xlsx`, es de solo lectura y lo dice, y el que no se puede leer se ve como
//! bytes diciendo por qué. Los dos juegos de archivos los genera `examples/xlsx_fixtures.rs`.
//! Se escribieron antes que el lector.

use std::path::Path;

use prodocs_core::book::{Book, Grid, Merge, Shown};
use prodocs_core::content::{Content, prepare};
use prodocs_core::document::Document;
use prodocs_core::xlsx::EditError;

const NAMES: [&str; 3] = ["cuadrante-sintetico", "cuadrante-horas-texto", "formatos"];

fn fixture(format: &str, name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/data")
        .join(format)
        .join(format!("{name}.{format}"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn prepared(name: &str, bytes: &[u8]) -> Content {
    let document = Document::read(name.into(), bytes, &std::env::temp_dir()).expect("se lee");
    prepare(document, 48)
}

fn book(format: &str, name: &str) -> Book {
    let file = format!("{name}.{format}");
    match prepared(&file, &fixture(format, name)) {
        Content::Book(book) => book,
        _ => panic!("{file} no se ve como un libro"),
    }
}

/// Todo lo que enseña una rejilla: dónde va cada cosa, lo que dice y su aspecto.
#[derive(Debug, PartialEq)]
struct Picture {
    rows: Vec<usize>,
    columns: Vec<(String, f32, f32)>,
    frozen: (usize, usize),
    merges: Vec<(Merge, Shown)>,
    cells: Vec<(usize, usize, Shown)>,
}

fn picture(book: &Book, grid: &Grid) -> Picture {
    let rows: Vec<usize> = (0..grid.rows())
        .map(|row| grid.row_number(row).expect("una fila"))
        .collect();
    let columns = (0..grid.columns())
        .map(|column| {
            let at = grid.column(column).expect("una columna");
            (grid.column_label(column), at.left, at.width)
        })
        .collect();
    let mut merges: Vec<(Merge, Shown)> = grid
        .merges_in(0..grid.rows(), 0..grid.columns())
        .map(|merge| (merge.clone(), book.merged(grid, merge)))
        .collect();
    merges.sort_by_key(|(merge, _)| (merge.rows.start, merge.columns.start));
    let cells = (0..grid.rows())
        .flat_map(|row| (0..grid.columns()).map(move |column| (row, column)))
        .map(|(row, column)| (row, column, book.cell(grid, row, column)))
        .collect();
    Picture {
        rows,
        columns,
        frozen: (grid.frozen_rows(), grid.frozen_columns()),
        merges,
        cells,
    }
}

#[track_caller]
fn same(xls: &Picture, xlsx: &Picture, what: &str) {
    assert_eq!(xls.rows, xlsx.rows, "{what}: filas");
    assert_eq!(xls.columns, xlsx.columns, "{what}: columnas");
    assert_eq!(xls.frozen, xlsx.frozen, "{what}: inmovilizadas");
    assert_eq!(xls.merges, xlsx.merges, "{what}: combinadas");
    assert_eq!(xls.cells.len(), xlsx.cells.len(), "{what}: celdas");
    for (found, expected) in xls.cells.iter().zip(&xlsx.cells) {
        assert_eq!(found, expected, "{what}: fila y columna a la vista");
    }
}

#[test]
fn cada_libro_antiguo_se_ve_como_su_version_nueva() {
    for name in NAMES {
        let (old, new) = (book("xls", name), book("xlsx", name));
        let tabs: Vec<&str> = old.tabs().collect();
        assert_eq!(tabs, new.tabs().collect::<Vec<_>>(), "{name}");
        for (tab, title) in tabs.iter().enumerate() {
            let what = format!("{name}, {title}");
            let (old_grid, new_grid) = (old.grid(tab), new.grid(tab));
            assert!(old_grid.rows() > 0, "{what}: vacía");
            same(&picture(&old, &old_grid), &picture(&new, &new_grid), &what);
        }
    }
}

#[test]
fn se_busca_en_el_igual_que_en_la_version_nueva() {
    for (name, queries) in [
        (
            "cuadrante-sintetico",
            &["estefania", "munoz", "PROPIOS", "7:00", "nadie de nada"][..],
        ),
        ("cuadrante-horas-texto", &["23:00", "estefanía"][..]),
        ("formatos", &["hora", "€", "oculta"][..]),
    ] {
        let (old, new) = (book("xls", name), book("xlsx", name));
        for query in queries {
            let what = format!("{name}, «{query}»");
            for tab in 0..old.tabs().count() {
                let old_found = old.index(tab).search(query).expect("se busca");
                let new_found = new.index(tab).search(query).expect("se busca");
                assert_eq!(old_found.matches(), new_found.matches(), "{what}");
                let old_grid = old.focused(tab, &old_found);
                let new_grid = new.focused(tab, &new_found);
                same(&picture(&old, &old_grid), &picture(&new, &new_grid), &what);
            }
        }
    }
}

#[test]
fn al_buscar_a_una_persona_queda_su_bloque_entero() {
    let book = book("xls", "cuadrante-sintetico");
    let found = book.index(0).search("estefania").expect("se busca");
    let grid = book.focused(0, &found);
    let numbers: Vec<usize> = (0..grid.rows())
        .filter_map(|row| grid.row_number(row))
        .collect();
    // La cabecera y las tres filas de su bloque.
    assert_eq!(numbers, [1, 2, 6, 7, 8]);
}

#[test]
fn es_de_solo_lectura_y_lo_dice() {
    for name in NAMES {
        let mut book = book("xls", name);
        assert!(book.description().starts_with("Excel antiguo · "), "{name}");
        // Aunque quien lo entrega deje escribir: cambiarlo no se sabe.
        book.allow_saving();
        assert!(!book.is_editable(), "{name}");
        assert!(book.description().ends_with(" · Solo lectura"), "{name}");
        assert!(book.snapshot().is_none(), "{name}");
        let grid = book.grid(0);
        let target = book.target(&grid, 0, 0).expect("hay celda");
        assert_eq!(target.unwrap_err(), EditError::OldFormat, "{name}");
    }
    let message = EditError::OldFormat.to_string();
    assert!(message.contains(".xls"), "{message}");
    assert!(message.contains("solo se puede ver"), "{message}");
}

#[test]
fn se_reconoce_por_lo_que_lleva_dentro_se_llame_como_se_llame() {
    let bytes = fixture("xls", "cuadrante-sintetico");
    for name in [
        "cuadrante.xls",
        "cuadrante.xlsx",
        "cuadrante.csv",
        "sin-nombre",
    ] {
        assert!(matches!(prepared(name, &bytes), Content::Book(_)), "{name}");
    }
}

/// El aviso de un archivo que se ve como bytes.
#[track_caller]
fn notice(bytes: &[u8]) -> String {
    match prepared("cuadrante.xls", bytes) {
        Content::Rows(view) => view.notice().expect("un aviso").to_owned(),
        _ => panic!("no se ve como bytes"),
    }
}

/// Cambia el primer sitio en el que aparece `from`.
fn replaced(mut bytes: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    let at = bytes
        .windows(from.len())
        .position(|window| window == from)
        .expect("está");
    bytes[at..at + to.len()].copy_from_slice(to);
    bytes
}

/// Un corte puede dejar fuera solo relleno: entonces no falta nada y se ve. Lo que no puede
/// pasar es que se vea un libro a medias.
#[test]
fn uno_cortado_se_ve_entero_o_como_bytes_diciendolo() {
    let bytes = fixture("xls", "cuadrante-sintetico");
    let whole = book("xls", "cuadrante-sintetico");
    let tabs: Vec<&str> = whole.tabs().collect();
    // A partir de aquí ya está lo que dice que es un libro.
    let lengths = (1500..bytes.len()).step_by(101);
    for length in lengths.chain([bytes.len() - 1]) {
        match prepared("cuadrante.xls", &bytes[..length]) {
            Content::Book(cut) => {
                assert_eq!(cut.tabs().collect::<Vec<_>>(), tabs, "{length}");
                for tab in 0..tabs.len() {
                    let found = picture(&cut, &cut.grid(tab));
                    let what = format!("cortado en {length}");
                    same(&found, &picture(&whole, &whole.grid(tab)), &what);
                }
            }
            Content::Rows(view) => {
                let why = view
                    .notice()
                    .unwrap_or_else(|| panic!("{length}: sin aviso"));
                assert!(why.contains("Excel antiguo"), "{length}: {why}");
            }
            _ => panic!("{length}: ni libro ni bytes"),
        }
    }
    let half = notice(&bytes[..bytes.len() / 2]);
    assert!(half.contains("Excel antiguo"), "{half}");
}

/// El principio del libro: un `BOF` de BIFF8.
const BOF: [u8; 8] = [0x09, 0x08, 0x10, 0x00, 0x00, 0x06, 0x05, 0x00];

#[test]
fn uno_con_contrasena_lo_dice() {
    // `WINDOW1`, el que Excel pone tras las opciones, cambiado por un `FILEPASS`.
    let window = [0x3D, 0x00, 0x12, 0x00];
    let password = [0x2F, 0x00, 0x12, 0x00];
    let bytes = replaced(fixture("xls", "cuadrante-sintetico"), &window, &password);
    let why = notice(&bytes);
    assert!(why.contains("contraseña"), "{why}");
}

#[test]
fn uno_de_antes_de_1997_lo_dice() {
    let older = [0x09, 0x08, 0x10, 0x00, 0x00, 0x05, 0x05, 0x00];
    let bytes = replaced(fixture("xls", "cuadrante-sintetico"), &BOF, &older);
    let why = notice(&bytes);
    assert!(why.contains("Excel antiguo"), "{why}");
    assert!(why.contains("1997"), "{why}");
}

/// Ningún archivo, por estropeado que esté, hace que la app falle: se ve como libro o como bytes.
#[test]
fn estropeado_de_cualquier_manera_no_hace_fallar_nada() {
    let bytes = fixture("xls", "formatos");
    // Una secuencia fija de «al azar», para que el test sea siempre el mismo.
    let mut state = 0x9E37_79B9_u64;
    let mut next = |limit: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % limit as u64) as usize
    };
    for round in 0..1500 {
        let mut broken = bytes.clone();
        for _ in 0..1 + round % 4 {
            let at = next(broken.len());
            broken[at] = next(256) as u8;
        }
        if round % 5 == 0 {
            broken.truncate(1 + next(bytes.len()));
        }
        if let Content::Book(book) = prepared("x.xls", &broken) {
            for tab in 0..book.tabs().count() {
                let grid = book.grid(tab);
                let columns = grid.columns().min(20);
                for row in 0..grid.rows().min(40) {
                    for column in 0..columns {
                        book.cell(&grid, row, column);
                    }
                }
            }
        }
    }
}

//! Abrir los CSV y TSV de prueba como lo hace la app: detectarlos, verlos como tabla y buscar en
//! ellos. Todos sus datos son inventados.

use std::path::Path;

use prodocs_core::book::Book;
use prodocs_core::content::{Content, prepare};
use prodocs_core::document::Document;

fn open(name: &str) -> (Book, Vec<u8>) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/data/csv")
        .join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let document = Document::read(name.to_owned(), &bytes[..], &std::env::temp_dir()).unwrap();
    match prepare(document, 48) {
        Content::Book(book) => (book, bytes),
        Content::Rows(view) => panic!("{name} no se ve como tabla: {:?}", view.notice()),
        Content::Pdf(_) => panic!("{name} se ve como PDF"),
        Content::Rich(_) => panic!("{name} se ve como documento"),
        Content::Archive(_) => panic!("{name} se ve como ZIP"),
    }
}

/// Todas las celdas de una tabla, como se ven.
fn cells(book: &Book) -> Vec<Vec<String>> {
    let grid = book.grid(0);
    (0..grid.rows())
        .map(|row| {
            (0..grid.columns())
                .map(|column| book.cell(&grid, row, column).text)
                .collect()
        })
        .collect()
}

/// Las filas que quedan al buscar, por su número.
fn search(book: &Book, query: &str) -> Vec<usize> {
    let found = book.index(0).search(query).expect("se busca algo");
    let grid = book.focused(0, &found);
    (0..grid.rows())
        .filter_map(|row| grid.row_number(row))
        .collect()
}

#[test]
fn un_cuadrante_con_punto_y_coma_se_ve_entero() {
    let (book, bytes) = open("turnos-punto-y-coma-utf8-bom.csv");
    assert_eq!(
        book.description(),
        format!("CSV · UTF-8 con BOM · {} bytes · Solo lectura", bytes.len())
    );
    let cells = cells(&book);
    assert_eq!(cells.len(), 6);
    // La fila más larga tiene cinco celdas; las demás quedan con vacías.
    assert_eq!(cells[0], ["Nombre", "Turno", "Horas", "Nota", ""]);
    assert_eq!(cells[1], ["Adrián Quiñones", "mañana", "7,5", "", ""]);
    assert_eq!(
        cells[2],
        ["Begoña Solís", "noche", "8", "cambia; ver  el cuadro", ""]
    );
    assert_eq!(cells[3][3], "dijo \"vale\"");
    assert_eq!(cells[4], ["Iñaki Peña", "mañana", "", "", ""]);
    assert_eq!(cells[5], ["Zoë Ortiz", "noche", "8", "extra", "más"]);
    assert_eq!(book.grid(0).frozen_rows(), 1);

    assert_eq!(search(&book, "estefania"), [1, 4]);
    assert_eq!(search(&book, "noche"), [1, 3, 6]);
    assert_eq!(search(&book, "cuadro"), [1, 3]);
}

#[test]
fn una_lista_con_comas_se_ve_con_sus_columnas() {
    let (book, _) = open("ciudades-coma-utf8.csv");
    assert_eq!(
        cells(&book),
        [["ciudad", "habitantes"], ["León", "123"], ["Vigo", "292"]]
    );
    assert_eq!(search(&book, "leon"), [1, 2]);
}

#[test]
fn un_csv_de_windows_conserva_sus_letras() {
    let (book, _) = open("precios-windows-1252.csv");
    assert!(book.description().contains("Windows-1252"));
    assert_eq!(
        cells(&book),
        [
            ["Artículo", "Precio"],
            ["Café", "1,20 €"],
            ["Piña", "2,00 €"]
        ]
    );
    assert_eq!(search(&book, "cafe"), [1, 2]);
}

#[test]
fn un_tsv_en_utf16_se_parte_por_tabuladores() {
    let (book, _) = open("inventario-utf16le-bom.tsv");
    assert!(book.description().starts_with("TSV · UTF-16 · "));
    assert_eq!(
        cells(&book),
        [
            ["código", "nombre"],
            ["A1", "añil, claro"],
            ["A2", "marrón"]
        ]
    );
    assert_eq!(search(&book, "marron"), [1, 3]);
}

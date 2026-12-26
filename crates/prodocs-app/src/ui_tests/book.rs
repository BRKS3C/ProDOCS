//! Tests de la vista de un libro de Excel: hojas, celdas con su formato, combinadas,
//! inmovilizadas y lo que se dice cuando no se puede ver. Se escribieron antes que la vista.
//!
//! Lo que hay en los XLSX de prueba lo describe `tests/examples/xlsx_fixtures.rs`.

use std::io::{Cursor, Write};

use prodocs_core::document::size_text;
use slint::Color;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;
use crate::BookData;

mod csv;
mod edit;
mod xls;
mod zoom;

const ROSTER: &[u8] =
    include_bytes!("../../../../tests/fixtures/data/xlsx/cuadrante-sintetico.xlsx");
const TEXT_HOURS: &[u8] =
    include_bytes!("../../../../tests/fixtures/data/xlsx/cuadrante-horas-texto.xlsx");
const FORMATS: &[u8] = include_bytes!("../../../../tests/fixtures/data/xlsx/formatos.xlsx");

const ADRIAN: &str = "1001 ADRIÁN QUIÑONES VEGA";
const RUBEN: &str = "1005 RUBÉN ECHEVARRÍA PONS";

/// Abre un archivo elegido en el selector.
fn open_book(ui: &MainWindow, name: &str, bytes: &[u8]) {
    opened::opening_picked(ui);
    opened::show(ui, Ok(document_with(name, bytes)));
    settle();
}

fn resize(ui: &MainWindow, width: f32, height: f32) {
    ui.window().set_size(LogicalSize::new(width, height));
    settle();
}

fn headers(ui: &MainWindow) -> Vec<Placed> {
    placed(ui, "BookColumnHeader")
}

fn numbers(ui: &MainWindow) -> Vec<Placed> {
    placed(ui, "BookRowNumber")
}

fn cells(ui: &MainWindow) -> Vec<Placed> {
    let mut all = placed(ui, "BookCell");
    // En las esquinas de un bloque combinado hay dos celdas en el mismo sitio, y los repetidos
    // de la herramienta de test no quedan seguidos.
    all.sort_by(|a, b| {
        (a.y, a.x, &a.label)
            .partial_cmp(&(b.y, b.x, &b.label))
            .unwrap()
    });
    all.dedup_by(|a, b| a.x == b.x && a.y == b.y && a.label == b.label);
    all
}

/// Como `scroll`, pero en el centro de la ventana que haya, que aquí cambia de tamaño.
fn scroll_sheet(ui: &MainWindow, delta_x: f32, delta_y: f32) {
    let size = ui.window().size().to_logical(ui.window().scale_factor());
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(size.width / 2.0, size.height / 2.0),
        delta_x,
        delta_y,
    });
    mock_elapsed_time(Duration::from_secs(2));
}

fn header(ui: &MainWindow, column: &str) -> Placed {
    headers(ui)
        .into_iter()
        .find(|header| header.label == column)
        .unwrap_or_else(|| panic!("no está la columna {column}"))
}

fn number(ui: &MainWindow, row: &str) -> Placed {
    numbers(ui)
        .into_iter()
        .find(|number| number.label == row)
        .unwrap_or_else(|| panic!("no está la fila {row}"))
}

/// Lo que dice la celda de una columna y una fila, por su letra y su número.
fn text_at(ui: &MainWindow, column: &str, row: &str) -> String {
    let (header, number) = (header(ui, column), number(ui, row));
    cells(ui)
        .into_iter()
        .filter(|cell| (cell.x - header.x).abs() < 0.5 && (cell.y - number.y).abs() < 0.5)
        // Sobre la celda de la esquina de unas combinadas va el bloque entero.
        .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
        .unwrap_or_else(|| panic!("no hay celda en {column}{row}"))
        .label
}

/// La celda que dice `text`, que solo puede haber una.
fn only_cell(ui: &MainWindow, text: &str) -> Placed {
    let mut found: Vec<Placed> = cells(ui)
        .into_iter()
        .filter(|cell| cell.label == text)
        .collect();
    assert_eq!(found.len(), 1, "«{text}»");
    found.remove(0)
}

fn has_cell(ui: &MainWindow, text: &str) -> bool {
    cells(ui).iter().any(|cell| cell.label == text)
}

fn any_label_contains(ui: &MainWindow, text: &str) -> bool {
    ElementQuery::from_root(ui)
        .match_descendants()
        .find_all()
        .iter()
        .any(|element| {
            element
                .accessible_label()
                .is_some_and(|label| label.contains(text))
        })
}

fn tabs(ui: &MainWindow) -> Vec<ElementHandle> {
    let mut all = of_type(ui, "BookTab");
    all.sort_by(|a, b| a.absolute_position().x.total_cmp(&b.absolute_position().x));
    all.dedup_by(|a, b| a.absolute_position() == b.absolute_position());
    all
}

fn tab_names(ui: &MainWindow) -> Vec<String> {
    tabs(ui)
        .iter()
        .map(|tab| tab.accessible_label().unwrap_or_default().to_string())
        .collect()
}

fn selected_tabs(ui: &MainWindow) -> Vec<String> {
    tabs(ui)
        .iter()
        .filter(|tab| tab.accessible_item_selected() == Some(true))
        .map(|tab| tab.accessible_label().unwrap_or_default().to_string())
        .collect()
}

fn tap_tab(ui: &MainWindow, name: &str) {
    let tab = tabs(ui)
        .into_iter()
        .find(|tab| tab.accessible_label().as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no hay pestaña «{name}»"));
    click(&tab);
    settle();
}

/// Lo que la interfaz recibe para pintar la celda de una fila y una columna a la vista (desde 0).
fn look(ui: &MainWindow, row: i32, column: i32) -> crate::BookCellData {
    let data = ui.global::<BookData>();
    data.invoke_cell(data.get_revision(), row, column)
}

fn rgb(value: u32) -> Color {
    let [_, red, green, blue] = value.to_be_bytes();
    Color::from_rgb_u8(red, green, blue)
}

/// Sin color: el de la app.
fn none(color: Color) -> bool {
    color.alpha() == 0
}

#[test]
fn an_xlsx_is_recognised_by_its_content_and_not_by_its_name() {
    let ui = window();
    for name in ["cuadrante.xlsx", "notas.txt", "datos", "foto.png"] {
        open_book(&ui, name, ROSTER);
        assert!(by_label(&ui, name).is_some(), "el nombre del archivo");
        assert!(has_cell(&ui, "DICIEMBRE"), "{name}");
        assert!(of_type(&ui, "ViewerLine").is_empty(), "{name}");
    }
    // Un texto que se llama como un Excel es un texto.
    open_book(&ui, "hoja.xlsx", b"solo texto");
    assert!(cells(&ui).is_empty());
    assert!(tabs(&ui).is_empty());
    assert_eq!(file_rows(&ui)[0].text, "solo texto");
}

#[test]
fn its_cells_are_shown_as_excel_shows_them() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    for (column, row, text) in [
        ("A", "1", "DICIEMBRE"),
        ("B", "1", "1"),
        ("A", "2", "NOMBRE"),
        ("B", "2", "M"),
        ("A", "3", ADRIAN),
        ("B", "3", "7:00"),
        ("B", "4", "15:00"),
        ("B", "5", "8:00"),
    ] {
        assert_eq!(text_at(&ui, column, row), text, "{column}{row}");
    }
    // El total del mes es el resultado que guardó quien escribió la fórmula.
    scroll_sheet(&ui, -1e7, 0.0);
    assert_eq!(text_at(&ui, "AH", "5"), "160:00");

    open_book(&ui, "formatos.xlsx", FORMATS);
    for (row, text) in [("2", "7:00"), ("3", "07:00"), ("6", "01/12/2026")] {
        assert_eq!(text_at(&ui, "B", row), text, "B{row}");
    }

    open_book(&ui, "horas.xlsx", TEXT_HOURS);
    assert_eq!(text_at(&ui, "B", "3"), "23:00:00");
}

#[test]
fn the_cells_keep_their_colours_bold_and_alignment() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    // La cabecera: gris, negrita y con la letra negra sobre el gris.
    let title = look(&ui, 0, 0);
    assert_eq!(title.fill, rgb(0x00D9_D9D9));
    assert_eq!(title.ink, rgb(0));
    assert!(title.bold);
    // Sin relleno ni color propios, los de la app.
    let name = look(&ui, 2, 0);
    assert!(none(name.fill) && none(name.ink) && name.bold);
    // Los números van a la derecha y el texto, a la izquierda.
    assert_eq!(look(&ui, 2, 1).align, 2);
    assert_eq!(look(&ui, 1, 1).align, 0);
    // El 21 es vacaciones: amarillo.
    assert_eq!(look(&ui, 2, 21).fill, rgb(0x00FF_FF00));
    assert_eq!(look(&ui, 2, 21).text, "V");

    open_book(&ui, "formatos.xlsx", FORMATS);
    // Filas y columnas a la vista: la C y la 17 están ocultas.
    let blue_on_yellow = look(&ui, 19, 1);
    assert_eq!(blue_on_yellow.text, "B");
    assert_eq!(blue_on_yellow.fill, rgb(0x00FF_FF00));
    assert_eq!(blue_on_yellow.ink, rgb(0x0000_00FF));
    assert_eq!(look(&ui, 18, 1).align, 1, "centrada");
}

#[test]
fn merged_cells_take_their_place() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    let row = number(&ui, "3");
    let block = only_cell(&ui, ADRIAN);
    let column = header(&ui, "A");
    assert!((block.x - column.x).abs() < 0.5 && (block.y - row.y).abs() < 0.5);
    assert!((block.width - column.width).abs() < 0.5, "{}", block.width);
    assert!(
        (block.height - 3.0 * row.height).abs() < 0.5,
        "{}",
        block.height
    );
    // Lo que tapa el bloque no dice nada.
    for hidden in ["4", "5"] {
        assert_eq!(text_at(&ui, "A", hidden), "");
    }

    // Una leyenda combinada a lo ancho: de la columna C a la G.
    resize(&ui, 700.0, HEIGHT);
    scroll_sheet(&ui, 0.0, -1e7);
    let legend = only_cell(&ui, "VACACIONES");
    let (first, last) = (header(&ui, "C"), header(&ui, "G"));
    assert!((legend.x - first.x).abs() < 0.5);
    assert!((legend.x + legend.width - (last.x + last.width)).abs() < 0.5);
}

#[test]
fn a_merged_block_half_scrolled_away_still_shows_its_text() {
    let ui = window();
    resize(&ui, WIDTH, 400.0);
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    let row_height = number(&ui, "3").height;
    scroll_sheet(&ui, 0.0, -2.0 * row_height);
    // Las filas 3 y 4 han pasado bajo las inmovilizadas; queda la 5 del bloque.
    let block = only_cell(&ui, ADRIAN);
    let last = number(&ui, "5");
    assert!((block.y + block.height - (last.y + last.height)).abs() < 0.5);
}

#[test]
fn there_are_tabs_to_change_sheet_and_each_keeps_its_place() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    assert_eq!(tab_names(&ui), ["RECEPCIÓN", "ALMACÉN", "NOCHES"]);
    assert_eq!(selected_tabs(&ui), ["RECEPCIÓN"]);
    for tab in tabs(&ui) {
        let size = tab.size();
        assert!(size.width >= 48.0 && size.height >= 48.0, "{size:?}");
    }

    tap_tab(&ui, "ALMACÉN");
    assert_eq!(selected_tabs(&ui), ["ALMACÉN"]);
    assert!(has_cell(&ui, RUBEN));
    assert!(!has_cell(&ui, ADRIAN));

    scroll_sheet(&ui, -300.0, 0.0);
    let moved = header(&ui, "H").x;
    tap_tab(&ui, "RECEPCIÓN");
    assert!(has_cell(&ui, ADRIAN), "la primera hoja sigue al principio");
    scroll_sheet(&ui, -100.0, 0.0);
    let first = header(&ui, "D").x;
    tap_tab(&ui, "ALMACÉN");
    assert!((header(&ui, "H").x - moved).abs() < 0.5);
    tap_tab(&ui, "RECEPCIÓN");
    assert!((header(&ui, "D").x - first).abs() < 0.5);
}

#[test]
fn the_frozen_rows_stay_when_scrolling() {
    let ui = window();
    resize(&ui, WIDTH, 400.0);
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    let (first, second) = (number(&ui, "1").y, number(&ui, "2").y);
    let row_height = number(&ui, "2").height;
    scroll_sheet(&ui, -400.0, -300.0);
    assert!((number(&ui, "1").y - first).abs() < 0.5);
    assert!((number(&ui, "2").y - second).abs() < 0.5);
    // Y sus celdas van con las columnas: el día 7 es lunes.
    assert_eq!(text_at(&ui, "H", "1"), "7");
    assert_eq!(text_at(&ui, "H", "2"), "L");
    // Debajo de las inmovilizadas ya no están las primeras filas.
    let below = numbers(&ui)
        .into_iter()
        .filter(|n| n.y >= second + row_height - 0.5)
        .map(|n| n.label.parse::<usize>().expect("un número"))
        .min()
        .expect("hay filas");
    assert!(below > 10, "{below}");
}

#[test]
fn frozen_columns_stay_too_unless_they_leave_no_room() {
    let ui = window();
    // Formatos inmoviliza la fila 1 y la columna A, y no cabe entera en 290 de ancho.
    resize(&ui, 290.0, 400.0);
    open_book(&ui, "formatos.xlsx", FORMATS);
    let (column_a, row_one) = (header(&ui, "A").x, number(&ui, "1").y);
    let column_b = header(&ui, "B").x;
    scroll_sheet(&ui, -1e7, -1e7);
    assert!((header(&ui, "A").x - column_a).abs() < 0.5);
    assert!((number(&ui, "1").y - row_one).abs() < 0.5);
    assert!(header(&ui, "B").x < column_b, "lo demás se mueve");
    assert_eq!(text_at(&ui, "A", "22"), "sí o no");
    assert_eq!(text_at(&ui, "A", "1"), "CASO");

    // Más estrecha, la columna inmovilizada no dejaría sitio a las demás: se desplaza con ellas.
    resize(&ui, 240.0, 400.0);
    open_book(&ui, "formatos.xlsx", FORMATS);
    let column_a = header(&ui, "A").x;
    scroll_sheet(&ui, -1e7, 0.0);
    assert!(
        headers(&ui)
            .iter()
            .all(|h| h.label != "A" || h.x < column_a - 0.5),
        "la columna A se ha quedado"
    );
}

#[test]
fn hidden_rows_and_columns_are_not_shown() {
    let ui = window();
    open_book(&ui, "formatos.xlsx", FORMATS);
    assert!(headers(&ui).iter().all(|header| header.label != "C"));
    assert!(numbers(&ui).iter().all(|number| number.label != "17"));
    assert!(!has_cell(&ui, "OCULTA") && !has_cell(&ui, "fila oculta"));
    assert_eq!(text_at(&ui, "A", "18"), "color de toda la fila");
}

#[test]
fn only_what_is_visible_is_drawn() {
    let ui = window();
    let asked = Rc::new(Cell::new(0));
    let counter = asked.clone();
    ui.global::<BookData>().on_cell(move |_, _, _| {
        counter.set(counter.get() + 1);
        crate::BookCellData::default()
    });
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    assert!(!cells(&ui).is_empty());
    // La primera hoja tiene 24 filas y 36 columnas; a la vista caben unas pocas columnas.
    assert!(asked.get() > 0 && asked.get() < 300, "{}", asked.get());
}

#[test]
fn the_last_row_and_column_can_be_reached() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    scroll_sheet(&ui, -1e7, -1e7);
    let column = header(&ui, "AJ");
    assert!(
        (column.x + column.width - WIDTH).abs() < 1.0,
        "{}",
        column.x
    );
    let tab = tabs(&ui)[0].absolute_position().y;
    let row = number(&ui, "24");
    assert!(row.y + row.height <= tab + 0.5, "tapada por las pestañas");
}

#[test]
fn the_screen_says_it_is_read_only() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    let line = format!("Excel · {} · Solo lectura", size_text(ROSTER.len() as u64));
    assert!(by_label(&ui, &line).is_some(), "{line}");
    assert!(by_label(&ui, "Guardar").is_none());
    let cell = of_type(&ui, "BookCell").remove(0);
    click(&cell);
    settle();
    assert!(!ui.global::<ViewerData>().get_editing());
}

/// Cambia unos bytes de lo comprimido de la primera hoja.
fn with_a_damaged_sheet(bytes: &[u8]) -> Vec<u8> {
    let name = b"xl/worksheets/sheet1.xml";
    let at = bytes
        .windows(name.len())
        .position(|window| window == name)
        .expect("la hoja");
    let mut damaged = bytes.to_vec();
    for byte in &mut damaged[at + name.len() + 8..at + name.len() + 40] {
        *byte ^= 0xFF;
    }
    damaged
}

/// El principio de un archivo de Office antiguo con una entrada de su directorio.
fn old_office(entry: &str) -> Vec<u8> {
    let mut bytes = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    bytes.resize(512, 0);
    bytes.extend(entry.encode_utf16().flat_map(u16::to_le_bytes));
    bytes.resize(1024, 0);
    bytes
}

#[test]
fn a_broken_xlsx_says_why_it_is_not_shown_and_its_bytes_can_be_seen() {
    let ui = window();
    for (bytes, why) in [
        (ROSTER[..ROSTER.len() / 2].to_vec(), "incompleto"),
        (
            with_a_damaged_sheet(ROSTER),
            "no se puede leer «xl/worksheets/sheet1.xml»",
        ),
        (old_office("Workbook"), "Excel antiguo"),
        (old_office("EncryptedPackage"), "contraseña"),
    ] {
        open_book(&ui, "libro.xlsx", &bytes);
        assert!(any_label_contains(&ui, why), "{why}");
        assert!(cells(&ui).is_empty(), "{why}");
        assert!(!file_rows(&ui).is_empty(), "{why}");
    }
    // El aviso se va con su archivo.
    open_book(&ui, "notas.txt", b"hola");
    assert!(!any_label_contains(&ui, "contraseña"));
}

fn zip_with(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(*name, SimpleFileOptions::default())
            .expect("entrada");
        zip.write_all(content.as_bytes()).expect("escribir");
    }
    zip.finish().expect("cerrar").into_inner()
}

#[test]
fn a_zip_or_an_old_file_that_is_not_a_workbook_is_seen_as_binary_without_a_notice() {
    let ui = window();
    let word = zip_with(&[
        (
            "_rels/.rels",
            r#"<Relationships><Relationship Id="a" Type="x/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        ("word/document.xml", "<document/>"),
    ]);
    for bytes in [
        zip_with(&[("notas.txt", "hola")]),
        word,
        old_office("WordDocument"),
    ] {
        open_book(&ui, "archivo.xlsx", &bytes);
        assert!(!file_rows(&ui).is_empty());
        assert!(cells(&ui).is_empty());
        assert!(by_label(&ui, "Abriendo el archivo…").is_none());
        assert!(!any_label_contains(&ui, "Excel"));
    }
}

#[test]
fn back_on_a_picked_workbook_returns_to_the_start_screen() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    assert!(cells(&ui).is_empty() && tabs(&ui).is_empty());
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());

    // Si llegó de otra app, Atrás vuelve a ella.
    opened::opening(&ui);
    opened::show(&ui, Ok(document_with("cuadrante.xlsx", ROSTER)));
    settle();
    assert!(has_cell(&ui, ADRIAN));
    assert!(!accepted(&ui, back_pressed()));
}

#[test]
fn another_workbook_starts_at_its_first_sheet_and_cell() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    tap_tab(&ui, "NOCHES");
    scroll_sheet(&ui, -500.0, -200.0);
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    assert_eq!(selected_tabs(&ui), ["RECEPCIÓN"]);
    assert_eq!(text_at(&ui, "A", "3"), ADRIAN);
}

#[test]
fn the_workbook_screen_respects_system_bars_and_says_nothing_of_its_tools() {
    let ui = window();
    ui.set_inset_top(40.0);
    ui.set_inset_bottom(32.0);
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    assert_inside(
        &by_label(&ui, "Volver").expect("volver"),
        40.0,
        HEIGHT - 32.0,
    );
    for tab in tabs(&ui) {
        assert_inside(&tab, 40.0, HEIGHT - 32.0);
    }
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
}

// Búsqueda con enfoque (`PLANS.md`, «R2»).

/// La persona B de la primera hoja; en la segunda es la primera.
const ESTEFANIA: &str = "1002 ESTEFANÍA MUÑOZ LARRAÑAGA";

fn shown_numbers(ui: &MainWindow) -> Vec<String> {
    numbers(ui).into_iter().map(|number| number.label).collect()
}

/// Dónde está cada letra de columna y cada número de fila a la vista.
fn place(ui: &MainWindow) -> Vec<(String, f32, f32)> {
    headers(ui)
        .into_iter()
        .chain(numbers(ui))
        .map(|at| (at.label, at.x, at.y))
        .collect()
}

#[test]
fn a_workbook_has_a_search_box_between_the_top_bar_and_the_grid() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    let back = by_label(&ui, "Volver").expect("volver");
    let input = search_box(&ui);
    assert!(input.absolute_position().y >= back.absolute_position().y + back.size().height);
    assert!(input.absolute_position().y + input.size().height <= headers(&ui)[0].y);
    assert_touch_targets(&ui);
}

#[test]
fn searching_a_person_leaves_the_headers_and_their_block_with_its_total() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    search(&ui, "estefania");
    assert_eq!(shown_numbers(&ui), ["1", "2", "6", "7", "8"]);
    assert!(!has_cell(&ui, ADRIAN));
    let row = number(&ui, "6").height;
    let name = only_cell(&ui, ESTEFANIA);
    assert!((name.height - 3.0 * row).abs() < 0.5, "{}", name.height);
    scroll_sheet(&ui, -1e7, 0.0);
    assert_eq!(text_at(&ui, "AH", "8"), "168:00");
}

#[test]
fn the_tabs_and_a_summary_say_in_which_sheets_there_are_matches() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    search(&ui, "estefania");
    assert_eq!(
        tab_names(&ui),
        ["RECEPCIÓN · 1", "ALMACÉN · 1", "NOCHES · 0"]
    );
    assert!(by_label(&ui, "Coincidencias en 2 de 3 hojas · Solo lectura").is_some());
    tap_tab(&ui, "ALMACÉN · 1");
    assert_eq!(selected_tabs(&ui), ["ALMACÉN · 1"]);
    assert_eq!(shown_numbers(&ui), ["1", "2", "3", "4", "5"]);
    tap_tab(&ui, "NOCHES · 0");
    assert!(cells(&ui).is_empty());
}

#[test]
fn a_sheet_without_matches_says_so_and_offers_the_ones_that_have_them() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    search(&ui, "rubén");
    assert!(by_label(&ui, "Sin coincidencias en esta hoja").is_some());
    assert!(by_label(&ui, "Esta hoja está vacía").is_none());
    assert!(cells(&ui).is_empty() && numbers(&ui).is_empty());
    assert_touch_targets(&ui);
    click(&by_label(&ui, "Ver ALMACÉN").expect("el botón de la hoja"));
    settle();
    assert_eq!(selected_tabs(&ui), ["ALMACÉN · 1"]);
    assert_eq!(shown_numbers(&ui), ["1", "2", "6", "7", "8"]);
    assert!(by_label(&ui, "Sin coincidencias en esta hoja").is_none());
}

#[test]
fn a_search_without_any_match_leaves_the_view_empty_and_says_so() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    search(&ui, "zzz");
    assert!(by_label(&ui, "Sin coincidencias").is_some());
    assert!(by_label(&ui, "Sin coincidencias · Solo lectura").is_some());
    assert!(cells(&ui).is_empty() && numbers(&ui).is_empty());
    assert!(!any_label_contains(&ui, "Ver "));
    assert_eq!(
        tab_names(&ui),
        ["RECEPCIÓN · 0", "ALMACÉN · 0", "NOCHES · 0"]
    );
}

#[test]
fn clearing_or_back_returns_to_the_same_place() {
    let ui = window();
    resize(&ui, WIDTH, 400.0);
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    scroll_sheet(&ui, -300.0, -200.0);
    let before = place(&ui);
    assert!(before.iter().all(|(label, ..)| label != "A"), "{before:?}");

    search(&ui, "estefania");
    clear_search(&ui);
    assert_eq!(place(&ui), before, "con el botón de borrar");
    assert_eq!(tab_names(&ui), ["RECEPCIÓN", "ALMACÉN", "NOCHES"]);

    search(&ui, "estefania");
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    settle();
    assert_eq!(search_box(&ui).accessible_value().as_deref(), Some(""));
    assert_eq!(place(&ui), before, "con Atrás");

    // Tras el botón «buscar» del teclado, Atrás sigue siendo de la app.
    search(&ui, "zzz");
    press(&ui, Key::Return);
    settle();
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    settle();
    assert_eq!(place(&ui), before);
}

#[test]
fn a_sheet_reached_while_searching_is_left_where_it_was() {
    let ui = window();
    resize(&ui, WIDTH, 400.0);
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    tap_tab(&ui, "ALMACÉN");
    scroll_sheet(&ui, -250.0, -100.0);
    let warehouse = place(&ui);
    tap_tab(&ui, "RECEPCIÓN");
    scroll_sheet(&ui, -300.0, -200.0);
    let reception = place(&ui);

    search(&ui, "estefania");
    tap_tab(&ui, "ALMACÉN · 1");
    clear_search(&ui);
    assert_eq!(selected_tabs(&ui), ["ALMACÉN"]);
    assert_eq!(place(&ui), warehouse);
    tap_tab(&ui, "RECEPCIÓN");
    assert_eq!(place(&ui), reception);
}

#[test]
fn each_change_of_the_search_of_a_workbook_starts_at_its_first_match() {
    let ui = window();
    resize(&ui, WIDTH, 400.0);
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    scroll_sheet(&ui, -300.0, 0.0);
    search(&ui, "e");
    assert!(shown_numbers(&ui).iter().any(|n| n == "3"));
    assert!(headers(&ui).iter().any(|h| h.label == "A"));
    scroll_sheet(&ui, -300.0, -1e7);
    assert!(shown_numbers(&ui).iter().all(|n| n != "3"));
    // Las cabeceras de la hoja se quedan arriba.
    assert_eq!(shown_numbers(&ui)[..2], ["1", "2"]);
    type_text(&ui, "s");
    settle();
    assert!(shown_numbers(&ui).iter().any(|n| n == "3"));
    assert!(headers(&ui).iter().any(|h| h.label == "A"));
}

#[test]
fn a_sheet_without_merged_cells_is_filtered_by_rows() {
    let ui = window();
    open_book(&ui, "formatos.xlsx", FORMATS);
    search(&ui, "hora");
    assert_eq!(shown_numbers(&ui), ["1", "2", "3", "4", "5", "15"]);
    assert_eq!(text_at(&ui, "A", "15"), "hora escrita como texto");
    assert!(by_label(&ui, "5 coincidencias · Solo lectura").is_some());
}

#[test]
fn what_is_hidden_is_not_found() {
    let ui = window();
    open_book(&ui, "formatos.xlsx", FORMATS);
    search(&ui, "fila oculta");
    assert!(by_label(&ui, "Sin coincidencias").is_some());
    assert!(cells(&ui).is_empty());
}

#[test]
fn searching_a_workbook_leaves_nothing_to_save() {
    let ui = window();
    let saves = Rc::new(Cell::new(0));
    let counter = saves.clone();
    ui.on_save_file(move || counter.set(counter.get() + 1));
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    search(&ui, "estefania");
    assert!(by_label(&ui, "Guardar").is_none());
    assert!(viewer::save_job(&ui).is_none());
    clear_search(&ui);
    assert!(viewer::save_job(&ui).is_none());
    assert_eq!(saves.get(), 0);
}

#[test]
fn another_workbook_starts_without_the_search() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    search(&ui, "estefania");
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    assert_eq!(search_box(&ui).accessible_value().as_deref(), Some(""));
    assert_eq!(tab_names(&ui), ["RECEPCIÓN", "ALMACÉN", "NOCHES"]);
    assert!(has_cell(&ui, ADRIAN));
    // Y se puede buscar en él.
    search(&ui, "estefania");
    assert_eq!(shown_numbers(&ui), ["1", "2", "6", "7", "8"]);
}

#[test]
fn the_results_of_a_workbook_are_above_the_keyboard() {
    let ui = window();
    ui.set_inset_bottom(320.0);
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    search(&ui, "estefania");
    let last = number(&ui, "8");
    assert!(last.y + last.height <= HEIGHT - 320.0, "{}", last.y);
    for tab in tabs(&ui) {
        assert_inside(&tab, 0.0, HEIGHT - 320.0);
    }
}

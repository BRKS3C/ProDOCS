//! Tests de ver un Excel antiguo (`.xls`) en la pantalla. Se escribieron antes que el lector.

use prodocs_core::content::{Content, prepare};

use super::*;

const OLD_ROSTER: &[u8] =
    include_bytes!("../../../../../tests/fixtures/data/xls/cuadrante-sintetico.xls");
const WHY: &str = "Es un Excel antiguo (.xls): solo se puede ver.";

/// El libro, como si viniera de quien deja escribir en él.
fn open_from_a_writable_place(ui: &MainWindow) {
    let request = opened::opening_picked(ui);
    let document = document_with("cuadrante.xls", OLD_ROSTER);
    let mut content = prepare(document, viewer::width(ui));
    match &mut content {
        Content::Book(book) => book.allow_saving(),
        _ => panic!("es un libro"),
    }
    opened::show_view_if_current(ui, request, Ok(content));
    settle();
}

/// Toca el centro de la celda de una columna y una fila.
fn tap_on(ui: &MainWindow, column: &str, row: &str) {
    let (header, number) = (header(ui, column), number(ui, row));
    let position = LogicalPosition::new(
        header.x + header.width / 2.0,
        number.y + number.height / 2.0,
    );
    let button = PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
}

#[test]
fn an_old_excel_shows_its_sheets_and_says_it_can_only_be_seen() {
    let ui = window();
    open_book(&ui, "cuadrante.xls", OLD_ROSTER);
    let size = size_text(OLD_ROSTER.len() as u64);
    let line = format!("Excel antiguo · {size} · Solo lectura");
    assert!(by_label(&ui, &line).is_some(), "{line}");
    assert_eq!(tab_names(&ui), ["RECEPCIÓN", "ALMACÉN", "NOCHES"]);
    assert_eq!(text_at(&ui, "A", "3"), ADRIAN);
    assert_eq!(text_at(&ui, "B", "3"), "7:00");
    assert!(by_label(&ui, "Guardar").is_none());
    assert_no_technology_names(&ui);
}

#[test]
fn an_old_excel_cannot_be_changed_even_if_the_place_lets_write() {
    let ui = window();
    open_from_a_writable_place(&ui);
    let size = size_text(OLD_ROSTER.len() as u64);
    let line = format!("Excel antiguo · {size} · Solo lectura");
    assert!(by_label(&ui, &line).is_some(), "{line}");

    tap_on(&ui, "B", "3");
    assert!(!ui.global::<ViewerData>().get_editing());
    assert!(by_label(&ui, "No se puede cambiar").is_some());
    assert!(by_label(&ui, WHY).is_some());
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
    tap_button(&ui, "Entendido");
    assert!(by_label(&ui, "No se puede cambiar").is_none());
    assert!(by_label(&ui, "Guardar").is_none());
}

#[test]
fn an_old_excel_is_searched_like_a_new_one() {
    let ui = window();
    open_book(&ui, "cuadrante.xls", OLD_ROSTER);
    search(&ui, "estefania");
    assert_eq!(shown_numbers(&ui), ["1", "2", "6", "7", "8"]);
    assert_eq!(
        tab_names(&ui),
        ["RECEPCIÓN · 1", "ALMACÉN · 1", "NOCHES · 0"]
    );
}

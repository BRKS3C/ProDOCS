//! Tests de la interfaz sin pantalla (`i-slint-backend-testing`). Describen lo que pide cada
//! pantalla: se escribieron antes que la interfaz.

mod book;
mod copy;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, mock_elapsed_time};
use prodocs_core::document::Document;
use prodocs_core::sample;
use prodocs_core::table::Table;
use prodocs_core::view::View;
use slint::platform::{Key, PointerEventButton, WindowEvent, WindowEventDispatchResult};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};

use super::{MainWindow, OpenedData, SheetData, Theme, ViewerData, new_window, opened, viewer};

/// Pantalla de un móvil (dp).
const WIDTH: f32 = 400.0;
const HEIGHT: f32 = 800.0;

fn window() -> MainWindow {
    i_slint_backend_testing::init_no_event_loop();
    let ui = new_window().expect("se crea la ventana");
    ui.window().set_size(LogicalSize::new(WIDTH, HEIGHT));
    ui.show().expect("se muestra la ventana");
    ui
}

fn by_label(ui: &MainWindow, label: &str) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(ui, label).next()
}

fn search_box(ui: &MainWindow) -> ElementHandle {
    ElementQuery::from_root(ui)
        .match_descendants()
        .match_accessible_role(AccessibleRole::TextInput)
        .find_first()
        .expect("hay una caja de búsqueda")
}

fn about_is_open(ui: &MainWindow) -> bool {
    by_label(ui, "Volver").is_some()
}

/// Envía una pulsación o una suelta de tecla y dice si la interfaz la ha usado.
fn accepted(ui: &MainWindow, event: WindowEvent) -> bool {
    matches!(
        ui.window().dispatch_event_with_result(event),
        Ok(WindowEventDispatchResult::Accepted)
    )
}

fn back_pressed() -> WindowEvent {
    WindowEvent::KeyPressed {
        text: Key::Back.into(),
    }
}

fn back_released() -> WindowEvent {
    WindowEvent::KeyReleased {
        text: Key::Back.into(),
    }
}

fn click(element: &ElementHandle) {
    element.mock_single_click(PointerEventButton::Left);
}

fn press(ui: &MainWindow, text: impl Into<SharedString>) {
    let text = text.into();
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

fn type_text(ui: &MainWindow, text: &str) {
    for character in text.chars() {
        press(ui, character.to_string());
    }
}

fn open_about(ui: &MainWindow) {
    click(&by_label(ui, "Menú").expect("botón del menú"));
    click(&by_label(ui, "Acerca de ProDOCS").expect("opción del menú"));
}

#[test]
fn the_start_screen_has_top_bar_search_box_and_empty_state() {
    let ui = window();
    assert!(by_label(&ui, "ProDOCS").is_some(), "barra superior");
    assert_eq!(
        search_box(&ui).accessible_label().as_deref(),
        Some("Buscar")
    );
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn typing_in_the_search_box_accepts_accents_and_enie() {
    let ui = window();
    click(&search_box(&ui));
    type_text(&ui, "canción ñandú");
    assert_eq!(
        search_box(&ui).accessible_value().as_deref(),
        Some("canción ñandú")
    );
    assert!(by_label(&ui, "No hay dónde buscar «canción ñandú»").is_some());
}

#[test]
fn the_clear_button_empties_the_search() {
    let ui = window();
    assert!(by_label(&ui, "Borrar búsqueda").is_none(), "no sobra");
    click(&search_box(&ui));
    type_text(&ui, "abc");
    click(&by_label(&ui, "Borrar búsqueda").expect("botón de borrar"));
    assert_eq!(search_box(&ui).accessible_value().as_deref(), Some(""));
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn about_with_the_version_is_reachable_from_the_top_menu() {
    let ui = window();
    assert!(!about_is_open(&ui));
    open_about(&ui);
    assert!(about_is_open(&ui));
    let version = concat!("Versión ", env!("CARGO_PKG_VERSION"));
    assert!(by_label(&ui, version).is_some());
}

/// Ningún texto de la pantalla actual nombra las herramientas con las que está hecha la app.
fn assert_no_technology_names(ui: &MainWindow) {
    for element in ElementQuery::from_root(ui).match_descendants().find_all() {
        let label = element
            .accessible_label()
            .unwrap_or_default()
            .to_lowercase();
        for name in ["slint", "rust", "skia"] {
            assert!(!label.contains(name), "se ve «{label}»");
        }
    }
}

#[test]
fn the_app_does_not_say_what_it_is_made_with() {
    let ui = window();
    assert_no_technology_names(&ui);
    click(&by_label(&ui, "Menú").expect("botón del menú"));
    assert_no_technology_names(&ui);
    click(&by_label(&ui, "Acerca de ProDOCS").expect("opción del menú"));
    assert_no_technology_names(&ui);
}

#[test]
fn back_closes_about_and_returns_to_the_start_screen() {
    let ui = window();
    open_about(&ui);
    press(&ui, Key::Back);
    assert!(!about_is_open(&ui));
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn back_closes_the_menu_without_opening_anything() {
    let ui = window();
    click(&by_label(&ui, "Menú").expect("botón del menú"));
    press(&ui, Key::Back);
    assert!(by_label(&ui, "Acerca de ProDOCS").is_none());
    assert!(!about_is_open(&ui));
}

// En Android, Atrás puede llegar como una tecla. Si la app usa la pulsación pero no la suelta,
// el sistema la vuelve a entregar como «Atrás» y, ya sin nada que cerrar, se sale de la app.
#[test]
fn regresion_back_is_used_both_when_pressed_and_when_released() {
    let ui = window();
    click(&by_label(&ui, "Menú").expect("botón del menú"));
    assert!(accepted(&ui, back_pressed()), "pulsar con el menú abierto");
    assert!(accepted(&ui, back_released()), "soltar tras cerrar el menú");

    open_about(&ui);
    assert!(accepted(&ui, back_pressed()), "pulsar en «Acerca de»");
    assert!(accepted(&ui, back_released()), "soltar tras volver");
}

// En el móvil, una sola pulsación de Atrás puede llegar dos veces: como tecla y como aviso de
// «Atrás» del sistema. Con trazas se vio: pulsada, pulsada, soltada, soltada.
#[test]
fn regresion_one_back_delivered_twice_goes_back_only_once() {
    let ui = window();
    click(&by_label(&ui, "Menú").expect("botón del menú"));
    for (event, name) in [
        (back_pressed(), "primera pulsada"),
        (back_pressed(), "segunda pulsada"),
        (back_released(), "primera soltada"),
        (back_released(), "segunda soltada"),
    ] {
        assert!(accepted(&ui, event), "{name}");
    }
    assert!(by_label(&ui, "Acerca de ProDOCS").is_none(), "menú cerrado");
    // La siguiente, ya en el inicio, es del sistema.
    assert!(!accepted(&ui, back_pressed()));
    assert!(!accepted(&ui, back_released()));
}

#[test]
fn a_back_without_release_does_not_block_the_next_one() {
    let ui = window();
    click(&by_label(&ui, "Menú").expect("botón del menú"));
    assert!(accepted(&ui, back_pressed())); // y la suelta no llega nunca

    open_about(&ui);
    press(&ui, Key::Back);
    assert!(!about_is_open(&ui));
    assert!(!accepted(&ui, back_pressed()));
}

#[test]
fn back_on_the_start_screen_is_left_to_the_system() {
    let ui = window();
    assert!(!accepted(&ui, back_pressed()));
    assert!(!accepted(&ui, back_released()));

    // Tampoco después de haber usado Atrás para volver.
    open_about(&ui);
    press(&ui, Key::Back);
    assert!(!accepted(&ui, back_pressed()));
    assert!(!accepted(&ui, back_released()));
}

#[test]
fn the_back_button_of_about_returns_to_the_start_screen() {
    let ui = window();
    open_about(&ui);
    click(&by_label(&ui, "Volver").expect("botón de volver"));
    assert!(!about_is_open(&ui));
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

/// Todo lo que se puede tocar en la pantalla actual mide al menos 48 x 48 dp.
fn assert_touch_targets(ui: &MainWindow) {
    let mut found = 0;
    for role in [
        AccessibleRole::Button,
        AccessibleRole::TextInput,
        AccessibleRole::ListItem,
    ] {
        for element in ElementQuery::from_root(ui)
            .match_descendants()
            .match_accessible_role(role)
            .find_all()
        {
            let size = element.size();
            let label = element.accessible_label().unwrap_or_default();
            assert!(
                size.width >= 48.0 && size.height >= 48.0,
                "«{label}» mide {size:?}"
            );
            found += 1;
        }
    }
    assert!(found > 0, "no se ha encontrado nada que tocar");
}

#[test]
fn touch_targets_are_at_least_48_dp() {
    let ui = window();
    assert_touch_targets(&ui);
    click(&search_box(&ui));
    type_text(&ui, "a");
    assert_touch_targets(&ui); // con el botón de borrar
    click(&by_label(&ui, "Menú").expect("botón del menú"));
    assert_touch_targets(&ui); // con el menú abierto
    click(&by_label(&ui, "Acerca de ProDOCS").expect("opción del menú"));
    assert_touch_targets(&ui); // en «Acerca de»
}

fn assert_inside(element: &ElementHandle, top: f32, bottom: f32) {
    let y = element.absolute_position().y;
    let height = element.size().height;
    let label = element.accessible_label().unwrap_or_default();
    assert!(y >= top, "«{label}» queda bajo la barra de estado: y = {y}");
    assert!(
        y + height <= bottom,
        "«{label}» queda tapado abajo: {}",
        y + height
    );
}

#[test]
fn nothing_is_drawn_under_the_system_bars() {
    let ui = window();
    ui.set_inset_top(40.0);
    ui.set_inset_bottom(32.0);
    let bottom = HEIGHT - 32.0;
    for label in ["ProDOCS", "Menú", "Buscar", "Ningún archivo abierto"] {
        assert_inside(&by_label(&ui, label).expect(label), 40.0, bottom);
    }
    open_about(&ui);
    assert_inside(&by_label(&ui, "Volver").expect("volver"), 40.0, bottom);
}

#[test]
fn the_message_stays_above_the_keyboard() {
    let ui = window();
    ui.set_inset_bottom(360.0); // teclado abierto
    let detail = "Tus archivos no salen de tu dispositivo.";
    assert_inside(&by_label(&ui, detail).expect(detail), 0.0, HEIGHT - 360.0);
}

/// Contraste WCAG entre dos colores opacos.
fn contrast(a: slint::Color, b: slint::Color) -> f32 {
    fn luminance(color: slint::Color) -> f32 {
        let linear = |channel: u8| {
            let c = f32::from(channel) / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.red())
            + 0.7152 * linear(color.green())
            + 0.0722 * linear(color.blue())
    }
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn light_and_dark_themes_are_readable() {
    let ui = window();
    let theme = ui.global::<Theme>();
    let mut backgrounds = Vec::new();
    for dark in [false, true] {
        theme.set_dark(dark);
        let background = theme.get_background().color();
        let surface = theme.get_surface().color();
        let field = theme.get_field().color();
        for (name, color, over) in [
            ("texto", theme.get_text(), background),
            ("texto en el menú", theme.get_text(), surface),
            ("texto en la caja", theme.get_text(), field),
            ("secundario", theme.get_muted(), background),
            ("secundario en la caja", theme.get_muted(), field),
        ] {
            let ratio = contrast(color.color(), over);
            assert!(ratio >= 4.5, "oscuro = {dark}, {name}: contraste {ratio}");
        }
        backgrounds.push(background);
    }
    assert!(contrast(backgrounds[0], backgrounds[1]) > 10.0);
}

// ---- La hoja: una rejilla grande con datos de ejemplo ----

/// Los mismos datos que muestra la app en «Hoja de ejemplo».
fn sample_table() -> Table {
    sample::schedule(sample::ROWS, sample::SEED)
}

fn open_sheet(ui: &MainWindow) {
    click(&by_label(ui, "Menú").expect("botón del menú"));
    click(&by_label(ui, "Hoja de ejemplo").expect("opción del menú"));
}

/// Los elementos de la rejilla de un tipo: `GridCell`, `ColumnHeader` o `RowNumber`.
fn of_type(ui: &MainWindow, type_name: &str) -> Vec<ElementHandle> {
    ElementQuery::from_root(ui)
        .match_descendants()
        .match_inherits(type_name)
        .find_all()
}

struct Placed {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    label: String,
}

/// Cada elemento una vez: la búsqueda de la herramienta de test repite los de la rejilla. Que
/// no estén repetidos de verdad lo comprueba `only_what_is_visible_is_drawn`.
fn placed(ui: &MainWindow, type_name: &str) -> Vec<Placed> {
    let mut all: Vec<Placed> = of_type(ui, type_name)
        .iter()
        .map(|element| Placed {
            x: element.absolute_position().x,
            y: element.absolute_position().y,
            width: element.size().width,
            height: element.size().height,
            label: element.accessible_label().unwrap_or_default().to_string(),
        })
        .collect();
    all.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
    all.dedup_by(|a, b| a.x == b.x && a.y == b.y && a.label == b.label);
    all
}

/// Lo que se ve de la rejilla: en cada hueco a la vista, entre las cabeceras y los bordes de
/// abajo y de la derecha, está la celda que toca con su texto. Devuelve las filas (desde 1) y
/// las columnas (desde 0) a la vista.
fn assert_no_blank_cells(ui: &MainWindow, table: &Table, bottom: f32) -> (Vec<usize>, Vec<usize>) {
    let mut headers = placed(ui, "ColumnHeader");
    let mut numbers = placed(ui, "RowNumber");
    assert!(!headers.is_empty() && !numbers.is_empty(), "sin cabeceras");
    let top = headers[0].y + headers[0].height;
    let left = numbers[0].x + numbers[0].width;

    headers.retain(|h| h.x < WIDTH && h.x + h.width > left);
    numbers.retain(|n| n.y < bottom && n.y + n.height > top);
    headers.sort_by(|a, b| a.x.total_cmp(&b.x));
    numbers.sort_by(|a, b| a.y.total_cmp(&b.y));

    let columns: Vec<usize> = headers
        .iter()
        .map(|header| {
            (0..table.columns())
                .find(|&column| table.header(column) == header.label)
                .unwrap_or_else(|| panic!("cabecera desconocida «{}»", header.label))
        })
        .collect();
    let rows: Vec<usize> = numbers
        .iter()
        .map(|number| number.label.parse().expect("número de fila"))
        .collect();

    // Las cabeceras cubren la vista sin saltos.
    assert!(columns.windows(2).all(|w| w[1] == w[0] + 1), "{columns:?}");
    assert!(rows.windows(2).all(|w| w[1] == w[0] + 1), "{rows:?}");
    assert!(headers[0].x <= left + 0.5, "hueco a la izquierda");
    let last_header = headers.last().unwrap();
    assert!(
        last_header.x + last_header.width >= WIDTH - 0.5
            || columns.last() == Some(&(table.columns() - 1)),
        "hueco a la derecha"
    );
    assert!(numbers[0].y <= top + 0.5, "hueco arriba");
    let last_number = numbers.last().unwrap();
    assert!(
        last_number.y + last_number.height >= bottom - 0.5 || rows.last() == Some(&table.rows()),
        "hueco abajo"
    );

    let cells = placed(ui, "GridCell");
    for (number, &row) in numbers.iter().zip(&rows) {
        for (header, &column) in headers.iter().zip(&columns) {
            let cell = cells
                .iter()
                .find(|c| (c.x - header.x).abs() < 0.5 && (c.y - number.y).abs() < 0.5)
                .unwrap_or_else(|| panic!("celda en blanco: fila {row}, columna {column}"));
            assert_eq!(cell.label, table.cell(row - 1, column), "fila {row}");
            assert!((cell.width - header.width).abs() < 0.5);
        }
    }
    (rows, columns)
}

/// Gesto de desplazamiento (rueda o panel táctil) y un rato para que pare.
fn scroll(ui: &MainWindow, delta_x: f32, delta_y: f32) {
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(WIDTH / 2.0, HEIGHT / 2.0),
        delta_x,
        delta_y,
    });
    mock_elapsed_time(Duration::from_secs(2));
}

/// Arrastre con el dedo desde el centro, con su inercia.
fn drag(ui: &MainWindow, delta_x: f32, delta_y: f32) {
    let start = LogicalPosition::new(WIDTH / 2.0, HEIGHT / 2.0);
    let window = ui.window();
    window.dispatch_event(WindowEvent::PointerMoved { position: start });
    window.dispatch_event(WindowEvent::PointerPressed {
        position: start,
        button: PointerEventButton::Left,
    });
    let mut position = start;
    for step in 1..=10_u8 {
        let part = f32::from(step) / 10.0;
        position = LogicalPosition::new(start.x + delta_x * part, start.y + delta_y * part);
        mock_elapsed_time(Duration::from_millis(16));
        window.dispatch_event(WindowEvent::PointerMoved { position });
    }
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
    mock_elapsed_time(Duration::from_secs(5));
}

#[test]
fn the_menu_opens_the_sample_sheet_at_its_first_cells() {
    let ui = window();
    assert!(of_type(&ui, "GridCell").is_empty());
    open_sheet(&ui);
    assert!(by_label(&ui, "Hoja de ejemplo").is_some(), "título");
    let table = sample_table();
    let (rows, columns) = assert_no_blank_cells(&ui, &table, HEIGHT);
    assert_eq!((rows[0], columns[0]), (1, 0));
    assert!(by_label(&ui, "Nombre").is_some());
    assert!(by_label(&ui, table.cell(0, 0)).is_some());
}

#[test]
fn only_what_is_visible_is_drawn() {
    let ui = window();
    // Cada celda que existe pide su texto una vez: se cuentan las peticiones.
    let asked = Rc::new(Cell::new(0));
    let (counter, table) = (asked.clone(), sample_table());
    ui.global::<SheetData>().on_cell(move |row, column| {
        counter.set(counter.get() + 1);
        table.cell(row as usize, column as usize).into()
    });
    open_sheet(&ui);
    let (rows, columns) = assert_no_blank_cells(&ui, &sample_table(), HEIGHT);
    // Como mucho, una fila y una columna de más; nunca las 300.000.
    assert!(
        asked.get() <= (rows.len() + 1) * (columns.len() + 1),
        "{} celdas para {} x {}",
        asked.get(),
        rows.len(),
        columns.len()
    );
}

#[test]
fn scrolling_leaves_no_blank_cells_and_the_headers_stay() {
    let ui = window();
    open_sheet(&ui);
    let table = sample_table();
    let header_y = placed(&ui, "ColumnHeader")[0].y;
    let number_x = placed(&ui, "RowNumber")[0].x;

    let role_x = || {
        let headers = placed(&ui, "ColumnHeader");
        headers.iter().find(|h| h.label == "Puesto").map(|h| h.x)
    };

    let mut seen = Vec::new();
    let mut role = Vec::new();
    for (dx, dy) in [
        (0.0, -53.0),
        (0.0, -1_000.0),
        (-91.0, 0.0),
        (-700.0, -90_000.0),
        (300.0, 45_000.0),
    ] {
        scroll(&ui, dx, dy);
        let (rows, columns) = assert_no_blank_cells(&ui, &table, HEIGHT);
        seen.push((rows[0], columns[0]));
        role.push(role_x());
        assert!(placed(&ui, "ColumnHeader").iter().all(|h| h.y == header_y));
        assert!(placed(&ui, "RowNumber").iter().all(|n| n.x == number_x));
    }
    assert!(seen[1].0 > seen[0].0 && seen[0].0 > 1, "vertical: {seen:?}");
    let moved = role[1].expect("a la vista") - role[2].expect("a la vista");
    assert!((moved - 91.0).abs() < 0.5, "horizontal: {role:?}");
    assert!(seen[3].1 > 3, "horizontal: {seen:?}");
    assert!(seen[3].0 > 2_000 && seen[4].0 < seen[3].0, "{seen:?}");
}

#[test]
fn a_finger_drags_the_sheet_both_ways() {
    let ui = window();
    open_sheet(&ui);
    let table = sample_table();
    drag(&ui, 0.0, -300.0);
    let (rows, columns) = assert_no_blank_cells(&ui, &table, HEIGHT);
    assert!(rows[0] > 5 && columns[0] == 0, "fila {}", rows[0]);
    drag(&ui, -250.0, 0.0);
    let (_, columns) = assert_no_blank_cells(&ui, &table, HEIGHT);
    assert!(columns[0] > 0);
}

#[test]
fn the_last_row_and_column_can_be_reached() {
    let ui = window();
    open_sheet(&ui);
    scroll(&ui, -1e7, -1e7);
    let (rows, columns) = assert_no_blank_cells(&ui, &sample_table(), HEIGHT);
    assert_eq!(rows.last(), Some(&sample::ROWS));
    assert_eq!(columns.last(), Some(&(sample::COLUMNS - 1)));
}

#[test]
fn the_sheet_follows_a_change_of_size() {
    let ui = window();
    open_sheet(&ui);
    scroll(&ui, -200.0, -4_000.0);
    ui.set_inset_bottom(360.0);
    assert_no_blank_cells(&ui, &sample_table(), HEIGHT - 360.0);
    ui.set_inset_bottom(0.0);
    assert_no_blank_cells(&ui, &sample_table(), HEIGHT);
}

#[test]
fn back_closes_the_sheet_and_returns_to_the_start_screen() {
    let ui = window();
    open_sheet(&ui);
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    assert!(of_type(&ui, "GridCell").is_empty());
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
    assert!(!accepted(&ui, back_pressed()));

    open_sheet(&ui);
    click(&by_label(&ui, "Volver").expect("botón de volver"));
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn reopening_the_sheet_starts_at_the_top() {
    let ui = window();
    open_sheet(&ui);
    scroll(&ui, -500.0, -5_000.0);
    press(&ui, Key::Back);
    open_sheet(&ui);
    let (rows, columns) = assert_no_blank_cells(&ui, &sample_table(), HEIGHT);
    assert_eq!((rows[0], columns[0]), (1, 0));
}

#[test]
fn the_sheet_respects_system_bars_touch_targets_and_says_nothing_of_its_tools() {
    let ui = window();
    ui.set_inset_top(40.0);
    ui.set_inset_bottom(32.0);
    open_sheet(&ui);
    assert_inside(
        &by_label(&ui, "Volver").expect("volver"),
        40.0,
        HEIGHT - 32.0,
    );
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
    let top = placed(&ui, "ColumnHeader")[0].y;
    assert!(
        top >= 40.0 + 56.0,
        "la rejilla va bajo la barra superior: {top}"
    );
    scroll(&ui, -1e7, -1e7);
    let last = placed(&ui, "RowNumber")
        .into_iter()
        .find(|n| n.label == "10000")
        .expect("última fila");
    assert!(last.y + last.height <= HEIGHT - 32.0 + 0.5, "tapada abajo");
}

// ---- La búsqueda con enfoque sobre la hoja (R2) ----

/// Un turno de la interfaz, como el que pasa entre un toque y el siguiente.
fn settle() {
    mock_elapsed_time(Duration::from_millis(16));
}

/// Toca la caja de búsqueda y escribe.
fn search(ui: &MainWindow, query: &str) {
    click(&search_box(ui));
    type_text(ui, query);
    settle();
}

fn clear_search(ui: &MainWindow) {
    click(&by_label(ui, "Borrar búsqueda").expect("botón de borrar"));
    settle();
}

fn total_rows(ui: &MainWindow) -> usize {
    usize::try_from(ui.global::<SheetData>().get_rows()).expect("filas")
}

/// Las filas (desde 1) cuyo nombre es exactamente `name`.
fn rows_of(table: &Table, name: &str) -> Vec<usize> {
    (0..table.rows())
        .filter(|&row| table.cell(row, 0) == name)
        .map(|row| row + 1)
        .collect()
}

/// Los números de las filas a la vista. De paso comprueba que en cada hueco a la vista está la
/// celda de esa fila y esa columna.
fn shown_rows(ui: &MainWindow, table: &Table, bottom: f32) -> Vec<usize> {
    let mut headers = placed(ui, "ColumnHeader");
    let mut numbers = placed(ui, "RowNumber");
    assert!(!headers.is_empty() && !numbers.is_empty(), "sin filas");
    let top = headers[0].y + headers[0].height;
    let left = numbers[0].x + numbers[0].width;
    headers.retain(|h| h.x < WIDTH && h.x + h.width > left);
    numbers.retain(|n| n.y < bottom && n.y + n.height > top);
    numbers.sort_by(|a, b| a.y.total_cmp(&b.y));

    let cells = placed(ui, "GridCell");
    numbers
        .iter()
        .map(|number| {
            let row: usize = number.label.parse().expect("número de fila");
            for header in &headers {
                let column = (0..table.columns())
                    .find(|&column| table.header(column) == header.label)
                    .expect("cabecera conocida");
                let cell = cells
                    .iter()
                    .find(|c| (c.x - header.x).abs() < 0.5 && (c.y - number.y).abs() < 0.5)
                    .unwrap_or_else(|| panic!("celda en blanco: fila {row}, columna {column}"));
                assert_eq!(cell.label, table.cell(row - 1, column), "fila {row}");
            }
            row
        })
        .collect()
}

#[test]
fn the_sheet_has_a_search_box_between_the_top_bar_and_the_grid() {
    let ui = window();
    open_sheet(&ui);
    let back = by_label(&ui, "Volver").expect("volver");
    let input = search_box(&ui);
    assert!(input.absolute_position().y >= back.absolute_position().y + back.size().height);
    let header_top = placed(&ui, "ColumnHeader")[0].y;
    assert!(input.absolute_position().y + input.size().height <= header_top);
}

#[test]
fn searching_leaves_only_the_matching_rows_with_their_numbers() {
    let ui = window();
    let table = sample_table();
    let expected = rows_of(&table, "Lucía Peña");
    open_sheet(&ui);
    search(&ui, "Lucía Peña");
    let rows = shown_rows(&ui, &table, HEIGHT);
    assert!(rows.len() > 5, "{rows:?}");
    assert_eq!(rows[..], expected[..rows.len()]);
    assert_eq!(total_rows(&ui), expected.len());
    assert!(by_label(&ui, "Nombre").is_some(), "cabeceras");
    scroll(&ui, 0.0, -1e7);
    assert_eq!(shown_rows(&ui, &table, HEIGHT).last(), expected.last());
    assert_touch_targets(&ui);
}

#[test]
fn the_search_on_the_sheet_ignores_case_and_accents() {
    let ui = window();
    let table = sample_table();
    let expected = rows_of(&table, "Lucía Peña");
    open_sheet(&ui);
    search(&ui, "lucia pena");
    let rows = shown_rows(&ui, &table, HEIGHT);
    assert_eq!(rows[..], expected[..rows.len()]);
    assert_eq!(total_rows(&ui), expected.len());
}

#[test]
fn a_search_without_results_says_so_and_clearing_brings_everything_back() {
    let ui = window();
    open_sheet(&ui);
    assert!(by_label(&ui, "Sin coincidencias").is_none());
    search(&ui, "zzz");
    assert!(by_label(&ui, "Sin coincidencias").is_some());
    assert!(of_type(&ui, "GridCell").is_empty());
    assert!(of_type(&ui, "RowNumber").is_empty());
    assert!(by_label(&ui, "Nombre").is_some(), "las cabeceras se quedan");
    clear_search(&ui);
    assert!(by_label(&ui, "Sin coincidencias").is_none());
    assert_eq!(total_rows(&ui), sample::ROWS);
    let (rows, columns) = assert_no_blank_cells(&ui, &sample_table(), HEIGHT);
    assert_eq!((rows[0], columns[0]), (1, 0));
}

#[test]
fn clearing_the_search_returns_to_the_same_position() {
    let ui = window();
    let table = sample_table();
    open_sheet(&ui);
    scroll(&ui, -300.0, -5_000.0);
    let before = assert_no_blank_cells(&ui, &table, HEIGHT);
    assert!(before.0[0] > 50 && before.1[0] > 0, "{before:?}");

    // Con el botón de borrar.
    search(&ui, "lucia");
    scroll(&ui, 0.0, -700.0);
    clear_search(&ui);
    assert_eq!(assert_no_blank_cells(&ui, &table, HEIGHT), before);

    // Borrando letra a letra.
    search(&ui, "ana");
    for _ in 0..3 {
        press(&ui, Key::Backspace);
        settle();
    }
    assert_eq!(assert_no_blank_cells(&ui, &table, HEIGHT), before);
}

#[test]
fn each_change_of_the_search_starts_at_its_first_match() {
    let ui = window();
    let table = sample_table();
    let expected = rows_of(&table, "Lucía Peña");
    open_sheet(&ui);
    scroll(&ui, 0.0, -5_000.0);
    search(&ui, "lucia pen");
    assert_eq!(shown_rows(&ui, &table, HEIGHT)[0], expected[0]);
    scroll(&ui, 0.0, -300.0);
    assert!(shown_rows(&ui, &table, HEIGHT)[0] > expected[0]);
    type_text(&ui, "a");
    settle();
    assert_eq!(shown_rows(&ui, &table, HEIGHT)[0], expected[0]);
}

#[test]
fn back_leaves_the_search_before_leaving_the_sheet() {
    let ui = window();
    open_sheet(&ui);
    search(&ui, "zzz");
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    settle();
    assert_eq!(search_box(&ui).accessible_value().as_deref(), Some(""));
    assert_eq!(total_rows(&ui), sample::ROWS);
    assert!(
        by_label(&ui, "Hoja de ejemplo").is_some(),
        "sigue en la hoja"
    );
    press(&ui, Key::Back);
    settle();
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

// El botón «buscar» del teclado lo cierra; Atrás tiene que seguir siendo de la app.
#[test]
fn back_still_leaves_the_search_after_the_search_key_of_the_keyboard() {
    let ui = window();
    open_sheet(&ui);
    search(&ui, "zzz");
    press(&ui, Key::Return);
    settle();
    assert!(
        accepted(&ui, back_pressed()),
        "si no, el sistema cierra la app"
    );
    assert!(accepted(&ui, back_released()));
    settle();
    assert_eq!(total_rows(&ui), sample::ROWS);
}

#[test]
fn closing_the_sheet_forgets_the_search() {
    let ui = window();
    open_sheet(&ui);
    scroll(&ui, 0.0, -3_000.0);
    search(&ui, "zzz");
    click(&by_label(&ui, "Volver").expect("botón de volver"));
    settle();
    open_sheet(&ui);
    settle();
    assert_eq!(search_box(&ui).accessible_value().as_deref(), Some(""));
    assert_eq!(total_rows(&ui), sample::ROWS);
    let (rows, columns) = assert_no_blank_cells(&ui, &sample_table(), HEIGHT);
    assert_eq!((rows[0], columns[0]), (1, 0));
}

#[test]
fn the_search_of_the_start_screen_does_not_filter_the_sheet() {
    let ui = window();
    search(&ui, "zzz");
    open_sheet(&ui);
    settle();
    assert_eq!(search_box(&ui).accessible_value().as_deref(), Some(""));
    assert_eq!(total_rows(&ui), sample::ROWS);
}

// El teclado de Android cambia el texto sin pasar por las teclas (y al borrar lo último que
// queda no avisa de que se ha «editado»): hay que filtrar cambie como cambie.
#[test]
fn the_search_follows_the_text_however_it_changes() {
    let ui = window();
    open_sheet(&ui);
    search_box(&ui).set_accessible_value("zzz");
    settle();
    assert!(by_label(&ui, "Sin coincidencias").is_some());
    search_box(&ui).set_accessible_value("");
    settle();
    assert_eq!(total_rows(&ui), sample::ROWS);
}

#[test]
fn results_are_shown_above_the_keyboard() {
    let ui = window();
    let table = sample_table();
    let expected = rows_of(&table, "Lucía Peña");
    open_sheet(&ui);
    ui.set_inset_bottom(360.0);
    search(&ui, "lucia pena");
    let rows = shown_rows(&ui, &table, HEIGHT - 360.0);
    assert!(!rows.is_empty());
    assert_eq!(rows[..], expected[..rows.len()]);
}

/// Un documento como los que llegan de otra app.
fn document(name: &str, length: usize) -> Document {
    let bytes = vec![b'a'; length];
    Document::read(name.into(), &bytes[..], &std::env::temp_dir()).expect("se lee")
}

#[test]
fn while_a_file_is_being_read_the_screen_says_so() {
    let ui = window();
    opened::opening(&ui);
    assert!(by_label(&ui, "Abriendo el archivo…").is_some());
    assert!(by_label(&ui, "Ningún archivo abierto").is_none());
}

#[test]
fn an_opened_file_shows_its_name_size_and_content() {
    let ui = window();
    opened::opening(&ui);
    opened::show(&ui, Ok(document("Año señalado.txt", 1_234)));
    settle();
    assert!(by_label(&ui, "Año señalado.txt").is_some(), "el nombre");
    assert!(by_label(&ui, "Texto · UTF-8 · 1,2 kB · Solo lectura").is_some());
    let rows = visible_file_rows(&ui, HEIGHT);
    assert!(rows.len() > 1, "cabe a lo ancho");
    let only_a = |row: &FileRow| !row.text.is_empty() && row.text.chars().all(|c| c == 'a');
    assert!(rows.iter().all(only_a));
    assert_eq!(rows[0].margin, "1");
    assert!(rows[1..].iter().all(|row| row.margin.is_empty()));
    // Las filas que no caben en la pantalla no se dibujan, pero están.
    let all: String = ui
        .global::<ViewerData>()
        .get_rows()
        .iter()
        .map(|row| row.text.to_string())
        .collect();
    assert_eq!(
        all,
        "a".repeat(1_234),
        "todo el contenido, partido en filas"
    );
    assert!(by_label(&ui, "Abriendo el archivo…").is_none());
    assert!(by_label(&ui, "Ningún archivo abierto").is_none());
    assert_no_technology_names(&ui);
}

#[test]
fn a_file_that_cannot_be_read_says_why() {
    let ui = window();
    opened::opening(&ui);
    opened::show(&ui, Err(std::io::ErrorKind::PermissionDenied.into()));
    assert!(by_label(&ui, "No se ha podido abrir el archivo").is_some());
    assert!(by_label(&ui, "No hay permiso para leerlo.").is_some());
    assert!(by_label(&ui, "Abriendo el archivo…").is_none());
}

#[test]
fn the_back_arrow_of_an_opened_file_goes_to_the_start_screen() {
    let ui = window();
    opened::show(&ui, Ok(document("notas.txt", 5)));
    click(&by_label(&ui, "Volver").expect("flecha"));
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
    assert!(by_label(&ui, "notas.txt").is_none());
}

#[test]
fn system_back_on_a_file_opened_from_another_app_returns_to_that_app() {
    let ui = window();
    opened::show(&ui, Ok(document("notas.txt", 5)));
    // La app no usa la tecla: el sistema la cierra y se vuelve a quien la llamó.
    assert!(!accepted(&ui, back_pressed()));
    assert!(!accepted(&ui, back_released()));
    assert!(
        by_label(&ui, "notas.txt").is_some(),
        "no salta antes al inicio"
    );
}

#[test]
fn the_start_screen_has_a_button_that_asks_for_a_file() {
    let ui = window();
    let asked = Rc::new(Cell::new(0));
    let counter = asked.clone();
    ui.on_open_file(move || counter.set(counter.get() + 1));
    let button = by_label(&ui, "Abrir archivo").expect("botón para abrir un archivo");
    assert!(button.size().height >= 48.0, "se toca con el dedo");
    click(&button);
    assert_eq!(asked.get(), 1);
    assert!(
        by_label(&ui, "Ningún archivo abierto").is_some(),
        "hasta que se elige uno no cambia nada"
    );
}

#[test]
fn system_back_on_a_picked_file_returns_to_the_start_screen() {
    let ui = window();
    opened::opening_picked(&ui);
    opened::show(&ui, Ok(document("notas.txt", 5)));
    // La pulsación llega dos veces en el móvil y solo retrocede una.
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    assert!(accepted(&ui, back_released()));
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
    assert!(by_label(&ui, "notas.txt").is_none());
    // Ya en el inicio, Atrás cierra la app.
    assert!(!accepted(&ui, back_pressed()));
}

#[test]
fn a_file_from_another_app_after_a_picked_one_still_returns_to_that_app() {
    let ui = window();
    opened::opening_picked(&ui);
    opened::opening(&ui);
    opened::show(&ui, Ok(document("notas.txt", 5)));
    assert!(!accepted(&ui, back_pressed()));
}

#[test]
fn a_file_still_being_read_does_not_come_back_after_leaving_its_screen() {
    let ui = window();
    let request = opened::opening_picked(&ui);
    click(&by_label(&ui, "Volver").expect("flecha"));
    opened::show_if_current(&ui, request, Ok(document("lento.txt", 5)));
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
    assert!(by_label(&ui, "lento.txt").is_none());
}

#[test]
fn only_the_last_requested_file_is_shown() {
    let ui = window();
    let first = opened::opening_picked(&ui);
    let second = opened::opening_picked(&ui);
    opened::show_if_current(&ui, second, Ok(document("segundo.txt", 5)));
    opened::show_if_current(&ui, first, Ok(document("primero.txt", 5)));
    assert!(by_label(&ui, "segundo.txt").is_some());
    assert!(by_label(&ui, "primero.txt").is_none());
}

#[test]
fn if_the_file_picker_cannot_be_shown_the_screen_says_so() {
    let ui = window();
    opened::picker_failed(&ui);
    assert!(by_label(&ui, "No se ha podido abrir el selector de archivos").is_some());
    assert!(accepted(&ui, back_pressed()), "se vuelve al inicio");
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn in_landscape_the_open_button_is_still_fully_on_screen() {
    let ui = window();
    // Un móvil pequeño tumbado.
    let (width, height) = (720.0, 360.0);
    ui.window().set_size(LogicalSize::new(width, height));
    let button = by_label(&ui, "Abrir archivo").expect("botón para abrir un archivo");
    let top = button.absolute_position().y;
    let search = search_box(&ui);
    let search_bottom = search.absolute_position().y + search.size().height;
    assert!(top >= search_bottom, "no se mete bajo la búsqueda: {top}");
    assert!(
        top + button.size().height <= height,
        "no queda cortado: {top}"
    );
}

// ---- El visor: texto y hexadecimal ----

struct FileRow {
    y: f32,
    height: f32,
    /// Número de línea o posición.
    margin: String,
    text: String,
}

/// Las filas del visor que existen, de arriba abajo.
fn file_rows(ui: &MainWindow) -> Vec<FileRow> {
    let mut all: Vec<FileRow> = of_type(ui, "ViewerLine")
        .iter()
        .map(|element| FileRow {
            y: element.absolute_position().y,
            height: element.size().height,
            margin: element.accessible_value().unwrap_or_default().to_string(),
            text: element.accessible_label().unwrap_or_default().to_string(),
        })
        .collect();
    all.sort_by(|a, b| a.y.total_cmp(&b.y));
    all.dedup_by(|a, b| a.y == b.y && a.text == b.text);
    all
}

/// Las filas que se ven, entre la caja de búsqueda y `bottom`. Comprueba que van seguidas, sin
/// huecos ni solapes.
fn visible_file_rows(ui: &MainWindow, bottom: f32) -> Vec<FileRow> {
    let search = search_box(ui);
    let top = search.absolute_position().y + search.size().height;
    let mut rows = file_rows(ui);
    rows.retain(|row| row.y < bottom && row.y + row.height > top);
    for pair in rows.windows(2) {
        assert!(
            (pair[1].y - pair[0].y - pair[0].height).abs() < 0.5,
            "hueco o solape entre «{}» y «{}»",
            pair[0].text,
            pair[1].text
        );
    }
    rows
}

fn texts(rows: &[FileRow]) -> Vec<&str> {
    rows.iter().map(|row| row.text.as_str()).collect()
}

fn document_with(name: &str, bytes: &[u8]) -> Document {
    Document::read(name.into(), bytes, &std::env::temp_dir()).expect("se lee")
}

/// Un archivo abierto, ya en pantalla.
fn open_file(ui: &MainWindow, bytes: &[u8]) {
    opened::opening_picked(ui);
    opened::show(ui, Ok(document_with("registro.log", bytes)));
    settle();
}

/// «línea 1», «línea 2»…
fn numbered(count: usize) -> Vec<u8> {
    (1..=count)
        .map(|n| format!("línea {n}\n"))
        .collect::<String>()
        .into_bytes()
}

#[test]
fn a_text_file_is_shown_line_by_line_with_its_numbers() {
    let ui = window();
    open_file(&ui, "Año señalado\r\n\tcon sangría\r\n\r\nfin".as_bytes());
    let rows = visible_file_rows(&ui, HEIGHT);
    assert_eq!(texts(&rows), ["Año señalado", "    con sangría", "", "fin"]);
    let margins: Vec<&str> = rows.iter().map(|row| row.margin.as_str()).collect();
    assert_eq!(margins, ["1", "2", "3", "4"]);
}

#[test]
fn a_binary_file_is_shown_in_hexadecimal() {
    let ui = window();
    open_file(&ui, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x10");
    assert!(by_label(&ui, "Binario en hexadecimal · 20 bytes · Solo lectura").is_some());
    let rows = visible_file_rows(&ui, HEIGHT);
    assert_eq!(rows[0].margin, "00000000");
    assert!(rows[0].text.starts_with("89 50 4E 47"), "{}", rows[0].text);
    assert!(rows[0].text.contains("·PNG"), "{}", rows[0].text);
}

#[test]
fn only_the_visible_rows_of_a_big_file_are_created() {
    let ui = window();
    let total = 100_000;
    open_file(&ui, &numbered(total));
    let rows = visible_file_rows(&ui, HEIGHT);
    assert_eq!(rows[0].text, "línea 1");
    let fit = (HEIGHT / rows[0].height) as usize;
    assert!(file_rows(&ui).len() <= fit + 2, "{}", file_rows(&ui).len());
    let last = rows.last().unwrap();
    assert!(last.y + last.height >= HEIGHT - 0.5, "hueco abajo");

    for (delta, first) in [(-53.0, 2), (-100_000.0, 4_000)] {
        scroll(&ui, 0.0, delta);
        let rows = visible_file_rows(&ui, HEIGHT);
        let number: usize = rows[0].margin.parse().expect("número de línea");
        assert!(number > first, "{number}");
        assert_eq!(rows[0].text, format!("línea {number}"));
        assert!(file_rows(&ui).len() <= fit + 2);
    }

    scroll(&ui, 0.0, -1e8);
    let rows = visible_file_rows(&ui, HEIGHT);
    assert_eq!(rows.last().unwrap().margin, total.to_string());
}

#[test]
fn a_finger_drags_the_file() {
    let ui = window();
    open_file(&ui, &numbered(500));
    drag(&ui, 0.0, -300.0);
    let rows = visible_file_rows(&ui, HEIGHT);
    assert!(rows[0].margin.parse::<usize>().unwrap() > 10);
}

#[test]
fn the_file_view_has_its_search_box_and_respects_bars_and_touch_targets() {
    let ui = window();
    ui.set_inset_top(40.0);
    ui.set_inset_bottom(32.0);
    open_file(&ui, &numbered(500));
    let back = by_label(&ui, "Volver").expect("volver");
    assert_inside(&back, 40.0, HEIGHT - 32.0);
    let input = search_box(&ui);
    assert!(input.absolute_position().y >= back.absolute_position().y + back.size().height);
    let rows = visible_file_rows(&ui, HEIGHT - 32.0);
    assert!(rows[0].y >= input.absolute_position().y + input.size().height - 0.5);
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
    scroll(&ui, 0.0, -1e7);
    let rows = visible_file_rows(&ui, HEIGHT - 32.0);
    let last = rows.last().unwrap();
    assert_eq!(last.margin, "500");
    assert!(last.y + last.height <= HEIGHT - 32.0 + 0.5, "tapada abajo");
}

#[test]
fn searching_in_a_file_leaves_the_matches_with_their_context() {
    let ui = window();
    let text = String::from_utf8(numbered(500)).unwrap();
    open_file(&ui, text.replace("línea 300\n", "aquí ESTÁ\n").as_bytes());
    scroll(&ui, 0.0, -2_000.0);
    let before = visible_file_rows(&ui, HEIGHT)[0].margin.clone();

    search(&ui, "esta");
    let rows = visible_file_rows(&ui, HEIGHT);
    assert_eq!(
        texts(&rows),
        [
            "línea 298",
            "línea 299",
            "aquí ESTÁ",
            "línea 301",
            "línea 302"
        ]
    );
    assert_eq!(rows[2].margin, "300");

    clear_search(&ui);
    assert_eq!(visible_file_rows(&ui, HEIGHT)[0].margin, before);
}

#[test]
fn a_search_without_results_in_a_file_says_so() {
    let ui = window();
    open_file(&ui, &numbered(20));
    search(&ui, "zzz");
    assert!(by_label(&ui, "Sin coincidencias").is_some());
    assert!(file_rows(&ui).is_empty());
    clear_search(&ui);
    assert!(by_label(&ui, "Sin coincidencias").is_none());
    assert_eq!(visible_file_rows(&ui, HEIGHT)[0].text, "línea 1");
}

#[test]
fn a_hexadecimal_view_can_be_searched() {
    let ui = window();
    let mut bytes = vec![0; 4_000];
    bytes[2_000..2_004].copy_from_slice(b"ProD");
    open_file(&ui, &bytes);
    search(&ui, "prod");
    let rows = visible_file_rows(&ui, HEIGHT);
    assert!(!rows.is_empty() && rows.len() <= 2, "{}", rows.len());
    assert!(rows[0].text.contains("50 72"), "{}", rows[0].text);
}

#[test]
fn back_leaves_the_search_before_leaving_a_picked_file() {
    let ui = window();
    open_file(&ui, &numbered(20));
    search(&ui, "zzz");
    press(&ui, Key::Back);
    settle();
    assert_eq!(search_box(&ui).accessible_value().as_deref(), Some(""));
    assert!(
        by_label(&ui, "registro.log").is_some(),
        "sigue en el archivo"
    );
    press(&ui, Key::Back);
    settle();
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn back_leaves_the_search_before_returning_to_the_other_app() {
    let ui = window();
    opened::opening(&ui);
    opened::show(&ui, Ok(document_with("notas.txt", &numbered(20))));
    settle();
    search(&ui, "zzz");
    press(&ui, Key::Return); // el botón «buscar» del teclado
    settle();
    assert!(
        accepted(&ui, back_pressed()),
        "primero se quita la búsqueda"
    );
    assert!(accepted(&ui, back_released()));
    settle();
    assert_eq!(visible_file_rows(&ui, HEIGHT)[0].text, "línea 1");
    assert!(!accepted(&ui, back_pressed()), "ahora vuelve a la otra app");
}

#[test]
fn an_empty_file_says_so() {
    let ui = window();
    open_file(&ui, b"");
    assert!(by_label(&ui, "El archivo está vacío").is_some());
    assert!(file_rows(&ui).is_empty());
}

#[test]
fn turning_the_phone_rewraps_the_text_without_losing_the_place() {
    let ui = window();
    let text: String = (1..=200)
        .map(|n| format!("línea {n}: {}\n", "palabra ".repeat(20)))
        .collect();
    open_file(&ui, text.as_bytes());
    let upright = visible_file_rows(&ui, HEIGHT);
    scroll(&ui, 0.0, -3_000.0);
    let line_on_top = |rows: &[FileRow]| {
        rows.iter()
            .find_map(|row| row.margin.parse::<usize>().ok())
            .expect("alguna línea empieza a la vista")
    };
    let before = line_on_top(&visible_file_rows(&ui, HEIGHT));
    assert!(before > 5);

    ui.window().set_size(LogicalSize::new(HEIGHT, WIDTH));
    settle();
    let turned = visible_file_rows(&ui, WIDTH);
    assert!(
        turned[0].text.len() > upright[0].text.len(),
        "filas más largas"
    );
    let after = line_on_top(&turned);
    assert!(before.abs_diff(after) <= 1, "{before} → {after}");
}

#[test]
fn opening_another_file_forgets_the_search_and_the_position() {
    let ui = window();
    open_file(&ui, &numbered(500));
    scroll(&ui, 0.0, -3_000.0);
    search(&ui, "línea 4");
    open_file(&ui, &numbered(100));
    assert_eq!(search_box(&ui).accessible_value().as_deref(), Some(""));
    assert_eq!(visible_file_rows(&ui, HEIGHT)[0].text, "línea 1");
}

#[test]
fn leaving_a_file_releases_it() {
    let ui = window();
    open_file(&ui, &numbered(500));
    assert_eq!(ui.global::<ViewerData>().get_rows().row_count(), 500);
    click(&by_label(&ui, "Volver").expect("flecha"));
    settle();
    assert_eq!(ui.global::<ViewerData>().get_rows().row_count(), 0);
    // Y al pedir otro, mientras se lee, tampoco se guarda el anterior.
    open_file(&ui, &numbered(500));
    opened::opening(&ui);
    assert_eq!(ui.global::<ViewerData>().get_rows().row_count(), 0);
}

// ---- Editar y guardar ----

/// Lo que se va escribiendo en el archivo cada vez que se guarda.
type Written = Rc<RefCell<Vec<Vec<u8>>>>;

/// Hace de Android al guardar: apunta lo que se escribe y contesta con `result`.
fn save_with(ui: &MainWindow, result: fn() -> std::io::Result<()>) -> Written {
    let written = Written::default();
    let (weak, log) = (ui.as_weak(), written.clone());
    ui.on_save_file(move || {
        let ui = weak.upgrade().expect("la ventana sigue");
        let job = viewer::save_job(&ui).expect("hay algo que guardar");
        let outcome = job.write(|content| {
            log.borrow_mut().push(content.to_vec());
            result()
        });
        viewer::saved(&ui, job, outcome);
    });
    written
}

/// Muestra un archivo en el que se puede escribir.
fn show_writable(ui: &MainWindow, request: i32, bytes: &[u8]) {
    let mut view = View::new(document_with("notas.txt", bytes), viewer::width(ui));
    view.allow_saving();
    opened::show_view_if_current(ui, request, Ok(view));
    settle();
}

/// Un archivo elegido en el selector, en el que se puede escribir.
fn open_writable(ui: &MainWindow, bytes: &[u8]) -> Written {
    let written = save_with(ui, || Ok(()));
    let request = opened::opening_picked(ui);
    show_writable(ui, request, bytes);
    written
}

/// Toca la línea que dice `text`.
fn tap_line(ui: &MainWindow, text: &str) {
    let line = of_type(ui, "ViewerLine")
        .into_iter()
        .find(|line| line.accessible_label().as_deref() == Some(text))
        .unwrap_or_else(|| panic!("no se ve la línea «{text}»"));
    click(&line);
    settle();
}

fn editor(ui: &MainWindow) -> Option<ElementHandle> {
    by_label(ui, "Texto de la línea")
}

fn editor_text(ui: &MainWindow) -> String {
    let editor = editor(ui).expect("el editor está abierto");
    editor.accessible_value().expect("tiene texto").to_string()
}

fn tap_button(ui: &MainWindow, label: &str) {
    click(&by_label(ui, label).unwrap_or_else(|| panic!("no hay botón «{label}»")));
    settle();
}

/// Abre la línea que dice `old`, la cambia por `new` y acepta.
fn change_line(ui: &MainWindow, old: &str, new: &str) {
    tap_line(ui, old);
    editor(ui).expect("editor").set_accessible_value(new);
    tap_button(ui, "Listo");
}

fn description(ui: &MainWindow) -> String {
    ui.global::<ViewerData>().get_description().to_string()
}

fn file_texts(ui: &MainWindow) -> Vec<String> {
    ui.global::<ViewerData>()
        .get_rows()
        .iter()
        .map(|row| row.text.to_string())
        .collect()
}

#[test]
fn tapping_a_line_edits_it_and_saving_writes_only_that_change() {
    let ui = window();
    let written = open_writable(&ui, "Año\r\nseñal\r\nfin\r\n".as_bytes());
    assert!(
        description(&ui).ends_with("Editable"),
        "{}",
        description(&ui)
    );
    assert!(
        by_label(&ui, "Guardar").is_none(),
        "nada que guardar todavía"
    );

    tap_line(&ui, "señal");
    assert!(by_label(&ui, "Línea 2").is_some());
    assert_eq!(editor_text(&ui), "señal");
    editor(&ui).expect("editor").set_accessible_value("señales");
    tap_button(&ui, "Listo");
    assert!(editor(&ui).is_none());
    assert_eq!(file_texts(&ui), ["Año", "señales", "fin"]);
    assert!(description(&ui).ends_with("Sin guardar"));
    assert!(written.borrow().is_empty(), "solo se guarda al pedirlo");

    tap_button(&ui, "Guardar");
    assert_eq!(*written.borrow(), ["Año\r\nseñales\r\nfin\r\n".as_bytes()]);
    assert!(
        description(&ui).ends_with("Guardado"),
        "{}",
        description(&ui)
    );
    assert!(by_label(&ui, "Guardar").is_none());
    assert_no_technology_names(&ui);
}

#[test]
fn the_editor_opens_ready_to_write_at_the_end_of_the_line() {
    let ui = window();
    open_writable(&ui, b"uno dos\ncuatro\n");
    tap_line(&ui, "uno dos");
    type_text(&ui, " tres");
    assert_eq!(editor_text(&ui), "uno dos tres");
    // Intro parte la línea en dos.
    press(&ui, Key::Return);
    type_text(&ui, "más");
    tap_button(&ui, "Listo");
    assert_eq!(file_texts(&ui), ["uno dos tres", "más", "cuatro"]);
}

#[test]
fn a_file_that_cannot_be_saved_is_not_edited() {
    let ui = window();
    open_file(&ui, b"uno\ndos\n");
    tap_line(&ui, "uno");
    assert!(editor(&ui).is_none());
    assert!(description(&ui).ends_with("Solo lectura"));
}

#[test]
fn cancelling_or_going_back_leaves_the_line_as_it_was() {
    let ui = window();
    open_writable(&ui, b"uno\ndos\n");
    for go_back in [false, true] {
        tap_line(&ui, "dos");
        editor(&ui)
            .expect("editor")
            .set_accessible_value("otra cosa");
        if go_back {
            press(&ui, Key::Back);
            settle();
        } else {
            tap_button(&ui, "Cancelar el cambio");
        }
        assert!(editor(&ui).is_none(), "{go_back}");
        assert_eq!(file_texts(&ui), ["uno", "dos"]);
        assert!(description(&ui).ends_with("Editable"));
    }
    // Y Atrás sigue llegando: del archivo, sin cambios, al inicio.
    press(&ui, Key::Back);
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn a_line_can_be_deleted() {
    let ui = window();
    let written = open_writable(&ui, b"uno\ndos\ntres\n");
    tap_line(&ui, "dos");
    tap_button(&ui, "Borrar línea");
    assert!(editor(&ui).is_none());
    assert_eq!(file_texts(&ui), ["uno", "tres"]);
    tap_button(&ui, "Guardar");
    assert_eq!(*written.borrow(), [b"uno\ntres\n"]);
}

#[test]
fn an_empty_file_can_be_written_by_tapping_it() {
    let ui = window();
    let written = open_writable(&ui, b"");
    tap_button(&ui, "El archivo está vacío. Toca para escribir.");
    assert_eq!(editor_text(&ui), "");
    type_text(&ui, "hola");
    tap_button(&ui, "Listo");
    tap_button(&ui, "Guardar");
    assert_eq!(*written.borrow(), [b"hola"]);
}

#[test]
fn a_letter_the_encoding_does_not_have_is_explained_without_losing_the_text() {
    let ui = window();
    open_writable(&ui, b"A\xF1o \x96 fin\n");
    change_line(&ui, "Año – fin", "Año 🎵");
    assert_eq!(editor_text(&ui), "Año 🎵", "el editor sigue con lo escrito");
    assert!(
        by_label(
            &ui,
            "Este archivo está en Windows-1252, que no tiene la letra «🎵»."
        )
        .is_some()
    );
    assert!(description(&ui).ends_with("Editable"));
}

#[test]
fn leaving_with_unsaved_changes_asks_first() {
    let ui = window();
    let written = open_writable(&ui, b"uno\n");
    change_line(&ui, "uno", "dos");

    press(&ui, Key::Back);
    settle();
    assert!(by_label(&ui, "Hay cambios sin guardar").is_some());
    press(&ui, Key::Back);
    settle();
    assert!(by_label(&ui, "Hay cambios sin guardar").is_none());
    assert_eq!(file_texts(&ui), ["dos"]);

    tap_button(&ui, "Volver");
    tap_button(&ui, "Seguir editando");
    assert_eq!(file_texts(&ui), ["dos"]);

    tap_button(&ui, "Volver");
    tap_button(&ui, "Descartar");
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
    assert!(written.borrow().is_empty());
}

#[test]
fn discarding_changes_to_a_file_of_another_app_goes_back_to_it() {
    let ui = window();
    let left = Rc::new(Cell::new(false));
    let flag = left.clone();
    ui.on_leave(move || flag.set(true));
    let request = opened::opening(&ui);
    show_writable(&ui, request, b"uno\n");
    change_line(&ui, "uno", "dos");

    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    settle();
    assert!(!left.get(), "antes pregunta");
    tap_button(&ui, "Descartar");
    assert!(left.get());
}

#[test]
fn a_save_that_fails_says_why_and_keeps_the_changes() {
    let ui = window();
    let written = save_with(&ui, || Err(std::io::ErrorKind::PermissionDenied.into()));
    let request = opened::opening_picked(&ui);
    show_writable(&ui, request, b"uno\n");
    change_line(&ui, "uno", "dos");
    tap_button(&ui, "Guardar");
    assert!(by_label(&ui, "No se ha podido guardar").is_some());
    assert!(
        by_label(
            &ui,
            "No hay permiso para cambiarlo. Tus cambios siguen aquí."
        )
        .is_some()
    );
    // Se intentó lo nuevo y después dejar lo que había.
    assert_eq!(*written.borrow(), [b"dos\n", b"uno\n"]);
    tap_button(&ui, "Entendido");
    assert!(description(&ui).ends_with("Sin guardar"));
    tap_button(&ui, "Guardar");
    assert_eq!(written.borrow().len(), 4, "se puede volver a intentar");
}

#[test]
fn while_saving_the_file_stays_open() {
    let ui = window();
    let pending = Rc::new(RefCell::new(Vec::new()));
    let (weak, jobs) = (ui.as_weak(), pending.clone());
    ui.on_save_file(move || {
        let ui = weak.upgrade().expect("la ventana sigue");
        jobs.borrow_mut().extend(viewer::save_job(&ui));
    });
    let request = opened::opening_picked(&ui);
    show_writable(&ui, request, b"uno\n");
    change_line(&ui, "uno", "dos");
    tap_button(&ui, "Guardar");
    assert!(by_label(&ui, "Guardando…").is_some());
    tap_button(&ui, "Guardando…");
    assert_eq!(pending.borrow().len(), 1, "no se guarda dos veces a la vez");
    press(&ui, Key::Back);
    tap_button(&ui, "Volver");
    assert_eq!(file_texts(&ui), ["dos"]);

    let job = pending.borrow_mut().pop().expect("el guardado");
    viewer::saved(&ui, job, Ok(()));
    settle();
    assert!(description(&ui).ends_with("Guardado"));
    press(&ui, Key::Back);
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn a_line_found_by_a_search_can_be_edited() {
    let ui = window();
    let text: String = (1..=30).map(|n| format!("línea {n}\n")).collect();
    let written = open_writable(&ui, text.as_bytes());
    search_box(&ui).set_accessible_value("línea 25");
    settle();
    change_line(&ui, "línea 25", "línea 25, cambiada");
    assert!(file_texts(&ui).contains(&"línea 25, cambiada".to_owned()));
    assert!(
        !file_texts(&ui).contains(&"línea 1".to_owned()),
        "sigue enfocada"
    );
    tap_button(&ui, "Guardar");
    let expected = text.replace("línea 25\n", "línea 25, cambiada\n");
    assert_eq!(*written.borrow(), [expected.into_bytes()]);
}

#[test]
fn a_file_that_arrives_while_editing_closes_the_editor() {
    let ui = window();
    open_writable(&ui, b"uno\n");
    tap_line(&ui, "uno");
    opened::opening(&ui);
    settle();
    assert!(editor(&ui).is_none());
    assert!(by_label(&ui, "Abriendo el archivo…").is_some());
}

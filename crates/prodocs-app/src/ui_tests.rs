//! Tests de la interfaz sin pantalla (`i-slint-backend-testing`). Describen lo que pide la
//! pantalla de inicio: se escribieron antes que la interfaz.

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::platform::{Key, PointerEventButton, WindowEvent, WindowEventDispatchResult};
use slint::{ComponentHandle, LogicalSize, SharedString};

use super::{MainWindow, Theme, new_window};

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

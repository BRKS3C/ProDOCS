//! El botón de actualizar y el mensaje de novedades.

use std::path::Path;

use prodocs_core::update::Version;
use tempfile::TempDir;

use super::*;
use crate::{NewsData, UpdateData, news};

const UPDATE: &str = "Actualizar";

/// Notas inventadas.
const NOTES: &str = "## 0.11.0\n- Novedad once.\n## 0.10.0\n- Novedad diez.\n## 0.9.0\n- Nueve.\n";

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

/// Algún texto de la pantalla contiene `part`.
fn shows(ui: &MainWindow, part: &str) -> bool {
    ElementQuery::from_root(ui)
        .match_descendants()
        .find_all()
        .iter()
        .any(|element| element.accessible_label().is_some_and(|l| l.contains(part)))
}

/// La app `current` recién abierta en la carpeta `folder`. Un test la abre varias veces, y la
/// plataforma de pruebas solo se prepara una: cada uno llama antes a `init`.
fn started(folder: &Path, current: &str, updated: bool) -> MainWindow {
    let ui = new_window().expect("se crea la ventana");
    ui.window().set_size(LogicalSize::new(WIDTH, HEIGHT));
    ui.show().expect("se muestra la ventana");
    news::show(&ui, folder, NOTES, v(current), updated);
    ui
}

fn init() {
    i_slint_backend_testing::init_no_event_loop();
}

fn close_news(ui: &MainWindow) {
    click(&by_label(ui, "Entendido").expect("botón para cerrar el aviso"));
}

#[test]
fn without_a_newer_version_there_is_no_update_button() {
    let ui = window();
    assert!(by_label(&ui, UPDATE).is_none());
}

#[test]
fn with_a_newer_version_the_button_is_next_to_the_menu() {
    let ui = window();
    ui.global::<UpdateData>().set_available(true);
    let button = by_label(&ui, UPDATE).expect("botón de actualizar");
    let menu = by_label(&ui, "Menú").expect("botón del menú");
    let (at, size) = (button.absolute_position(), button.size());
    assert_eq!(at.y, menu.absolute_position().y, "en la misma fila");
    let gap = menu.absolute_position().x - (at.x + size.width);
    assert!(
        (0.0..=8.0).contains(&gap),
        "pegado a los tres puntos: {gap}"
    );
    assert!(size.height >= 48.0 && size.width >= 48.0, "se puede tocar");
}

#[test]
fn tapping_the_button_asks_to_update() {
    let ui = window();
    let taps = Rc::new(Cell::new(0));
    let seen = taps.clone();
    ui.global::<UpdateData>()
        .on_install(move || seen.set(seen.get() + 1));
    ui.global::<UpdateData>().set_available(true);
    click(&by_label(&ui, UPDATE).expect("botón de actualizar"));
    assert_eq!(taps.get(), 1);
}

#[test]
fn what_is_said_about_the_update_is_shown_until_closed() {
    let ui = window();
    let data = ui.global::<UpdateData>();
    data.set_title("Descargando".into());
    data.set_detail("Se instalará al terminar.".into());
    assert!(by_label(&ui, "Descargando").is_some());
    assert!(by_label(&ui, "Se instalará al terminar.").is_some());
    click(&by_label(&ui, "Entendido").expect("se puede cerrar"));
    assert!(by_label(&ui, "Descargando").is_none());
    // Y con Atrás.
    data.set_title("Descargando".into());
    assert!(accepted(&ui, back_pressed()));
    accepted(&ui, back_released());
    assert!(by_label(&ui, "Descargando").is_none());
}

#[test]
fn after_updating_the_changes_are_shown_once() {
    init();
    let folder = TempDir::new().unwrap();
    // La versión de antes, recién instalada: no dice nada.
    let ui = started(folder.path(), "0.10.0", false);
    assert!(!shows(&ui, "Novedad"));
    // Actualizada.
    let ui = started(folder.path(), "0.11.0", true);
    assert!(by_label(&ui, "Novedades de la versión 0.11.0").is_some());
    assert!(shows(&ui, "Novedad once."));
    assert!(!shows(&ui, "Novedad diez."), "esa ya la traía");
    close_news(&ui);
    assert!(!shows(&ui, "Novedad"));
    // La siguiente vez que se abre.
    let ui = started(folder.path(), "0.11.0", true);
    assert!(!shows(&ui, "Novedad"));
}

#[test]
fn if_it_was_not_closed_it_is_shown_again() {
    init();
    let folder = TempDir::new().unwrap();
    started(folder.path(), "0.10.0", false);
    started(folder.path(), "0.11.0", true);
    let ui = started(folder.path(), "0.11.0", true);
    assert!(shows(&ui, "Novedad once."));
}

#[test]
fn a_new_install_shows_no_changes_even_later() {
    init();
    let folder = TempDir::new().unwrap();
    for _ in 0..2 {
        let ui = started(folder.path(), "0.11.0", false);
        assert!(!shows(&ui, "Novedad"));
    }
}

#[test]
fn the_first_time_it_comes_from_a_version_that_kept_no_record() {
    init();
    let folder = TempDir::new().unwrap();
    let ui = started(folder.path(), "0.11.0", true);
    assert!(by_label(&ui, "Novedades").is_some(), "son varias versiones");
    for part in [
        "Versión 0.11.0",
        "Novedad once.",
        "Versión 0.10.0",
        "Novedad diez.",
    ] {
        assert!(shows(&ui, part), "{part}");
    }
    assert!(!shows(&ui, "Nueve."));
}

#[test]
fn back_closes_the_changes_and_they_do_not_return() {
    init();
    let folder = TempDir::new().unwrap();
    let ui = started(folder.path(), "0.11.0", true);
    assert!(accepted(&ui, back_pressed()));
    accepted(&ui, back_released());
    assert!(!shows(&ui, "Novedad"));
    let ui = started(folder.path(), "0.11.0", true);
    assert!(!shows(&ui, "Novedad"));
}

// Con «Abrir con» lo que se quiere ver es el archivo: el mensaje espera al inicio.
#[test]
fn the_changes_wait_while_a_file_is_open() {
    let folder = TempDir::new().unwrap();
    let ui = window();
    opened::opening(&ui);
    news::show(&ui, folder.path(), NOTES, v("0.11.0"), true);
    assert!(!shows(&ui, "Novedad"));
    ui.global::<OpenedData>().invoke_close();
    assert!(shows(&ui, "Novedad once."));
}

#[test]
fn many_changes_never_push_the_button_off_the_screen() {
    let ui = window();
    ui.set_inset_top(40.0);
    ui.set_inset_bottom(40.0);
    let data = ui.global::<NewsData>();
    data.set_title("Novedades".into());
    data.set_text(
        "• Una línea de novedades bastante larga para que dé dos\n"
            .repeat(60)
            .into(),
    );
    let button = by_label(&ui, "Entendido").expect("botón para cerrar el aviso");
    let (at, size) = (button.absolute_position(), button.size());
    assert!(at.y >= 40.0, "bajo la barra de arriba: {}", at.y);
    assert!(at.y + size.height <= HEIGHT - 40.0, "se sale: {}", at.y);
}

#[test]
fn the_changes_of_this_version_do_not_say_what_the_app_is_made_with() {
    let folder = TempDir::new().unwrap();
    let ui = window();
    let current = v(env!("CARGO_PKG_VERSION"));
    // Como si nunca se hubiera visto ninguna.
    std::fs::write(folder.path().join("novedades-vistas"), "0.0.0").unwrap();
    news::show(&ui, folder.path(), news::NOTES, current, true);
    assert!(by_label(&ui, "Entendido").is_some(), "se enseñan");
    ui.global::<UpdateData>().set_available(true);
    assert_no_technology_names(&ui);
}

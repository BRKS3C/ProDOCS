//! Los archivos abiertos hace poco: se ven al entrar en la app y se vuelven a abrir sin elegirlos
//! otra vez, aunque se haya cerrado el archivo o la app.

use std::path::Path;

use prodocs_core::recent::{MAX, Recent, Source};

use super::*;
use crate::recents;

/// Lo que se le pide a Android desde la lista.
#[derive(Default, Clone)]
struct Asked {
    opened: Rc<RefCell<Vec<Recent>>>,
    released: Rc<RefCell<Vec<String>>>,
}

/// La app recién abierta, con sus recientes guardados en `folder`.
fn app(folder: &Path) -> (MainWindow, Asked) {
    connected(window(), folder)
}

/// La app abierta otra vez en el mismo test: la herramienta de pruebas solo se inicia una.
fn reopened(folder: &Path) -> (MainWindow, Asked) {
    let ui = new_window().expect("se crea la ventana");
    ui.window().set_size(LogicalSize::new(WIDTH, HEIGHT));
    ui.show().expect("se muestra la ventana");
    connected(ui, folder)
}

fn connected(ui: MainWindow, folder: &Path) -> (MainWindow, Asked) {
    let asked = Asked::default();
    let (opened, released) = (asked.opened.clone(), asked.released.clone());
    recents::connect(
        &ui,
        folder.to_owned(),
        move |_, entry| opened.borrow_mut().push(entry),
        move |uri| released.borrow_mut().push(uri.to_owned()),
    );
    settle();
    (ui, asked)
}

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().expect("carpeta temporal")
}

fn picked(name: &str) -> Recent {
    Recent {
        source: Source::Uri(format!("content://docs/{name}")),
        name: name.into(),
        size: 1_234,
    }
}

fn remember(ui: &MainWindow, entry: &Recent) {
    recents::remember(ui, entry);
    settle();
}

/// Los nombres de la lista, de arriba abajo.
fn listed(ui: &MainWindow) -> Vec<String> {
    let mut items: Vec<(f32, String)> = of_type(ui, "RecentItem")
        .iter()
        .map(|item| {
            (
                item.absolute_position().y,
                item.accessible_label().unwrap_or_default().to_string(),
            )
        })
        .collect();
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    items.dedup();
    items.into_iter().map(|(_, name)| name).collect()
}

fn remove(ui: &MainWindow, name: &str) {
    let label = format!("Quitar «{name}» de recientes");
    click(&by_label(ui, &label).expect("botón de quitar"));
    settle();
}

#[test]
fn with_nothing_opened_yet_the_start_screen_is_as_always() {
    let folder = folder();
    let (ui, _) = app(folder.path());
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
    assert!(by_label(&ui, "Recientes").is_none());
    assert!(by_label(&ui, "Abrir archivo").is_some());
}

#[test]
fn an_opened_file_is_waiting_on_the_start_screen_even_after_closing_the_app() {
    let folder = folder();
    {
        let (ui, _) = app(folder.path());
        remember(&ui, &picked("Cuadrante año.xlsx"));
        assert_eq!(listed(&ui), ["Cuadrante año.xlsx"]);
    }
    let (ui, asked) = reopened(folder.path());
    assert!(by_label(&ui, "Recientes").is_some());
    assert_eq!(listed(&ui), ["Cuadrante año.xlsx"]);
    assert!(by_label(&ui, "1,2 kB").is_some(), "el tamaño");
    assert!(
        by_label(&ui, "Abrir archivo").is_some(),
        "se puede abrir otro"
    );
    assert!(asked.opened.borrow().is_empty(), "no se abre solo");
}

#[test]
fn touching_one_opens_it_without_the_file_picker() {
    let folder = folder();
    let (ui, asked) = app(folder.path());
    let picker = Rc::new(Cell::new(0));
    let counter = picker.clone();
    ui.on_open_file(move || counter.set(counter.get() + 1));
    remember(&ui, &picked("notas.txt"));
    remember(&ui, &picked("otro.txt"));
    click(&by_label(&ui, "notas.txt").expect("el reciente"));
    assert_eq!(*asked.opened.borrow(), [picked("notas.txt")]);
    assert_eq!(picker.get(), 0);
}

#[test]
fn the_last_one_opened_goes_first_and_is_not_repeated() {
    let folder = folder();
    let (ui, asked) = app(folder.path());
    for name in ["a.txt", "b.txt", "a.txt"] {
        remember(&ui, &picked(name));
    }
    assert_eq!(listed(&ui), ["a.txt", "b.txt"]);
    assert!(
        asked.released.borrow().is_empty(),
        "los dos se siguen usando"
    );
}

#[test]
fn closing_a_file_leaves_it_in_the_list() {
    let folder = folder();
    let (ui, _) = app(folder.path());
    opened::opening_picked(&ui);
    opened::show(&ui, Ok(document("notas.txt", 5)));
    remember(&ui, &picked("notas.txt"));
    press(&ui, Key::Back);
    settle();
    assert_eq!(listed(&ui), ["notas.txt"]);
}

#[test]
fn one_can_be_removed_and_its_permission_is_given_back() {
    let folder = folder();
    {
        let (ui, asked) = app(folder.path());
        remember(&ui, &picked("a.txt"));
        remember(&ui, &picked("b.txt"));
        remove(&ui, "a.txt");
        assert_eq!(listed(&ui), ["b.txt"]);
        assert_eq!(*asked.released.borrow(), ["content://docs/a.txt"]);
        assert!(asked.opened.borrow().is_empty(), "quitar no es abrir");
    }
    let (ui, _) = reopened(folder.path());
    assert_eq!(listed(&ui), ["b.txt"]);
    remove(&ui, "b.txt");
    assert!(by_label(&ui, "Recientes").is_none());
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn a_file_that_cannot_be_read_again_is_kept_as_a_copy_that_goes_with_it() {
    let folder = folder();
    let (ui, _) = app(folder.path());
    let copy =
        recents::store_copy(folder.path(), "enviado.csv", b"a;b\r\n").expect("se guarda la copia");
    let path = recents::copy_path(folder.path(), &copy);
    assert_eq!(std::fs::read(&path).expect("la copia"), b"a;b\r\n");
    remember(
        &ui,
        &Recent {
            source: Source::Copy(copy),
            name: "enviado.csv".into(),
            size: 5,
        },
    );
    assert!(
        by_label(&ui, "5 bytes · copia guardada en la app").is_some(),
        "se dice que es una copia"
    );
    remove(&ui, "enviado.csv");
    assert!(!path.exists(), "la copia se borra");
}

#[test]
fn copies_that_no_longer_belong_to_any_are_deleted_when_the_app_starts() {
    let folder = folder();
    let copy = recents::store_copy(folder.path(), "suelta.txt", b"x").expect("se guarda la copia");
    let path = recents::copy_path(folder.path(), &copy);
    let _app = app(folder.path());
    assert!(!path.exists());
}

#[test]
fn only_the_last_ones_are_listed() {
    let folder = folder();
    let (ui, asked) = app(folder.path());
    for n in 0..=MAX {
        remember(&ui, &picked(&format!("{n}.txt")));
    }
    assert_eq!(*asked.released.borrow(), ["content://docs/0.txt"]);
    assert!(by_label(&ui, "0.txt").is_none());
}

#[test]
fn the_search_of_the_start_screen_leaves_only_the_names_that_match() {
    let folder = folder();
    let (ui, asked) = app(folder.path());
    for name in ["Nómina.pdf", "notas.txt", "cuadrante.xlsx"] {
        remember(&ui, &picked(name));
    }
    search(&ui, "nomina");
    assert_eq!(listed(&ui), ["Nómina.pdf"]);
    // Lo que se toca o se quita es lo que se ve, no lo que ocupaba su lugar.
    click(&by_label(&ui, "Nómina.pdf").expect("el reciente"));
    assert_eq!(*asked.opened.borrow(), [picked("Nómina.pdf")]);
    clear_search(&ui);
    search(&ui, "no");
    remove(&ui, "Nómina.pdf");
    assert_eq!(listed(&ui), ["notas.txt"]);
    search(&ui, "zzz");
    assert!(listed(&ui).is_empty());
    assert!(by_label(&ui, "Sin coincidencias").is_some());
    clear_search(&ui);
    assert_eq!(listed(&ui), ["cuadrante.xlsx", "notas.txt"]);
}

#[test]
fn the_list_respects_bars_keyboard_and_touch_targets() {
    let folder = folder();
    let (ui, _) = app(folder.path());
    for n in 0..MAX {
        remember(&ui, &picked(&format!("archivo {n}.txt")));
    }
    ui.set_inset_top(40.0);
    ui.set_inset_bottom(32.0);
    settle();
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
    let button = by_label(&ui, "Abrir archivo").expect("botón de abrir");
    assert_inside(&button, 40.0, HEIGHT - 32.0);
    // Con el teclado, el botón sigue a la vista.
    ui.set_inset_bottom(360.0);
    settle();
    let button = by_label(&ui, "Abrir archivo").expect("botón de abrir");
    assert_inside(&button, 40.0, HEIGHT - 360.0);
    // Y tumbado.
    ui.set_inset_bottom(0.0);
    ui.window().set_size(LogicalSize::new(720.0, 360.0));
    settle();
    let button = by_label(&ui, "Abrir archivo").expect("botón de abrir");
    assert_inside(&button, 40.0, 360.0);
}

#[test]
fn the_last_of_a_long_list_can_be_reached() {
    let folder = folder();
    let (ui, asked) = app(folder.path());
    for n in 0..MAX {
        remember(&ui, &picked(&format!("archivo {n}.txt")));
    }
    scroll(&ui, 0.0, -1e6);
    let last = by_label(&ui, "archivo 0.txt").expect("el más antiguo");
    let button = by_label(&ui, "Abrir archivo").expect("botón de abrir");
    assert!(last.absolute_position().y + last.size().height <= button.absolute_position().y);
    click(&last);
    assert_eq!(*asked.opened.borrow(), [picked("archivo 0.txt")]);
}

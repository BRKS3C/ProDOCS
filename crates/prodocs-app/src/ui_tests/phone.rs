//! Buscar en todo el teléfono: el permiso, lo encontrado bajo «Recientes» y abrirlo.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, UNIX_EPOCH};

use prodocs_core::finder::{Found, walk};
use prodocs_core::recent::{Recent, Source};

use super::*;
use crate::phone::{self, Storage};
use crate::{PhoneData, recents};

const INTERNAL: &str = "/storage/emulated/0";
const CARD: &str = "/storage/1A2B-3C4D";
const BUTTON: &str = "Buscar en todo el teléfono";
const EXPLANATION: &str = "Explicación de prueba.";

/// Lo que se le pide a Android.
#[derive(Default, Clone)]
struct Asked {
    access: Rc<Cell<usize>>,
    opened: Rc<RefCell<Vec<PathBuf>>>,
}

/// La app recién abierta, con o sin permiso para ver el teléfono.
fn app(allowed: bool) -> (MainWindow, Asked) {
    connected(window(), allowed)
}

fn connected(ui: MainWindow, allowed: bool) -> (MainWindow, Asked) {
    let asked = Asked::default();
    let (access, opened) = (asked.access.clone(), asked.opened.clone());
    phone::connect(
        &ui,
        EXPLANATION,
        move |_| access.set(access.get() + 1),
        move |_, found| opened.borrow_mut().push(found.path()),
    );
    phone::set_allowed(&ui, allowed);
    settle();
    (ui, asked)
}

fn storages() -> [Storage; 2] {
    [
        Storage {
            path: INTERNAL.into(),
            name: String::new(),
        },
        Storage {
            path: CARD.into(),
            name: "Tarjeta SD".into(),
        },
    ]
}

/// Un archivo de la carpeta `folder`, modificado el día `day`.
fn file(folder: &str, name: &str, size: u64, day: u64) -> Found {
    let modified = UNIX_EPOCH + Duration::from_secs(day * 86_400);
    Found::new(Path::new(folder).into(), name.into(), size, modified)
}

fn download(name: &str, day: u64) -> Found {
    file(&format!("{INTERNAL}/Download"), name, 1_234, day)
}

/// Un recorrido entero que encuentra `files`.
fn walked(ui: &MainWindow, files: Vec<Found>) {
    let scan = phone::begin(ui, &storages());
    phone::add(ui, scan.id, files);
    phone::finished(ui, scan.id);
    settle();
}

/// Los nombres de «En el teléfono», de arriba abajo.
fn found(ui: &MainWindow) -> Vec<String> {
    placed(ui, "PhoneItem")
        .into_iter()
        .map(|item| item.label)
        .collect()
}

fn has(ui: &MainWindow, label: &str) -> bool {
    by_label(ui, label).is_some()
}

#[test]
fn without_permission_a_button_offers_to_search_the_whole_phone() {
    let (ui, asked) = app(false);
    assert!(has(&ui, BUTTON));
    // Todo lo demás, como siempre.
    assert!(has(&ui, "Ningún archivo abierto"));
    assert!(has(&ui, "Abrir archivo"));
    search(&ui, "abc");
    assert!(has(&ui, "No hay dónde buscar «abc»"));
    assert!(has(&ui, BUTTON));
    assert!(!has(&ui, "En el teléfono"));
    assert_eq!(asked.access.get(), 0, "no se pide solo");
}

#[test]
fn the_button_explains_before_going_to_the_settings() {
    let (ui, asked) = app(false);
    assert!(!has(&ui, EXPLANATION));
    click(&by_label(&ui, BUTTON).expect("el botón"));
    settle();
    assert!(has(&ui, EXPLANATION));
    assert_eq!(asked.access.get(), 0, "primero se explica");
    assert_touch_targets(&ui);
    click(&by_label(&ui, "Ahora no").expect("no"));
    settle();
    assert!(!has(&ui, EXPLANATION));
    assert_eq!(asked.access.get(), 0);

    click(&by_label(&ui, BUTTON).expect("el botón"));
    settle();
    click(&by_label(&ui, "Continuar").expect("sí"));
    settle();
    assert!(!has(&ui, EXPLANATION));
    assert_eq!(asked.access.get(), 1);
}

#[test]
fn back_closes_the_explanation() {
    let (ui, asked) = app(false);
    click(&by_label(&ui, BUTTON).expect("el botón"));
    settle();
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    settle();
    assert!(!has(&ui, EXPLANATION));
    assert_eq!(asked.access.get(), 0);
}

#[test]
fn with_permission_there_is_nothing_to_ask() {
    let (ui, _) = app(true);
    assert!(!has(&ui, BUTTON));
    assert!(has(&ui, "Ningún archivo abierto"));
}

#[test]
fn the_button_goes_away_when_the_permission_arrives() {
    let (ui, _) = app(false);
    phone::set_allowed(&ui, true);
    settle();
    assert!(!has(&ui, BUTTON));
}

#[test]
fn what_is_written_finds_the_files_of_the_phone() {
    let (ui, _) = app(true);
    walked(
        &ui,
        vec![
            download("Nómina marzo.pdf", 3),
            file(CARD, "nomina.xlsx", 5, 2),
            file(INTERNAL, "nominal.txt", 1, 1),
            download("foto.jpg", 4),
        ],
    );
    search(&ui, "nomina");
    assert!(has(&ui, "En el teléfono"));
    assert_eq!(
        found(&ui),
        ["Nómina marzo.pdf", "nomina.xlsx", "nominal.txt"]
    );
    assert!(has(&ui, "1,2 kB · Download"), "tamaño y carpeta");
    assert!(has(&ui, "5 bytes · Tarjeta SD"));
    assert!(has(&ui, "1 byte · Almacenamiento interno"));
    assert!(has(&ui, "3 archivos"));
}

#[test]
fn an_extension_finds_every_file_of_that_kind() {
    let (ui, _) = app(true);
    walked(
        &ui,
        vec![
            download("cuadrante.xlsx", 2),
            download("viejo.xls", 3),
            download("notas.txt", 4),
            file(&format!("{CARD}/Documentos/2026"), "turnos.XLSX", 9, 1),
        ],
    );
    search(&ui, ".xlsx");
    assert_eq!(found(&ui), ["cuadrante.xlsx", "turnos.XLSX"]);
    assert!(has(&ui, "9 bytes · Tarjeta SD/Documentos/2026"));
}

#[test]
fn without_anything_written_the_start_screen_is_as_always() {
    let (ui, _) = app(true);
    walked(&ui, vec![download("nomina.pdf", 1)]);
    assert!(!has(&ui, "En el teléfono"));
    assert!(found(&ui).is_empty());
    assert!(has(&ui, "Ningún archivo abierto"));
    search(&ui, "nom");
    assert_eq!(found(&ui), ["nomina.pdf"]);
    clear_search(&ui);
    assert!(!has(&ui, "En el teléfono"));
    assert!(has(&ui, "Ningún archivo abierto"));
}

#[test]
fn the_list_fills_in_while_the_folders_are_walked() {
    let (ui, _) = app(true);
    let scan = phone::begin(&ui, &storages());
    search(&ui, "informe");
    assert!(has(&ui, "En el teléfono"));
    assert!(has(&ui, "Buscando…"));
    phone::add(&ui, scan.id, vec![download("informe 1.pdf", 1)]);
    mock_elapsed_time(Duration::from_millis(500));
    assert_eq!(found(&ui), ["informe 1.pdf"]);
    assert!(has(&ui, "Buscando… 1 archivo"));
    phone::add(&ui, scan.id, vec![download("informe 2.pdf", 2)]);
    mock_elapsed_time(Duration::from_millis(500));
    assert_eq!(found(&ui), ["informe 2.pdf", "informe 1.pdf"]);
    phone::finished(&ui, scan.id);
    settle();
    assert!(has(&ui, "2 archivos"));
}

#[test]
fn recent_files_go_first_and_the_phone_below() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let ui = window();
    recents::connect(&ui, folder.path().to_owned(), |_, _| {}, |_| {});
    let (ui, _) = connected(ui, true);
    recents::remember(
        &ui,
        &Recent {
            source: Source::Uri("content://docs/1".into()),
            name: "informe abierto.txt".into(),
            size: 7,
        },
    );
    walked(&ui, vec![download("informe del teléfono.pdf", 1)]);
    search(&ui, "informe");
    let recent = by_label(&ui, "informe abierto.txt").expect("el reciente");
    let title = by_label(&ui, "En el teléfono").expect("la sección");
    let other = by_label(&ui, "informe del teléfono.pdf").expect("el del teléfono");
    assert!(recent.absolute_position().y < title.absolute_position().y);
    assert!(title.absolute_position().y < other.absolute_position().y);
    assert!(has(&ui, "Recientes"));
    assert_touch_targets(&ui);
    // Lo que no tiene ningún reciente no enseña su título.
    clear_search(&ui);
    search(&ui, "teléfono");
    assert!(!has(&ui, "Recientes"));
    assert_eq!(found(&ui), ["informe del teléfono.pdf"]);
}

#[test]
fn a_recent_file_can_still_be_opened_and_removed_while_searching() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let ui = window();
    let opened = Rc::new(RefCell::new(Vec::new()));
    let seen = opened.clone();
    recents::connect(
        &ui,
        folder.path().to_owned(),
        move |_, entry| seen.borrow_mut().push(entry.name),
        |_| {},
    );
    let (ui, _) = connected(ui, true);
    for name in ["informe a.txt", "informe b.txt"] {
        recents::remember(
            &ui,
            &Recent {
                source: Source::Uri(format!("content://docs/{name}")),
                name: name.into(),
                size: 1,
            },
        );
    }
    walked(&ui, Vec::new());
    search(&ui, "informe");
    click(&by_label(&ui, "informe a.txt").expect("el reciente"));
    assert_eq!(*opened.borrow(), ["informe a.txt"]);
    let remove = "Quitar «informe b.txt» de recientes";
    click(&by_label(&ui, remove).expect("quitar"));
    settle();
    assert!(!has(&ui, "informe b.txt"));
    assert!(has(&ui, "informe a.txt"));
}

#[test]
fn touching_a_result_opens_it() {
    let (ui, asked) = app(true);
    let picker = Rc::new(Cell::new(0));
    let counter = picker.clone();
    ui.on_open_file(move || counter.set(counter.get() + 1));
    walked(
        &ui,
        vec![download("uno.txt", 2), file(CARD, "dos.txt", 1, 1)],
    );
    search(&ui, ".txt");
    click(&by_label(&ui, "dos.txt").expect("el resultado"));
    assert_eq!(*asked.opened.borrow(), [Path::new(CARD).join("dos.txt")]);
    assert_eq!(picker.get(), 0, "sin el selector");
}

#[test]
fn back_from_a_result_returns_to_the_results_with_the_search() {
    let (ui, asked) = app(true);
    walked(
        &ui,
        (0..40)
            .map(|n| download(&format!("nota {n:02}.txt"), n))
            .collect(),
    );
    search(&ui, "nota");
    scroll(&ui, 0.0, -600.0);
    let before = found(&ui);
    assert!(
        !before.contains(&"nota 39.txt".to_owned()),
        "se ha desplazado"
    );
    let name = before[2].clone();
    click(&by_label(&ui, &name).expect("el resultado"));
    assert_eq!(asked.opened.borrow().len(), 1);
    opened::opening_picked(&ui);
    opened::show(&ui, Ok(document(&name, 5)));
    settle();
    press(&ui, Key::Back);
    settle();
    assert_eq!(search_box(&ui).accessible_value().as_deref(), Some("nota"));
    assert_eq!(found(&ui), before, "por donde se iba");
}

#[test]
fn a_new_walk_replaces_what_was_found_when_it_ends() {
    let (ui, _) = app(true);
    walked(&ui, vec![download("viejo.txt", 1)]);
    search(&ui, ".txt");
    let scan = phone::begin(&ui, &storages());
    phone::add(&ui, scan.id, vec![download("nuevo.txt", 2)]);
    mock_elapsed_time(Duration::from_millis(500));
    assert_eq!(found(&ui), ["viejo.txt"], "sin parpadeos mientras tanto");
    phone::finished(&ui, scan.id);
    settle();
    assert_eq!(found(&ui), ["nuevo.txt"]);
}

#[test]
fn what_arrives_from_a_cancelled_walk_is_ignored() {
    let (ui, _) = app(true);
    let old = phone::begin(&ui, &storages());
    let new = phone::begin(&ui, &storages());
    assert!(old.cancel.load(Ordering::Relaxed), "el anterior se para");
    assert!(!new.cancel.load(Ordering::Relaxed));
    search(&ui, ".txt");
    phone::add(&ui, old.id, vec![download("tarde.txt", 1)]);
    phone::finished(&ui, old.id);
    mock_elapsed_time(Duration::from_millis(500));
    assert!(found(&ui).is_empty());
    assert!(has(&ui, "Buscando…"), "el nuevo sigue");
}

#[test]
fn losing_the_permission_forgets_what_was_found() {
    let (ui, _) = app(true);
    walked(&ui, vec![download("secreto.txt", 1)]);
    search(&ui, "secreto");
    let scan = phone::begin(&ui, &storages());
    phone::set_allowed(&ui, false);
    settle();
    assert!(scan.cancel.load(Ordering::Relaxed));
    assert!(found(&ui).is_empty());
    assert!(!has(&ui, "En el teléfono"));
    assert!(has(&ui, BUTTON));
    phone::set_allowed(&ui, true);
    settle();
    assert!(found(&ui).is_empty(), "hay que volver a recorrer");
}

#[test]
fn when_nothing_matches_it_says_so() {
    let (ui, _) = app(true);
    walked(&ui, vec![download("algo.txt", 1)]);
    search(&ui, "zzz");
    assert!(has(&ui, "Sin coincidencias en el teléfono"));
    assert!(found(&ui).is_empty());
}

#[test]
fn only_the_visible_results_are_built() {
    let (ui, _) = app(true);
    walked(
        &ui,
        (0..50_000)
            .map(|n| download(&format!("informe {n:05}.pdf"), n))
            .collect(),
    );
    search(&ui, "informe");
    assert_eq!(ui.global::<PhoneData>().get_rows().row_count(), 50_000);
    assert!(has(&ui, "50000 archivos"));
    assert_eq!(
        found(&ui).first().map(String::as_str),
        Some("informe 49999.pdf")
    );
    let built = phone::rows_built(&ui);
    assert!(built < 500, "se han preparado {built} filas");
    scroll(&ui, 0.0, -1e8);
    assert_eq!(
        found(&ui).last().map(String::as_str),
        Some("informe 00000.pdf")
    );
    assert!(phone::rows_built(&ui) < 1_000);
}

#[test]
fn the_results_respect_bars_keyboard_and_touch_targets() {
    let (ui, _) = app(true);
    walked(
        &ui,
        (0..30)
            .map(|n| download(&format!("dato {n:02}.csv"), n))
            .collect(),
    );
    search(&ui, "dato");
    ui.set_inset_top(40.0);
    ui.set_inset_bottom(360.0); // teclado abierto
    settle();
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
    let title = by_label(&ui, "En el teléfono").expect("la sección");
    assert_inside(&title, 40.0, HEIGHT - 360.0);
    let first = by_label(&ui, "dato 29.csv").expect("el primero");
    assert_inside(&first, 40.0, HEIGHT - 360.0);
    // Tumbado.
    ui.set_inset_bottom(0.0);
    ui.window().set_size(LogicalSize::new(720.0, 360.0));
    settle();
    let first = by_label(&ui, "dato 29.csv").expect("el primero");
    assert_inside(&first, 40.0, 360.0);
}

#[test]
fn the_offer_fits_with_the_recent_list_and_the_keyboard() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let ui = window();
    recents::connect(&ui, folder.path().to_owned(), |_, _| {}, |_| {});
    let (ui, _) = connected(ui, false);
    for n in 0..10 {
        recents::remember(
            &ui,
            &Recent {
                source: Source::Uri(format!("content://docs/{n}")),
                name: format!("archivo {n}.txt"),
                size: 1,
            },
        );
    }
    ui.set_inset_top(40.0);
    ui.set_inset_bottom(360.0);
    settle();
    assert_touch_targets(&ui);
    for label in [BUTTON, "Abrir archivo"] {
        let element = by_label(&ui, label).expect(label);
        assert_inside(&element, 40.0, HEIGHT - 360.0);
    }
}

#[test]
fn a_file_of_the_phone_is_kept_in_recents_by_its_path() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let ui = window();
    let released = Rc::new(Cell::new(0));
    let count = released.clone();
    recents::connect(
        &ui,
        folder.path().to_owned(),
        |_, _| {},
        move |_| count.set(count.get() + 1),
    );
    let entry = Recent {
        source: Source::Path(format!("{INTERNAL}/Download/hoja.csv")),
        name: "hoja.csv".into(),
        size: 5,
    };
    recents::remember(&ui, &entry);
    settle();
    assert!(has(&ui, "5 bytes"), "sin decir que es una copia");
    recents::remember(&ui, &entry);
    settle();
    assert_eq!(of_type(&ui, "RecentItem").len(), 1, "sin repetirse");
    recents::forget(&ui, &entry.source);
    settle();
    assert!(!has(&ui, "hoja.csv"));
    assert_eq!(released.get(), 0, "no hay permiso que devolver");
}

#[test]
fn what_the_walk_finds_on_disk_is_what_gets_searched() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let inside = folder.path().join("Download").join("trabajo");
    std::fs::create_dir_all(&inside).expect("se crea");
    std::fs::write(inside.join("Cuadrante enero.xlsx"), b"123").expect("se escribe");
    let (ui, asked) = app(true);
    let root = folder.path().to_owned();
    let scan = phone::begin(
        &ui,
        &[Storage {
            path: root.clone(),
            name: String::new(),
        }],
    );
    walk(&[root], &scan.cancel, |batch| {
        phone::add(&ui, scan.id, batch)
    });
    phone::finished(&ui, scan.id);
    search(&ui, "cuadra");
    assert!(has(&ui, "3 bytes · Download/trabajo"));
    click(&by_label(&ui, "Cuadrante enero.xlsx").expect("el resultado"));
    assert_eq!(
        *asked.opened.borrow(),
        [inside.join("Cuadrante enero.xlsx")]
    );
}

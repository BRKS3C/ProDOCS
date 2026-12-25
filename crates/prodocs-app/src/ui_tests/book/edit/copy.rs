//! Un libro que llega de solo lectura (o en el que falla el guardado) se puede seguir editando en
//! una copia. Se escribieron antes que el arreglo.

use std::io;

use super::*;

/// Lo que dice el aviso de un archivo que no se puede cambiar.
const WHY: &str = "no deja escribir";
const COPY: &str = "Guardar una copia";
const COPY_AT: &str = "content://copias/1";

/// Atiende «Guardar una copia» como si en el selector se hubiera elegido «copia.xlsx», y anota lo
/// que se escribe en ella.
fn copy_with(ui: &MainWindow, result: fn() -> io::Result<()>) -> Written {
    let written = Written::default();
    let (weak, log) = (ui.as_weak(), written.clone());
    ui.on_save_copy(move || {
        let ui = weak.upgrade().expect("la ventana sigue");
        let job = viewer::copy_job(&ui).expect("hay un archivo que copiar");
        log.borrow_mut().push(job.snapshot.bytes.to_vec());
        let outcome = result().map(|()| viewer::Copied {
            source: COPY_AT.to_owned(),
            name: "copia.xlsx".to_owned(),
        });
        viewer::copied(&ui, job, outcome);
    });
    written
}

fn source(ui: &MainWindow) -> String {
    ui.global::<OpenedData>().get_source().to_string()
}

/// Un libro en el que se puede escribir, pero en el que el guardado falla (como en un proveedor que
/// dice dejar escribir y no deja).
fn open_unsaveable(ui: &MainWindow) -> Written {
    let written = save_with(ui, || Err(io::ErrorKind::Unsupported.into()));
    let request = opened::opening_picked(ui);
    show_writable(ui, request, ROSTER);
    written
}

#[test]
fn a_read_only_workbook_offers_to_save_a_copy() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    tap_cell(&ui, "B", "3");
    assert!(by_label(&ui, "No se puede cambiar").is_some());
    assert!(any_label_contains(&ui, WHY));
    assert!(by_label(&ui, COPY).is_some(), "hay salida");
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
}

#[test]
fn the_copy_of_a_read_only_workbook_is_identical_and_can_be_edited() {
    let ui = window();
    let saved = save_with(&ui, || Ok(()));
    let copies = copy_with(&ui, || Ok(()));
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    tap_cell(&ui, "B", "3");
    tap_button(&ui, COPY);

    assert_eq!(*copies.borrow(), [ROSTER]);
    assert!(by_label(&ui, "No se puede cambiar").is_none());
    assert!(by_label(&ui, "copia.xlsx").is_some(), "ahora es la copia");
    assert_eq!(source(&ui), COPY_AT);
    assert!(line(&ui).ends_with("Editable"), "{}", line(&ui));
    assert!(by_label(&ui, "Guardar").is_none());
    assert!(saved.borrow().is_empty(), "el original no se toca");

    change_cell(&ui, "B", "3", "9:30");
    tap_button(&ui, "Guardar");
    assert_eq!(saved.borrow().len(), 1);
    assert!(line(&ui).ends_with("Guardado"), "{}", line(&ui));
}

#[test]
fn a_save_that_fails_can_be_saved_as_a_copy_with_the_changes() {
    let ui = window();
    let saved = open_unsaveable(&ui);
    let copies = copy_with(&ui, || Ok(()));
    change_cell(&ui, "B", "3", "9:30");
    tap_button(&ui, "Guardar");
    assert!(by_label(&ui, "No se ha podido guardar").is_some());
    assert!(by_label(&ui, COPY).is_some());
    assert_touch_targets(&ui);
    let attempted = saved.borrow()[0].clone();

    tap_button(&ui, COPY);
    assert_eq!(*copies.borrow(), [attempted]);
    assert!(by_label(&ui, "No se ha podido guardar").is_none());
    assert!(by_label(&ui, "copia.xlsx").is_some());
    assert_eq!(source(&ui), COPY_AT);
    assert!(line(&ui).ends_with("Guardado"), "{}", line(&ui));
    assert!(
        by_label(&ui, "Guardar").is_none(),
        "ya no hay nada sin guardar"
    );
}

#[test]
fn a_copy_that_fails_says_why_and_leaves_everything_as_it_was() {
    let ui = window();
    let copies = copy_with(&ui, || Err(io::ErrorKind::PermissionDenied.into()));
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    let before = source(&ui);
    tap_cell(&ui, "B", "3");
    tap_button(&ui, COPY);
    assert_eq!(copies.borrow().len(), 1);
    assert!(by_label(&ui, "No se ha podido guardar").is_some());
    assert!(by_label(&ui, "No hay permiso para cambiarlo.").is_some());
    tap_button(&ui, "Entendido");
    assert!(by_label(&ui, "cuadrante.xlsx").is_some());
    assert_eq!(source(&ui), before);
    assert!(line(&ui).ends_with("Solo lectura"), "{}", line(&ui));
}

#[test]
fn a_copy_that_fails_keeps_the_unsaved_changes() {
    let ui = window();
    open_unsaveable(&ui);
    copy_with(&ui, || Err(io::ErrorKind::StorageFull.into()));
    change_cell(&ui, "B", "3", "9:30");
    tap_button(&ui, "Guardar");
    tap_button(&ui, COPY);
    assert!(by_label(&ui, "No se ha podido guardar").is_some());
    assert!(any_label_contains(&ui, "Tus cambios siguen aquí."));
    tap_button(&ui, "Entendido");
    assert!(line(&ui).ends_with("Sin guardar"), "{}", line(&ui));
    assert!(by_label(&ui, "Guardar").is_some());
}

#[test]
fn a_copy_that_ends_after_leaving_the_file_changes_nothing() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    let job = viewer::copy_job(&ui).expect("hay un archivo que copiar");
    open_book(&ui, "otro.xlsx", ROSTER);
    viewer::copied(
        &ui,
        job,
        Ok(viewer::Copied {
            source: COPY_AT.to_owned(),
            name: "copia.xlsx".to_owned(),
        }),
    );
    settle();
    assert!(by_label(&ui, "otro.xlsx").is_some());
    assert_ne!(source(&ui), COPY_AT);
    assert!(line(&ui).ends_with("Solo lectura"));
}

#[test]
fn a_formula_offers_no_copy() {
    let ui = window();
    open_writable(&ui, ROSTER);
    scroll_sheet(&ui, -1e7, 0.0);
    tap_cell(&ui, "AH", "5");
    assert!(by_label(&ui, "No se puede cambiar").is_some());
    assert!(
        by_label(&ui, COPY).is_none(),
        "en la copia tampoco se podría"
    );
}

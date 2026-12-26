//! Un CSV visto como tabla. Se escribieron antes que la vista.

use prodocs_core::content::{Content, prepare};

use super::*;

/// Una tabla inventada: la cabecera y tres personas.
const PEOPLE: &str = "Nombre;Turno;Horas\r\nAna Ruiz;mañana;7,5\r\n\
                      Begoña Solís;noche;8\r\nEstefanía Muñoz;tarde;6\r\n";

/// Una cabecera y `count` filas numeradas.
fn numbered_table(count: usize) -> Vec<u8> {
    let mut text = String::from("id;nombre\n");
    for row in 1..=count {
        text.push_str(&format!("{row};persona {row}\n"));
    }
    text.into_bytes()
}

fn line(ui: &MainWindow) -> String {
    ui.global::<BookData>().get_description().to_string()
}

fn is_a_table(ui: &MainWindow) -> bool {
    ui.global::<BookData>().get_open()
}

fn open_delivered(ui: &MainWindow, name: &str, mime: &str, bytes: &[u8]) {
    let mut document = document_with(name, bytes);
    document.mime = Some(mime.to_owned());
    opened::opening_picked(ui);
    opened::show(ui, Ok(document));
    settle();
}

#[test]
fn a_csv_is_shown_as_a_table() {
    let ui = window();
    open_book(&ui, "turnos.csv", PEOPLE.as_bytes());
    assert_eq!(text_at(&ui, "A", "1"), "Nombre");
    assert_eq!(text_at(&ui, "B", "3"), "noche");
    assert_eq!(text_at(&ui, "C", "2"), "7,5");
    assert_eq!(text_at(&ui, "A", "4"), "Estefanía Muñoz");
    let size = size_text(PEOPLE.len() as u64);
    let wanted = format!("CSV · UTF-8 · {size} · Solo lectura");
    assert!(by_label(&ui, &wanted).is_some(), "{}", line(&ui));
    assert!(by_label(&ui, "turnos.csv").is_some(), "el nombre, arriba");
    assert!(by_label(&ui, "Guardar").is_none());
    assert!(tabs(&ui).is_empty(), "un CSV no tiene hojas");
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
}

#[test]
fn a_tsv_is_a_table_too_and_so_is_what_its_type_says() {
    let ui = window();
    open_book(&ui, "turnos.tsv", b"a\tb\n1\t2\n");
    assert_eq!(text_at(&ui, "B", "2"), "2");
    assert!(line(&ui).starts_with("TSV"), "{}", line(&ui));

    open_delivered(&ui, "sin extensión", "text/csv", b"a,b\n3,4\n");
    assert_eq!(text_at(&ui, "B", "2"), "4");
}

#[test]
fn the_first_row_of_a_csv_stays_when_scrolling() {
    let ui = window();
    open_book(&ui, "datos.csv", &numbered_table(500));
    let top = number(&ui, "1").y;
    scroll_sheet(&ui, 0.0, -1e7);
    assert!((number(&ui, "1").y - top).abs() < 0.5);
    assert_eq!(text_at(&ui, "A", "1"), "id");
    assert!(numbers(&ui).iter().any(|number| number.label == "501"));
    assert_eq!(text_at(&ui, "B", "501"), "persona 500");
}

#[test]
fn only_what_is_visible_of_a_big_csv_is_drawn() {
    let ui = window();
    let asked = Rc::new(Cell::new(0));
    let counter = asked.clone();
    ui.global::<BookData>().on_cell(move |_, _, _| {
        counter.set(counter.get() + 1);
        crate::BookCellData::default()
    });
    open_book(&ui, "datos.csv", &numbered_table(100_000));
    assert!(!cells(&ui).is_empty());
    assert!(asked.get() > 0 && asked.get() < 200, "{}", asked.get());
}

#[test]
fn searching_a_csv_leaves_the_first_row_and_the_matching_ones() {
    let ui = window();
    open_book(&ui, "turnos.csv", PEOPLE.as_bytes());
    search(&ui, "estefania");
    assert_eq!(shown_numbers(&ui), ["1", "4"]);
    assert_eq!(text_at(&ui, "A", "1"), "Nombre");
    assert_eq!(text_at(&ui, "A", "4"), "Estefanía Muñoz");
    assert_eq!(line(&ui), "1 coincidencia · Solo lectura");
    clear_search(&ui);
    assert_eq!(shown_numbers(&ui), ["1", "2", "3", "4"]);
}

#[test]
fn a_csv_search_without_results_says_so_and_back_returns() {
    let ui = window();
    open_book(&ui, "turnos.csv", PEOPLE.as_bytes());
    search(&ui, "zzz");
    assert!(by_label(&ui, "Sin coincidencias").is_some());
    assert!(accepted(&ui, back_pressed()));
    accepted(&ui, back_released());
    settle();
    assert_eq!(shown_numbers(&ui), ["1", "2", "3", "4"]);
    click(&by_label(&ui, "Volver").expect("flecha"));
    settle();
    assert!(!is_a_table(&ui));
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn a_text_that_is_not_named_as_a_table_stays_a_text() {
    let ui = window();
    open_book(&ui, "turnos.txt", PEOPLE.as_bytes());
    assert!(!is_a_table(&ui));
    assert_eq!(file_rows(&ui)[0].text, "Nombre;Turno;Horas");
}

#[test]
fn a_csv_that_cannot_be_a_table_is_seen_as_text_and_says_why() {
    let ui = window();
    open_book(&ui, "roto.csv", b"a,b\n\"sin cerrar,1\n");
    assert!(!is_a_table(&ui));
    assert_eq!(file_rows(&ui)[0].text, "a,b");
    let notice = ui.global::<ViewerData>().get_notice().to_string();
    assert!(notice.contains("comillas"), "{notice}");
    assert!(by_label(&ui, &notice).is_some(), "se ve en pantalla");
}

#[test]
fn a_workbook_after_a_csv_has_its_tabs_again() {
    let ui = window();
    open_book(&ui, "turnos.csv", PEOPLE.as_bytes());
    assert!(tabs(&ui).is_empty());
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    assert_eq!(tabs(&ui).len(), 3);
    open_book(&ui, "turnos.csv", PEOPLE.as_bytes());
    assert!(tabs(&ui).is_empty());
}

#[test]
fn a_csv_uses_the_height_the_tabs_would_take() {
    let ui = window();
    open_book(&ui, "datos.csv", &numbered_table(500));
    let lowest = numbers(&ui)
        .iter()
        .map(|number| number.y + number.height)
        .fold(0.0, f32::max);
    assert!(lowest >= HEIGHT - 0.5, "hueco abajo: {lowest}");
}

// ---- Editar y guardar ----

/// Abre un CSV en el que se puede escribir, apuntando lo que se guarda.
fn open_writable_csv(ui: &MainWindow, name: &str, bytes: &[u8]) -> Written {
    let written = save_with(ui, || Ok(()));
    let request = opened::opening_picked(ui);
    show_writable_csv(ui, request, name, bytes);
    written
}

fn show_writable_csv(ui: &MainWindow, request: i32, name: &str, bytes: &[u8]) {
    let document = document_with(name, bytes);
    let mut content = prepare(document, viewer::width(ui));
    match &mut content {
        Content::Book(book) => book.allow_saving(),
        Content::Rows(_) => panic!("es una tabla"),
        Content::Pdf(_) => panic!("es una tabla"),
        Content::Rich(_) => panic!("es una tabla"),
        Content::Archive(_) => panic!("es una tabla"),
    }
    opened::show_view_if_current(ui, request, Ok(content));
    settle();
}

/// Toca el centro de la celda de una columna y una fila, por su letra y su número.
fn tap_cell(ui: &MainWindow, column: &str, row: &str) {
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

fn cell_editor(ui: &MainWindow) -> Option<ElementHandle> {
    by_label(ui, "Valor de la celda")
}

fn cell_value(ui: &MainWindow) -> String {
    let editor = cell_editor(ui).expect("el editor está abierto");
    editor.accessible_value().expect("tiene texto").to_string()
}

/// Toca la celda, escribe `typed` y acepta.
fn change_cell(ui: &MainWindow, column: &str, row: &str, typed: &str) {
    tap_cell(ui, column, row);
    cell_editor(ui)
        .expect("el editor")
        .set_accessible_value(typed);
    tap_button(ui, "Listo");
}

#[test]
fn a_csv_that_can_be_saved_says_it_can_be_edited() {
    let ui = window();
    open_writable_csv(&ui, "turnos.csv", PEOPLE.as_bytes());
    let size = size_text(PEOPLE.len() as u64);
    let wanted = format!("CSV · UTF-8 · {size} · Editable");
    assert!(by_label(&ui, &wanted).is_some(), "{}", line(&ui));
    assert!(by_label(&ui, "Guardar").is_none(), "nada que guardar");
}

#[test]
fn tapping_a_cell_of_a_csv_opens_what_it_says() {
    let ui = window();
    open_writable_csv(&ui, "turnos.csv", PEOPLE.as_bytes());
    tap_cell(&ui, "A", "2");
    assert!(by_label(&ui, "Celda A2").is_some());
    assert_eq!(cell_value(&ui), "Ana Ruiz");
    assert!(
        by_label(&ui, "Borrar línea").is_none(),
        "eso es de un texto"
    );
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
}

#[test]
fn a_csv_cell_is_changed_and_saving_writes_only_its_bytes() {
    let ui = window();
    let written = open_writable_csv(&ui, "turnos.csv", PEOPLE.as_bytes());
    change_cell(&ui, "B", "2", "noche");
    assert!(cell_editor(&ui).is_none());
    assert_eq!(text_at(&ui, "B", "2"), "noche");
    assert!(line(&ui).ends_with("Sin guardar"), "{}", line(&ui));
    assert!(written.borrow().is_empty(), "solo se guarda al pedirlo");

    tap_button(&ui, "Guardar");
    let saved = written.borrow().clone();
    let wanted = PEOPLE.replace("Ana Ruiz;mañana", "Ana Ruiz;noche");
    assert_eq!(saved, [wanted.as_bytes()]);
    assert!(line(&ui).ends_with("Guardado"), "{}", line(&ui));
    assert!(by_label(&ui, "Guardar").is_none());

    // Y al volver a abrirlo está.
    open_writable_csv(&ui, "turnos.csv", &saved[0]);
    assert_eq!(text_at(&ui, "B", "2"), "noche");
}

#[test]
fn the_return_key_accepts_a_csv_cell_and_back_leaves_it_as_it_was() {
    let ui = window();
    open_writable_csv(&ui, "turnos.csv", PEOPLE.as_bytes());
    tap_cell(&ui, "C", "2");
    press(&ui, Key::Backspace);
    type_text(&ui, "9");
    press(&ui, Key::Return);
    settle();
    assert_eq!(text_at(&ui, "C", "2"), "7,9");

    tap_cell(&ui, "C", "3");
    cell_editor(&ui)
        .expect("el editor")
        .set_accessible_value("otra cosa");
    press(&ui, Key::Back);
    settle();
    assert!(cell_editor(&ui).is_none());
    assert_eq!(text_at(&ui, "C", "3"), "8");
}

#[test]
fn a_letter_the_csv_cannot_write_is_said_and_the_editor_stays() {
    let ui = window();
    let written = open_writable_csv(&ui, "precios.csv", b"Art\xEDculo;Precio\r\nCaf\xE9;1\r\n");
    change_cell(&ui, "A", "2", "日");
    assert!(cell_editor(&ui).is_some(), "el editor se queda");
    let why = ui.global::<ViewerData>().get_editor_error().to_string();
    assert!(why.contains("Windows-1252"), "{why}");
    assert!(by_label(&ui, &why).is_some(), "se ve en pantalla");
    assert!(!ui.global::<ViewerData>().get_unsaved());
    assert!(written.borrow().is_empty());
}

#[test]
fn a_read_only_csv_says_why_and_offers_to_save_a_copy() {
    let ui = window();
    open_book(&ui, "turnos.csv", PEOPLE.as_bytes());
    tap_cell(&ui, "A", "2");
    assert!(!ui.global::<ViewerData>().get_editing());
    assert!(by_label(&ui, "No se puede cambiar").is_some());
    let why = ui.global::<ViewerData>().get_failure().to_string();
    assert!(why.contains("no deja escribir"), "{why}");
    assert!(by_label(&ui, "Guardar una copia").is_some(), "hay salida");
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
}

#[test]
fn the_copy_of_a_read_only_csv_is_identical_and_can_be_edited() {
    let ui = window();
    let saved = save_with(&ui, || Ok(()));
    let copies = Written::default();
    let (weak, log) = (ui.as_weak(), copies.clone());
    ui.on_save_copy(move || {
        let ui = weak.upgrade().expect("la ventana sigue");
        let job = viewer::copy_job(&ui).expect("hay un archivo que copiar");
        log.borrow_mut().push(job.snapshot.bytes.to_vec());
        let copy = viewer::Copied {
            source: "content://copias/1".to_owned(),
            name: "copia.csv".to_owned(),
        };
        viewer::copied(&ui, job, Ok(copy));
    });
    open_book(&ui, "turnos.csv", PEOPLE.as_bytes());
    tap_cell(&ui, "A", "2");
    tap_button(&ui, "Guardar una copia");
    assert_eq!(*copies.borrow(), [PEOPLE.as_bytes()]);
    assert!(by_label(&ui, "copia.csv").is_some(), "ahora es la copia");
    assert!(line(&ui).ends_with("Editable"), "{}", line(&ui));
    assert!(saved.borrow().is_empty(), "el original no se toca");

    change_cell(&ui, "B", "2", "noche");
    tap_button(&ui, "Guardar");
    assert_eq!(saved.borrow().len(), 1);
    assert!(line(&ui).ends_with("Guardado"), "{}", line(&ui));
}

#[test]
fn leaving_a_csv_with_unsaved_cells_asks_first() {
    let ui = window();
    open_writable_csv(&ui, "turnos.csv", PEOPLE.as_bytes());
    change_cell(&ui, "B", "2", "noche");
    press(&ui, Key::Back);
    settle();
    assert!(by_label(&ui, "Hay cambios sin guardar").is_some());
    tap_button(&ui, "Seguir editando");
    assert_eq!(text_at(&ui, "B", "2"), "noche");
}

#[test]
fn changing_a_cell_while_searching_leaves_the_search_up_to_date() {
    let ui = window();
    let written = open_writable_csv(&ui, "turnos.csv", PEOPLE.as_bytes());
    search(&ui, "noche");
    assert_eq!(shown_numbers(&ui), ["1", "3"]);
    change_cell(&ui, "C", "3", "9");
    assert_eq!(shown_numbers(&ui), ["1", "3"]);
    assert_eq!(text_at(&ui, "C", "3"), "9");
    assert_eq!(line(&ui), "1 coincidencia · Sin guardar");
    // Lo que deja de coincidir sale.
    change_cell(&ui, "B", "3", "tarde");
    assert!(by_label(&ui, "Sin coincidencias").is_some());
    tap_button(&ui, "Guardar");
    let wanted = PEOPLE.replace("Begoña Solís;noche;8", "Begoña Solís;tarde;9");
    assert_eq!(*written.borrow(), [wanted.as_bytes()]);
    clear_search(&ui);
    assert_eq!(text_at(&ui, "B", "3"), "tarde");
}

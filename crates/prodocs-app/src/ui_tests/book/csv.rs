//! Un CSV visto como tabla. Se escribieron antes que la vista.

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
fn tapping_a_cell_of_a_csv_says_it_can_only_be_seen() {
    let ui = window();
    open_book(&ui, "turnos.csv", PEOPLE.as_bytes());
    let cell = only_cell(&ui, "Ana Ruiz");
    let position = LogicalPosition::new(cell.x + cell.width / 2.0, cell.y + cell.height / 2.0);
    let window = ui.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
    mock_elapsed_time(Duration::from_millis(200));
    assert!(!ui.global::<ViewerData>().get_editing());
    assert!(by_label(&ui, "No se puede cambiar").is_some());
    let why = ui.global::<ViewerData>().get_failure().to_string();
    assert!(why.contains("solo se pueden ver"), "{why}");
    assert!(by_label(&ui, "Guardar una copia").is_none());
    tap_button(&ui, "Entendido");
    assert!(by_label(&ui, "No se puede cambiar").is_none());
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

//! Tests de editar una celda de Excel y guardar. Se escribieron antes que la edición.
//!
//! En el cuadrante sintético, el bloque de Adrián son las filas 3 a 5: entrada, salida y horas, con
//! su total del mes en AH5.

use std::cell::Cell;
use std::rc::Rc;

use i_slint_core::input::{TouchHistory, TouchPhase};
use i_slint_core::lengths::LogicalPoint;
use i_slint_core::platform::InternalEvent;
use prodocs_core::content::{Content, prepare};
use prodocs_core::xlsx::{self, CellRef};

use super::*;

mod copy;

const WRITE_PERMISSION: &str = "No hay permiso para cambiarlo. Tus cambios siguen aquí.";
const FORMULA_WHY: &str =
    "La celda tiene una fórmula: lo que se ve es su resultado y no se puede cambiar.";

/// El libro, como si viniera de quien deja escribir en él.
fn show_writable(ui: &MainWindow, request: i32, bytes: &[u8]) {
    let document = document_with("cuadrante.xlsx", bytes);
    let mut content = prepare(document, viewer::width(ui));
    match &mut content {
        Content::Book(book) => book.allow_saving(),
        Content::Rows(_) => panic!("es un libro"),
        Content::Pdf(_) => panic!("es un libro"),
        Content::Rich(_) => panic!("es un libro"),
        Content::Archive(_) => panic!("es un libro"),
    }
    opened::show_view_if_current(ui, request, Ok(content));
    settle();
}

/// Un libro elegido en el selector, en el que se puede escribir.
fn open_writable(ui: &MainWindow, bytes: &[u8]) -> Written {
    let written = save_with(ui, || Ok(()));
    let request = opened::opening_picked(ui);
    show_writable(ui, request, bytes);
    written
}

/// Toca el punto de la pantalla.
fn tap_at(ui: &MainWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
}

/// Toca el centro de la celda de una columna y una fila, por su letra y su número.
fn tap_cell(ui: &MainWindow, column: &str, row: &str) {
    let (header, number) = (header(ui, column), number(ui, row));
    tap_at(
        ui,
        header.x + header.width / 2.0,
        number.y + number.height / 2.0,
    );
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

fn line(ui: &MainWindow) -> String {
    ui.global::<BookData>().get_description().to_string()
}

/// Lo que la lógica da al cambiar una celda de la primera hoja.
fn expected(original: &[u8], cell: &str, typed: &str) -> Vec<u8> {
    let workbook = xlsx::read(original).expect("se lee");
    let at = CellRef::parse(cell).expect("una referencia");
    workbook
        .change(original, 0, at, typed)
        .expect("se puede")
        .expect("cambia")
        .bytes
}

/// Un libro de una hoja con `rows` dentro de `<sheetData>`, sin estilos.
fn small_book(rows: &str) -> Vec<u8> {
    zip_with(&[
        (
            "xl/workbook.xml",
            r#"<workbook xmlns:r="r"><sheets><sheet name="Uno" r:id="a"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="a" Type="x/worksheet" Target="h.xml"/></Relationships>"#,
        ),
        (
            "xl/h.xml",
            &format!("<worksheet><sheetData>{rows}</sheetData></worksheet>"),
        ),
    ])
}

#[test]
fn a_workbook_that_can_be_saved_says_it_can_be_edited() {
    let ui = window();
    open_writable(&ui, ROSTER);
    let size = size_text(ROSTER.len() as u64);
    let wanted = format!("Excel · {size} · Editable");
    assert!(by_label(&ui, &wanted).is_some(), "{}", line(&ui));
    assert!(by_label(&ui, "Guardar").is_none(), "nada que guardar");
}

#[test]
fn tapping_a_cell_opens_its_value() {
    let ui = window();
    open_writable(&ui, ROSTER);
    tap_cell(&ui, "B", "3");
    assert!(by_label(&ui, "Celda B3").is_some());
    assert_eq!(cell_value(&ui), "7:00");
    assert!(
        by_label(&ui, "Borrar línea").is_none(),
        "eso es de un texto"
    );
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
}

#[test]
fn accepting_shows_the_new_value_and_saving_writes_what_the_logic_gives() {
    let ui = window();
    let written = open_writable(&ui, ROSTER);
    change_cell(&ui, "B", "3", "9:30");
    assert!(cell_editor(&ui).is_none());
    assert_eq!(text_at(&ui, "B", "3"), "9:30");
    assert!(line(&ui).ends_with("Sin guardar"), "{}", line(&ui));
    assert!(written.borrow().is_empty(), "solo se guarda al pedirlo");

    tap_button(&ui, "Guardar");
    let saved = written.borrow().clone();
    assert_eq!(saved, [expected(ROSTER, "B3", "9:30")]);
    assert!(line(&ui).ends_with("Guardado"), "{}", line(&ui));
    assert!(by_label(&ui, "Guardar").is_none());

    // Y al volver a abrirlo está.
    open_writable(&ui, &saved[0]);
    assert_eq!(text_at(&ui, "B", "3"), "9:30");
    assert!(line(&ui).ends_with("Editable"), "{}", line(&ui));
}

#[test]
fn the_totals_show_the_new_result() {
    let ui = window();
    open_writable(&ui, ROSTER);
    // Las horas del día 1 de Adrián, de 8:00 a 6:00: el mes pasa de 160:00 a 158:00.
    change_cell(&ui, "B", "5", "6:00");
    assert_eq!(text_at(&ui, "B", "5"), "6:00");
    scroll_sheet(&ui, -1e7, 0.0);
    assert_eq!(text_at(&ui, "AH", "5"), "158:00");
}

#[test]
fn accepting_the_same_value_leaves_nothing_to_save() {
    let ui = window();
    let written = open_writable(&ui, ROSTER);
    tap_cell(&ui, "B", "3");
    tap_button(&ui, "Listo");
    assert!(cell_editor(&ui).is_none());
    assert!(by_label(&ui, "Guardar").is_none());
    assert!(line(&ui).ends_with("Editable"));
    assert!(written.borrow().is_empty());
}

#[test]
fn cancelling_or_going_back_leaves_the_cell_as_it_was() {
    let ui = window();
    open_writable(&ui, ROSTER);
    for go_back in [false, true] {
        tap_cell(&ui, "B", "3");
        cell_editor(&ui)
            .expect("el editor")
            .set_accessible_value("otra cosa");
        if go_back {
            press(&ui, Key::Back);
            settle();
        } else {
            tap_button(&ui, "Cancelar el cambio");
        }
        assert!(cell_editor(&ui).is_none(), "{go_back}");
        assert_eq!(text_at(&ui, "B", "3"), "7:00");
        assert!(by_label(&ui, "Guardar").is_none());
    }
    // Atrás sigue llegando: del libro, sin cambios, al inicio.
    press(&ui, Key::Back);
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn the_return_key_of_the_keyboard_accepts_a_cell() {
    let ui = window();
    open_writable(&ui, ROSTER);
    tap_cell(&ui, "B", "3");
    press(&ui, Key::Backspace);
    type_text(&ui, "5");
    press(&ui, Key::Return);
    settle();
    assert!(cell_editor(&ui).is_none());
    assert_eq!(text_at(&ui, "B", "3"), "7:05");
}

#[test]
fn an_empty_value_empties_the_cell() {
    let ui = window();
    open_writable(&ui, ROSTER);
    change_cell(&ui, "B", "3", "");
    assert_eq!(text_at(&ui, "B", "3"), "");
    assert!(line(&ui).ends_with("Sin guardar"));
}

#[test]
fn a_merged_cell_is_edited_by_its_block() {
    let ui = window();
    open_writable(&ui, ROSTER);
    // Cualquier punto del bloque: aquí, abajo del todo.
    let block = only_cell(&ui, ADRIAN);
    tap_at(&ui, block.x + 10.0, block.y + block.height - 5.0);
    assert!(by_label(&ui, "Celda A3").is_some());
    assert_eq!(cell_value(&ui), ADRIAN);
    cell_editor(&ui)
        .expect("el editor")
        .set_accessible_value("1001 PEPA PRUEBA");
    tap_button(&ui, "Listo");
    let block = only_cell(&ui, "1001 PEPA PRUEBA");
    let row = number(&ui, "3").height;
    assert!((block.height - 3.0 * row).abs() < 0.5, "{}", block.height);
}

#[test]
fn a_cell_is_found_wherever_the_sheet_is() {
    let ui = window();
    resize(&ui, WIDTH, 400.0);
    open_writable(&ui, ROSTER);
    scroll_sheet(&ui, -300.0, -200.0);
    // Una celda del medio de la pantalla, con las columnas y filas movidas.
    let mut columns = headers(&ui);
    let column = columns.swap_remove(columns.len() / 2);
    let mut rows = numbers(&ui);
    let row = rows.swap_remove(rows.len() / 2);
    assert!(
        row.label.parse::<usize>().expect("un número") > 3,
        "{}",
        row.label
    );
    tap_at(&ui, column.x + 2.0, row.y + 2.0);
    let title = format!("Celda {}{}", column.label, row.label);
    assert!(by_label(&ui, &title).is_some(), "{title}");
    press(&ui, Key::Back);
    settle();
    // Las filas inmovilizadas no se han movido.
    let first = number(&ui, "1");
    tap_at(&ui, column.x + 2.0, first.y + 2.0);
    let title = format!("Celda {}1", column.label);
    assert!(by_label(&ui, &title).is_some(), "{title}");
}

#[test]
fn a_cell_is_found_at_any_zoom_and_with_frozen_columns() {
    let ui = window();
    resize(&ui, 400.0, 500.0);
    open_writable(&ui, FORMATS);
    ui.global::<BookData>().set_zoom(1.5);
    settle();
    scroll_sheet(&ui, -1e7, -40.0);
    // La columna A está inmovilizada.
    let column = header(&ui, "A");
    let row = number(&ui, "5");
    tap_at(&ui, column.x + column.width / 2.0, row.y + row.height / 2.0);
    assert!(by_label(&ui, "Celda A5").is_some());
    press(&ui, Key::Back);
    settle();
    // La de más a la derecha, por su borde: el otro puede quedar bajo la inmovilizada.
    let column = headers(&ui)
        .into_iter()
        .filter(|header| header.label != "A")
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .expect("hay otra columna");
    tap_at(&ui, column.x + column.width - 4.0, row.y + row.height / 2.0);
    let title = format!("Celda {}5", column.label);
    assert!(by_label(&ui, &title).is_some(), "{title}");
}

/// Un dedo, como lo manda Android.
fn touch(ui: &MainWindow, finger: i32, x: f32, y: f32, phase: TouchPhase) {
    ui.window()
        .dispatch_event(WindowEvent::internal(InternalEvent::Touch {
            id: finger,
            position: LogicalPoint::new(x, y),
            phase,
            event_time: None,
            history: TouchHistory::default(),
        }));
    mock_elapsed_time(Duration::from_millis(8));
}

/// Nada abierto: ni el editor ni un aviso.
#[track_caller]
fn assert_nothing_opened(ui: &MainWindow) {
    assert!(cell_editor(ui).is_none(), "se ha abierto el editor");
    assert!(
        by_label(ui, "No se puede cambiar").is_none(),
        "hay un aviso"
    );
}

/// Apoya dos dedos en medio de la hoja, los separa y los levanta en el orden que se diga, con
/// una pausa entre uno y otro.
fn pinch_and_lift(ui: &MainWindow, order: [i32; 2], pause: u64) {
    let (x, y) = (250.0, 400.0);
    let mut at = [x - 40.0, x + 40.0];
    touch(ui, 0, at[0], y, TouchPhase::Started);
    touch(ui, 1, at[1], y, TouchPhase::Started);
    for _ in 0..5 {
        at = [at[0] - 5.0, at[1] + 5.0];
        touch(ui, 0, at[0], y, TouchPhase::Moved);
        touch(ui, 1, at[1], y, TouchPhase::Moved);
    }
    for finger in order {
        touch(ui, finger, at[finger as usize], y, TouchPhase::Ended);
        mock_elapsed_time(Duration::from_millis(pause));
    }
    settle();
}

#[test]
fn a_finger_that_touches_and_lifts_opens_the_cell() {
    let ui = window();
    open_writable(&ui, ROSTER);
    let (header, number) = (header(&ui, "B"), number(&ui, "3"));
    let (x, y) = (header.x + 20.0, number.y + 10.0);
    touch(&ui, 0, x, y, TouchPhase::Started);
    mock_elapsed_time(Duration::from_millis(150));
    touch(&ui, 0, x + 2.0, y + 2.0, TouchPhase::Ended);
    settle();
    assert!(by_label(&ui, "Celda B3").is_some());
}

#[test]
fn a_finger_that_rests_and_then_moves_away_opens_nothing() {
    let ui = window();
    open_writable(&ui, ROSTER);
    touch(&ui, 0, 300.0, 400.0, TouchPhase::Started);
    mock_elapsed_time(Duration::from_millis(900));
    for step in 1..=6_u8 {
        touch(
            &ui,
            0,
            300.0 - 12.0 * f32::from(step),
            400.0,
            TouchPhase::Moved,
        );
    }
    touch(&ui, 0, 228.0, 400.0, TouchPhase::Ended);
    settle();
    assert_nothing_opened(&ui);
}

#[test]
fn pinching_opens_no_cell_however_the_fingers_are_lifted() {
    let ui = window();
    for writable in [true, false] {
        if writable {
            open_writable(&ui, ROSTER);
        } else {
            open_book(&ui, "cuadrante.xlsx", ROSTER);
        }
        for order in [[0, 1], [1, 0]] {
            for pause in [0, 600] {
                pinch_and_lift(&ui, order, pause);
                assert_nothing_opened(&ui);
            }
        }
        // Y después se sigue pudiendo tocar una celda.
        ui.global::<BookData>().set_zoom(1.0);
        scroll_sheet(&ui, 1e7, 1e7);
        mock_elapsed_time(Duration::from_secs(1));
        tap_cell(&ui, "B", "3");
        let title = if writable {
            "Celda B3"
        } else {
            "No se puede cambiar"
        };
        assert!(by_label(&ui, title).is_some(), "{title}");
    }
}

#[test]
fn a_cell_with_a_formula_says_why_it_cannot_be_changed() {
    let ui = window();
    open_writable(&ui, ROSTER);
    scroll_sheet(&ui, -1e7, 0.0);
    tap_cell(&ui, "AH", "5");
    assert!(cell_editor(&ui).is_none());
    assert!(by_label(&ui, "No se puede cambiar").is_some());
    assert!(by_label(&ui, FORMULA_WHY).is_some());
    assert_touch_targets(&ui);
    assert_no_technology_names(&ui);
    // Atrás y «Entendido» lo cierran.
    press(&ui, Key::Back);
    settle();
    assert!(by_label(&ui, "No se puede cambiar").is_none());
    tap_cell(&ui, "AH", "5");
    tap_button(&ui, "Entendido");
    assert!(by_label(&ui, "No se puede cambiar").is_none());
}

#[test]
fn a_file_that_cannot_be_written_says_so() {
    let ui = window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    tap_cell(&ui, "B", "3");
    assert!(cell_editor(&ui).is_none());
    assert!(by_label(&ui, "No se puede cambiar").is_some());
    assert!(any_label_contains(&ui, "no deja escribir"));
    tap_button(&ui, "Entendido");
    assert!(line(&ui).ends_with("Solo lectura"));
}

#[test]
fn leaving_with_unsaved_cells_asks_first() {
    let ui = window();
    let written = open_writable(&ui, ROSTER);
    change_cell(&ui, "B", "3", "9:30");

    press(&ui, Key::Back);
    settle();
    assert!(by_label(&ui, "Hay cambios sin guardar").is_some());
    press(&ui, Key::Back);
    settle();
    assert_eq!(text_at(&ui, "B", "3"), "9:30");

    tap_button(&ui, "Volver");
    tap_button(&ui, "Seguir editando");
    assert_eq!(text_at(&ui, "B", "3"), "9:30");

    tap_button(&ui, "Volver");
    tap_button(&ui, "Descartar");
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
    assert!(written.borrow().is_empty());
}

#[test]
fn discarding_the_cells_of_a_file_of_another_app_goes_back_to_it() {
    let ui = window();
    let left = Rc::new(Cell::new(false));
    let flag = left.clone();
    ui.on_leave(move || flag.set(true));
    let request = opened::opening(&ui);
    show_writable(&ui, request, ROSTER);
    change_cell(&ui, "B", "3", "9:30");
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    settle();
    assert!(!left.get(), "antes pregunta");
    tap_button(&ui, "Descartar");
    assert!(left.get());
}

#[test]
fn a_save_of_a_workbook_that_fails_keeps_the_changes() {
    let ui = window();
    let written = save_with(&ui, || Err(std::io::ErrorKind::PermissionDenied.into()));
    let request = opened::opening_picked(&ui);
    show_writable(&ui, request, ROSTER);
    change_cell(&ui, "B", "3", "9:30");
    tap_button(&ui, "Guardar");
    assert!(by_label(&ui, "No se ha podido guardar").is_some());
    assert!(by_label(&ui, WRITE_PERMISSION).is_some());
    // Se intentó lo nuevo y después dejar lo que había.
    assert_eq!(
        *written.borrow(),
        [expected(ROSTER, "B3", "9:30"), ROSTER.to_vec()]
    );
    tap_button(&ui, "Entendido");
    assert!(line(&ui).ends_with("Sin guardar"));
    assert_eq!(text_at(&ui, "B", "3"), "9:30");
}

#[test]
fn several_cells_are_saved_together_and_a_second_save_starts_from_the_first() {
    let ui = window();
    let written = open_writable(&ui, ROSTER);
    change_cell(&ui, "B", "3", "9:30");
    change_cell(&ui, "B", "4", "17:30");
    tap_button(&ui, "Guardar");
    let first = expected(&expected(ROSTER, "B3", "9:30"), "B4", "17:30");
    assert_eq!(written.borrow().as_slice(), std::slice::from_ref(&first));
    change_cell(&ui, "C", "3", "6:00");
    tap_button(&ui, "Guardar");
    assert_eq!(written.borrow()[1], expected(&first, "C3", "6:00"));
}

#[test]
fn editing_while_searching_leaves_the_search_as_it_was() {
    let ui = window();
    resize(&ui, WIDTH, 500.0);
    let written = open_writable(&ui, ROSTER);
    search(&ui, "estefania");
    scroll_sheet(&ui, -100.0, 0.0);
    let before = place(&ui);
    change_cell(&ui, "C", "8", "6:00");
    assert_eq!(
        search_box(&ui).accessible_value().as_deref(),
        Some("estefania")
    );
    assert_eq!(shown_numbers(&ui), ["1", "2", "6", "7", "8"]);
    assert_eq!(place(&ui), before, "la vista no se mueve");
    assert_eq!(text_at(&ui, "C", "8"), "6:00");
    assert!(
        by_label(&ui, "Coincidencias en 2 de 3 hojas · Sin guardar").is_some(),
        "{}",
        line(&ui)
    );
    tap_button(&ui, "Guardar");
    assert_eq!(*written.borrow(), [expected(ROSTER, "C8", "6:00")]);
    assert!(by_label(&ui, "Coincidencias en 2 de 3 hojas · Guardado").is_some());
    // Y al borrar la búsqueda se ve entera, con lo nuevo.
    clear_search(&ui);
    assert_eq!(text_at(&ui, "C", "8"), "6:00");
}

#[test]
fn a_block_that_stops_matching_leaves_the_search() {
    let ui = window();
    open_writable(&ui, ROSTER);
    search(&ui, "estefania");
    let block = only_cell(&ui, ESTEFANIA);
    tap_at(&ui, block.x + 5.0, block.y + 5.0);
    cell_editor(&ui)
        .expect("el editor")
        .set_accessible_value("1002 OTRA PERSONA");
    tap_button(&ui, "Listo");
    // En esta hoja ya no hay quien buscar; en la otra, sí.
    assert!(by_label(&ui, "Sin coincidencias en esta hoja").is_some());
    assert_eq!(
        tab_names(&ui),
        ["RECEPCIÓN · 0", "ALMACÉN · 1", "NOCHES · 0"]
    );
    assert_eq!(
        search_box(&ui).accessible_value().as_deref(),
        Some("estefania")
    );
}

#[test]
fn an_hour_kept_as_text_inside_a_sum_is_told() {
    let ui = window();
    let bytes = small_book(concat!(
        r#"<row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c>"#,
        r#"<c r="C1"><f>SUM(A1:B1)</f><v>3</v></c></row>"#,
    ));
    let written = open_writable(&ui, &bytes);
    change_cell(&ui, "A", "1", "8:00");
    assert!(any_label_contains(&ui, "no cuenta"), "aviso de la suma");
    assert!(any_label_contains(&ui, "A1"));
    assert_eq!(text_at(&ui, "C", "1"), "2");
    // Sigue puesto tras guardar, y con otro cambio.
    tap_button(&ui, "Guardar");
    assert_eq!(written.borrow().len(), 1);
    change_cell(&ui, "B", "1", "5");
    assert!(any_label_contains(&ui, "no cuenta"));
    // Arreglada la celda, se va.
    change_cell(&ui, "A", "1", "4");
    assert!(!any_label_contains(&ui, "no cuenta"));
    assert_eq!(text_at(&ui, "C", "1"), "9");
}

#[test]
fn what_cannot_be_recalculated_is_told_and_adds_up() {
    let ui = window();
    let bytes = small_book(concat!(
        r#"<row r="1"><c r="A1"><v>2</v></c><c r="B1"><f>A1^2</f><v>4</v></c>"#,
        r#"<c r="C1"><v>3</v></c><c r="D1"><f>C1^2</f><v>9</v></c></row>"#,
    ));
    open_writable(&ui, &bytes);
    assert!(!any_label_contains(&ui, "recalcular"));
    change_cell(&ui, "A", "1", "5");
    assert!(any_label_contains(&ui, "No se ha podido recalcular B1"));
    // Se conserva lo que guardaba.
    assert_eq!(text_at(&ui, "B", "1"), "4");
    change_cell(&ui, "C", "1", "7");
    assert!(any_label_contains(&ui, "No se han podido recalcular"));
    assert!(any_label_contains(&ui, "B1") && any_label_contains(&ui, "D1"));
    // Otro archivo empieza sin avisos.
    open_writable(&ui, &bytes);
    assert!(!any_label_contains(&ui, "recalcular"));
}

#[test]
fn a_value_too_long_is_explained_without_losing_it() {
    let ui = window();
    open_writable(&ui, ROSTER);
    let long = "a".repeat(32_768);
    tap_cell(&ui, "B", "3");
    cell_editor(&ui)
        .expect("el editor")
        .set_accessible_value(long.as_str());
    tap_button(&ui, "Listo");
    assert!(any_label_contains(&ui, "32.767"));
    assert_eq!(cell_value(&ui), long, "el editor sigue con lo escrito");
    assert!(line(&ui).ends_with("Editable"));
}

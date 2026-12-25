//! Ampliar y reducir la hoja con dos dedos. Los toques entran dedo a dedo, como los manda
//! Android, y de ellos sale el gesto. Se escribieron antes que la función.

use i_slint_core::input::{TouchHistory, TouchPhase};
use i_slint_core::lengths::LogicalPoint;
use i_slint_core::platform::InternalEvent;

use super::*;

/// Una fila al 100 %.
const ROW: f32 = 28.0;

/// Un punto de la hoja en una ventana de 400 × 400, por debajo de lo inmovilizado.
const MIDDLE: (f32, f32) = (230.0, 290.0);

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

/// Dos dedos a `distance` uno del otro, en horizontal y con `centre` en medio.
fn two_fingers(ui: &MainWindow, centre: (f32, f32), distance: f32, phase: TouchPhase) {
    touch(ui, 0, centre.0 - distance / 2.0, centre.1, phase);
    touch(ui, 1, centre.0 + distance / 2.0, centre.1, phase);
}

/// Dos dedos alrededor de `from` que se separan `factor` veces (menos de 1, se juntan) y
/// acaban alrededor de `to`.
fn pinch_moving(ui: &MainWindow, from: (f32, f32), to: (f32, f32), factor: f32) {
    two_fingers(ui, from, 80.0, TouchPhase::Started);
    // El gesto se reconoce cuando los dedos ya se han movido algo, y desde ahí se mide.
    two_fingers(ui, from, 90.0, TouchPhase::Moved);
    for step in 1..=10_u8 {
        let part = f32::from(step) / 10.0;
        let centre = (
            from.0 + (to.0 - from.0) * part,
            from.1 + (to.1 - from.1) * part,
        );
        let distance = 90.0 * (1.0 + (factor - 1.0) * part);
        two_fingers(ui, centre, distance, TouchPhase::Moved);
    }
    two_fingers(ui, to, 90.0 * factor, TouchPhase::Ended);
    settle();
}

fn pinch(ui: &MainWindow, at: (f32, f32), factor: f32) {
    pinch_moving(ui, at, at, factor);
}

fn to_the_start(ui: &MainWindow) {
    scroll_sheet(ui, 1e7, 1e7);
}

fn small_window() -> MainWindow {
    let ui = window();
    resize(&ui, WIDTH, 400.0);
    ui
}

fn row_height(ui: &MainWindow) -> f32 {
    numbers(ui)[0].height
}

fn near(found: f32, wanted: f32) -> bool {
    (found - wanted).abs() < 0.6
}

#[track_caller]
fn assert_row_height(ui: &MainWindow, wanted: f32) {
    let found = row_height(ui);
    assert!(near(found, wanted), "fila de {found} y no de {wanted}");
}

/// Los bordes de la hoja: por la izquierda, por arriba y por abajo (donde van las pestañas).
fn edges(ui: &MainWindow) -> (f32, f32, f32) {
    let number = &numbers(ui)[0];
    let header = &headers(ui)[0];
    (
        number.x + number.width,
        header.y + header.height,
        tabs(ui)[0].absolute_position().y,
    )
}

/// Las columnas y las filas que asoman.
fn visible(ui: &MainWindow) -> (Vec<Placed>, Vec<Placed>) {
    let (left, top, bottom) = edges(ui);
    let width = ui
        .window()
        .size()
        .to_logical(ui.window().scale_factor())
        .width;
    let mut columns = headers(ui);
    columns.retain(|h| h.x < width && h.x + h.width > left + 0.5);
    columns.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut rows = numbers(ui);
    rows.retain(|n| n.y < bottom && n.y + n.height > top + 0.5);
    rows.sort_by(|a, b| a.y.total_cmp(&b.y));
    (columns, rows)
}

/// En cada cruce de una columna y una fila a la vista hay una celda pintada.
#[track_caller]
fn assert_no_blank_places(ui: &MainWindow) {
    let (left, top, bottom) = edges(ui);
    let width = ui
        .window()
        .size()
        .to_logical(ui.window().scale_factor())
        .width;
    let (columns, rows) = visible(ui);
    let cells = cells(ui);
    for row in &rows {
        let y = (row.y + row.height / 2.0).clamp(top + 0.5, bottom - 0.5);
        for column in &columns {
            let x = (column.x + column.width / 2.0).clamp(left + 0.5, width - 0.5);
            assert!(
                cells
                    .iter()
                    .any(|c| c.x <= x && x < c.x + c.width && c.y <= y && y < c.y + c.height),
                "hueco en {}{}",
                column.label,
                row.label
            );
        }
    }
}

/// Qué hay en un punto de la hoja: la columna, la fila y por dónde va de cada una.
struct Spot {
    column: String,
    row: String,
    across: f32,
    down: f32,
}

fn spot(ui: &MainWindow, at: (f32, f32)) -> Spot {
    let column = headers(ui)
        .into_iter()
        .find(|h| h.x <= at.0 && at.0 < h.x + h.width)
        .expect("hay una columna en el punto");
    let row = numbers(ui)
        .into_iter()
        .find(|n| n.y <= at.1 && at.1 < n.y + n.height)
        .expect("hay una fila en el punto");
    Spot {
        across: (at.0 - column.x) / column.width,
        down: (at.1 - row.y) / row.height,
        column: column.label,
        row: row.label,
    }
}

#[track_caller]
fn assert_spot_at(ui: &MainWindow, spot: &Spot, at: (f32, f32)) {
    let column = header(ui, &spot.column);
    let row = number(ui, &spot.row);
    let x = column.x + spot.across * column.width;
    let y = row.y + spot.down * row.height;
    assert!(
        (x - at.0).abs() < 1.5 && (y - at.1).abs() < 1.5,
        "{}{} ha saltado a ({x}, {y}) y los dedos están en {at:?}",
        spot.column,
        spot.row
    );
}

#[test]
fn closing_the_fingers_shows_more_of_the_sheet_and_opening_them_less() {
    let ui = small_window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    let (columns, rows) = visible(&ui);
    let normal = (columns.len(), rows.len());
    let names = header(&ui, "A").width;
    assert!(
        names > WIDTH / 2.0,
        "los nombres ocupan más de media pantalla"
    );
    assert_row_height(&ui, ROW);

    pinch(&ui, MIDDLE, 0.5);
    to_the_start(&ui);
    let (columns, rows) = visible(&ui);
    assert!(
        columns.len() > normal.0 && rows.len() > normal.1,
        "{} x {} y antes {normal:?}",
        columns.len(),
        rows.len()
    );
    assert_row_height(&ui, ROW / 2.0);
    assert!(near(header(&ui, "A").width, names / 2.0));
    assert_no_blank_places(&ui);

    pinch(&ui, MIDDLE, 4.0);
    to_the_start(&ui);
    let (columns, rows) = visible(&ui);
    assert!(
        columns.len() < normal.0 && rows.len() < normal.1,
        "{} x {} y antes {normal:?}",
        columns.len(),
        rows.len()
    );
    assert_row_height(&ui, 2.0 * ROW);
    assert!(near(header(&ui, "A").width, 2.0 * names));
    assert_no_blank_places(&ui);
}

#[test]
fn the_zoom_stays_between_half_and_double() {
    let ui = small_window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    pinch(&ui, MIDDLE, 4.0);
    assert_row_height(&ui, 2.0 * ROW);
    pinch(&ui, MIDDLE, 3.0);
    assert_row_height(&ui, 2.0 * ROW);
    pinch(&ui, MIDDLE, 0.1);
    assert_row_height(&ui, ROW / 2.0);
    pinch(&ui, MIDDLE, 0.5);
    assert_row_height(&ui, ROW / 2.0);
    // Desde el límite se vuelve con lo que se abren los dedos, sin un tramo muerto.
    pinch(&ui, MIDDLE, 2.0);
    assert_row_height(&ui, ROW);
}

#[test]
fn the_zoom_is_as_much_as_the_fingers_open_however_many_steps_they_take() {
    let ui = small_window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    pinch(&ui, MIDDLE, 1.5);
    assert_row_height(&ui, 1.5 * ROW);
    pinch(&ui, MIDDLE, 0.5);
    assert_row_height(&ui, 0.75 * ROW);
}

#[test]
fn what_is_between_the_fingers_does_not_jump() {
    let ui = small_window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    scroll_sheet(&ui, -300.0, -100.0);
    let under = spot(&ui, MIDDLE);
    assert!(under.row.parse::<usize>().unwrap() > 2, "no inmovilizada");

    pinch(&ui, MIDDLE, 1.5);
    assert_spot_at(&ui, &under, MIDDLE);
    pinch(&ui, MIDDLE, 0.8);
    assert_spot_at(&ui, &under, MIDDLE);
    // Y va con los dedos si además se desplazan.
    let to = (MIDDLE.0 - 40.0, MIDDLE.1 - 20.0);
    pinch_moving(&ui, MIDDLE, to, 1.25);
    assert_spot_at(&ui, &under, to);
}

#[test]
fn the_zoom_belongs_to_the_workbook_and_another_one_starts_at_100() {
    let ui = small_window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    pinch(&ui, MIDDLE, 1.5);
    for name in ["ALMACÉN", "NOCHES"] {
        tap_tab(&ui, name);
        assert_row_height(&ui, 1.5 * ROW);
    }
    pinch(&ui, MIDDLE, 0.5);
    tap_tab(&ui, "RECEPCIÓN");
    assert_row_height(&ui, 0.75 * ROW);

    open_book(&ui, "cuadrante.xlsx", ROSTER);
    assert_row_height(&ui, ROW);
    pinch(&ui, MIDDLE, 1.5);
    open_book(&ui, "notas.txt", b"hola");
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    assert_row_height(&ui, ROW);
}

#[test]
fn searching_and_leaving_the_search_keep_the_zoom_and_the_place() {
    let ui = small_window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    pinch(&ui, MIDDLE, 1.5);
    scroll_sheet(&ui, -300.0, -100.0);
    let before = place(&ui);

    search(&ui, "estefania");
    assert_row_height(&ui, 1.5 * ROW);
    clear_search(&ui);
    assert_row_height(&ui, 1.5 * ROW);
    let after = place(&ui);
    assert_eq!(after.len(), before.len());
    for (a, b) in after.iter().zip(&before) {
        assert!(
            a.0 == b.0 && near(a.1, b.1) && near(a.2, b.2),
            "{a:?} {b:?}"
        );
    }

    // Lo que se amplía o reduce buscando se queda, y se vuelve a la misma columna.
    let first = visible(&ui).0[0].label.clone();
    search(&ui, "estefania");
    pinch(&ui, MIDDLE, 0.5);
    assert_row_height(&ui, 0.75 * ROW);
    assert_no_blank_places(&ui);
    clear_search(&ui);
    assert_row_height(&ui, 0.75 * ROW);
    assert_eq!(visible(&ui).0[0].label, first);
}

#[test]
fn frozen_rows_and_merged_blocks_stay_in_their_place_at_any_zoom() {
    let ui = window();
    for (height, factor, zoom) in [(400.0, 0.5, 0.5), (HEIGHT, 4.0, 2.0)] {
        resize(&ui, WIDTH, height);
        open_book(&ui, "cuadrante.xlsx", ROSTER);
        pinch(&ui, MIDDLE, factor);
        assert_row_height(&ui, zoom * ROW);
        to_the_start(&ui);

        let (column, row) = (header(&ui, "A"), number(&ui, "3"));
        let block = only_cell(&ui, ADRIAN);
        assert!(near(block.x, column.x) && near(block.y, row.y), "{zoom}");
        assert!(near(block.width, column.width), "{zoom}: {}", block.width);
        assert!(near(block.height, 3.0 * row.height), "{zoom}");

        let (first, second) = (number(&ui, "1").y, number(&ui, "2").y);
        scroll_sheet(&ui, -1e7, -100.0);
        assert!(near(number(&ui, "1").y, first), "{zoom}");
        assert!(near(number(&ui, "2").y, second), "{zoom}");
        assert!(
            numbers(&ui)
                .iter()
                .all(|n| n.label != "3" || n.y < row.y - 1.0)
        );
    }
}

/// Un libro con la fila 1 y la columna A, ancha, inmovilizadas, y bastantes columnas y filas
/// más.
fn wide_with_a_frozen_column() -> Vec<u8> {
    zip_with(&[
        (
            "xl/workbook.xml",
            r#"<workbook xmlns:r="r"><sheets><sheet name="ANCHA" r:id="r0"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="r0" Type="x/worksheet" Target="hoja.xml"/></Relationships>"#,
        ),
        (
            "xl/hoja.xml",
            concat!(
                r#"<worksheet><sheetViews><sheetView>"#,
                r#"<pane xSplit="1" ySplit="1" state="frozen"/></sheetView></sheetViews>"#,
                r#"<cols><col min="1" max="1" width="20"/></cols><sheetData>"#,
                r#"<row r="1"><c r="A1" t="str"><v>CASO</v></c><c r="L1"><v>1</v></c></row>"#,
                r#"<row r="30"><c r="A30"><v>2</v></c></row></sheetData></worksheet>"#,
            ),
        ),
    ])
}

#[test]
fn a_frozen_column_stays_when_zoomed_unless_it_leaves_no_room() {
    let ui = window();
    resize(&ui, 360.0, 400.0);
    let book = wide_with_a_frozen_column();
    open_book(&ui, "ancha.xlsx", &book);
    pinch(&ui, (250.0, 280.0), 1.2);
    assert!(near(header(&ui, "A").x, edges(&ui).0));
    let one = number(&ui, "1").y;
    scroll_sheet(&ui, -1e7, -1e7);
    assert!(near(header(&ui, "A").x, edges(&ui).0));
    assert!(near(number(&ui, "1").y, one));
    assert_eq!(text_at(&ui, "A", "1"), "CASO");

    // Al 200 % no dejaría ver lo demás: se desplaza con el resto.
    open_book(&ui, "ancha.xlsx", &book);
    pinch(&ui, (250.0, 280.0), 3.0);
    let column = header(&ui, "A").x;
    scroll_sheet(&ui, -1e7, 0.0);
    assert!(
        headers(&ui)
            .iter()
            .all(|h| h.label != "A" || h.x < column - 1.0),
        "la columna A se ha quedado"
    );
}

#[test]
fn pinching_over_the_frozen_column_does_not_scroll_the_rest() {
    let ui = window();
    resize(&ui, 360.0, 400.0);
    open_book(&ui, "ancha.xlsx", &wide_with_a_frozen_column());
    scroll_sheet(&ui, -30.0, 0.0);
    // Cuánto de la columna B queda debajo de la A.
    let hidden = |ui: &MainWindow| {
        let (a, b) = (header(ui, "A"), header(ui, "B"));
        (a.x + a.width - b.x) / b.width
    };
    let before = hidden(&ui);
    assert!(before > 0.1, "{before}");
    pinch(&ui, (100.0, 290.0), 1.2);
    let after = hidden(&ui);
    assert!((after - before).abs() < 0.02, "{before} → {after}");
}

#[test]
fn closing_the_fingers_at_the_end_of_a_sheet_leaves_no_gap() {
    let ui = small_window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    pinch(&ui, MIDDLE, 2.0);
    scroll_sheet(&ui, -1e7, -1e7);
    pinch(&ui, MIDDLE, 0.25);
    assert_row_height(&ui, ROW / 2.0);
    let column = header(&ui, "AJ");
    assert!(near(column.x + column.width, WIDTH), "{}", column.x);
    let row = number(&ui, "24");
    assert!(near(row.y + row.height, edges(&ui).2), "{}", row.y);
}

#[test]
fn a_sheet_left_at_its_end_has_no_gap_after_zooming_out_in_another() {
    let ui = small_window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    pinch(&ui, MIDDLE, 2.0);
    tap_tab(&ui, "ALMACÉN");
    scroll_sheet(&ui, -1e7, -1e7);
    tap_tab(&ui, "RECEPCIÓN");
    pinch(&ui, MIDDLE, 0.25);
    tap_tab(&ui, "ALMACÉN");
    let (columns, rows) = visible(&ui);
    let (last_column, last_row) = (columns.last().unwrap(), rows.last().unwrap());
    assert!(
        near(last_column.x + last_column.width, WIDTH),
        "hueco a la derecha: {}",
        last_column.x + last_column.width
    );
    assert!(
        near(last_row.y + last_row.height, edges(&ui).2),
        "hueco abajo: {}",
        last_row.y + last_row.height
    );
    assert_no_blank_places(&ui);
}

#[test]
fn a_pinch_after_a_flick_leaves_the_sheet_still() {
    let ui = small_window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    // Un dedo lanza la hoja y, sin levantarlo, se apoya el otro.
    touch(&ui, 0, 280.0, 320.0, TouchPhase::Started);
    for step in 1..=5_u8 {
        let x = 280.0 - 24.0 * f32::from(step);
        touch(&ui, 0, x, 320.0, TouchPhase::Moved);
    }
    touch(&ui, 1, 240.0, 320.0, TouchPhase::Started);
    // En cuanto se reconoce el gesto, se queda quieta aunque los dedos no se muevan más.
    touch(&ui, 1, 260.0, 320.0, TouchPhase::Moved);
    let caught = place(&ui);
    mock_elapsed_time(Duration::from_millis(500));
    assert_eq!(place(&ui), caught, "sigue moviéndose bajo los dedos");
    for distance in [115.0, 130.0, 140.0] {
        touch(&ui, 1, 160.0 + distance, 320.0, TouchPhase::Moved);
    }
    touch(&ui, 1, 300.0, 320.0, TouchPhase::Ended);
    touch(&ui, 0, 160.0, 320.0, TouchPhase::Ended);
    settle();
    assert!(row_height(&ui) > ROW + 1.0, "no se ha ampliado");
    let still = place(&ui);
    mock_elapsed_time(Duration::from_secs(3));
    assert_eq!(place(&ui), still);
}

#[test]
fn one_finger_still_drags_the_sheet_after_a_pinch() {
    let ui = small_window();
    open_book(&ui, "cuadrante.xlsx", ROSTER);
    pinch(&ui, MIDDLE, 0.8);
    let before = header(&ui, "E").x;
    touch(&ui, 0, 300.0, 290.0, TouchPhase::Started);
    for step in 1..=10_u8 {
        let x = 300.0 - 10.0 * f32::from(step);
        touch(&ui, 0, x, 290.0, TouchPhase::Moved);
    }
    touch(&ui, 0, 200.0, 290.0, TouchPhase::Ended);
    mock_elapsed_time(Duration::from_secs(3));
    let moved = before - header(&ui, "E").x;
    assert!(moved > 50.0, "solo se ha movido {moved}");
}

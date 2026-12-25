//! Une la rejilla de la interfaz con la tabla que muestra.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use prodocs_core::grid::visible_span;
use prodocs_core::sample;
use prodocs_core::search::SearchIndex;
use prodocs_core::table::Table;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{MainWindow, SheetData, Span};

/// La hoja abierta.
struct Open {
    table: Table,
    /// Se prepara con la primera búsqueda: abrir sin buscar no lo paga.
    index: Option<SearchIndex>,
}

pub fn connect(ui: &MainWindow) {
    // La hoja abierta, si hay alguna. Se suelta al cerrarla para no ocupar memoria.
    let open: Rc<RefCell<Option<Open>>> = Rc::default();
    let data = ui.global::<SheetData>();

    data.on_span(|offset, view, cell, total| {
        let span = visible_span(offset, view, cell, index(total));
        Span {
            first: int(span.first),
            count: int(span.count),
        }
    });

    let shown = open.clone();
    data.on_header(move |column| text(&shown, |table| table.header(index(column))));
    let shown = open.clone();
    data.on_cell(move |row, column| text(&shown, |table| table.cell(index(row), index(column))));

    let shown = open.clone();
    let weak = ui.as_weak();
    data.on_open_sample(move || {
        let Some(ui) = weak.upgrade() else { return };
        let started = Instant::now();
        let table = sample::schedule(sample::ROWS, sample::SEED);
        log::info!(
            "hoja de ejemplo: {} filas x {} columnas en {} ms",
            table.rows(),
            table.columns(),
            started.elapsed().as_millis()
        );
        let (rows, columns) = (table.rows(), int(table.columns()));
        // La tabla va antes que sus medidas, que hacen dibujar las celdas.
        shown.replace(Some(Open { table, index: None }));
        let data = ui.global::<SheetData>();
        data.set_focused(false);
        data.set_offset_y(0.0);
        data.set_row_map(row_map(0..rows));
        data.set_rows(int(rows));
        data.set_columns(columns);
    });

    let shown = open.clone();
    let weak = ui.as_weak();
    data.on_filter(move |query| {
        let Some(ui) = weak.upgrade() else { return };
        let mut open = shown.borrow_mut();
        let Some(Open { table, index }) = open.as_mut() else {
            return;
        };
        let index = index.get_or_insert_with(|| {
            let started = Instant::now();
            let index = SearchIndex::new(table);
            log::info!("índice de búsqueda en {:.2} ms", millis(started.elapsed()));
            index
        });
        // Lo buscado no va al registro: puede ser el nombre de una persona.
        let started = Instant::now();
        let found = index.matching_rows(&query);
        let total = table.rows();
        drop(open);

        let data = ui.global::<SheetData>();
        data.set_focused(found.is_some());
        let rows = found.as_ref().map_or(total, Vec::len);
        data.set_row_map(found.map_or_else(|| row_map(0..total), row_map));
        data.set_rows(int(rows));
        log::info!(
            "filtro: {rows} de {total} filas en {:.2} ms",
            millis(started.elapsed())
        );
    });

    let shown = open;
    let weak = ui.as_weak();
    data.on_close(move || {
        let Some(ui) = weak.upgrade() else { return };
        let data = ui.global::<SheetData>();
        data.set_rows(0);
        data.set_columns(0);
        data.set_row_map(row_map(0..0));
        data.set_focused(false);
        data.set_offset_y(0.0);
        shown.replace(None);
    });
}

/// El modelo que dice qué fila de la tabla es cada fila a la vista.
fn row_map(rows: impl IntoIterator<Item = usize>) -> ModelRc<i32> {
    ModelRc::new(rows.into_iter().map(int).collect::<VecModel<i32>>())
}

fn text(open: &RefCell<Option<Open>>, pick: impl Fn(&Table) -> &str) -> SharedString {
    open.borrow()
        .as_ref()
        .map_or_else(SharedString::default, |open| pick(&open.table).into())
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1_000.0
}

fn index(value: i32) -> usize {
    usize::try_from(value).unwrap_or(0)
}

fn int(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

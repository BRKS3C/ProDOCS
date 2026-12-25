//! Une la rejilla de la interfaz con la tabla que muestra.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use prodocs_core::grid::visible_span;
use prodocs_core::sample;
use prodocs_core::table::Table;
use slint::{ComponentHandle, SharedString};

use crate::{MainWindow, SheetData, Span};

pub fn connect(ui: &MainWindow) {
    // La tabla abierta, si hay alguna. Se suelta al cerrarla para no ocupar memoria.
    let table: Rc<RefCell<Option<Table>>> = Rc::default();
    let data = ui.global::<SheetData>();

    data.on_span(|offset, view, cell, total| {
        let span = visible_span(offset, view, cell, index(total));
        Span {
            first: int(span.first),
            count: int(span.count),
        }
    });

    let shown = table.clone();
    data.on_header(move |column| text(&shown, |table| table.header(index(column))));
    let shown = table.clone();
    data.on_cell(move |row, column| text(&shown, |table| table.cell(index(row), index(column))));

    let shown = table.clone();
    let weak = ui.as_weak();
    data.on_open_sample(move || {
        let Some(ui) = weak.upgrade() else { return };
        let started = Instant::now();
        let sheet = sample::schedule(sample::ROWS, sample::SEED);
        log::info!(
            "hoja de ejemplo: {} filas x {} columnas en {} ms",
            sheet.rows(),
            sheet.columns(),
            started.elapsed().as_millis()
        );
        let (rows, columns) = (int(sheet.rows()), int(sheet.columns()));
        // La tabla va antes que sus medidas, que hacen dibujar las celdas.
        shown.replace(Some(sheet));
        let data = ui.global::<SheetData>();
        data.set_rows(rows);
        data.set_columns(columns);
    });

    let shown = table;
    let weak = ui.as_weak();
    data.on_close(move || {
        let Some(ui) = weak.upgrade() else { return };
        let data = ui.global::<SheetData>();
        data.set_rows(0);
        data.set_columns(0);
        shown.replace(None);
    });
}

fn text(table: &RefCell<Option<Table>>, pick: impl Fn(&Table) -> &str) -> SharedString {
    table
        .borrow()
        .as_ref()
        .map_or_else(SharedString::default, |table| pick(table).into())
}

fn index(value: i32) -> usize {
    usize::try_from(value).unwrap_or(0)
}

fn int(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

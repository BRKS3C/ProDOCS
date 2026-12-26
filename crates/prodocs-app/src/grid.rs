//! Qué parte de una rejilla o de una lista larga hay que dibujar.

use prodocs_core::grid::visible_span;
use slint::ComponentHandle;

use crate::{Grid, MainWindow, Span};

pub fn connect(ui: &MainWindow) {
    ui.global::<Grid>().on_span(|offset, view, cell, total| {
        let span = visible_span(offset, view, cell, usize::try_from(total).unwrap_or(0));
        Span {
            first: i32::try_from(span.first).unwrap_or(i32::MAX),
            count: i32::try_from(span.count).unwrap_or(i32::MAX),
        }
    });
}

//! La pantalla del archivo abierto.

use std::io;

use prodocs_core::document::{Document, failure_text};
use slint::ComponentHandle;

use crate::{MainWindow, OpenedData};

/// El archivo se está leyendo.
pub fn opening(ui: &MainWindow) {
    set(ui, "Abriendo el archivo…", "");
}

/// El archivo leído, o por qué no se ha podido leer.
pub fn show(ui: &MainWindow, result: io::Result<Document>) {
    match result {
        Ok(document) => set(ui, &document.name, &document.summary()),
        Err(error) => set(ui, "No se ha podido abrir el archivo", failure_text(&error)),
    }
}

fn set(ui: &MainWindow, title: &str, detail: &str) {
    let data = ui.global::<OpenedData>();
    data.set_title(title.into());
    data.set_detail(detail.into());
    data.set_open(true);
}

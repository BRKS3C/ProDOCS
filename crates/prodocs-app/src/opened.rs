//! La pantalla del archivo abierto.
//!
//! Cada archivo que se pide lleva un número: si cuando termina de leerse ya se ha salido de su
//! pantalla o se ha pedido otro, no se muestra.

use std::io;

use prodocs_core::document::{Document, failure_text};
use slint::ComponentHandle;

use crate::{MainWindow, OpenedData};

/// Se está leyendo un archivo que ha llegado de otra app.
pub fn opening(ui: &MainWindow) -> i32 {
    start(ui, false)
}

/// Se está leyendo el archivo elegido en el selector: Atrás volverá al inicio.
pub fn opening_picked(ui: &MainWindow) -> i32 {
    start(ui, true)
}

/// El archivo pedido con el número `request`, si todavía es el que se espera.
pub fn show_if_current(ui: &MainWindow, request: i32, result: io::Result<Document>) {
    if ui.global::<OpenedData>().get_request() == request {
        show(ui, result);
    }
}

/// El archivo leído, o por qué no se ha podido leer.
pub fn show(ui: &MainWindow, result: io::Result<Document>) {
    match result {
        Ok(document) => set(ui, &document.name, &document.summary()),
        Err(error) => set(ui, "No se ha podido abrir el archivo", failure_text(&error)),
    }
}

/// Android no ha podido mostrar el selector de archivos.
pub fn picker_failed(ui: &MainWindow) {
    start(ui, true);
    set(
        ui,
        "No se ha podido abrir el selector de archivos",
        "Abre el archivo desde otra app con «Abrir con».",
    );
}

fn start(ui: &MainWindow, picked: bool) -> i32 {
    let data = ui.global::<OpenedData>();
    let request = data.get_request().wrapping_add(1);
    data.set_request(request);
    data.set_picked(picked);
    set(ui, "Abriendo el archivo…", "");
    request
}

fn set(ui: &MainWindow, title: &str, detail: &str) {
    let data = ui.global::<OpenedData>();
    data.set_title(title.into());
    data.set_detail(detail.into());
    data.set_open(true);
}

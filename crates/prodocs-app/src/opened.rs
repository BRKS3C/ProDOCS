//! La pantalla del archivo abierto.
//!
//! Cada archivo que se pide lleva un número: si cuando termina de leerse ya se ha salido de su
//! pantalla o se ha pedido otro, no se muestra.

use std::io;

use prodocs_core::content::{Content, prepare};
use prodocs_core::document::{Document, failure_text};
use slint::ComponentHandle;

use crate::{
    BookData, DocData, MainWindow, OpenedData, PdfData, PictureData, book, doc, pdf, picture,
    viewer,
};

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
    if is_current(ui, request) {
        show(ui, result);
    }
}

/// Lo mismo con el archivo ya preparado fuera del hilo de la interfaz.
pub fn show_view_if_current(ui: &MainWindow, request: i32, result: io::Result<impl Into<Content>>) {
    if is_current(ui, request) {
        show_content(ui, result.map(Into::into));
    }
}

/// El archivo leído, o por qué no se ha podido leer.
pub fn show(ui: &MainWindow, result: io::Result<Document>) {
    let result = result.map(|document| prepare(document, viewer::width(ui)));
    show_content(ui, result);
}

/// `request` es todavía el archivo que se espera.
pub fn is_current(ui: &MainWindow, request: i32) -> bool {
    ui.global::<OpenedData>().get_request() == request
}

fn show_content(ui: &MainWindow, result: io::Result<Content>) {
    match result {
        Ok(Content::Rows(mut view)) => {
            set(ui, view.name(), "");
            // Una imagen se ve ella, y no sus bytes.
            if let Some(found) = view.take_picture() {
                picture::show(ui, found);
            } else {
                match view.take_formatted() {
                    Some(formatted) => doc::show_markdown(ui, view, formatted),
                    None => viewer::show(ui, view),
                }
            }
            ui.global::<OpenedData>().set_viewing(true);
        }
        Ok(Content::Book(found)) => {
            set(ui, found.name(), "");
            book::show(ui, found);
            ui.global::<OpenedData>().set_viewing(true);
        }
        Ok(Content::Pdf(file)) => {
            set(ui, file.name(), "");
            pdf::show(ui, file);
            ui.global::<OpenedData>().set_viewing(true);
        }
        Ok(Content::Rich(file)) => {
            set(ui, file.name(), "");
            doc::show(ui, file);
            ui.global::<OpenedData>().set_viewing(true);
        }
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

/// Android ha cerrado la app mientras se elegía dónde guardar una copia: no queda nada que
/// escribir en ella.
pub fn copy_lost(ui: &MainWindow) {
    start(ui, true);
    set(
        ui,
        "No se ha podido guardar la copia",
        "Android ha cerrado la app mientras elegías dónde guardarla. Abre el archivo y repítelo.",
    );
}

fn start(ui: &MainWindow, picked: bool) -> i32 {
    let data = ui.global::<OpenedData>();
    let request = data.get_request().wrapping_add(1);
    data.set_request(request);
    data.set_picked(picked);
    data.set_source("".into());
    data.set_kept_copy("".into());
    set(ui, "Abriendo el archivo…", "");
    data.set_loading(true);
    request
}

/// Deja la pantalla del archivo sin contenido, con un título y una explicación.
fn set(ui: &MainWindow, title: &str, detail: &str) {
    ui.set_viewer_query("".into());
    viewer::release(ui);
    ui.global::<BookData>().invoke_close();
    ui.global::<PdfData>().invoke_close();
    ui.global::<PictureData>().invoke_close();
    ui.global::<DocData>().invoke_close();
    let data = ui.global::<OpenedData>();
    data.set_viewing(false);
    data.set_loading(false);
    data.set_title(title.into());
    data.set_detail(detail.into());
    data.set_open(true);
}

//! La pantalla del archivo abierto.
//!
//! Cada archivo que se pide lleva un número: si cuando termina de leerse ya se ha salido de su
//! pantalla o se ha pedido otro, no se muestra.

use std::io;

use prodocs_core::content::{Content, prepare};
use prodocs_core::document::{Document, failure_text};
use slint::ComponentHandle;

use crate::{
    ArchiveData, BookData, DocData, MainWindow, OpenedData, PdfData, PictureData, archive, book,
    doc, pdf, picture, viewer,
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

/// Lo de otro archivo: se olvida el ZIP del que se hubiera salido.
fn show_content(ui: &MainWindow, result: io::Result<Content>) {
    ui.global::<ArchiveData>().invoke_close();
    match result {
        Ok(content) => present(ui, content),
        Err(error) => set(ui, "No se ha podido abrir el archivo", failure_text(&error)),
    }
}

/// Pone en pantalla el contenido, sin olvidar el ZIP del que sale.
pub fn present(ui: &MainWindow, content: Content) {
    match content {
        Content::Rows(mut view) => {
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
        Content::Book(found) => {
            set(ui, found.name(), "");
            book::show(ui, found);
            ui.global::<OpenedData>().set_viewing(true);
        }
        Content::Pdf(file) => {
            set(ui, file.name(), "");
            pdf::show(ui, file);
            ui.global::<OpenedData>().set_viewing(true);
        }
        Content::Rich(file) => {
            set(ui, file.name(), "");
            doc::show(ui, file);
            ui.global::<OpenedData>().set_viewing(true);
        }
        Content::Archive(found) => {
            set(ui, found.name(), "");
            archive::show(ui, found);
            ui.global::<OpenedData>().set_viewing(true);
        }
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

/// Se va a pedir otra cosa: lo que llegue de lo anterior ya no se enseña.
pub fn next_request(ui: &MainWindow) -> i32 {
    let data = ui.global::<OpenedData>();
    let request = data.get_request().wrapping_add(1);
    data.set_request(request);
    request
}

fn start(ui: &MainWindow, picked: bool) -> i32 {
    let data = ui.global::<OpenedData>();
    let request = next_request(ui);
    data.set_picked(picked);
    data.set_source("".into());
    data.set_kept_copy("".into());
    ui.global::<ArchiveData>().invoke_close();
    set(ui, "Abriendo el archivo…", "");
    data.set_loading(true);
    request
}

/// Se está sacando un archivo del ZIP que está abierto.
pub fn opening_inside(ui: &MainWindow) -> i32 {
    let request = next_request(ui);
    set(ui, "Abriendo el archivo…", "");
    ui.global::<OpenedData>().set_loading(true);
    request
}

/// Suelta lo que se esté enseñando, menos la lista de un ZIP.
pub fn clear(ui: &MainWindow) {
    ui.set_viewer_query("".into());
    viewer::release(ui);
    ui.global::<BookData>().invoke_close();
    ui.global::<PdfData>().invoke_close();
    ui.global::<PictureData>().invoke_close();
    ui.global::<DocData>().invoke_close();
}

/// Deja la pantalla del archivo sin contenido, con un título y una explicación.
fn set(ui: &MainWindow, title: &str, detail: &str) {
    clear(ui);
    let data = ui.global::<OpenedData>();
    data.set_viewing(false);
    data.set_loading(false);
    data.set_title(title.into());
    data.set_detail(detail.into());
    data.set_open(true);
}

//! Pone en pantalla una imagen ya descodificada por `prodocs-core`.

use prodocs_core::picture::Picture;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::{MainWindow, PictureData};

pub fn connect(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.global::<PictureData>().on_zoomed(move || {
        if let Some(ui) = weak.upgrade() {
            log::info!(
                "imagen al {:.0} %",
                ui.global::<PictureData>().get_zoom() * 100.0
            );
        }
    });
}

pub fn show(ui: &MainWindow, picture: Picture) {
    let data = ui.global::<PictureData>();
    data.set_description(picture.description().into());
    data.set_note(picture.note().into());
    data.set_transparent(picture.transparent);
    let pixels = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &picture.rgba,
        picture.shown_width,
        picture.shown_height,
    );
    data.set_picture(Image::from_rgba8(pixels));
    data.set_open(true);
}

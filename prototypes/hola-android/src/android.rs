//! Ciclo de vida de la `NativeActivity` y pintado de la ventana.

use android_activity::ndk::hardware_buffer_format::HardwareBufferFormat;
use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent};

use crate::paint;

/// Verde azulado (#00897B), opaco.
const COLOR: [u8; 4] = [0x00, 0x89, 0x7B, 0xFF];

// Android puede llamar a `android_main` más de una vez en el mismo proceso, si destruye la
// actividad y la vuelve a crear.
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("ProDOCS"),
    );
    log::info!("ProDOCS hola");

    let mut quit = false;
    while !quit {
        let mut redraw = false;
        // Sin tiempo límite: el hilo duerme hasta que haya un evento.
        app.poll_events(None, |event| match event {
            PollEvent::Main(
                MainEvent::InitWindow { .. }
                | MainEvent::RedrawNeeded { .. }
                | MainEvent::WindowResized { .. },
            ) => redraw = true,
            PollEvent::Main(MainEvent::InputAvailable { .. }) => drain_input(&app),
            PollEvent::Main(MainEvent::Destroy) => quit = true,
            _ => {}
        });
        if redraw {
            paint_window(&app);
        }
    }
}

/// Consume los eventos de entrada: si se dejan en la cola, Android declara la app colgada (ANR).
fn drain_input(app: &AndroidApp) {
    match app.input_events_iter() {
        Ok(mut events) => while events.next(|_| InputStatus::Unhandled) {},
        Err(err) => log::error!("no se pueden leer los eventos de entrada: {err}"),
    }
}

fn paint_window(app: &AndroidApp) {
    let Some(window) = app.native_window() else {
        return;
    };
    let format = HardwareBufferFormat::R8G8B8A8_UNORM;
    if let Err(err) = window.set_buffers_geometry(0, 0, Some(format)) {
        log::error!("no se puede fijar el formato de la ventana: {err}");
        return;
    }
    // Al soltar `buffer` se desbloquea la superficie y se muestra.
    let mut buffer = match window.lock(None) {
        Ok(buffer) => buffer,
        Err(err) => {
            log::error!("no se puede bloquear la ventana: {err}");
            return;
        }
    };
    if buffer.format() != format {
        log::error!("formato de ventana inesperado: {:?}", buffer.format());
        return;
    }
    let (width, height) = (buffer.width(), buffer.height());
    if let Some(lines) = buffer.lines() {
        lines.for_each(|line| paint::fill_line(line, COLOR));
        log::info!("pantalla pintada: {width}x{height}");
    }
}

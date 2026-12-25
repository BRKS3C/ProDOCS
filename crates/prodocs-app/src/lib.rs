//! La app de ProDOCS: la interfaz (en `ui/`) unida a la lógica de `prodocs-core`.

slint::include_modules!();

#[cfg(target_os = "android")]
mod android;
mod book;
pub mod opened;
mod sheet;
#[cfg(test)]
mod ui_tests;
pub mod viewer;

/// La ventana principal, lista para mostrarse.
pub fn new_window() -> Result<MainWindow, slint::PlatformError> {
    let ui = MainWindow::new()?;
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    ui.on_empty_message(|query| {
        let state = prodocs_core::home::empty_state(&query);
        EmptyMessage {
            title: state.title.into(),
            detail: state.detail.into(),
        }
    });
    sheet::connect(&ui);
    viewer::connect(&ui);
    book::connect(&ui);
    Ok(ui)
}

/// Punto de entrada en Android (`MainActivity`, una `NativeActivity`).
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    use std::cell::OnceCell;
    use std::rc::Rc;

    use slint::ComponentHandle;
    use slint::android::android_activity::{MainEvent, PollEvent};

    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("ProDOCS")
            .with_max_level(log::LevelFilter::Info),
    );
    // La ventana se crea después de decirle a Slint quién escucha los avisos de Android.
    let window = Rc::new(OnceCell::<slint::Weak<MainWindow>>::new());
    let listener = {
        let (app, window) = (app.clone(), window.clone());
        move |event: &PollEvent| {
            // Cada vez que la actividad pasa a primer plano puede haber un archivo: el de «Abrir
            // con» al arrancar o el elegido en el selector.
            if matches!(event, PollEvent::Main(MainEvent::Resume { .. }))
                && let Some(ui) = window.get().and_then(slint::Weak::upgrade)
            {
                open_incoming(&ui, &app);
            }
            // Sin esto, un archivo que llega con el teclado puesto se ve con su hueco.
            if matches!(event, PollEvent::Main(MainEvent::GainedFocus)) {
                android::refresh_insets(&app);
            }
        }
    };
    // Android puede recrear la actividad sin cerrar el proceso y volver a llamar aquí.
    if let Err(error) = slint::android::init_with_event_listener(app.clone(), listener) {
        log::error!("no se puede iniciar la interfaz: {error}");
        return;
    }
    android::replace_previous_activity(&app);
    let ui = match new_window() {
        Ok(ui) => ui,
        Err(error) => {
            log::error!("no se puede crear la ventana: {error}");
            return;
        }
    };
    log::info!("ProDOCS {} iniciada", env!("CARGO_PKG_VERSION"));
    // Solo falla si ya tuviera una ventana, y es la primera.
    let _ = window.set(ui.as_weak());
    connect_picker(&ui, app.clone());
    connect_saving(&ui, app);
    if let Err(error) = ui.run() {
        log::error!("la interfaz ha fallado: {error}");
    }
}

/// El botón «Abrir archivo» muestra el selector de Android.
#[cfg(target_os = "android")]
fn connect_picker(ui: &MainWindow, app: slint::android::AndroidApp) {
    use slint::ComponentHandle;

    let weak = ui.as_weak();
    ui.on_open_file(move || {
        let weak = weak.clone();
        android::pick_file(&app, move || {
            if let Err(error) = weak.upgrade_in_event_loop(|ui| opened::picker_failed(&ui)) {
                log::warn!("la ventana ya no está: {error}");
            }
        });
    });
}

/// Guardar escribe en el archivo de donde salió, sin parar la interfaz. «Guardar una copia» pide
/// antes dónde: lo elegido llega como un archivo entregado (ver [`write_copy`]).
#[cfg(target_os = "android")]
fn connect_saving(ui: &MainWindow, app: slint::android::AndroidApp) {
    use slint::ComponentHandle;

    let leave_app = app.clone();
    ui.on_leave(move || android::finish(&leave_app));
    let (copy_app, weak) = (app.clone(), ui.as_weak());
    ui.on_save_copy(move || {
        let Some(ui) = weak.upgrade() else { return };
        let name = ui.global::<OpenedData>().get_title().to_string();
        let weak = weak.clone();
        android::create_document(&copy_app, name, move || {
            if let Err(error) = weak.upgrade_in_event_loop(|ui| viewer::copy_picker_failed(&ui)) {
                log::warn!("la ventana ya no está: {error}");
            }
        });
    });
    let weak = ui.as_weak();
    ui.on_save_file(move || {
        let Some(ui) = weak.upgrade() else { return };
        let Some(job) = viewer::save_job(&ui) else {
            return;
        };
        let uri = ui.global::<OpenedData>().get_source().to_string();
        let (app, weak) = (app.clone(), weak.clone());
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let result = job.write(|content| android::write_document(&app, &uri, content));
            match &result {
                Ok(()) => log::info!(
                    "archivo guardado: {} bytes en {} ms",
                    job.snapshot.bytes.len(),
                    started.elapsed().as_millis()
                ),
                Err(error) => log::warn!("no se puede guardar el archivo: {:?}", error.kind()),
            }
            let told = weak.upgrade_in_event_loop(move |ui| viewer::saved(&ui, job, result));
            if let Err(error) = told {
                log::warn!("la ventana ya no está: {error}");
            }
        });
    });
}

/// Abre lo que le hayan entregado a la actividad, si le han entregado algo.
#[cfg(target_os = "android")]
fn open_incoming(ui: &MainWindow, app: &slint::android::AndroidApp) {
    let Some(incoming) = android::take_incoming(app) else {
        return;
    };
    let request = match incoming.kind {
        android::Kind::Copy => return write_copy(ui, app.clone(), incoming.uri),
        android::Kind::Picked => opened::opening_picked(ui),
        android::Kind::Shared => opened::opening(ui),
    };
    {
        use slint::ComponentHandle;
        ui.global::<OpenedData>()
            .set_source(incoming.uri.as_str().into());
    }
    read_in_background(ui, app.clone(), incoming.uri, request);
}

/// Escribe en `uri`, recién creado en el selector, lo que hay en pantalla y sigue en él.
#[cfg(target_os = "android")]
fn write_copy(ui: &MainWindow, app: slint::android::AndroidApp, uri: String) {
    use slint::ComponentHandle;

    let Some(job) = viewer::copy_job(ui) else {
        // Android cerró la app mientras se elegía dónde: ya no hay nada que copiar.
        log::warn!("no hay nada que copiar");
        if !ui.global::<OpenedData>().get_open() {
            opened::copy_lost(ui);
        }
        return;
    };
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let written = android::write_document(&app, &uri, &job.snapshot.bytes);
        match &written {
            Ok(()) => log::info!(
                "copia guardada: {} bytes en {} ms",
                job.snapshot.bytes.len(),
                started.elapsed().as_millis()
            ),
            Err(error) => log::warn!("no se puede guardar la copia: {:?}", error.kind()),
        }
        let result = written.map(|()| viewer::Copied {
            name: android::name_of(&app, &uri),
            source: uri,
        });
        let told = weak.upgrade_in_event_loop(move |ui| viewer::copied(&ui, job, result));
        if let Err(error) = told {
            log::warn!("la ventana ya no está: {error}");
        }
    });
}

/// Lee el archivo sin parar la interfaz y lo muestra cuando está.
#[cfg(target_os = "android")]
fn read_in_background(ui: &MainWindow, app: slint::android::AndroidApp, uri: String, request: i32) {
    use slint::ComponentHandle;

    let width = viewer::width(ui);
    let ui = ui.as_weak();
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let result = android::read_document(&app, &uri);
        let writable = android::can_write(&app, &uri);
        // Ni el nombre ni la dirección van al registro: pueden ser de una persona.
        match &result {
            Ok(document) => log::info!(
                "archivo leído: {} bytes en {} ms",
                document.bytes.len(),
                started.elapsed().as_millis()
            ),
            Err(error) => log::warn!("no se puede abrir el archivo: {:?}", error.kind()),
        }
        // Mirar qué es y partirlo en filas también va fuera de la interfaz.
        let result = result.map(|document| {
            use prodocs_core::content::{Content, prepare};

            let started = std::time::Instant::now();
            let mut content = prepare(document, width);
            match &mut content {
                Content::Rows(view) => {
                    if writable {
                        view.allow_saving();
                    }
                    log::info!(
                        "vista preparada: {} filas en {} ms",
                        view.rows(),
                        started.elapsed().as_millis()
                    );
                }
                Content::Book(book) => {
                    if writable {
                        book.allow_saving();
                    }
                    log::info!(
                        "libro preparado: {} hojas en {} ms",
                        book.tabs().count(),
                        started.elapsed().as_millis()
                    );
                }
            }
            content
        });
        let shown = ui.upgrade_in_event_loop(move |ui| {
            opened::show_view_if_current(&ui, request, result);
        });
        if let Err(error) = shown {
            log::warn!("la ventana ya no está: {error}");
        }
    });
}

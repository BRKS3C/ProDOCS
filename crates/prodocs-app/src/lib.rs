//! La app de ProDOCS: la interfaz (en `ui/`) unida a la lógica de `prodocs-core`.

slint::include_modules!();

#[cfg(target_os = "android")]
mod android;
pub mod opened;
mod sheet;
#[cfg(test)]
mod ui_tests;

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
    Ok(ui)
}

/// Punto de entrada en Android (`android.app.NativeActivity`).
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    use slint::ComponentHandle;

    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("ProDOCS")
            .with_max_level(log::LevelFilter::Info),
    );
    // Android puede recrear la actividad sin cerrar el proceso y volver a llamar aquí.
    if let Err(error) = slint::android::init(app.clone()) {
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
    if let Some(uri) = android::incoming_uri(&app) {
        open_in_background(&ui, app, uri);
    }
    if let Err(error) = ui.run() {
        log::error!("la interfaz ha fallado: {error}");
    }
}

/// Lee el archivo sin parar la interfaz y lo muestra cuando está.
#[cfg(target_os = "android")]
fn open_in_background(ui: &MainWindow, app: slint::android::AndroidApp, uri: String) {
    use slint::ComponentHandle;

    opened::opening(ui);
    let ui = ui.as_weak();
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let result = android::read_document(&app, &uri);
        // Ni el nombre ni la dirección van al registro: pueden ser de una persona.
        match &result {
            Ok(document) => log::info!(
                "archivo leído: {} bytes en {} ms",
                document.bytes.len(),
                started.elapsed().as_millis()
            ),
            Err(error) => log::warn!("no se puede abrir el archivo: {:?}", error.kind()),
        }
        if let Err(error) = ui.upgrade_in_event_loop(move |ui| opened::show(&ui, result)) {
            log::warn!("la ventana ya no está: {error}");
        }
    });
}

//! La app de ProDOCS: la interfaz (en `ui/`) unida a la lógica de `prodocs-core`.

slint::include_modules!();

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
    if let Err(error) = slint::android::init(app) {
        log::error!("no se puede iniciar la interfaz: {error}");
        return;
    }
    let ui = match new_window() {
        Ok(ui) => ui,
        Err(error) => {
            log::error!("no se puede crear la ventana: {error}");
            return;
        }
    };
    log::info!("ProDOCS {} iniciada", env!("CARGO_PKG_VERSION"));
    if let Err(error) = ui.run() {
        log::error!("la interfaz ha fallado: {error}");
    }
}

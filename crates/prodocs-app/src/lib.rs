//! La app de ProDOCS: la interfaz (en `ui/`) unida a la lógica de `prodocs-core`.

slint::include_modules!();

#[cfg(target_os = "android")]
use std::path::{Path, PathBuf};

#[cfg(target_os = "android")]
use prodocs_core::document::Document;
#[cfg(target_os = "android")]
use prodocs_core::recent::{Recent, Source, is_path};

#[cfg(target_os = "android")]
mod android;
mod archive;
mod book;
mod doc;
mod grid;
pub mod news;
pub mod opened;
pub mod pdf;
pub mod phone;
pub mod picture;
pub mod recents;
#[cfg(test)]
mod ui_tests;
#[cfg(target_os = "android")]
mod updater;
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
    grid::connect(&ui);
    viewer::connect(&ui);
    book::connect(&ui);
    pdf::connect(&ui);
    picture::connect(&ui);
    doc::connect(&ui);
    archive::connect(&ui);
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
    let folder = app.internal_data_path();
    // Android puede haber otra actividad viva: desde ahora manda esta.
    let activity = updater::new_activity();
    // La ventana se crea después de decirle a Slint quién escucha los avisos de Android.
    let window = Rc::new(OnceCell::<slint::Weak<MainWindow>>::new());
    let listener = {
        let (app, window) = (app.clone(), window.clone());
        move |event: &PollEvent| {
            let ui = || window.get().and_then(slint::Weak::upgrade);
            // Cada vez que la actividad pasa a primer plano puede haber un archivo: el de «Abrir
            // con» al arrancar o el elegido en el selector. O un aviso del instalador.
            if matches!(event, PollEvent::Main(MainEvent::Resume { .. }))
                && let Some(ui) = ui()
            {
                updater::foreground(activity, true);
                updater::handle_status(&ui, &app);
                open_incoming(&ui, &app);
                // Puede venir de dar el permiso, o de otra app que ha cambiado los archivos.
                search_phone(&ui, &app);
                // Después de abrir lo que haya llegado: instalar cierra la app.
                updater::check(activity, &ui, &app);
                updater::evaluate(activity, &ui, &app);
            }
            // Quien tocó «Actualizar» y se ha ido antes de que acabara la descarga.
            if matches!(event, PollEvent::Main(MainEvent::Stop))
                && updater::foreground(activity, false)
                && let Some(ui) = ui()
            {
                updater::evaluate(activity, &ui, &app);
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
    connect_archive(&ui);
    connect_picker(&ui, app.clone());
    if let Some(folder) = folder {
        show_news(&ui, &app, &folder);
        connect_recents(&ui, app.clone(), folder);
    }
    connect_phone(&ui, app.clone());
    connect_saving(&ui, app.clone());
    connect_updating(&ui, app.clone(), activity);
    let weak = ui.as_weak();
    // De vuelta en el inicio: si se pidió actualizar y está esperando, puede ser el momento.
    ui.on_returned_home(move || {
        if let Some(ui) = weak.upgrade() {
            updater::evaluate(activity, &ui, &app);
        }
    });
    if let Err(error) = ui.run() {
        log::error!("la interfaz ha fallado: {error}");
    }
}

/// Sacar un archivo de un ZIP puede tardar: se hace fuera de la interfaz.
#[cfg(target_os = "android")]
fn connect_archive(ui: &MainWindow) {
    use slint::ComponentHandle;

    let weak = ui.as_weak();
    ui.global::<ArchiveData>().on_open_entry(move |row| {
        let Some(ui) = weak.upgrade() else { return };
        let Some(job) = usize::try_from(row)
            .ok()
            .and_then(|row| archive::open_entry(&ui, row))
        else {
            return;
        };
        let weak = weak.clone();
        std::thread::spawn(move || {
            let done = job.run();
            if let Err(error) =
                weak.upgrade_in_event_loop(move |ui| archive::entry_ready(&ui, done))
            {
                log::warn!("la ventana ya no está: {error}");
            }
        });
    });
}

/// Lo que ha cambiado, si la app se ha actualizado desde la última vez.
#[cfg(target_os = "android")]
fn show_news(ui: &MainWindow, app: &slint::android::AndroidApp, folder: &std::path::Path) {
    let Some(current) = prodocs_core::update::Version::parse(env!("CARGO_PKG_VERSION")) else {
        return;
    };
    let updated = android::update::context(app).is_ok_and(|context| context.was_updated());
    news::show(ui, folder, news::NOTES, current, updated);
}

/// El botón «Actualizar» del inicio.
#[cfg(target_os = "android")]
fn connect_updating(ui: &MainWindow, app: slint::android::AndroidApp, activity: u64) {
    use slint::ComponentHandle;

    let weak = ui.as_weak();
    ui.global::<UpdateData>().on_install(move || {
        if let Some(ui) = weak.upgrade() {
            updater::update_now(activity, &ui, &app);
        }
    });
}

/// El botón «Abrir archivo» muestra el selector de Android.
#[cfg(target_os = "android")]
fn connect_picker(ui: &MainWindow, app: slint::android::AndroidApp) {
    use slint::ComponentHandle;

    let weak = ui.as_weak();
    ui.on_open_file(move || {
        let weak = weak.clone();
        updater::picking();
        android::pick_file(&app, move || {
            if let Err(error) = weak.upgrade_in_event_loop(|ui| opened::picker_failed(&ui)) {
                log::warn!("la ventana ya no está: {error}");
            }
        });
    });
}

/// Lo más grande de lo que se guarda copia para volver a abrirlo.
#[cfg(target_os = "android")]
const MAX_COPY: usize = 64 * 1024 * 1024;

/// De dónde sale lo que se va a leer.
#[cfg(target_os = "android")]
enum Origin {
    /// Recién entregado por Android.
    Delivered(String),
    /// De la lista de recientes.
    Remembered(Recent),
    /// Encontrado al buscar en el teléfono.
    Found(PathBuf),
}

/// La lista de recientes del inicio. Tocar uno lo abre como si se eligiera en el selector.
#[cfg(target_os = "android")]
fn connect_recents(ui: &MainWindow, app: slint::android::AndroidApp, folder: std::path::PathBuf) {
    use slint::ComponentHandle;

    let release_app = app.clone();
    recents::connect(
        ui,
        folder,
        move |ui, entry| {
            let request = opened::opening_picked(ui);
            let data = ui.global::<OpenedData>();
            match &entry.source {
                Source::Uri(source) | Source::Path(source) => {
                    data.set_source(source.as_str().into());
                }
                Source::Copy(copy) => data.set_kept_copy(copy.as_str().into()),
            }
            read_in_background(ui, app.clone(), Origin::Remembered(entry), request);
        },
        move |uri| android::release_permission(&release_app, uri),
    );
}

/// «Buscar en todo el teléfono»: tocar uno de los encontrados lo abre como uno del selector.
#[cfg(target_os = "android")]
fn connect_phone(ui: &MainWindow, app: slint::android::AndroidApp) {
    use slint::ComponentHandle;

    let ask_app = app.clone();
    phone::connect(
        ui,
        android::storage::explanation(&app),
        move |_| {
            updater::picking();
            android::storage::ask(&ask_app);
        },
        move |ui, found| {
            let request = opened::opening_picked(ui);
            let path = found.path();
            // Sin un nombre que se pueda escribir no se puede volver a él para guardar.
            if let Some(source) = path.to_str() {
                ui.global::<OpenedData>().set_source(source.into());
            }
            read_in_background(ui, app.clone(), Origin::Found(path), request);
        },
    );
}

/// Mira si hay permiso y, si lo hay, recorre el teléfono en otro hilo.
#[cfg(target_os = "android")]
fn search_phone(ui: &MainWindow, app: &slint::android::AndroidApp) {
    use slint::ComponentHandle;

    let allowed = android::storage::allowed(app);
    phone::set_allowed(ui, allowed);
    if !allowed {
        return;
    }
    let storages = android::storage::storages(app);
    let roots: Vec<PathBuf> = storages
        .iter()
        .map(|storage| storage.path.clone())
        .collect();
    let scan = phone::begin(ui, &storages);
    let ui = ui.as_weak();
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let mut files = 0;
        prodocs_core::finder::walk(&roots, &scan.cancel, |batch| {
            files += batch.len();
            let id = scan.id;
            if ui
                .upgrade_in_event_loop(move |ui| phone::add(&ui, id, batch))
                .is_err()
            {
                scan.cancel
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
        });
        if scan.cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        // Solo cuántos y cuánto: los nombres no van al registro.
        log::info!(
            "teléfono recorrido: {files} archivos en {} ms, almacenamientos {}",
            started.elapsed().as_millis(),
            roots.len()
        );
        let id = scan.id;
        if let Err(error) = ui.upgrade_in_event_loop(move |ui| phone::finished(&ui, id)) {
            log::warn!("la ventana ya no está: {error}");
        }
    });
}

/// Cómo volver a leer lo que se acaba de leer: conservando el permiso o, si no se puede, con una
/// copia.
#[cfg(target_os = "android")]
fn recent_of(
    app: &slint::android::AndroidApp,
    origin: &Origin,
    document: &Document,
) -> Option<Recent> {
    let source = match origin {
        Origin::Remembered(entry) => entry.source.clone(),
        Origin::Found(path) => Source::Path(path.to_str()?.to_owned()),
        Origin::Delivered(uri) if android::keep_permission(app, uri) => Source::Uri(uri.clone()),
        Origin::Delivered(_) => Source::Copy(keep_copy(app, &document.name, &document.bytes)?),
    };
    Some(Recent {
        source,
        name: document.name.clone(),
        size: document.bytes.len() as u64,
    })
}

#[cfg(target_os = "android")]
fn keep_copy(app: &slint::android::AndroidApp, name: &str, bytes: &[u8]) -> Option<String> {
    if bytes.len() > MAX_COPY {
        log::info!("demasiado grande para guardar una copia en recientes");
        return None;
    }
    let folder = app.internal_data_path()?;
    recents::store_copy(&folder, name, bytes)
        .inspect_err(|error| log::warn!("no se puede guardar la copia: {:?}", error.kind()))
        .ok()
}

/// Apunta en recientes el archivo que está en pantalla.
#[cfg(target_os = "android")]
fn note(ui: &MainWindow, entry: &Recent) {
    use slint::ComponentHandle;

    if let Source::Copy(copy) = &entry.source {
        ui.global::<OpenedData>()
            .set_kept_copy(copy.as_str().into());
    }
    recents::remember(ui, entry);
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
        updater::picking();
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
        let data = ui.global::<OpenedData>();
        let uri = data.get_source().to_string();
        let name = data.get_title().to_string();
        let old_copy = data.get_kept_copy().to_string();
        let (app, weak) = (app.clone(), weak.clone());
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let result = job.write(|content| {
                if is_path(&uri) {
                    prodocs_core::local::write(Path::new(&uri), content)
                } else {
                    android::write_document(&app, &uri, content)
                }
            });
            match &result {
                Ok(()) => log::info!(
                    "archivo guardado: {} bytes en {} ms",
                    job.snapshot.bytes.len(),
                    started.elapsed().as_millis()
                ),
                Err(error) => log::warn!("no se puede guardar el archivo: {:?}", error.kind()),
            }
            // Lo que enseña la lista tiene que ser lo que se acaba de guardar.
            let entry = result.is_ok().then(|| {
                let source = if is_path(&uri) {
                    Some(Source::Path(uri.clone()))
                } else if old_copy.is_empty() {
                    android::keep_permission(&app, &uri).then(|| Source::Uri(uri.clone()))
                } else {
                    keep_copy(&app, &name, &job.snapshot.bytes).map(Source::Copy)
                };
                source.map(|source| Recent {
                    source,
                    name,
                    size: job.snapshot.bytes.len() as u64,
                })
            });
            let told = weak.upgrade_in_event_loop(move |ui| {
                viewer::saved(&ui, job, result);
                if let Some(Some(entry)) = entry {
                    let old = Source::Copy(old_copy);
                    if matches!(&old, Source::Copy(copy) if !copy.is_empty()) && old != entry.source
                    {
                        recents::forget(&ui, &old);
                    }
                    note(&ui, &entry);
                }
            });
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
    read_in_background(ui, app.clone(), Origin::Delivered(incoming.uri), request);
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
        let entry = (written.is_ok() && android::keep_permission(&app, &uri)).then(|| Recent {
            source: Source::Uri(uri.clone()),
            name: android::name_of(&app, &uri),
            size: job.snapshot.bytes.len() as u64,
        });
        let result = written.map(|()| viewer::Copied {
            name: android::name_of(&app, &uri),
            source: uri,
        });
        let told = weak.upgrade_in_event_loop(move |ui| {
            viewer::copied(&ui, job, result);
            if let Some(entry) = entry {
                ui.global::<OpenedData>().set_kept_copy("".into());
                note(&ui, &entry);
            }
        });
        if let Err(error) = told {
            log::warn!("la ventana ya no está: {error}");
        }
    });
}

/// La copia propia `copy`, con el nombre que tenía el archivo.
#[cfg(target_os = "android")]
fn read_copy(
    app: &slint::android::AndroidApp,
    copy: &str,
    name: &str,
) -> std::io::Result<Document> {
    let folder = app
        .internal_data_path()
        .ok_or_else(|| std::io::Error::other("la app no tiene carpeta propia"))?;
    let file = std::fs::File::open(recents::copy_path(&folder, copy))?;
    Document::read(name.to_owned(), file, &folder)
}

/// El archivo del teléfono que está en `path`.
#[cfg(target_os = "android")]
fn read_path(app: &slint::android::AndroidApp, path: &Path) -> std::io::Result<Document> {
    let folder = app
        .internal_data_path()
        .ok_or_else(|| std::io::Error::other("la app no tiene carpeta propia"))?;
    // La carpeta de datos se crea la primera vez que se pide desde Java.
    std::fs::create_dir_all(&folder)?;
    prodocs_core::local::read(path, &folder)
}

/// Lee el archivo sin parar la interfaz y lo muestra cuando está.
#[cfg(target_os = "android")]
fn read_in_background(
    ui: &MainWindow,
    app: slint::android::AndroidApp,
    origin: Origin,
    request: i32,
) {
    use slint::ComponentHandle;

    let width = viewer::width(ui);
    let ui = ui.as_weak();
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let uri = match &origin {
            Origin::Delivered(uri)
            | Origin::Remembered(Recent {
                source: Source::Uri(uri),
                ..
            }) => Some(uri.as_str()),
            Origin::Remembered(_) | Origin::Found(_) => None,
        };
        let path = match &origin {
            Origin::Found(path) => Some(path.as_path()),
            Origin::Remembered(Recent {
                source: Source::Path(path),
                ..
            }) => Some(Path::new(path)),
            _ => None,
        };
        let result = match (&origin, uri, path) {
            (_, Some(uri), _) => android::read_document(&app, uri),
            (_, _, Some(path)) => read_path(&app, path),
            (
                Origin::Remembered(Recent {
                    source: Source::Copy(copy),
                    name,
                    ..
                }),
                None,
                None,
            ) => read_copy(&app, copy, name),
            _ => Err(std::io::ErrorKind::NotFound.into()),
        };
        // En una copia no se guarda: el original está donde estaba.
        // Sin haberlo podido leer no hay por qué pedirle nada más a quien lo guarda.
        let writable = result.is_ok()
            && (uri.is_some_and(|uri| android::can_write(&app, uri))
                || path.is_some_and(|path| {
                    path.to_str().is_some() && prodocs_core::local::can_write(path)
                }));
        // Ni el nombre ni la dirección van al registro: pueden ser de una persona.
        match &result {
            Ok(document) => log::info!(
                "archivo leído: {} bytes en {} ms, tipo {}",
                document.bytes.len(),
                started.elapsed().as_millis(),
                document.mime.as_deref().unwrap_or("sin declarar")
            ),
            Err(error) => log::warn!("no se puede abrir el archivo: {:?}", error.kind()),
        }
        // Antes de que el documento se convierta en lo que se ve.
        let recent = result
            .as_ref()
            .ok()
            .and_then(|document| recent_of(&app, &origin, document));
        // Mirar qué es y partirlo en filas también va fuera de la interfaz.
        let result = result.map(|document| {
            use prodocs_core::content::{Content, prepare};

            let started = std::time::Instant::now();
            let mut content = prepare(document, width);
            match &mut content {
                Content::Pdf(file) => {
                    log::info!(
                        "PDF preparado: {} páginas en {} ms",
                        file.page_count(),
                        started.elapsed().as_millis()
                    );
                }
                Content::Rich(file) => {
                    log::info!(
                        "documento preparado: {} piezas en {} ms",
                        file.doc().len(),
                        started.elapsed().as_millis()
                    );
                }
                Content::Archive(found) => {
                    log::info!(
                        "ZIP preparado: {} entradas en {} ms",
                        found.entries().len(),
                        started.elapsed().as_millis()
                    );
                }
                Content::Rows(view) => {
                    if writable {
                        view.allow_saving();
                    }
                    if let Some(picture) = view.picture() {
                        log::info!(
                            "imagen preparada: {} x {}, a la vista {} x {}, en {} ms",
                            picture.width,
                            picture.height,
                            picture.shown_width,
                            picture.shown_height,
                            started.elapsed().as_millis()
                        );
                    } else {
                        match view.formatted() {
                            Some(doc) => log::info!(
                                "Markdown preparado: {} piezas y {} filas en {} ms",
                                doc.len(),
                                view.rows(),
                                started.elapsed().as_millis()
                            ),
                            None => log::info!(
                                "vista preparada: {} filas en {} ms",
                                view.rows(),
                                started.elapsed().as_millis()
                            ),
                        }
                    }
                }
                Content::Book(book) => {
                    if writable {
                        book.allow_saving();
                    }
                    if book.is_table() {
                        log::info!("tabla preparada en {} ms", started.elapsed().as_millis());
                    } else {
                        log::info!(
                            "libro preparado: {} hojas en {} ms",
                            book.tabs().count(),
                            started.elapsed().as_millis()
                        );
                    }
                }
            }
            content
        });
        let shown = ui.upgrade_in_event_loop(move |ui| {
            let current = opened::is_current(&ui, request);
            opened::show_view_if_current(&ui, request, result);
            if let Some(entry) = recent.filter(|_| current) {
                note(&ui, &entry);
            }
        });
        if let Err(error) = shown {
            log::warn!("la ventana ya no está: {error}");
        }
    });
}

//! La app **nunca se actualiza sola**. Al abrirla solo pregunta por la última versión publicada: si
//! es mayor, el inicio tiene el botón «Actualizar». Al tocarlo se descarga y se instala en cuanto
//! no se puede perder nada. Qué hacer lo decide `prodocs_core::update`.
//!
//! Solo se dice algo a quien toca el botón: sin red al abrirla, la app funciona igual y el motivo
//! queda en el registro.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use prodocs_core::update::{
    Counted, Download, Front, LATEST_URL, Release, Situation, Tap, Updater, Version, read_release,
};
use slint::ComponentHandle;
use slint::android::android_activity::AndroidApp;

use crate::android::update::{self as system, Context};
use crate::{MainWindow, OpenedData, UpdateData, ViewerData};

/// Lo que contesta GitHub cabe de sobra.
const REPLY_LIMIT: u64 = 1_000_000;

struct State {
    /// Ya se ha preguntado en este proceso.
    checked: bool,
    /// Qué actividad manda y si está a la vista.
    front: Front,
    /// Hay un selector de archivos delante.
    picking: bool,
    /// La ventana de la actividad que manda, para contarle lo que pasa en otro hilo.
    window: Option<(u64, slint::Weak<MainWindow>, AndroidApp)>,
    updater: Updater,
    /// Cuánto va de la descarga o de la entrega, de 0 a 100; -1 mientras instala Android.
    percent: i32,
}

static STATE: Mutex<State> = Mutex::new(State {
    checked: false,
    front: Front::new(),
    picking: false,
    window: None,
    updater: Updater::new(),
    percent: 0,
});

fn state() -> MutexGuard<'static, State> {
    STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn current() -> Option<Version> {
    Version::parse(env!("CARGO_PKG_VERSION"))
}

fn folder(app: &AndroidApp) -> Option<PathBuf> {
    Some(app.internal_data_path()?.join("actualizacion"))
}

/// Hay una actividad nueva. Devuelve el número con el que se presenta después.
pub fn new_activity() -> u64 {
    state().front.created()
}

/// La actividad `activity` pasa a la vista o deja de estarlo. `false` si ya hay otra por delante.
pub fn foreground(activity: u64, visible: bool) -> bool {
    let mut state = state();
    let leads = state.front.changed(activity, visible);
    if leads && visible {
        state.picking = false;
    }
    leads
}

/// Se ha pedido el selector de archivos: hasta volver, no se instala.
pub fn picking() {
    state().picking = true;
}

/// Lo que se cuenta mientras se actualiza.
enum Notice {
    Downloading,
    /// Entregando al instalador o, sin porcentaje, instalando Android.
    Installing,
    DownloadFailed,
    InstallFailed,
}

fn say(ui: &MainWindow, notice: Notice) {
    let (version, percent) = {
        let state = state();
        (state.updater.offered(), state.percent)
    };
    let version = version.map(|version| version.to_string());
    let version = version.unwrap_or_default();
    let failed = "No se ha podido actualizar".to_owned();
    // Android no siempre deja que se abra sola: no se promete.
    let reopen = "La app se cerrará un momento. Si no vuelve a abrirse sola, ábrela para ver las \
                  novedades.";
    let (title, detail, working) = match notice {
        Notice::Downloading => (
            format!("Descargando la versión {version}"),
            "Se instalará en cuanto termine. La app se cerrará un momento. Si no vuelve a \
             abrirse sola, ábrela para ver las novedades.",
            true,
        ),
        Notice::Installing if percent >= 0 => {
            (format!("Preparando la versión {version}"), reopen, true)
        }
        Notice::Installing => (format!("Instalando la versión {version}"), reopen, true),
        Notice::DownloadFailed => (
            failed,
            "No se ha podido descargar. Revisa la conexión a Internet y vuelve a tocar \
             «Actualizar».",
            false,
        ),
        Notice::InstallFailed => (
            failed,
            "Android no ha instalado la versión nueva. Toca «Actualizar» para intentarlo otra vez.",
            false,
        ),
    };
    let data = ui.global::<UpdateData>();
    data.set_percent(percent);
    data.set_working(working);
    data.set_title(title.into());
    data.set_detail(detail.into());
}

/// Apunta cuánto va y lo pone en la barra, sin abrir el aviso si se cerró. Desde cualquier hilo.
fn advance(percent: u8) {
    state().percent = i32::from(percent);
    tell(|_, ui, _| {
        let percent = state().percent;
        ui.global::<UpdateData>().set_percent(percent);
    });
}

/// Ejecuta `action` en la interfaz de la actividad que manda, desde cualquier hilo.
fn tell(action: impl FnOnce(u64, &MainWindow, &AndroidApp) + Send + 'static) {
    let Some((activity, window, app)) = state().window.clone() else {
        return;
    };
    let told = window.upgrade_in_event_loop(move |ui| action(activity, &ui, &app));
    if let Err(error) = told {
        log::info!("la ventana ya no está: {error}");
    }
}

fn show_button(ui: &MainWindow) {
    let available = state().updater.offered().is_some();
    ui.global::<UpdateData>().set_available(available);
}

/// Cada vez que la app pasa a la vista. Pregunta si hay una versión nueva, una vez por proceso y
/// sin parar la interfaz.
pub fn check(activity: u64, ui: &MainWindow, app: &AndroidApp) {
    let first = {
        let mut state = state();
        state.window = Some((activity, ui.as_weak(), app.clone()));
        !std::mem::replace(&mut state.checked, true)
    };
    show_button(ui);
    if first {
        look(app);
    }
}

/// Solo pregunta: con una versión mayor sale el botón. No descarga ni instala nada.
fn look(app: &AndroidApp) {
    let (Some(folder), Ok(context)) = (folder(app), system::context(app)) else {
        log::warn!("no se puede buscar la versión nueva");
        return;
    };
    std::thread::spawn(move || {
        // Lo que quedó a medias otra vez.
        context.abandon_sessions();
        match latest(&context) {
            Ok(release) => {
                // Lo descargado de otra versión ya no hace falta.
                let newer = current().is_some_and(|current| release.version > current);
                delete_downloads(
                    &folder,
                    newer.then(|| apk_path(&folder, &release)).as_deref(),
                );
                note(&release);
                tell(|_, ui, _| show_button(ui));
            }
            Err(error) => log::info!("no se puede buscar la versión nueva: {error}"),
        }
    });
}

/// Lo último publicado.
fn latest(context: &Context) -> io::Result<Release> {
    let mut reply = Vec::new();
    context.fetch(LATEST_URL, REPLY_LIMIT, &mut reply)?;
    read_release(&String::from_utf8_lossy(&reply))
        .ok_or_else(|| io::Error::other("la última versión publicada no se entiende"))
}

/// Apunta lo publicado. `true` si es mayor que la instalada.
fn note(release: &Release) -> bool {
    let Some(current) = current() else {
        return false;
    };
    let mut state = state();
    state.updater.latest(current, release.version);
    state.updater.offered().is_some()
}

/// Solo tiene ese nombre lo que ya se ha comprobado.
fn apk_path(folder: &Path, release: &Release) -> PathBuf {
    folder.join(format!("{}.apk", release.sha256))
}

/// Se ha tocado «Actualizar»: se descarga y se instala.
pub fn update_now(activity: u64, ui: &MainWindow, app: &AndroidApp) {
    // Antes del `match`: dentro se vuelve a pedir el estado.
    let tap = state().updater.tap();
    match tap {
        Tap::Nothing => {}
        Tap::Download => {
            start_download(app);
            say(ui, Notice::Downloading);
        }
        Tap::Downloading => say(ui, Notice::Downloading),
        Tap::Installing => say(ui, Notice::Installing),
        Tap::Install { abandon } => {
            if abandon && let Ok(context) = system::context(app) {
                context.abandon_sessions();
            }
            evaluate(activity, ui, app);
        }
    }
}

fn start_download(app: &AndroidApp) {
    state().percent = 0;
    let (Some(folder), Ok(context)) = (folder(app), system::context(app)) else {
        log::warn!("no se puede preparar la actualización");
        state().updater.download_failed();
        return;
    };
    std::thread::spawn(move || match download(&context, &folder) {
        Ok(Some(download)) => {
            log::info!("versión {} descargada", download.version);
            state().updater.downloaded(download);
            tell(evaluate);
        }
        // La han retirado desde que salió el botón.
        Ok(None) => {
            state().updater.download_failed();
            tell(|_, ui, _| {
                ui.global::<UpdateData>().invoke_close();
                show_button(ui);
            });
        }
        Err(error) => {
            log::info!("no se puede descargar la versión nueva: {error}");
            if state().updater.download_failed() {
                tell(|_, ui, _| say(ui, Notice::DownloadFailed));
            }
        }
    });
}

/// La versión nueva, descargada y con la huella publicada. `None` si ya no hay ninguna.
fn download(context: &Context, folder: &Path) -> io::Result<Option<Download>> {
    let release = latest(context)?;
    if !note(&release) {
        return Ok(None);
    }
    let apk = apk_path(folder, &release);
    delete_downloads(folder, Some(&apk));
    // Si ya se descargó y no llegó a instalarse, no se vuelve a bajar.
    if fs::metadata(&apk).map(|data| data.len()).ok() != Some(release.size) {
        fetch_apk(context, &release, &apk)?;
    }
    Ok(Some(Download {
        version: release.version,
        apk,
    }))
}

fn fetch_apk(context: &Context, release: &Release, apk: &Path) -> io::Result<()> {
    if let Some(parent) = apk.parent() {
        fs::create_dir_all(parent)?;
    }
    let part = apk.with_extension("part");
    let mut file = Counted::new(File::create(&part)?, release.size, advance);
    let (size, hash) = context.fetch(&release.url, release.size, &mut file)?;
    drop(file);
    if !release.matches(size, &hash) {
        fs::remove_file(&part)?;
        return Err(io::Error::other("lo descargado no es lo publicado"));
    }
    fs::rename(&part, apk)
}

/// Borra lo descargado que ya no hace falta.
fn delete_downloads(folder: &Path, keep: Option<&Path>) {
    let Ok(files) = fs::read_dir(folder) else {
        return;
    };
    for path in files.flatten().map(|file| file.path()) {
        let download = path.extension().is_some_and(|e| e == "apk" || e == "part");
        if download
            && Some(path.as_path()) != keep
            && let Err(error) = fs::remove_file(&path)
        {
            log::warn!("no se puede borrar una descarga: {:?}", error.kind());
        }
    }
}

/// Instalar cierra la app: solo sin nada abierto, abriéndose, eligiéndose ni guardándose.
fn idle(ui: &MainWindow, picking: bool) -> bool {
    let viewer = ui.global::<ViewerData>();
    !picking
        && !ui.global::<OpenedData>().get_open()
        && !viewer.get_saving()
        && !viewer.get_unsaved()
}

/// Instala la versión descargada, si se ha pedido y ya se puede. `activity` es la de `ui`: lo que
/// diga una que ya no manda no cuenta.
pub fn evaluate(activity: u64, ui: &MainWindow, app: &AndroidApp) {
    let Some(current) = current() else { return };
    let mut state = state();
    if !state.front.leads(activity) || !state.updater.pending() {
        return;
    }
    let Ok(context) = system::context(app) else {
        return;
    };
    let now = Situation {
        silent_allowed: context.can_install_silently(),
        foreground: state.front.visible(),
        idle: idle(ui, state.picking),
    };
    let Some(download) = state.updater.next(current, now) else {
        return;
    };
    state.percent = 0;
    drop(state);
    log::info!("se instala la versión {}", download.version);
    if now.foreground {
        say(ui, Notice::Installing);
    }
    std::thread::spawn(move || install(&context, download));
}

/// Entrega la versión al instalador.
fn install(context: &Context, download: Download) {
    let installed = File::open(&download.apk).and_then(|apk| {
        let length = apk.metadata()?.len();
        let mut apk = Counted::new(apk, length, advance);
        context.install(&mut apk, length, |id| {
            // Antes de entregarla: el aviso puede llegar enseguida.
            state().updater.sent(id, download.clone());
        })
    });
    if let Err(error) = installed {
        log::warn!("no se puede instalar: {error}");
        state().updater.install_failed(download);
        tell(|_, ui, _| say(ui, Notice::InstallFailed));
        return;
    }
    let mut state = state();
    state.updater.handed_over();
    // Ahora instala Android, y de eso no se sabe cuánto queda.
    state.percent = -1;
    drop(state);
    tell(|_, ui, _| {
        let data = ui.global::<UpdateData>();
        if data.get_working() && !data.get_title().is_empty() {
            say(ui, Notice::Installing);
        }
    });
}

/// Atiende lo que diga el instalador sobre lo que se ha pedido.
pub fn handle_status(ui: &MainWindow, app: &AndroidApp) {
    let Some(status) = system::take_status(app) else {
        return;
    };
    let mut state = state();
    // Cualquier app puede mandar un *intent*: solo vale el de la sesión pedida aquí.
    if !state.updater.expects(status.session) {
        log::info!("aviso de una instalación que no se ha pedido ahora");
        return;
    }
    // Lo que se estaba diciendo ya no vale: ahora habla Android.
    ui.global::<UpdateData>().invoke_close();
    match status.status {
        system::PENDING_USER_ACTION => {
            let now = state.front.visible() && idle(ui, state.picking);
            match status.confirm {
                Some(confirm) if now => {
                    state.percent = -1;
                    drop(state);
                    // Detrás de la pregunta de Android, la barra: es lo que se verá si se acepta.
                    say(ui, Notice::Installing);
                    system::show_confirmation(app, confirm);
                }
                _ => {
                    // Ha abierto algo mientras tanto: otra vez será.
                    state.updater.postpone();
                    drop(state);
                    if let Ok(context) = system::context(app) {
                        context.abandon_sessions();
                    }
                }
            }
        }
        system::SUCCESS => log::info!("versión instalada"),
        code => {
            log::info!("no se ha instalado: estado {code} {}", status.message);
            state.updater.not_installed();
            drop(state);
            // Cancelar es cosa suya: no hay nada que contarle.
            if code != system::ABORTED {
                say(ui, Notice::InstallFailed);
            }
        }
    }
}

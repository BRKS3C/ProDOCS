//! La app se actualiza sola: al abrirla pregunta por la última versión publicada, descarga la
//! nueva y la instala cuando no se puede perder nada. Qué hacer lo decide `prodocs_core::update`.
//!
//! Nada de esto se ve: sin red o si algo falla, la app funciona igual y el motivo queda en el
//! registro.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use prodocs_core::update::{
    Front, History, LATEST_URL, Release, Situation, Step, Version, next_step, read_release,
};
use slint::ComponentHandle;
use slint::android::android_activity::AndroidApp;

use crate::android::update::{self as system, Context};
use crate::{MainWindow, OpenedData, ViewerData};

/// Lo que contesta GitHub cabe de sobra.
const REPLY_LIMIT: u64 = 1_000_000;

/// Una versión descargada y comprobada.
struct Ready {
    version: Version,
    apk: PathBuf,
}

struct State {
    /// Ya se ha preguntado en este proceso.
    checked: bool,
    /// Qué actividad manda y si está a la vista.
    front: Front,
    /// Hay un selector de archivos delante.
    picking: bool,
    ready: Option<Ready>,
    /// La instalación pedida en este proceso con confirmación: solo se atienden sus avisos.
    session: Option<(i32, Ready)>,
}

static STATE: Mutex<State> = Mutex::new(State {
    checked: false,
    front: Front::new(),
    picking: false,
    ready: None,
    session: None,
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

fn history(folder: &Path) -> History {
    fs::read_to_string(folder.join("historia.json"))
        .map(|text| History::from_json(&text))
        .unwrap_or_default()
}

fn remember(folder: &Path, history: &History) {
    let saved = fs::create_dir_all(folder)
        .and_then(|()| fs::write(folder.join("historia.json"), history.to_json()));
    if let Err(error) = saved {
        log::warn!(
            "no se puede guardar lo de la actualización: {:?}",
            error.kind()
        );
    }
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

/// Busca una versión nueva, una vez por proceso y sin parar la interfaz.
pub fn check(activity: u64, ui: &MainWindow, app: &AndroidApp) {
    if std::mem::replace(&mut state().checked, true) {
        return;
    }
    let (Some(folder), Ok(context)) = (folder(app), system::context(app)) else {
        log::warn!("no se puede preparar la actualización");
        return;
    };
    let (weak, app) = (ui.as_weak(), app.clone());
    std::thread::spawn(move || match download(&context, &folder) {
        Ok(Some(ready)) => {
            log::info!("versión {} descargada", ready.version);
            state().ready = Some(ready);
            let told = weak.upgrade_in_event_loop(move |ui| evaluate(activity, &ui, &app));
            if let Err(error) = told {
                log::info!("la ventana ya no está: {error}");
            }
        }
        Ok(None) => log::info!("no hay versión nueva que instalar"),
        Err(error) => log::info!("no se puede buscar o descargar la versión nueva: {error}"),
    });
}

/// La versión nueva, descargada y con la huella publicada. `None` si no hay ninguna que instalar.
fn download(context: &Context, folder: &Path) -> io::Result<Option<Ready>> {
    // Lo que quedó a medias otra vez: se vuelve a empezar.
    context.abandon_sessions();
    let mut reply = Vec::new();
    context.fetch(LATEST_URL, REPLY_LIMIT, &mut reply)?;
    let release = read_release(&String::from_utf8_lossy(&reply))
        .ok_or_else(|| io::Error::other("la última versión publicada no se entiende"))?;
    let newer = current().is_some_and(|current| release.version > current);
    let wanted = newer && history(folder).declined != Some(release.version);
    let apk = folder.join(format!("{}.apk", release.sha256));
    delete_downloads(folder, wanted.then_some(apk.as_path()));
    if !wanted {
        return Ok(None);
    }
    // Solo tiene ese nombre lo que ya se ha comprobado.
    if fs::metadata(&apk).map(|data| data.len()).ok() != Some(release.size) {
        fetch_apk(context, &release, &apk)?;
    }
    Ok(Some(Ready {
        version: release.version,
        apk,
    }))
}

fn fetch_apk(context: &Context, release: &Release, apk: &Path) -> io::Result<()> {
    if let Some(parent) = apk.parent() {
        fs::create_dir_all(parent)?;
    }
    let part = apk.with_extension("part");
    let mut file = File::create(&part)?;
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

/// Instala la versión descargada, si la hay y ya se puede. `activity` es la de `ui`: lo que diga
/// una que ya no manda no cuenta.
pub fn evaluate(activity: u64, ui: &MainWindow, app: &AndroidApp) {
    let (Some(folder), Some(current)) = (folder(app), current()) else {
        return;
    };
    let mut state = state();
    if !state.front.leads(activity) {
        return;
    }
    let Some(version) = state.ready.as_ref().map(|ready| ready.version) else {
        return;
    };
    let Ok(context) = system::context(app) else {
        return;
    };
    let mut history = history(&folder);
    let now = Situation {
        silent_allowed: context.can_install_silently(),
        foreground: state.front.visible(),
        idle: idle(ui, state.picking),
    };
    let ask = match next_step(current, version, &history, now) {
        Step::Wait => return,
        Step::Nothing => {
            state.ready = None;
            return;
        }
        Step::InstallSilently => false,
        Step::AskToInstall => true,
    };
    let Some(ready) = state.ready.take() else {
        return;
    };
    drop(state);
    // Se apunta antes: instalar cierra la app.
    if ask {
        history.asked = Some(version);
    } else {
        history.silent = Some(version);
    }
    remember(&folder, &history);
    log::info!(
        "se instala la versión {version}{}",
        if ask { " con confirmación" } else { "" }
    );
    std::thread::spawn(move || install(&context, ready, ask));
}

fn install(context: &Context, ready: Ready, ask: bool) {
    let installed = File::open(&ready.apk).and_then(|mut apk| {
        let length = apk.metadata()?.len();
        context.install(&mut apk, length, ask, |session| {
            // Antes de entregarla: el aviso puede llegar enseguida.
            if ask {
                state().session = Some((
                    session,
                    Ready {
                        version: ready.version,
                        apk: ready.apk.clone(),
                    },
                ));
            }
        })
    });
    if let Err(error) = installed {
        log::warn!("no se puede instalar: {error}");
    }
}

/// Atiende lo que diga el instalador sobre lo que se ha pedido.
pub fn handle_status(ui: &MainWindow, app: &AndroidApp) {
    let Some(status) = system::take_status(app) else {
        return;
    };
    let Some(folder) = folder(app) else { return };
    let mut state = state();
    // Cualquier app puede mandar un *intent*: solo vale el de la sesión pedida aquí.
    if state.session.as_ref().map(|(id, _)| *id) != Some(status.session) {
        log::info!("aviso de una instalación que no se ha pedido ahora");
        return;
    }
    let mut history = history(&folder);
    match status.status {
        system::PENDING_USER_ACTION => {
            let now = state.front.visible() && idle(ui, state.picking);
            match status.confirm {
                Some(confirm) if now => system::show_confirmation(app, confirm),
                _ => {
                    // Ha abierto algo mientras tanto: otra vez será.
                    if let Some((_, ready)) = state.session.take() {
                        state.ready = Some(ready);
                    }
                    history.asked = None;
                    remember(&folder, &history);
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
            if let Some((_, ready)) = state.session.take()
                && (code == system::ABORTED || system::HOPELESS.contains(&code))
            {
                history.declined = Some(ready.version);
                remember(&folder, &history);
            }
        }
    }
}

//! La app se actualiza sola: al abrirla pregunta por la última versión publicada, descarga la
//! nueva y la instala cuando no se puede perder nada. Qué hacer lo decide `prodocs_core::update`.
//!
//! Si hay una versión nueva, el inicio tiene además el botón «Actualizar», que la instala ya.
//! Solo se dice algo a quien lo toca: sin red o si algo falla por su cuenta, la app funciona igual
//! y el motivo queda en el registro.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use prodocs_core::update::{
    Counted, Front, History, LATEST_URL, Release, Situation, Step, Version, next_step,
    read_release, reopens, requested_step,
};
use slint::ComponentHandle;
use slint::android::android_activity::AndroidApp;

use crate::android::update::{self as system, Context};
use crate::{MainWindow, OpenedData, UpdateData, ViewerData};

/// Lo que contesta GitHub cabe de sobra.
const REPLY_LIMIT: u64 = 1_000_000;

/// Una versión descargada y comprobada.
struct Ready {
    version: Version,
    apk: PathBuf,
}

impl Ready {
    fn copy(&self) -> Ready {
        Ready {
            version: self.version,
            apk: self.apk.clone(),
        }
    }
}

struct State {
    /// Ya se ha preguntado en este proceso.
    checked: bool,
    /// Qué actividad manda y si está a la vista.
    front: Front,
    /// Hay un selector de archivos delante.
    picking: bool,
    /// La ventana de la actividad que manda, para contarle lo que pasa en otro hilo.
    window: Option<(u64, slint::Weak<MainWindow>, AndroidApp)>,
    /// La versión publicada, si es mayor que la instalada: con ella sale el botón.
    found: Option<Version>,
    /// Se ha tocado «Actualizar» y aún no se ha entregado al instalador.
    requested: bool,
    downloading: bool,
    /// Se está entregando al instalador.
    installing: bool,
    /// Cuánto va de la descarga o de la entrega, de 0 a 100; -1 mientras instala Android.
    percent: i32,
    ready: Option<Ready>,
    session: Option<Session>,
}

/// Una instalación pedida en este proceso que puede contestar: solo se atienden sus avisos.
struct Session {
    id: i32,
    ready: Ready,
    /// La pidió el botón: si falla, se dice.
    requested: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    checked: false,
    front: Front::new(),
    picking: false,
    window: None,
    found: None,
    requested: false,
    downloading: false,
    installing: false,
    percent: 0,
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
        (state.found, state.percent)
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
    let available = state().found.is_some();
    ui.global::<UpdateData>().set_available(available);
}

/// Cada vez que la app pasa a la vista. Busca una versión nueva, una vez por proceso y sin parar
/// la interfaz.
pub fn check(activity: u64, ui: &MainWindow, app: &AndroidApp) {
    let first = {
        let mut state = state();
        state.window = Some((activity, ui.as_weak(), app.clone()));
        !std::mem::replace(&mut state.checked, true)
    };
    show_button(ui);
    if first {
        start_download(app);
    }
}

/// Se ha tocado «Actualizar»: se instala ya, o en cuanto esté descargada.
pub fn update_now(activity: u64, ui: &MainWindow, app: &AndroidApp) {
    let mut state = state();
    if state.found.is_none() {
        return;
    }
    state.requested = true;
    if state.installing {
        drop(state);
        say(ui, Notice::Installing);
        return;
    }
    // Una confirmación que se quedó a medias: se vuelve a pedir.
    let unfinished = state.session.take();
    let again = unfinished.is_some();
    if let Some(session) = unfinished {
        state.ready = Some(session.ready);
    }
    let ready = state.ready.is_some();
    drop(state);
    if again && let Ok(context) = system::context(app) {
        context.abandon_sessions();
    }
    if ready {
        evaluate(activity, ui, app);
    } else {
        // Rechazada antes, sin descargar o descargándose.
        start_download(app);
        say(ui, Notice::Downloading);
    }
}

fn start_download(app: &AndroidApp) {
    let (Some(folder), Ok(context)) = (folder(app), system::context(app)) else {
        log::warn!("no se puede preparar la actualización");
        return;
    };
    {
        let mut state = state();
        if std::mem::replace(&mut state.downloading, true) {
            return;
        }
        state.percent = 0;
    }
    std::thread::spawn(move || {
        loop {
            let result = download(&context, &folder);
            let mut state = state();
            match result {
                Ok(Some(ready)) => {
                    log::info!("versión {} descargada", ready.version);
                    state.ready = Some(ready);
                }
                // Se ha pedido mientras se veía que estaba rechazada: ahora sí se descarga.
                Ok(None) if state.requested && state.found.is_some() => continue,
                Ok(None) => log::info!("no hay versión nueva que instalar"),
                Err(error) => {
                    log::info!("no se puede buscar o descargar la versión nueva: {error}");
                    if std::mem::take(&mut state.requested) {
                        state.downloading = false;
                        drop(state);
                        tell(|_, ui, _| say(ui, Notice::DownloadFailed));
                        return;
                    }
                }
            }
            state.downloading = false;
            break;
        }
        tell(evaluate);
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
    let requested = {
        let mut state = state();
        state.found = newer.then_some(release.version);
        state.requested
    };
    // El botón sale ya, aunque la descarga tarde.
    tell(|_, ui, _| show_button(ui));
    // Lo rechazado no se descarga solo; si se pide, sí.
    let wanted = newer && (requested || history(folder).declined != Some(release.version));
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
    let step = if state.requested {
        requested_step(current, version, now)
    } else {
        next_step(current, version, &history, now)
    };
    let ask = match step {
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
    let requested = std::mem::take(&mut state.requested);
    state.installing = true;
    state.percent = 0;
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
        if ask { " a la vista" } else { "" }
    );
    if now.foreground {
        say(ui, Notice::Installing);
    }
    let answer = reopens(requested, now);
    std::thread::spawn(move || install(&context, ready, answer, requested));
}

/// Entrega la versión al instalador. Con `answer`, lo que conteste llega a la actividad: es como se
/// le pide a Android que vuelva a abrir la app al terminar.
fn install(context: &Context, ready: Ready, answer: bool, requested: bool) {
    let installed = File::open(&ready.apk).and_then(|apk| {
        let length = apk.metadata()?.len();
        let mut apk = Counted::new(apk, length, advance);
        context.install(&mut apk, length, answer, |id| {
            // Antes de entregarla: el aviso puede llegar enseguida.
            if answer {
                state().session = Some(Session {
                    id,
                    ready: ready.copy(),
                    requested,
                });
            }
        })
    });
    let mut state = state();
    state.installing = false;
    if let Err(error) = installed {
        log::warn!("no se puede instalar: {error}");
        state.session = None;
        state.ready = Some(ready);
        drop(state);
        if requested {
            tell(|_, ui, _| say(ui, Notice::InstallFailed));
        }
        return;
    }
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
    let Some(folder) = folder(app) else { return };
    let mut state = state();
    // Cualquier app puede mandar un *intent*: solo vale el de la sesión pedida aquí.
    if state.session.as_ref().map(|session| session.id) != Some(status.session) {
        log::info!("aviso de una instalación que no se ha pedido ahora");
        return;
    }
    let mut history = history(&folder);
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
                    if let Some(session) = state.session.take() {
                        state.ready = Some(session.ready);
                        state.requested = session.requested;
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
            let Some(session) = state.session.take() else {
                return;
            };
            drop(state);
            if code == system::ABORTED || system::HOPELESS.contains(&code) {
                history.declined = Some(session.ready.version);
                remember(&folder, &history);
            }
            // Cancelar es cosa suya: no hay nada que contarle.
            if session.requested && code != system::ABORTED {
                say(ui, Notice::InstallFailed);
            }
        }
    }
}

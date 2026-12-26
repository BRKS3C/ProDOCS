//! La app se actualiza desde las versiones publicadas, solo cuando se toca «Actualizar»: qué
//! versión hay, qué se descarga, cuánto va y cuándo se puede instalar. Lo que necesita Android (la
//! red y el instalador) está en la app.

use std::io::{self, Read, Write};
use std::path::PathBuf;

use serde_json::Value;

/// El único archivo que se instala de una versión publicada.
pub const ASSET: &str = "ProDOCS.apk";
/// De dónde se pregunta cuál es la última.
pub const LATEST_URL: &str = "https://api.github.com/repos/BRKS3C/ProDOCS/releases/latest";
/// De dónde se admite descargar.
const DOWNLOADS: &str = "https://github.com/BRKS3C/ProDOCS/releases/download/";
/// Ningún APK razonable pasa de aquí.
const MAX_SIZE: u64 = 200_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Version {
        Version {
            major,
            minor,
            patch,
        }
    }

    /// `1.2.3` o `v1.2.3`.
    pub fn parse(text: &str) -> Option<Version> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut number = || {
            let part = parts.next()?;
            // `parse` admite un «+» delante.
            part.bytes()
                .all(|byte| byte.is_ascii_digit())
                .then(|| part.parse().ok())?
        };
        let version = Version {
            major: number()?,
            minor: number()?,
            patch: number()?,
        };
        parts.next().is_none().then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Una versión publicada con su APK.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub url: String,
    pub size: u64,
    /// SHA-256 en hexadecimal y en minúsculas.
    pub sha256: String,
}

impl Release {
    /// Lo descargado es lo publicado.
    pub fn matches(&self, size: u64, sha256: &[u8]) -> bool {
        let hex: String = sha256.iter().map(|byte| format!("{byte:02x}")).collect();
        size == self.size && hex == self.sha256
    }
}

/// La versión que describe la respuesta de GitHub. `None` si no es una que se pueda instalar.
pub fn read_release(json: &str) -> Option<Release> {
    let reply: Value = serde_json::from_str(json).ok()?;
    let no = |key| reply.get(key).and_then(Value::as_bool) == Some(false);
    if !no("draft") || !no("prerelease") {
        return None;
    }
    let version = Version::parse(reply.get("tag_name")?.as_str()?)?;
    let asset = reply
        .get("assets")?
        .as_array()?
        .iter()
        .find(|asset| asset.get("name").and_then(Value::as_str) == Some(ASSET))?;
    let url = asset.get("browser_download_url")?.as_str()?;
    let size = asset.get("size")?.as_u64()?;
    let sha256 = asset
        .get("digest")?
        .as_str()?
        .strip_prefix("sha256:")?
        .to_ascii_lowercase();
    let trusted = url.starts_with(DOWNLOADS)
        && (1..=MAX_SIZE).contains(&size)
        && sha256.len() == 64
        && sha256.bytes().all(|byte| byte.is_ascii_hexdigit());
    trusted.then(|| Release {
        version,
        url: url.to_owned(),
        size,
        sha256,
    })
}

/// Cuánto va de `total`, de 0 a 100. Solo es 100 cuando está todo.
pub fn percent(done: u64, total: u64) -> u8 {
    if done >= total {
        return 100;
    }
    (u128::from(done) * 100 / u128::from(total)) as u8
}

/// Lee o escribe en `inner` contando los bytes, y cada vez que cambia el porcentaje de `total` se
/// lo dice a `report`.
pub struct Counted<T, F> {
    inner: T,
    done: u64,
    total: u64,
    told: Option<u8>,
    report: F,
}

impl<T, F: FnMut(u8)> Counted<T, F> {
    pub fn new(inner: T, total: u64, report: F) -> Self {
        Counted {
            inner,
            done: 0,
            total,
            told: None,
            report,
        }
    }

    pub fn into_inner(self) -> T {
        self.inner
    }

    fn count(&mut self, bytes: usize) {
        self.done = self.done.saturating_add(bytes as u64);
        let now = percent(self.done, self.total);
        if self.told != Some(now) {
            self.told = Some(now);
            (self.report)(now);
        }
    }
}

impl<T: Read, F: FnMut(u8)> Read for Counted<T, F> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        self.count(read);
        Ok(read)
    }
}

impl<T: Write, F: FnMut(u8)> Write for Counted<T, F> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buffer)?;
        self.count(written);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Qué actividad de la app manda. Android crea otra con cada «Abrir con» y avisa de que la
/// anterior se ha detenido *después* de que la nueva esté a la vista: ese aviso no es salir.
#[derive(Debug, Clone, Copy)]
pub struct Front {
    latest: u64,
    visible: bool,
}

impl Front {
    #[expect(clippy::new_without_default, reason = "hace falta en un `static`")]
    pub const fn new() -> Front {
        Front {
            latest: 0,
            visible: false,
        }
    }

    /// Hay una actividad nueva: desde ahora manda ella. Devuelve su número.
    pub fn created(&mut self) -> u64 {
        self.latest += 1;
        self.latest
    }

    /// `activity` es la que manda.
    pub fn leads(&self, activity: u64) -> bool {
        activity == self.latest
    }

    /// `activity` pasa a la vista o deja de estarlo. `false` si ya no manda: su aviso no cuenta.
    pub fn changed(&mut self, activity: u64, visible: bool) -> bool {
        let leads = self.leads(activity);
        if leads {
            self.visible = visible;
        }
        leads
    }

    /// La app está a la vista.
    pub fn visible(&self) -> bool {
        self.visible
    }
}

/// Cómo está la app y el teléfono.
#[derive(Debug, Clone, Copy)]
pub struct Situation {
    /// Android deja que la app se actualice sin preguntar.
    pub silent_allowed: bool,
    /// La app está a la vista.
    pub foreground: bool,
    /// No hay ningún archivo abierto, abriéndose ni eligiéndose, ni nada guardándose: instalar
    /// cierra la app y no se pierde nada.
    pub idle: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Todavía no.
    Wait,
    /// Instalar ya, sin preguntar.
    InstallSilently,
    /// Instalar y que Android pida confirmación.
    AskToInstall,
    /// Esta versión no se instala.
    Nothing,
}

/// Qué hacer con la versión `found`, que el usuario ha pedido con «Actualizar», cuando la app es la
/// `current`. Con la app a la vista se entrega al instalador y Android pregunta solo si tiene que
/// hacerlo; si se ha ido, solo se instala si no hace falta preguntar.
pub fn requested_step(current: Version, found: Version, now: Situation) -> Step {
    if found <= current {
        Step::Nothing
    } else if !now.idle {
        Step::Wait
    } else if now.foreground {
        Step::AskToInstall
    } else if now.silent_allowed {
        Step::InstallSilently
    } else {
        Step::Wait
    }
}

/// Lo descargado y comprobado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub version: Version,
    pub apk: PathBuf,
}

/// Qué hay que hacer al tocar «Actualizar».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tap {
    /// No hay versión nueva.
    Nothing,
    /// Descargarla.
    Download,
    /// Ya se está descargando: se instalará al terminar.
    Downloading,
    /// Ya está descargada: instalarla si se puede. Con `abandon`, antes hay que descartar la
    /// instalación que quedó a medias.
    Install { abandon: bool },
    /// Ya se está entregando al instalador.
    Installing,
}

/// La actualización de la app. **Nada se descarga ni se instala hasta que se toca «Actualizar»**:
/// lo publicado solo hace que salga el botón.
#[derive(Debug)]
pub struct Updater {
    /// La versión publicada, si es mayor que la instalada.
    offered: Option<Version>,
    /// Se ha tocado «Actualizar» y aún no se ha entregado al instalador.
    requested: bool,
    downloading: bool,
    installing: bool,
    ready: Option<Download>,
    /// Entregada al instalador, que contesta con este número.
    sent: Option<(i32, Download)>,
}

impl Updater {
    #[expect(clippy::new_without_default, reason = "hace falta en un `static`")]
    pub const fn new() -> Updater {
        Updater {
            offered: None,
            requested: false,
            downloading: false,
            installing: false,
            ready: None,
            sent: None,
        }
    }

    /// Lo último publicado es `latest` y la app es la `current`.
    pub fn latest(&mut self, current: Version, latest: Version) {
        self.offered = (latest > current).then_some(latest);
        self.requested &= self.offered.is_some();
    }

    /// La versión que anuncia el botón; sin ella no hay botón.
    pub fn offered(&self) -> Option<Version> {
        self.offered
    }

    /// Se ha tocado «Actualizar».
    pub fn tap(&mut self) -> Tap {
        if self.offered.is_none() {
            return Tap::Nothing;
        }
        if self.installing {
            return Tap::Installing;
        }
        self.requested = true;
        // Una confirmación que se quedó a medias: se vuelve a pedir.
        let abandon = self.sent.is_some();
        if let Some((_, download)) = self.sent.take() {
            self.ready = Some(download);
        }
        if self.ready.is_some() {
            Tap::Install { abandon }
        } else if std::mem::replace(&mut self.downloading, true) {
            Tap::Downloading
        } else {
            Tap::Download
        }
    }

    pub fn downloaded(&mut self, download: Download) {
        self.downloading = false;
        self.ready = Some(download);
    }

    /// La descarga no ha llegado. `true` si hay que decirlo, porque se había pedido.
    pub fn download_failed(&mut self) -> bool {
        self.downloading = false;
        std::mem::take(&mut self.requested)
    }

    /// Se ha pedido y está descargada: falta poder instalarla.
    pub fn pending(&self) -> bool {
        self.requested && self.ready.is_some()
    }

    /// Lo que hay que entregar ahora al instalador, si se ha pedido y ya se puede.
    pub fn next(&mut self, current: Version, now: Situation) -> Option<Download> {
        if !self.requested {
            return None;
        }
        match requested_step(current, self.ready.as_ref()?.version, now) {
            Step::Wait => None,
            Step::Nothing => {
                self.requested = false;
                self.ready = None;
                None
            }
            Step::InstallSilently | Step::AskToInstall => {
                self.requested = false;
                self.installing = true;
                self.ready.take()
            }
        }
    }

    /// El instalador va a recibir `download` y contestará con el número `session`.
    pub fn sent(&mut self, session: i32, download: Download) {
        self.sent = Some((session, download));
    }

    /// Ya está entregada: ahora habla el instalador.
    pub fn handed_over(&mut self) {
        self.installing = false;
    }

    /// No se ha podido entregar: queda para cuando se vuelva a tocar el botón.
    pub fn install_failed(&mut self, download: Download) {
        self.installing = false;
        self.sent = None;
        self.ready = Some(download);
    }

    /// Solo se atiende lo que diga el instalador sobre lo que se le ha pedido ahora.
    pub fn expects(&self, session: i32) -> bool {
        self.sent.as_ref().is_some_and(|(id, _)| *id == session)
    }

    /// Android quiere preguntar y ahora no se puede: se deja para cuando se pueda.
    pub fn postpone(&mut self) {
        if let Some((_, download)) = self.sent.take() {
            self.ready = Some(download);
            self.requested = true;
        }
    }

    /// Cancelada o fallida: no se repite sola.
    pub fn not_installed(&mut self) {
        if let Some((_, download)) = self.sent.take() {
            self.ready = Some(download);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn versions_are_compared_by_their_numbers_not_as_text() {
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert!(v("0.2.1") > v("0.2.0"));
        assert_eq!(v("v0.2.0"), v("0.2.0"));
        assert_eq!(v("v1.2.3").to_string(), "1.2.3");
    }

    #[test]
    fn what_is_not_a_version_is_not_read_as_one() {
        for text in [
            "",
            "v",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1..3",
            "-1.0.0",
            "1.0.0-beta",
            " 1.0.0",
        ] {
            assert_eq!(Version::parse(text), None, "«{text}»");
        }
    }

    const HASH: &str = "42896cdee89d6d3498329c3d84e1955073f0017a816b7d6ee85119e68e1240d0";

    /// Lo que contesta GitHub, con solo lo que importa y algo de lo que sobra.
    fn reply(tag: &str, draft: bool, pre: bool, name: &str, url: &str, digest: &str) -> String {
        format!(
            r#"{{"tag_name":"{tag}","draft":{draft},"prerelease":{pre},"body":"notas",
            "assets":[
              {{"name":"THIRD_PARTY_NOTICES.md","size":10,"digest":"sha256:{HASH}",
                "browser_download_url":"https://github.com/BRKS3C/ProDOCS/releases/download/{tag}/THIRD_PARTY_NOTICES.md"}},
              {{"name":"{name}","size":14004958,"digest":"{digest}","browser_download_url":"{url}"}}
            ]}}"#
        )
    }

    const URL: &str = "https://github.com/BRKS3C/ProDOCS/releases/download/v0.3.0/ProDOCS.apk";

    fn good() -> String {
        reply(
            "v0.3.0",
            false,
            false,
            ASSET,
            URL,
            &format!("sha256:{HASH}"),
        )
    }

    #[test]
    fn the_apk_of_the_latest_release_is_read() {
        assert_eq!(
            read_release(&good()),
            Some(Release {
                version: v("0.3.0"),
                url: URL.into(),
                size: 14_004_958,
                sha256: HASH.into(),
            })
        );
    }

    #[test]
    fn a_release_that_cannot_be_trusted_or_installed_is_ignored() {
        let digest = format!("sha256:{HASH}");
        for (why, text) in [
            (
                "borrador",
                reply("v0.3.0", true, false, ASSET, URL, &digest),
            ),
            ("previa", reply("v0.3.0", false, true, ASSET, URL, &digest)),
            (
                "etiqueta",
                reply("latest", false, false, ASSET, URL, &digest),
            ),
            (
                "sin APK",
                reply("v0.3.0", false, false, "otro.apk", URL, &digest),
            ),
            (
                "de otro sitio",
                reply(
                    "v0.3.0",
                    false,
                    false,
                    ASSET,
                    "https://example.com/ProDOCS.apk",
                    &digest,
                ),
            ),
            (
                "sin cifrar",
                reply(
                    "v0.3.0",
                    false,
                    false,
                    ASSET,
                    &URL.replace("https", "http"),
                    &digest,
                ),
            ),
            ("sin huella", reply("v0.3.0", false, false, ASSET, URL, "")),
            (
                "otra huella",
                reply("v0.3.0", false, false, ASSET, URL, "md5:abc"),
            ),
            (
                "huella corta",
                reply("v0.3.0", false, false, ASSET, URL, "sha256:abc"),
            ),
            ("error de GitHub", r#"{"message":"Not Found"}"#.to_owned()),
            ("no es json", "<html>".to_owned()),
        ] {
            assert_eq!(read_release(&text), None, "{why}");
        }
    }

    #[test]
    fn an_absurd_size_is_ignored() {
        for size in ["0", "999999999999", "-5", "\"14\""] {
            let text = good().replace("14004958", size);
            assert_eq!(read_release(&text), None, "{size}");
        }
    }

    #[test]
    fn only_the_published_bytes_are_accepted() {
        let release = read_release(&good()).unwrap();
        let hash: Vec<u8> = (0..32)
            .map(|at| u8::from_str_radix(&HASH[2 * at..2 * at + 2], 16).unwrap())
            .collect();
        assert!(release.matches(14_004_958, &hash));
        assert!(!release.matches(14_004_957, &hash), "cortado");
        let mut other = hash.clone();
        other[31] ^= 1;
        assert!(!release.matches(14_004_958, &other), "cambiado");
        assert!(!release.matches(14_004_958, &[]), "sin huella");
    }

    const HOME: Situation = Situation {
        silent_allowed: false,
        foreground: true,
        idle: true,
    };

    /// Todas las formas en que puede estar la app y el teléfono.
    fn situations() -> impl Iterator<Item = Situation> {
        (0..8).map(|bits| Situation {
            silent_allowed: bits & 1 != 0,
            foreground: bits & 2 != 0,
            idle: bits & 4 != 0,
        })
    }

    /// La app 0.2.0 recién abierta, cuando lo publicado es `latest`.
    fn opened(latest: &str) -> Updater {
        let mut updater = Updater::new();
        updater.latest(v("0.2.0"), v(latest));
        updater
    }

    /// Lo que se instalaría ahora.
    fn next(updater: &mut Updater, now: Situation) -> Option<Download> {
        updater.next(v("0.2.0"), now)
    }

    fn apk() -> Download {
        Download {
            version: v("0.3.0"),
            apk: PathBuf::from("0.3.0.apk"),
        }
    }

    /// Descargada tras tocar «Actualizar» y entregada al instalador, que contesta con el 7.
    fn sent() -> Updater {
        let mut updater = opened("0.3.0");
        assert_eq!(updater.tap(), Tap::Download);
        updater.downloaded(apk());
        assert_eq!(next(&mut updater, HOME), Some(apk()));
        updater.sent(7, apk());
        updater.handed_over();
        updater
    }

    /// Ni al abrirla, ni al salir, ni al volver: nada se instala.
    fn assert_never_installs_by_itself(updater: &mut Updater) {
        for now in situations() {
            assert_eq!(next(updater, now), None, "{now:?}");
        }
    }

    #[test]
    fn with_a_newer_version_nothing_is_downloaded_or_installed_by_itself() {
        let mut updater = opened("0.3.0");
        assert_eq!(updater.offered(), Some(v("0.3.0")), "sale el botón");
        assert_never_installs_by_itself(&mut updater);
        // Ni aunque el archivo ya estuviera descargado.
        updater.downloaded(apk());
        assert_never_installs_by_itself(&mut updater);
    }

    #[test]
    fn each_opening_starts_from_scratch() {
        // Lo que se pidió y no acabó en la vez anterior no se arrastra.
        let mut before = sent();
        before.not_installed();
        let mut after = opened("0.3.0");
        assert_eq!(after.offered(), Some(v("0.3.0")));
        assert_never_installs_by_itself(&mut after);
        assert_eq!(after.tap(), Tap::Download);
    }

    #[test]
    fn tapping_the_button_downloads_and_then_installs() {
        let mut updater = opened("0.3.0");
        assert_eq!(updater.tap(), Tap::Download);
        assert_eq!(updater.tap(), Tap::Downloading, "no se baja dos veces");
        assert_eq!(next(&mut updater, HOME), None, "aún no ha llegado");
        updater.downloaded(apk());
        assert_eq!(next(&mut updater, HOME), Some(apk()));
        assert_eq!(updater.tap(), Tap::Installing);
        assert_eq!(next(&mut updater, HOME), None, "no se instala dos veces");
    }

    #[test]
    fn leaving_the_app_after_tapping_does_not_forget_it() {
        let away = Situation {
            foreground: false,
            ..HOME
        };
        let mut updater = opened("0.3.0");
        updater.tap();
        updater.downloaded(apk());
        assert_eq!(next(&mut updater, away), None, "Android no puede preguntar");
        assert_eq!(next(&mut updater, HOME), Some(apk()), "al volver");
    }

    #[test]
    fn if_the_download_fails_it_is_said_and_can_be_tried_again() {
        let mut updater = opened("0.3.0");
        updater.tap();
        assert!(updater.download_failed(), "lo ha pedido: se le dice");
        assert!(!updater.download_failed(), "solo una vez");
        assert_never_installs_by_itself(&mut updater);
        assert_eq!(updater.tap(), Tap::Download);
    }

    #[test]
    fn cancelling_androids_confirmation_leaves_the_button_working() {
        let mut updater = sent();
        assert!(updater.expects(7));
        assert!(!updater.expects(8), "de otra sesión");
        updater.not_installed();
        assert!(!updater.expects(7), "ya ha contestado");
        assert_eq!(updater.offered(), Some(v("0.3.0")), "el botón sigue");
        assert_never_installs_by_itself(&mut updater);
        assert_eq!(updater.tap(), Tap::Install { abandon: false });
        assert_eq!(next(&mut updater, HOME), Some(apk()));
    }

    // Hay teléfonos que, al quitar la confirmación, no dicen nada.
    #[test]
    fn a_confirmation_left_halfway_is_abandoned_and_asked_again() {
        let mut updater = sent();
        assert_never_installs_by_itself(&mut updater);
        assert_eq!(updater.tap(), Tap::Install { abandon: true });
        assert_eq!(next(&mut updater, HOME), Some(apk()));
    }

    #[test]
    fn if_handing_it_over_fails_the_button_works_again() {
        let mut updater = opened("0.3.0");
        updater.tap();
        updater.downloaded(apk());
        let download = next(&mut updater, HOME).unwrap();
        updater.install_failed(download);
        assert_never_installs_by_itself(&mut updater);
        assert_eq!(updater.tap(), Tap::Install { abandon: false });
    }

    // Android va a preguntar cuando ya hay algo abierto: se deja para cuando se vuelva al inicio.
    #[test]
    fn a_question_that_cannot_be_asked_now_waits_for_the_home_screen() {
        let mut updater = sent();
        updater.postpone();
        assert!(!updater.expects(7));
        let busy = Situation {
            idle: false,
            ..HOME
        };
        assert_eq!(next(&mut updater, busy), None);
        assert_eq!(next(&mut updater, HOME), Some(apk()));
    }

    #[test]
    fn the_same_or_an_older_version_is_never_installed() {
        for latest in ["0.2.0", "0.1.9"] {
            let mut updater = opened(latest);
            assert_eq!(updater.offered(), None, "no hay botón");
            assert_eq!(updater.tap(), Tap::Nothing);
            assert_never_installs_by_itself(&mut updater);
        }
    }

    #[test]
    fn a_withdrawn_version_is_not_installed() {
        let mut updater = opened("0.3.0");
        updater.tap();
        updater.latest(v("0.2.0"), v("0.2.0"));
        assert_eq!(updater.offered(), None);
        updater.downloaded(apk());
        assert_never_installs_by_itself(&mut updater);
    }

    #[test]
    fn nothing_is_installed_while_something_could_be_lost() {
        let mut updater = opened("0.3.0");
        updater.tap();
        updater.downloaded(apk());
        for now in situations().filter(|now| !now.idle) {
            assert_eq!(next(&mut updater, now), None, "{now:?}");
        }
        assert_eq!(next(&mut updater, HOME), Some(apk()), "al cerrarlo");
    }

    // Con cada «Abrir con» Android crea otra actividad, y avisa de que la anterior se ha detenido
    // después de que la nueva esté a la vista. Tomarlo por «he salido» instalaría, y cerraría la
    // app, justo al abrir el archivo.
    #[test]
    fn the_previous_activity_stopping_is_not_leaving_the_app() {
        let mut front = Front::new();
        let first = front.created();
        assert!(front.changed(first, true));
        assert!(front.visible());
        let second = front.created();
        assert!(front.changed(second, true));
        assert!(!front.changed(first, false), "ya no manda");
        assert!(front.visible());
        assert!(front.changed(second, false));
        assert!(!front.visible());
    }

    fn requested(found: &str, now: Situation) -> Step {
        requested_step(v("0.2.0"), v(found), now)
    }

    // Quien toca «Actualizar» lo pide ahora: se instala con la app a la vista, aunque antes se
    // rechazara esa versión o ya se le preguntara (por eso aquí no cuenta el historial).
    #[test]
    fn what_the_user_asks_for_is_installed_at_once() {
        for silent_allowed in [false, true] {
            let now = Situation {
                silent_allowed,
                ..HOME
            };
            assert_eq!(requested("0.3.0", now), Step::AskToInstall);
        }
    }

    #[test]
    fn what_the_user_asks_for_never_loses_what_is_open() {
        for silent_allowed in [false, true] {
            for foreground in [false, true] {
                let now = Situation {
                    silent_allowed,
                    foreground,
                    idle: false,
                };
                assert_eq!(requested("0.3.0", now), Step::Wait);
            }
        }
    }

    // Ha tocado el botón y se ha ido antes de que acabara la descarga.
    #[test]
    fn if_the_user_leaves_after_asking_android_cannot_ask_them() {
        let away = Situation {
            foreground: false,
            ..HOME
        };
        assert_eq!(requested("0.3.0", away), Step::Wait);
        let allowed = Situation {
            silent_allowed: true,
            ..away
        };
        assert_eq!(requested("0.3.0", allowed), Step::InstallSilently);
    }

    #[test]
    fn asking_for_the_version_already_there_does_nothing() {
        for found in ["0.2.0", "0.1.9"] {
            assert_eq!(requested(found, HOME), Step::Nothing);
        }
    }

    #[test]
    fn the_percentage_only_reaches_one_hundred_when_it_is_all_there() {
        for (done, total, expected) in [
            (0, 200, 0),
            (1, 200, 0),
            (2, 200, 1),
            (100, 200, 50),
            (199, 200, 99),
            (200, 200, 100),
            (500, 200, 100),
            (0, 0, 100),
            (u64::MAX / 2, u64::MAX, 49),
        ] {
            assert_eq!(percent(done, total), expected, "{done} de {total}");
        }
    }

    #[test]
    fn progress_is_told_once_per_percent_while_writing() {
        let mut told = Vec::new();
        let mut sink = Counted::new(Vec::new(), 1000, |percent| told.push(percent));
        for _ in 0..1000 {
            sink.write_all(&[7]).unwrap();
        }
        let written = sink.into_inner();
        assert_eq!(written, vec![7; 1000], "lo escrito no cambia");
        assert_eq!(told, (0..=100).collect::<Vec<u8>>());
    }

    #[test]
    fn progress_is_told_while_reading() {
        let source: Vec<u8> = (0..=255).cycle().take(300_000).collect();
        let mut told = Vec::new();
        let mut reader = Counted::new(source.as_slice(), 300_000, |percent| told.push(percent));
        let mut read = Vec::new();
        let mut chunk = [0; 30_000];
        loop {
            match reader.read(&mut chunk).unwrap() {
                0 => break,
                length => read.extend_from_slice(&chunk[..length]),
            }
        }
        assert!(reader.into_inner().is_empty(), "se ha leído todo");
        assert_eq!(read, source, "lo leído no cambia");
        assert_eq!(told, [10, 20, 30, 40, 50, 60, 70, 80, 90, 100]);
    }
}

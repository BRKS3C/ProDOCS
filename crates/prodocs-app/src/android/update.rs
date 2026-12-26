//! Lo que la actualización pide a Android por JNI: descargar, calcular la huella e instalar con el
//! instalador del sistema. Qué se instala y cuándo se decide en `prodocs_core::update`.
//!
//! Instalar no depende de la actividad (puede haberse cerrado ya): se usa el contexto de la
//! aplicación, que dura lo que el proceso.

use std::io::{self, Read, Write};

use jni::objects::{JByteArray, JObject, JValue};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str};
use slint::android::android_activity::AndroidApp;

use super::{java_error, string, with_activity};

/// La acción del *intent* con el que el instalador dice cómo va.
const STATUS: &str = "app.prodocs.INSTALL_STATUS";
const PACKAGE: &str = "app.prodocs";
const ACTIVITY: &str = "app.prodocs.MainActivity";

/// `PackageInstaller.STATUS_PENDING_USER_ACTION`, `_SUCCESS` y los fallos.
pub const PENDING_USER_ACTION: i32 = -1;
pub const SUCCESS: i32 = 0;
pub const ABORTED: i32 = 3;
/// Los fallos que no se arreglan reintentando: bloqueado, no válido, en conflicto e incompatible.
pub const HOPELESS: [i32; 4] = [2, 4, 5, 7];

/// El contexto de la aplicación.
pub struct Context(Global<JObject<'static>>);

pub fn context(app: &AndroidApp) -> jni::errors::Result<Context> {
    with_activity(app, |env, activity| {
        let context = env
            .call_method(
                activity,
                jni_str!("getApplicationContext"),
                jni_sig!("()Landroid/content/Context;"),
                &[],
            )?
            .l()?;
        Ok(Context(env.new_global_ref(&context)?))
    })
}

impl Context {
    /// Ejecuta `use_it` en este hilo. Una excepción de Java se convierte en el error.
    fn run<T>(
        &self,
        use_it: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>,
    ) -> io::Result<T> {
        let vm = JavaVM::singleton().map_err(io::Error::other)?;
        let result: jni::errors::Result<io::Result<T>> = vm.attach_current_thread(|env| {
            Ok(use_it(env, self.0.as_ref()).map_err(|error| java_error(env, error)))
        });
        result.map_err(io::Error::other)?
    }

    /// Pide `url` sin decir nada de quien lo pide y escribe la respuesta en `sink`, hasta
    /// `limit` bytes. Devuelve cuántos han llegado y su SHA-256.
    pub fn fetch(&self, url: &str, limit: u64, sink: &mut dyn Write) -> io::Result<(u64, Vec<u8>)> {
        let mut failed = None;
        let done = self.run(|env, _| {
            let url = env.new_string(url)?;
            let url = env.new_object(
                jni_str!("java/net/URL"),
                jni_sig!("(Ljava/lang/String;)V"),
                &[JValue::Object(&url)],
            )?;
            let connection = env
                .call_method(
                    &url,
                    jni_str!("openConnection"),
                    jni_sig!("()Ljava/net/URLConnection;"),
                    &[],
                )?
                .l()?;
            for (method, milliseconds) in [
                (jni_str!("setConnectTimeout"), 15_000),
                (jni_str!("setReadTimeout"), 30_000),
            ] {
                env.call_method(
                    &connection,
                    method,
                    jni_sig!("(I)V"),
                    &[JValue::Int(milliseconds)],
                )?;
            }
            // Sin esto, Android se presenta con su versión y el modelo del teléfono.
            for (key, value) in [("User-Agent", "ProDOCS"), ("Accept", "*/*")] {
                let key = env.new_string(key)?;
                let value = env.new_string(value)?;
                env.call_method(
                    &connection,
                    jni_str!("setRequestProperty"),
                    jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
                    &[JValue::Object(&key), JValue::Object(&value)],
                )?;
            }
            let code = env
                .call_method(
                    &connection,
                    jni_str!("getResponseCode"),
                    jni_sig!("()I"),
                    &[],
                )?
                .i()?;
            if code != 200 {
                failed = Some(io::Error::other(format!("el servidor contesta {code}")));
                return Ok(None);
            }
            let input = env
                .call_method(
                    &connection,
                    jni_str!("getInputStream"),
                    jni_sig!("()Ljava/io/InputStream;"),
                    &[],
                )?
                .l()?;
            let algorithm = env.new_string("SHA-256")?;
            let digest = env
                .call_static_method(
                    jni_str!("java/security/MessageDigest"),
                    jni_str!("getInstance"),
                    jni_sig!("(Ljava/lang/String;)Ljava/security/MessageDigest;"),
                    &[JValue::Object(&algorithm)],
                )?
                .l()?;
            let buffer = env.new_byte_array(64 * 1024)?;
            let mut total = 0_u64;
            loop {
                let read = env
                    .call_method(
                        &input,
                        jni_str!("read"),
                        jni_sig!("([B)I"),
                        &[JValue::Object(&buffer)],
                    )?
                    .i()?;
                let Ok(read) = usize::try_from(read) else {
                    break; // -1: se acabó
                };
                total += read as u64;
                if total > limit {
                    failed = Some(io::Error::other("llega más de lo anunciado"));
                    break;
                }
                env.call_method(
                    &digest,
                    jni_str!("update"),
                    jni_sig!("([BII)V"),
                    &[
                        JValue::Object(&buffer),
                        JValue::Int(0),
                        JValue::Int(read as i32),
                    ],
                )?;
                let bytes = env.convert_byte_array(&buffer)?;
                if let Err(error) = sink.write_all(&bytes[..read]) {
                    failed = Some(error);
                    break;
                }
            }
            env.call_method(&connection, jni_str!("disconnect"), jni_sig!("()V"), &[])?;
            let hash = env
                .call_method(&digest, jni_str!("digest"), jni_sig!("()[B"), &[])?
                .l()?;
            let hash = env.cast_local::<JByteArray>(hash)?;
            Ok(Some((total, env.convert_byte_array(&hash)?)))
        })?;
        match (failed, done) {
            (None, Some(done)) => Ok(done),
            (Some(error), _) => Err(error),
            (None, None) => Err(io::ErrorKind::Other.into()),
        }
    }

    /// La app se ha instalado encima de otra versión: Android distingue cuándo se instaló por
    /// primera vez de cuándo se actualizó por última.
    pub fn was_updated(&self) -> bool {
        let updated = self.run(|env, context| {
            let packages = packages(env, context)?;
            let package = env.new_string(PACKAGE)?;
            let info = env
                .call_method(
                    &packages,
                    jni_str!("getPackageInfo"),
                    jni_sig!("(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;"),
                    &[JValue::Object(&package), JValue::Int(0)],
                )?
                .l()?;
            let first = env
                .get_field(&info, jni_str!("firstInstallTime"), jni_sig!("J"))?
                .j()?;
            let last = env
                .get_field(&info, jni_str!("lastUpdateTime"), jni_sig!("J"))?
                .j()?;
            Ok(first != last)
        });
        updated.unwrap_or_else(|error| {
            log::warn!("no se puede saber si la app se ha actualizado: {error}");
            false
        })
    }

    /// Android dejaría que la app se actualizara sin preguntar: desde Android 12 y con el permiso
    /// para instalar ya dado.
    pub fn can_install_silently(&self) -> bool {
        let allowed = self.run(|env, context| {
            let sdk = sdk(env)?;
            let packages = packages(env, context)?;
            let may = env
                .call_method(
                    &packages,
                    jni_str!("canRequestPackageInstalls"),
                    jni_sig!("()Z"),
                    &[],
                )?
                .z()?;
            Ok(sdk >= 31 && may)
        });
        allowed.unwrap_or_else(|error| {
            log::warn!("no se puede saber si se puede instalar: {error}");
            false
        })
    }

    /// Entrega el APK de `source` al instalador del sistema. Con `answer`, lo que conteste llega a
    /// la actividad: la confirmación, si hace falta, y el final, que la vuelve a abrir. Sin él, a
    /// nadie, y la app se queda cerrada. `on_session` recibe el número de la sesión antes de
    /// entregarla.
    pub fn install(
        &self,
        source: &mut dyn Read,
        length: u64,
        answer: bool,
        on_session: impl FnOnce(i32),
    ) -> io::Result<()> {
        let mut failed = None;
        self.run(|env, context| {
            let sdk = sdk(env)?;
            let installer = installer(env, context)?;
            // 1 es `MODE_FULL_INSTALL`.
            let params = env.new_object(
                jni_str!("android/content/pm/PackageInstaller$SessionParams"),
                jni_sig!("(I)V"),
                &[JValue::Int(1)],
            )?;
            let package = env.new_string(PACKAGE)?;
            env.call_method(
                &params,
                jni_str!("setAppPackageName"),
                jni_sig!("(Ljava/lang/String;)V"),
                &[JValue::Object(&package)],
            )?;
            env.call_method(
                &params,
                jni_str!("setSize"),
                jni_sig!("(J)V"),
                &[JValue::Long(length as i64)],
            )?;
            if sdk >= 31 {
                // 2 es `USER_ACTION_NOT_REQUIRED`.
                env.call_method(
                    &params,
                    jni_str!("setRequireUserAction"),
                    jni_sig!("(I)V"),
                    &[JValue::Int(2)],
                )?;
            }
            let id = env
                .call_method(
                    &installer,
                    jni_str!("createSession"),
                    jni_sig!("(Landroid/content/pm/PackageInstaller$SessionParams;)I"),
                    &[JValue::Object(&params)],
                )?
                .i()?;
            on_session(id);
            let session = env
                .call_method(
                    &installer,
                    jni_str!("openSession"),
                    jni_sig!("(I)Landroid/content/pm/PackageInstaller$Session;"),
                    &[JValue::Int(id)],
                )?
                .l()?;
            let name = env.new_string("ProDOCS.apk")?;
            let output = env
                .call_method(
                    &session,
                    jni_str!("openWrite"),
                    jni_sig!("(Ljava/lang/String;JJ)Ljava/io/OutputStream;"),
                    &[
                        JValue::Object(&name),
                        JValue::Long(0),
                        JValue::Long(length as i64),
                    ],
                )?
                .l()?;
            let mut chunk = vec![0; 64 * 1024];
            loop {
                let read = match source.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(read) => read,
                    Err(error) => {
                        failed = Some(error);
                        break;
                    }
                };
                env.with_local_frame(4, |env| -> jni::errors::Result<()> {
                    let bytes = env.byte_array_from_slice(&chunk[..read])?;
                    env.call_method(
                        &output,
                        jni_str!("write"),
                        jni_sig!("([B)V"),
                        &[JValue::Object(&bytes)],
                    )?;
                    Ok(())
                })?;
            }
            if failed.is_none() {
                env.call_method(
                    &session,
                    jni_str!("fsync"),
                    jni_sig!("(Ljava/io/OutputStream;)V"),
                    &[JValue::Object(&output)],
                )?;
            }
            env.call_method(&output, jni_str!("close"), jni_sig!("()V"), &[])?;
            if failed.is_some() {
                env.call_method(&session, jni_str!("abandon"), jni_sig!("()V"), &[])?;
                return Ok(());
            }
            let sender = status_sender(env, context, sdk, id, answer)?;
            env.call_method(
                &session,
                jni_str!("commit"),
                jni_sig!("(Landroid/content/IntentSender;)V"),
                &[JValue::Object(&sender)],
            )?;
            env.call_method(&session, jni_str!("close"), jni_sig!("()V"), &[])?;
            Ok(())
        })?;
        match failed {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Descarta las instalaciones que quedaron a medias y devuelve sus números.
    pub fn abandon_sessions(&self) -> Vec<i32> {
        let abandoned = self.run(|env, context| {
            let installer = installer(env, context)?;
            let sessions = env
                .call_method(
                    &installer,
                    jni_str!("getMySessions"),
                    jni_sig!("()Ljava/util/List;"),
                    &[],
                )?
                .l()?;
            let count = env
                .call_method(&sessions, jni_str!("size"), jni_sig!("()I"), &[])?
                .i()?;
            let mut abandoned = Vec::new();
            for index in 0..count {
                let session = env
                    .call_method(
                        &sessions,
                        jni_str!("get"),
                        jni_sig!("(I)Ljava/lang/Object;"),
                        &[JValue::Int(index)],
                    )?
                    .l()?;
                let id = env
                    .call_method(&session, jni_str!("getSessionId"), jni_sig!("()I"), &[])?
                    .i()?;
                // Una que ya está en marcha no se deja descartar: no pasa nada.
                let dropped = env.call_method(
                    &installer,
                    jni_str!("abandonSession"),
                    jni_sig!("(I)V"),
                    &[JValue::Int(id)],
                );
                if dropped.is_err() {
                    env.exception_clear();
                }
                abandoned.push(id);
            }
            Ok(abandoned)
        });
        abandoned.unwrap_or_else(|error| {
            log::warn!("no se pueden descartar las instalaciones a medias: {error}");
            Vec::new()
        })
    }
}

fn sdk(env: &mut Env) -> jni::errors::Result<i32> {
    env.get_static_field(
        jni_str!("android/os/Build$VERSION"),
        jni_str!("SDK_INT"),
        jni_sig!("I"),
    )?
    .i()
}

fn packages<'local>(
    env: &mut Env<'local>,
    context: &JObject,
) -> jni::errors::Result<JObject<'local>> {
    env.call_method(
        context,
        jni_str!("getPackageManager"),
        jni_sig!("()Landroid/content/pm/PackageManager;"),
        &[],
    )?
    .l()
}

fn installer<'local>(
    env: &mut Env<'local>,
    context: &JObject,
) -> jni::errors::Result<JObject<'local>> {
    let packages = packages(env, context)?;
    env.call_method(
        &packages,
        jni_str!("getPackageInstaller"),
        jni_sig!("()Landroid/content/pm/PackageInstaller;"),
        &[],
    )?
    .l()
}

/// A quién avisa el instalador de cómo va la sesión `id`.
fn status_sender<'local>(
    env: &mut Env<'local>,
    context: &JObject,
    sdk: i32,
    id: i32,
    answer: bool,
) -> jni::errors::Result<JObject<'local>> {
    let action = env.new_string(STATUS)?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&action)],
    )?;
    let package = env.new_string(PACKAGE)?;
    if answer {
        let activity = env.new_string(ACTIVITY)?;
        env.call_method(
            &intent,
            jni_str!("setClassName"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&package), JValue::Object(&activity)],
        )?;
        // La actividad que ya está, sin crear otra (`SINGLE_TOP` y `CLEAR_TOP`).
        env.call_method(
            &intent,
            jni_str!("addFlags"),
            jni_sig!("(I)Landroid/content/Intent;"),
            &[JValue::Int(0x2400_0000)],
        )?;
    } else {
        env.call_method(
            &intent,
            jni_str!("setPackage"),
            jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&package)],
        )?;
    }
    // `FLAG_UPDATE_CURRENT` y, desde Android 12, `FLAG_MUTABLE`: el instalador añade el estado.
    let flags = 0x0800_0000 | if sdk >= 31 { 0x0200_0000 } else { 0 };
    let pending_intent = jni_str!("android/app/PendingIntent");
    let arguments = [
        JValue::Object(context),
        JValue::Int(id),
        JValue::Object(&intent),
        JValue::Int(flags),
    ];
    let pending = if answer && sdk >= 34 {
        // Desde Android 14, quien crea el aviso tiene que permitir que abra la app, aunque esté a
        // la vista. No la abre si está en segundo plano.
        let options = env
            .call_static_method(
                jni_str!("android/app/ActivityOptions"),
                jni_str!("makeBasic"),
                jni_sig!("()Landroid/app/ActivityOptions;"),
                &[],
            )?
            .l()?;
        // 1 es `MODE_BACKGROUND_ACTIVITY_START_ALLOWED`.
        env.call_method(
            &options,
            jni_str!("setPendingIntentCreatorBackgroundActivityStartMode"),
            jni_sig!("(I)Landroid/app/ActivityOptions;"),
            &[JValue::Int(1)],
        )?;
        let options = env
            .call_method(
                &options,
                jni_str!("toBundle"),
                jni_sig!("()Landroid/os/Bundle;"),
                &[],
            )?
            .l()?;
        let [context, id, intent, flags] = arguments;
        env.call_static_method(
            pending_intent,
            jni_str!("getActivity"),
            jni_sig!(
                "(Landroid/content/Context;ILandroid/content/Intent;ILandroid/os/Bundle;)Landroid/app/PendingIntent;"
            ),
            &[context, id, intent, flags, JValue::Object(&options)],
        )?
        .l()?
    } else {
        let kind = if answer {
            jni_str!("getActivity")
        } else {
            jni_str!("getBroadcast")
        };
        env.call_static_method(
            pending_intent,
            kind,
            jni_sig!(
                "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;"
            ),
            &arguments,
        )?
        .l()?
    };
    env.call_method(
        &pending,
        jni_str!("getIntentSender"),
        jni_sig!("()Landroid/content/IntentSender;"),
        &[],
    )?
    .l()
}

/// Lo que el instalador ha dejado en el *intent* de la actividad.
pub struct Status {
    pub session: i32,
    pub status: i32,
    pub message: String,
    /// La pantalla de confirmación de Android, si la pide.
    pub confirm: Option<Global<JObject<'static>>>,
}

/// El aviso del instalador, si lo hay. El *intent* se cambia por uno vacío, como al recoger un
/// archivo.
pub fn take_status(app: &AndroidApp) -> Option<Status> {
    let status = with_activity(app, |env, activity| {
        let intent = env
            .call_method(
                activity,
                jni_str!("getIntent"),
                jni_sig!("()Landroid/content/Intent;"),
                &[],
            )?
            .l()?;
        let action = env
            .call_method(
                &intent,
                jni_str!("getAction"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        if string(env, action)?.as_deref() != Some(STATUS) {
            return Ok(None);
        }
        let number = |env: &mut Env, key: &str| -> jni::errors::Result<i32> {
            let key = env.new_string(key)?;
            env.call_method(
                &intent,
                jni_str!("getIntExtra"),
                jni_sig!("(Ljava/lang/String;I)I"),
                &[JValue::Object(&key), JValue::Int(i32::MIN)],
            )?
            .i()
        };
        let text = |env: &mut Env, key: &str| -> jni::errors::Result<String> {
            let key = env.new_string(key)?;
            let value = env
                .call_method(
                    &intent,
                    jni_str!("getStringExtra"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                    &[JValue::Object(&key)],
                )?
                .l()?;
            Ok(string(env, value)?.unwrap_or_default())
        };
        let session = number(env, "android.content.pm.extra.SESSION_ID")?;
        let status = number(env, "android.content.pm.extra.STATUS")?;
        let message = text(env, "android.content.pm.extra.STATUS_MESSAGE")?;
        let key = env.new_string("android.intent.extra.INTENT")?;
        let confirm = env
            .call_method(
                &intent,
                jni_str!("getParcelableExtra"),
                jni_sig!("(Ljava/lang/String;)Landroid/os/Parcelable;"),
                &[JValue::Object(&key)],
            )?
            .l()?;
        let confirm = if confirm.is_null() {
            None
        } else {
            Some(env.new_global_ref(&confirm)?)
        };
        let empty = env.new_object(jni_str!("android/content/Intent"), jni_sig!("()V"), &[])?;
        env.call_method(
            activity,
            jni_str!("setIntent"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&empty)],
        )?;
        Ok(Some(Status {
            session,
            status,
            message,
            confirm,
        }))
    });
    status.unwrap_or_else(|error| {
        log::warn!("no se puede leer el aviso del instalador: {error}");
        None
    })
}

/// Enseña la confirmación de Android.
pub fn show_confirmation(app: &AndroidApp, confirm: Global<JObject<'static>>) {
    let activity_app = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        let shown = with_activity(&activity_app, |env, activity| {
            let shown = env.call_method(
                activity,
                jni_str!("startActivity"),
                jni_sig!("(Landroid/content/Intent;)V"),
                &[JValue::Object(&confirm)],
            );
            if shown.is_err() {
                env.exception_clear();
            }
            shown.map(drop)
        });
        if let Err(error) = shown {
            log::warn!("no se puede pedir la confirmación: {error}");
        }
    }));
}

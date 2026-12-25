//! Lo que se pide a Android por JNI: el selector de archivos y los archivos que entrega, igual que
//! los de «Abrir con».
//!
//! `NativeActivity` no avisa de un *intent* nuevo (`onNewIntent`), así que la app usa el modo de
//! lanzamiento normal: cada archivo de «Abrir con» llega en una actividad nueva, con su
//! `android_main`. Solo puede quedar una viva, porque la interfaz manda el teclado y las barras del
//! sistema a la última creada; por eso la anterior se cierra.
//!
//! Tampoco recibe el resultado de otra pantalla: lo hace `MainActivity.java`, que deja el archivo
//! elegido en el *intent* de la actividad para que se recoja al volver a primer plano.

use std::fs::File;
use std::io;
use std::os::fd::FromRawFd;
use std::sync::Mutex;

use jni::objects::{JObject, JString, JValue};
use jni::refs::Global;
use jni::sys::jobject;
use jni::{Env, JavaVM, jni_sig, jni_str};
use prodocs_core::document::{Document, display_name};
use slint::android::android_activity::AndroidApp;

const OPEN_DOCUMENT: &str = "android.intent.action.OPEN_DOCUMENT";

/// La actividad que está en uso.
static CURRENT: Mutex<Option<Global<JObject<'static>>>> = Mutex::new(None);

/// Se queda con la actividad de `app` y cierra la que hubiera.
pub fn replace_previous_activity(app: &AndroidApp) {
    let previous = with_activity(app, |env, activity| {
        let current = env.new_global_ref(activity)?;
        let mut slot = CURRENT
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(slot.replace(current))
    });
    match previous {
        Ok(Some(previous)) => app.run_on_java_main_thread(Box::new(move || {
            let result = JavaVM::singleton().and_then(|vm| {
                vm.attach_current_thread(|env| {
                    env.call_method(&previous, jni_str!("finish"), jni_sig!("()V"), &[])
                        .map(drop)
                })
            });
            if let Err(error) = result {
                log::warn!("no se puede cerrar la actividad anterior: {error}");
            }
        })),
        Ok(None) => {}
        Err(error) => log::warn!("no se puede guardar la actividad: {error}"),
    }
}

/// Pide a Android que vuelva a decir cuánto ocupan las barras y el teclado. La interfaz manda esos
/// avisos a la última ventana creada: si un archivo llega con el teclado puesto, la nueva se queda
/// con un hueco que ya no existe.
pub fn refresh_insets(app: &AndroidApp) {
    let activity_app = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        let asked = with_activity(&activity_app, |env, activity| {
            let asked = request_insets(env, activity);
            if asked.is_err() {
                env.exception_clear();
            }
            asked
        });
        if let Err(error) = asked {
            log::warn!("no se pueden pedir los márgenes: {error}");
        }
    }));
}

fn request_insets(env: &mut Env, activity: &JObject) -> jni::errors::Result<()> {
    let window = env
        .call_method(
            activity,
            jni_str!("getWindow"),
            jni_sig!("()Landroid/view/Window;"),
            &[],
        )?
        .l()?;
    let view = env
        .call_method(
            &window,
            jni_str!("getDecorView"),
            jni_sig!("()Landroid/view/View;"),
            &[],
        )?
        .l()?;
    env.call_method(&view, jni_str!("requestApplyInsets"), jni_sig!("()V"), &[])?;
    Ok(())
}

/// Un archivo entregado a la actividad.
pub struct Incoming {
    pub uri: String,
    /// Se ha elegido en el selector; si no, ha llegado con «Abrir con».
    pub picked: bool,
}

/// Lo entregado a la actividad y aún sin abrir. El *intent* se cambia por uno vacío para no volver a
/// abrirlo cada vez que la app vuelve a primer plano.
pub fn take_incoming(app: &AndroidApp) -> Option<Incoming> {
    let incoming = with_activity(app, |env, activity| {
        let intent = env
            .call_method(
                activity,
                jni_str!("getIntent"),
                jni_sig!("()Landroid/content/Intent;"),
                &[],
            )?
            .l()?;
        let uri = env
            .call_method(
                &intent,
                jni_str!("getDataString"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let Some(uri) = string(env, uri)? else {
            return Ok(None);
        };
        let action = env
            .call_method(
                &intent,
                jni_str!("getAction"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let picked = string(env, action)?.as_deref() == Some(OPEN_DOCUMENT);
        let empty = env.new_object(jni_str!("android/content/Intent"), jni_sig!("()V"), &[])?;
        env.call_method(
            activity,
            jni_str!("setIntent"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&empty)],
        )?;
        Ok(Some(Incoming { uri, picked }))
    });
    incoming.unwrap_or_else(|error| {
        log::error!("no se puede leer el intent: {error}");
        None
    })
}

/// Abre el selector de archivos de Android. Lo elegido llega a `MainActivity` y se recoge con
/// [`take_incoming`]. Si el selector no se puede mostrar, se avisa a `failed`.
pub fn pick_file(app: &AndroidApp, failed: impl FnOnce() + Send + 'static) {
    let activity_app = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        let shown = with_activity(&activity_app, |env, activity| {
            let shown = start_picker(env, activity);
            if shown.is_err() {
                // Una excepción sin limpiar cerraría la app al volver a Java.
                env.exception_clear();
            }
            shown
        });
        if let Err(error) = shown {
            log::warn!("no se puede abrir el selector: {error}");
            failed();
        }
    }));
}

fn start_picker(env: &mut Env, activity: &JObject) -> jni::errors::Result<()> {
    let action = env.new_string(OPEN_DOCUMENT)?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&action)],
    )?;
    // Solo lo que se puede leer como un archivo, sea del tipo que sea.
    let openable = env.new_string("android.intent.category.OPENABLE")?;
    env.call_method(
        &intent,
        jni_str!("addCategory"),
        jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&openable)],
    )?;
    let any = env.new_string("*/*")?;
    env.call_method(
        &intent,
        jni_str!("setType"),
        jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&any)],
    )?;
    // El número de petición da igual: solo se pide un resultado.
    env.call_method(
        activity,
        jni_str!("startActivityForResult"),
        jni_sig!("(Landroid/content/Intent;I)V"),
        &[JValue::Object(&intent), JValue::Int(1)],
    )?;
    Ok(())
}

/// Lee el archivo de `uri`. Puede tardar: no se llama en el hilo de la interfaz.
pub fn read_document(app: &AndroidApp, uri: &str) -> io::Result<Document> {
    let spill_dir = app
        .internal_data_path()
        .ok_or_else(|| io::Error::other("la app no tiene carpeta propia"))?;
    let (name, file) = open(app, uri)?;
    // La carpeta de datos se crea la primera vez que se pide desde Java.
    std::fs::create_dir_all(&spill_dir)?;
    Document::read(name, file, &spill_dir)
}

/// Pide al dueño de `uri` el nombre del archivo y un descriptor para leerlo.
fn open(app: &AndroidApp, uri: &str) -> io::Result<(String, File)> {
    let opened = with_activity(app, |env, activity| {
        let resolver = env
            .call_method(
                activity,
                jni_str!("getContentResolver"),
                jni_sig!("()Landroid/content/ContentResolver;"),
                &[],
            )?
            .l()?;
        let text = env.new_string(uri)?;
        let uri = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&text)],
            )?
            .l()?;

        // Sin nombre no se deja de abrir: hay proveedores que no lo dan.
        let given = given_name(env, &resolver, &uri).unwrap_or_else(|error| {
            env.exception_clear();
            log::warn!("no se puede saber el nombre: {error}");
            None
        });
        let last = env
            .call_method(
                &uri,
                jni_str!("getLastPathSegment"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let last = string(env, last)?;
        let name = display_name(given.as_deref(), last.as_deref());

        let mode = env.new_string("r")?;
        let descriptor = env.call_method(
            &resolver,
            jni_str!("openFileDescriptor"),
            jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;"),
            &[JValue::Object(&uri), JValue::Object(&mode)],
        );
        let descriptor = match descriptor {
            Ok(descriptor) => descriptor.l()?,
            Err(error) => return Ok(Err(java_error(env, error))),
        };
        if descriptor.is_null() {
            return Ok(Err(io::ErrorKind::NotFound.into()));
        }
        let fd = env
            .call_method(&descriptor, jni_str!("detachFd"), jni_sig!("()I"), &[])?
            .i()?;
        // SAFETY: `detachFd` entrega el descriptor: desde aquí solo lo cierra este `File`.
        let file = unsafe { File::from_raw_fd(fd) };
        Ok(Ok((name, file)))
    });
    opened.map_err(io::Error::other)?
}

/// El nombre que declara el proveedor del archivo (`OpenableColumns.DISPLAY_NAME`).
fn given_name(
    env: &mut Env,
    resolver: &JObject,
    uri: &JObject,
) -> jni::errors::Result<Option<String>> {
    let null = JObject::null();
    let cursor = env
        .call_method(
            resolver,
            jni_str!("query"),
            jni_sig!(
                "(Landroid/net/Uri;[Ljava/lang/String;Landroid/os/Bundle;Landroid/os/CancellationSignal;)Landroid/database/Cursor;"
            ),
            &[
                JValue::Object(uri),
                JValue::Object(&null),
                JValue::Object(&null),
                JValue::Object(&null),
            ],
        )?
        .l()?;
    if cursor.is_null() {
        return Ok(None);
    }
    let mut name = None;
    if env
        .call_method(&cursor, jni_str!("moveToFirst"), jni_sig!("()Z"), &[])?
        .z()?
    {
        let column = env.new_string("_display_name")?;
        let index = env
            .call_method(
                &cursor,
                jni_str!("getColumnIndex"),
                jni_sig!("(Ljava/lang/String;)I"),
                &[JValue::Object(&column)],
            )?
            .i()?;
        if index >= 0 {
            let value = env
                .call_method(
                    &cursor,
                    jni_str!("getString"),
                    jni_sig!("(I)Ljava/lang/String;"),
                    &[JValue::Int(index)],
                )?
                .l()?;
            name = string(env, value)?;
        }
    }
    env.call_method(&cursor, jni_str!("close"), jni_sig!("()V"), &[])?;
    Ok(name)
}

/// Un `String` de Java que puede ser nulo.
fn string(env: &mut Env, object: JObject) -> jni::errors::Result<Option<String>> {
    if object.is_null() {
        return Ok(None);
    }
    Ok(Some(env.cast_local::<JString>(object)?.try_to_string(env)?))
}

/// Convierte la excepción pendiente en un error del que la app sabe explicar el motivo.
fn java_error(env: &mut Env, error: jni::errors::Error) -> io::Error {
    let Some(thrown) = env.exception_occurred() else {
        return io::Error::other(error);
    };
    env.exception_clear();
    let is = |env: &mut Env, class| env.is_instance_of(&thrown, class).unwrap_or(false);
    let kind = if is(env, jni_str!("java/lang/SecurityException")) {
        io::ErrorKind::PermissionDenied
    } else if is(env, jni_str!("java/io/FileNotFoundException")) {
        io::ErrorKind::NotFound
    } else {
        io::ErrorKind::Other
    };
    io::Error::new(kind, error)
}

fn with_activity<T>(
    app: &AndroidApp,
    use_it: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>,
) -> jni::errors::Result<T> {
    // SAFETY: es el puntero a la máquina virtual de Java que da `android-activity`.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr() as jobject;
        // SAFETY: la referencia vale mientras exista `app`, y no es nuestra: no se libera.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        use_it(env, activity.as_ref())
    })
}

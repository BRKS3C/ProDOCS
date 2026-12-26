//! Lo que se pide a Android por JNI: el selector de archivos y los archivos que entrega, igual que
//! los de «Abrir con», y escribir en ellos al guardar.
//!
//! `NativeActivity` no avisa de un *intent* nuevo (`onNewIntent`), así que la app usa el modo de
//! lanzamiento normal: cada archivo de «Abrir con» llega en una actividad nueva, con su
//! `android_main`. Solo puede quedar una viva, porque la interfaz manda el teclado y las barras del
//! sistema a la última creada; por eso la anterior se cierra.
//!
//! Tampoco recibe el resultado de otra pantalla: lo hace `MainActivity.java`, que deja el archivo
//! elegido en el *intent* de la actividad para que se recoja al volver a primer plano.

pub mod storage;
pub mod update;

use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{BorrowedFd, FromRawFd};
use std::sync::Mutex;

use jni::objects::{JObject, JString, JValue};
use jni::refs::Global;
use jni::sys::jobject;
use jni::{Env, JavaVM, jni_sig, jni_str};
use prodocs_core::document::{Document, display_name};
use prodocs_core::save;
use slint::android::android_activity::AndroidApp;

const OPEN_DOCUMENT: &str = "android.intent.action.OPEN_DOCUMENT";
const CREATE_DOCUMENT: &str = "android.intent.action.CREATE_DOCUMENT";
/// Los números de petición a otra pantalla: los que distingue `MainActivity`.
const TO_OPEN: i32 = 1;
const TO_COPY: i32 = 2;
/// `Intent.FLAG_GRANT_READ_URI_PERMISSION` y `FLAG_GRANT_WRITE_URI_PERMISSION`.
const READ_PERMISSION: i32 = 1;
const WRITE_PERMISSION: i32 = 2;
/// `DocumentsContract.Document.FLAG_SUPPORTS_WRITE`.
const SUPPORTS_WRITE: i32 = 2;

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
    pub kind: Kind,
}

/// Para qué se ha entregado un archivo.
pub enum Kind {
    /// Ha llegado con «Abrir con».
    Shared,
    /// Se ha elegido en el selector para abrirlo.
    Picked,
    /// Se ha creado en el selector para guardar en él una copia.
    Copy,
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
        let kind = match string(env, action)?.as_deref() {
            Some(OPEN_DOCUMENT) => Kind::Picked,
            Some(CREATE_DOCUMENT) => Kind::Copy,
            _ => Kind::Shared,
        };
        let empty = env.new_object(jni_str!("android/content/Intent"), jni_sig!("()V"), &[])?;
        env.call_method(
            activity,
            jni_str!("setIntent"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&empty)],
        )?;
        Ok(Some(Incoming { uri, kind }))
    });
    incoming.unwrap_or_else(|error| {
        log::error!("no se puede leer el intent: {error}");
        None
    })
}

/// Abre el selector de archivos de Android. Lo elegido llega a `MainActivity` y se recoge con
/// [`take_incoming`]. Si el selector no se puede mostrar, se avisa a `failed`.
pub fn pick_file(app: &AndroidApp, failed: impl FnOnce() + Send + 'static) {
    show_picker(app, failed, |env, activity| {
        // Solo lo que se puede leer como un archivo, sea del tipo que sea.
        let intent = openable_intent(env, OPEN_DOCUMENT, "*/*")?;
        start_for_result(env, activity, &intent, TO_OPEN)
    });
}

/// Pide al selector dónde crear una copia que se llame `name`. Lo elegido se recoge igual.
pub fn create_document(app: &AndroidApp, name: String, failed: impl FnOnce() + Send + 'static) {
    show_picker(app, failed, move |env, activity| {
        let mime = mime_of(env, &name)?;
        let intent = openable_intent(env, CREATE_DOCUMENT, &mime)?;
        let key = env.new_string("android.intent.extra.TITLE")?;
        let name = env.new_string(&name)?;
        env.call_method(
            &intent,
            jni_str!("putExtra"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&key), JValue::Object(&name)],
        )?;
        start_for_result(env, activity, &intent, TO_COPY)
    });
}

fn show_picker(
    app: &AndroidApp,
    failed: impl FnOnce() + Send + 'static,
    start: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<()> + Send + 'static,
) {
    let activity_app = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        let shown = with_activity(&activity_app, |env, activity| {
            let shown = start(env, activity);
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

/// Un *intent* del selector para archivos de tipo `mime`.
fn openable_intent<'local>(
    env: &mut Env<'local>,
    action: &str,
    mime: &str,
) -> jni::errors::Result<JObject<'local>> {
    let action = env.new_string(action)?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&action)],
    )?;
    let openable = env.new_string("android.intent.category.OPENABLE")?;
    env.call_method(
        &intent,
        jni_str!("addCategory"),
        jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&openable)],
    )?;
    let mime = env.new_string(mime)?;
    env.call_method(
        &intent,
        jni_str!("setType"),
        jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&mime)],
    )?;
    Ok(intent)
}

fn start_for_result(
    env: &mut Env,
    activity: &JObject,
    intent: &JObject,
    request: i32,
) -> jni::errors::Result<()> {
    env.call_method(
        activity,
        jni_str!("startActivityForResult"),
        jni_sig!("(Landroid/content/Intent;I)V"),
        &[JValue::Object(intent), JValue::Int(request)],
    )?;
    Ok(())
}

/// El tipo que Android da a la extensión de `name`: con él, si ya hay uno igual, el selector numera
/// antes de la extensión y no detrás.
fn mime_of(env: &mut Env, name: &str) -> jni::errors::Result<String> {
    let unknown = "application/octet-stream";
    let Some((_, extension)) = name.rsplit_once('.') else {
        return Ok(unknown.to_owned());
    };
    let map = env
        .call_static_method(
            jni_str!("android/webkit/MimeTypeMap"),
            jni_str!("getSingleton"),
            jni_sig!("()Landroid/webkit/MimeTypeMap;"),
            &[],
        )?
        .l()?;
    let extension = env.new_string(extension.to_lowercase())?;
    let mime = env
        .call_method(
            &map,
            jni_str!("getMimeTypeFromExtension"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&extension)],
        )?
        .l()?;
    Ok(string(env, mime)?.unwrap_or_else(|| unknown.to_owned()))
}

/// Lee el archivo de `uri`. Puede tardar: no se llama en el hilo de la interfaz.
pub fn read_document(app: &AndroidApp, uri: &str) -> io::Result<Document> {
    let spill_dir = app
        .internal_data_path()
        .ok_or_else(|| io::Error::other("la app no tiene carpeta propia"))?;
    let (name, mime, file) = open(app, uri)?;
    // La carpeta de datos se crea la primera vez que se pide desde Java.
    std::fs::create_dir_all(&spill_dir)?;
    let mut document = Document::read(name, file, &spill_dir)?;
    document.mime = mime;
    Ok(document)
}

/// Se queda con el permiso de `uri` para las próximas veces que se abra la app. `false` si quien lo
/// ha entregado no lo deja conservar («Abrir con», casi siempre).
pub fn keep_permission(app: &AndroidApp, uri: &str) -> bool {
    permission(app, uri, jni_str!("takePersistableUriPermission"))
}

/// Devuelve el permiso conservado de `uri`.
pub fn release_permission(app: &AndroidApp, uri: &str) {
    permission(app, uri, jni_str!("releasePersistableUriPermission"));
}

/// Pide `method` al `ContentResolver` para leer y escribir y, si no puede ser, solo para leer.
fn permission(app: &AndroidApp, uri: &str, method: &'static jni::strings::JNIStr) -> bool {
    let done = with_activity(app, |env, activity| {
        let resolver = resolver(env, activity)?;
        let uri = parse(env, uri)?;
        for flags in [READ_PERMISSION | WRITE_PERMISSION, READ_PERMISSION] {
            let done = env.call_method(
                &resolver,
                method,
                jni_sig!("(Landroid/net/Uri;I)V"),
                &[JValue::Object(&uri), JValue::Int(flags)],
            );
            match done {
                Ok(_) => return Ok(true),
                // `SecurityException`: ese permiso no se tiene o no se puede conservar.
                Err(_) => env.exception_clear(),
            }
        }
        Ok(false)
    });
    done.unwrap_or_else(|error| {
        log::warn!("no se puede cambiar el permiso conservado: {error}");
        false
    })
}

/// Quien ha entregado `uri` deja escribir en él («Abrir con», según la app que lo envía; el
/// selector, según el proveedor). Ver [`save::can_write`].
pub fn can_write(app: &AndroidApp, uri: &str) -> bool {
    let checked = with_activity(app, |env, activity| {
        let uri = parse(env, uri)?;
        let permission = env
            .call_method(
                activity,
                jni_str!("checkCallingOrSelfUriPermission"),
                jni_sig!("(Landroid/net/Uri;I)I"),
                &[JValue::Object(&uri), JValue::Int(WRITE_PERMISSION)],
            )?
            .i()?;
        let declared = declares_writing(env, activity, &uri).unwrap_or_else(|error| {
            env.exception_clear();
            log::warn!("no se puede saber si el proveedor admite escribir: {error}");
            None
        });
        let authority = env
            .call_method(
                &uri,
                jni_str!("getAuthority"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let resolver = resolver(env, activity)?;
        // 0 es `PackageManager.PERMISSION_GRANTED`.
        let granted = permission == 0;
        let writable = save::can_write(granted, declared, || {
            opens_for_writing(env, &resolver, &uri)
        });
        // El proveedor es la app que da el archivo: no dice nada del archivo ni de nadie.
        log::info!(
            "proveedor {}: permiso de escritura {}, declara admitirla {}, se puede escribir {}",
            string(env, authority)?.unwrap_or_default(),
            yes_or_no(Some(granted)),
            yes_or_no(declared),
            yes_or_no(Some(writable)),
        );
        Ok(writable)
    });
    checked.unwrap_or_else(|error| {
        log::warn!("no se puede saber si se puede escribir: {error}");
        false
    })
}

/// Si el documento se deja abrir para leer y escribir. No lo vacía ni escribe nada (`rw`; `w` y
/// `wt` sí lo vaciarían).
fn opens_for_writing(env: &mut Env, resolver: &JObject, uri: &JObject) -> bool {
    let Ok(descriptor) = descriptor(env, resolver, uri, "rw") else {
        return false;
    };
    if env
        .call_method(&descriptor, jni_str!("close"), jni_sig!("()V"), &[])
        .is_err()
    {
        env.exception_clear();
    }
    true
}

fn yes_or_no(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "sí",
        Some(false) => "no",
        None => "sin decirlo",
    }
}

/// Lo que declara el proveedor de un documento del selector (`Document.COLUMN_FLAGS`). `None` si no
/// es un documento o no lo dice.
fn declares_writing(
    env: &mut Env,
    activity: &JObject,
    uri: &JObject,
) -> jni::errors::Result<Option<bool>> {
    let is_document = env
        .call_static_method(
            jni_str!("android/provider/DocumentsContract"),
            jni_str!("isDocumentUri"),
            jni_sig!("(Landroid/content/Context;Landroid/net/Uri;)Z"),
            &[JValue::Object(activity), JValue::Object(uri)],
        )?
        .z()?;
    if !is_document {
        return Ok(None);
    }
    let resolver = resolver(env, activity)?;
    let flags = first_value(env, &resolver, uri, "flags")?;
    Ok(flags
        .and_then(|flags| flags.parse::<i32>().ok())
        .map(|flags| flags & SUPPORTS_WRITE != 0))
}

/// Sustituye todo el contenido del archivo de `uri`. Puede tardar: no se llama en el hilo de la
/// interfaz.
pub fn write_document(app: &AndroidApp, uri: &str, content: &[u8]) -> io::Result<()> {
    let written = with_activity(app, |env, activity| {
        let resolver = resolver(env, activity)?;
        let uri = parse(env, uri)?;
        // «wt»: vaciándolo antes.
        let descriptor = match descriptor(env, &resolver, &uri, "wt") {
            Ok(descriptor) => descriptor,
            Err(error) => return Ok(Err(error)),
        };
        // El descriptor sigue siendo del `ParcelFileDescriptor`: se escribe por una copia y al
        // cerrarlo después desde Java, quien da el archivo sabe que ha terminado.
        let fd = env
            .call_method(&descriptor, jni_str!("getFd"), jni_sig!("()I"), &[])?
            .i()?;
        // SAFETY: el descriptor está abierto hasta el `close` de más abajo.
        let written = unsafe { BorrowedFd::borrow_raw(fd) }
            .try_clone_to_owned()
            .and_then(|copy| write_all(File::from(copy), content));
        let closed = env.call_method(&descriptor, jni_str!("close"), jni_sig!("()V"), &[]);
        Ok(match closed {
            Ok(_) => written,
            Err(error) => written.and(Err(java_error(env, error))),
        })
    });
    written.map_err(io::Error::other)?
}

fn write_all(mut file: File, content: &[u8]) -> io::Result<()> {
    file.write_all(content)?;
    // Por si no lo ha vaciado al abrirlo. Una tubería no se puede recortar.
    if file.metadata().is_ok_and(|data| data.is_file()) {
        file.set_len(content.len() as u64)?;
    }
    // Que un disco lleno se sepa ahora. Una tubería no tiene nada que sincronizar.
    match file.sync_data() {
        Err(error) if error.kind() != io::ErrorKind::InvalidInput => Err(error),
        _ => Ok(()),
    }
}

/// Cierra la actividad: se vuelve a la app de la que se venía.
pub fn finish(app: &AndroidApp) {
    let activity_app = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        let finished = with_activity(&activity_app, |env, activity| {
            env.call_method(activity, jni_str!("finish"), jni_sig!("()V"), &[])
                .map(drop)
        });
        if let Err(error) = finished {
            log::warn!("no se puede cerrar la actividad: {error}");
        }
    }));
}

fn resolver<'local>(
    env: &mut Env<'local>,
    activity: &JObject,
) -> jni::errors::Result<JObject<'local>> {
    env.call_method(
        activity,
        jni_str!("getContentResolver"),
        jni_sig!("()Landroid/content/ContentResolver;"),
        &[],
    )?
    .l()
}

fn parse<'local>(env: &mut Env<'local>, uri: &str) -> jni::errors::Result<JObject<'local>> {
    let text = env.new_string(uri)?;
    env.call_static_method(
        jni_str!("android/net/Uri"),
        jni_str!("parse"),
        jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
        &[JValue::Object(&text)],
    )?
    .l()
}

/// El `ParcelFileDescriptor` de `uri`, abierto en `mode`.
fn descriptor<'local>(
    env: &mut Env<'local>,
    resolver: &JObject,
    uri: &JObject,
    mode: &str,
) -> io::Result<JObject<'local>> {
    let mode = env
        .new_string(mode)
        .map_err(|error| java_error(env, error))?;
    let descriptor = env
        .call_method(
            resolver,
            jni_str!("openFileDescriptor"),
            jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;"),
            &[JValue::Object(uri), JValue::Object(&mode)],
        )
        .and_then(|descriptor| descriptor.l())
        .map_err(|error| java_error(env, error))?;
    if descriptor.is_null() {
        return Err(io::ErrorKind::NotFound.into());
    }
    Ok(descriptor)
}

/// El nombre del archivo de `uri`.
pub fn name_of(app: &AndroidApp, uri: &str) -> String {
    let name = with_activity(app, |env, activity| {
        let resolver = resolver(env, activity)?;
        let uri = parse(env, uri)?;
        name(env, &resolver, &uri)
    });
    name.map_or_else(|_| display_name(None, None), |(name, _)| name)
}

/// El nombre del archivo y si quien lo entrega ha sabido darlo: entonces, lo tiene.
fn name(env: &mut Env, resolver: &JObject, uri: &JObject) -> jni::errors::Result<(String, bool)> {
    // Sin nombre no se deja de abrir: hay proveedores que no lo dan.
    let given = first_value(env, resolver, uri, "_display_name").unwrap_or_else(|error| {
        env.exception_clear();
        log::warn!("no se puede saber el nombre: {error}");
        None
    });
    let last = env
        .call_method(
            uri,
            jni_str!("getLastPathSegment"),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let last = string(env, last)?;
    let known = given.is_some();
    Ok((display_name(given.as_deref(), last.as_deref()), known))
}

/// El tipo que dice el proveedor (`text/csv`…). Sin él no se deja de abrir.
fn mime_type(env: &mut Env, resolver: &JObject, uri: &JObject) -> Option<String> {
    let asked = env
        .call_method(
            resolver,
            jni_str!("getType"),
            jni_sig!("(Landroid/net/Uri;)Ljava/lang/String;"),
            &[JValue::Object(uri)],
        )
        .and_then(|value| value.l())
        .and_then(|value| string(env, value));
    asked.unwrap_or_else(|error| {
        env.exception_clear();
        log::warn!("no se puede saber el tipo: {error}");
        None
    })
}

/// Pide al dueño de `uri` el nombre del archivo, su tipo y un descriptor para leerlo.
fn open(app: &AndroidApp, uri: &str) -> io::Result<(String, Option<String>, File)> {
    let opened = with_activity(app, |env, activity| {
        let resolver = resolver(env, activity)?;
        let uri = parse(env, uri)?;
        let (name, known) = name(env, &resolver, &uri)?;
        let mime = mime_type(env, &resolver, &uri);

        let descriptor = match descriptor(env, &resolver, &uri, "r") {
            Ok(descriptor) => descriptor,
            // Ha dicho cómo se llama y no lo da: no es que no esté.
            Err(error) if known && error.kind() == io::ErrorKind::NotFound => {
                return Ok(Err(io::ErrorKind::NotConnected.into()));
            }
            Err(error) => return Ok(Err(error)),
        };
        let fd = env
            .call_method(&descriptor, jni_str!("detachFd"), jni_sig!("()I"), &[])?
            .i()?;
        // SAFETY: `detachFd` entrega el descriptor: desde aquí solo lo cierra este `File`.
        let file = unsafe { File::from_raw_fd(fd) };
        Ok(Ok((name, mime, file)))
    });
    opened.map_err(io::Error::other)?
}

/// Lo que dice el proveedor del archivo en la columna `column`.
fn first_value(
    env: &mut Env,
    resolver: &JObject,
    uri: &JObject,
    column: &str,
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
    let mut found = None;
    if env
        .call_method(&cursor, jni_str!("moveToFirst"), jni_sig!("()Z"), &[])?
        .z()?
    {
        let column = env.new_string(column)?;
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
            found = string(env, value)?;
        }
    }
    env.call_method(&cursor, jni_str!("close"), jni_sig!("()V"), &[])?;
    Ok(found)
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
    // Solo la clase: el mensaje de Java puede llevar la ruta del archivo.
    log::warn!("excepción de Java: {}", class_name(env, &thrown));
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

/// El nombre de la clase de `thrown`.
fn class_name(env: &mut Env, thrown: &JObject) -> String {
    let name: jni::errors::Result<Option<String>> = (|| {
        let class = env.get_object_class(thrown)?;
        let name = env
            .call_method(
                &class,
                jni_str!("getName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        string(env, name)
    })();
    env.exception_clear();
    name.ok().flatten().unwrap_or_default()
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

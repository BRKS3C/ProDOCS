//! El permiso para ver los archivos del teléfono y dónde están sus almacenamientos.
//!
//! Desde Android 11 es «Acceso a todos los archivos», que se activa en los ajustes; en Android 8
//! a 10, el permiso de almacenamiento, que se concede en un aviso de Android.

use std::path::PathBuf;

use jni::objects::{JObject, JObjectArray, JString, JValue};
use jni::{Env, jni_sig, jni_str};
use slint::android::android_activity::AndroidApp;

use super::{parse, string, with_activity};
use crate::phone::Storage;

/// Desde esta versión el permiso se activa en los ajustes (Android 11).
const ALL_FILES: i32 = 30;
/// `PackageManager.PERMISSION_GRANTED`.
const GRANTED: i32 = 0;
/// El número de la petición del permiso. Su respuesta no se espera: al volver se mira.
const TO_SEARCH: i32 = 3;
const READ: &str = "android.permission.READ_EXTERNAL_STORAGE";
const WRITE: &str = "android.permission.WRITE_EXTERNAL_STORAGE";
/// Archivo de la carpeta de la app que dice que el permiso ya se pidió alguna vez.
const ASKED: &str = "permiso-pedido";

fn sdk(env: &mut Env) -> jni::errors::Result<i32> {
    env.get_static_field(
        jni_str!("android/os/Build$VERSION"),
        jni_str!("SDK_INT"),
        jni_sig!("I"),
    )?
    .i()
}

/// Si la app puede ver los archivos del teléfono.
pub fn allowed(app: &AndroidApp) -> bool {
    let allowed = with_activity(app, |env, activity| {
        if sdk(env)? >= ALL_FILES {
            env.call_static_method(
                jni_str!("android/os/Environment"),
                jni_str!("isExternalStorageManager"),
                jni_sig!("()Z"),
                &[],
            )?
            .z()
        } else {
            let permission = env.new_string(READ)?;
            let state = env
                .call_method(
                    activity,
                    jni_str!("checkSelfPermission"),
                    jni_sig!("(Ljava/lang/String;)I"),
                    &[JValue::Object(&permission)],
                )?
                .i()?;
            Ok(state == GRANTED)
        }
    });
    allowed.unwrap_or_else(|error| {
        log::warn!("no se puede saber si hay permiso para buscar: {error}");
        false
    })
}

/// Para qué se pide, y qué va a pasar al aceptar.
pub fn explanation(app: &AndroidApp) -> &'static str {
    let in_settings = with_activity(app, |env, _| Ok(sdk(env)? >= ALL_FILES)).unwrap_or(true);
    if in_settings {
        "Para encontrar tus archivos por su nombre, ProDOCS necesita permiso para verlos. Se \
         abrirán los ajustes: activa el permiso y vuelve. Nada sale del móvil: ni los archivos \
         ni sus nombres."
    } else {
        "Para encontrar tus archivos por su nombre, ProDOCS necesita permiso para verlos. \
         Android te lo va a preguntar. Nada sale del móvil: ni los archivos ni sus nombres."
    }
}

/// Lleva a conceder el permiso. Al volver a la app se mira si se tiene ([`allowed`]).
pub fn ask(app: &AndroidApp) {
    let asked_before = app.internal_data_path().map(|folder| folder.join(ASKED));
    let activity_app = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        let asked = with_activity(&activity_app, |env, activity| {
            let asked = if sdk(env)? >= ALL_FILES {
                open_all_files_settings(env, activity)
            } else {
                request_storage(env, activity, asked_before.as_deref())
            };
            if asked.is_err() {
                env.exception_clear();
            }
            asked
        });
        if let Err(error) = asked {
            log::warn!("no se puede pedir el permiso para buscar: {error}");
        }
    }));
}

/// La página de ajustes de «Acceso a todos los archivos» de esta app o, si no la hay, la lista de
/// todas.
fn open_all_files_settings(env: &mut Env, activity: &JObject) -> jni::errors::Result<()> {
    let mine = open_settings(
        env,
        activity,
        "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION",
        true,
    );
    if mine.is_ok() {
        return Ok(());
    }
    env.exception_clear();
    open_settings(
        env,
        activity,
        "android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION",
        false,
    )
}

/// Pide el permiso de almacenamiento. Si ya no se puede preguntar (se negó dos veces), lleva a los
/// ajustes de la app, que es donde queda darlo.
fn request_storage(
    env: &mut Env,
    activity: &JObject,
    asked_before: Option<&std::path::Path>,
) -> jni::errors::Result<()> {
    let permission = env.new_string(WRITE)?;
    // Falso antes de preguntar por primera vez y también cuando ya no se va a preguntar.
    let explainable = env
        .call_method(
            activity,
            jni_str!("shouldShowRequestPermissionRationale"),
            jni_sig!("(Ljava/lang/String;)Z"),
            &[JValue::Object(&permission)],
        )?
        .z()?;
    if !explainable && asked_before.is_some_and(std::path::Path::exists) {
        return open_settings(
            env,
            activity,
            "android.settings.APPLICATION_DETAILS_SETTINGS",
            true,
        );
    }
    if let Some(mark) = asked_before {
        // La carpeta puede no estar todavía: sin la marca solo se vuelve a preguntar.
        if let Err(error) = mark
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(mark, []))
        {
            log::warn!("no se puede apuntar que se ha pedido: {:?}", error.kind());
        }
    }
    let read = env.new_string(READ)?;
    let permissions = JObjectArray::<JString>::new(env, 2, &read)?;
    permissions.set_element(env, 1, &permission)?;
    env.call_method(
        activity,
        jni_str!("requestPermissions"),
        jni_sig!("([Ljava/lang/String;I)V"),
        &[JValue::Object(&permissions), JValue::Int(TO_SEARCH)],
    )?;
    Ok(())
}

/// Abre la pantalla de ajustes `action`, de esta app si `own`.
fn open_settings(
    env: &mut Env,
    activity: &JObject,
    action: &str,
    own: bool,
) -> jni::errors::Result<()> {
    let action = env.new_string(action)?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&action)],
    )?;
    if own {
        let package = env
            .call_method(
                activity,
                jni_str!("getPackageName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let package = string(env, package)?.unwrap_or_default();
        let uri = parse(env, &format!("package:{package}"))?;
        env.call_method(
            &intent,
            jni_str!("setData"),
            jni_sig!("(Landroid/net/Uri;)Landroid/content/Intent;"),
            &[JValue::Object(&uri)],
        )?;
    }
    env.call_method(
        activity,
        jni_str!("startActivity"),
        jni_sig!("(Landroid/content/Intent;)V"),
        &[JValue::Object(&intent)],
    )?;
    Ok(())
}

/// Los almacenamientos donde buscar: el del teléfono y las tarjetas que haya puestas.
pub fn storages(app: &AndroidApp) -> Vec<Storage> {
    let found = with_activity(app, |env, activity| {
        // Android da la carpeta propia de la app en cada uno: de ahí sale su raíz.
        let null = JObject::null();
        let folders = env
            .call_method(
                activity,
                jni_str!("getExternalFilesDirs"),
                jni_sig!("(Ljava/lang/String;)[Ljava/io/File;"),
                &[JValue::Object(&null)],
            )?
            .l()?;
        let folders = env.cast_local::<JObjectArray>(folders)?;
        let mut roots: Vec<PathBuf> = Vec::new();
        for index in 0..folders.len(env)? {
            let folder = folders.get_element(env, index)?;
            // Una tarjeta que se está quitando no da nada.
            if folder.is_null() {
                continue;
            }
            let path = env
                .call_method(
                    &folder,
                    jni_str!("getAbsolutePath"),
                    jni_sig!("()Ljava/lang/String;"),
                    &[],
                )?
                .l()?;
            if let Some(path) = string(env, path)?
                && let Some((root, _)) = path.split_once("/Android/")
            {
                roots.push(root.into());
            }
        }
        Ok(roots)
    });
    let roots = found.unwrap_or_else(|error| {
        log::warn!("no se puede saber dónde buscar: {error}");
        Vec::new()
    });
    // El primero es el del teléfono.
    let cards = roots.len().saturating_sub(1);
    roots
        .into_iter()
        .enumerate()
        .map(|(index, path)| Storage {
            path,
            name: match index {
                0 => String::new(),
                _ if cards == 1 => "Tarjeta SD".to_owned(),
                _ => format!("Tarjeta SD {index}"),
            },
        })
        .collect()
}

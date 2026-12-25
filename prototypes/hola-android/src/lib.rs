//! Prototipo mínimo de ProDOCS en Android: una `NativeActivity` escrita solo en Rust que pinta
//! la pantalla de un color y escribe «ProDOCS hola» en logcat.

#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "android", test))]
mod paint;

# Informe de tests — feat/preparar-publicacion

- **Fecha**: 2026-12-26
- **Rama**: `feat/preparar-publicacion`
- **Commit**: `a7c43ae`
- **Qué cambia**: lo necesario para publicar la app. Avisos de terceros completos, `README.md`
  con la insignia de Slint y un APK sin rutas del PC. El código de la app no cambia; cambia cómo
  se compila.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | Y el de Android (`cargo ndk … clippy`) |
| `cargo test --workspace` | ✅ | 427 tests, 427 pasan |
| Guion de empaquetado | ✅ | APK de `x86_64` y `arm64-v8a`, y el de `-Fast`, sin rutas del PC |
| Tests en Android (`tests/android/`) | ✅ | En el nubia: `run-on-emulator.ps1 -Device` y `open-with.ps1` |
| Prueba manual en la app | ✅ | Captura del inicio tras instalar el APK nuevo (141 ms en frío) |

## Tests nuevos o modificados

En `tests/integration/notices.rs`:

- `cada_crate_del_apk_sale_en_los_avisos_de_terceros`: cada crate que se enlaza en el APK está
  en `THIRD_PARTY_NOTICES.md` con su versión.
- `los_avisos_llevan_lo_que_va_dentro_sin_ser_una_crate`: Skia y sus bibliotecas, la biblioteca
  estándar de Rust, lo del NDK y las frases que piden FreeType y libjpeg.
- `la_pagina_de_descarga_lleva_la_insignia_de_slint_y_los_avisos`.

Con los avisos anteriores, los dos primeros fallaban. La comprobación de rutas del guion también
se probó antes del arreglo: el APK anterior llevaba 427 apariciones en la librería.

Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- La biblioteca estándar: sus avisos en HTML no nombran todas las crates que lleva dentro
  (`addr2line`, por ejemplo). Las licencias se leen del código que instala `rust-src`.

## Veredicto

✅ Se fusiona con `main`.

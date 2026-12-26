# Informe de tests — feat/guion-emulador

- **Fecha**: 2026-12-25
- **Rama**: `feat/guion-emulador`
- **Commit**: `2a83f41`
- **Qué cambia**: guiones para empaquetar un APK sin Gradle (`tools/build-apk.ps1`) y para
  probarlo en el emulador o en el móvil (`tests/android/run-on-emulator.ps1`).

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | En `prototypes/hola-android` (rama `proto/hola-android`); `main` aún no tiene código Rust |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | En el PC y para `x86_64` y `arm64-v8a` |
| `cargo test --workspace` | ✅ | 1 test, 1 pasa |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API37` y móvil (nubia, Android 16, `arm64-v8a`) |
| Prueba manual en la app | ✅ | Capturas y logcat revisados; ciclo de vida completo en los dos |
| Revisión de seguridad (`security-audit`) | no hecha | El usuario pidió no hacerla en esta tarea |

## Tests nuevos o modificados

- `rellena_todos_los_pixeles_de_la_linea_con_el_color` (prototipo): el relleno de una línea.
- `prototypes/hola-android/test-lifecycle.ps1`: la app sigue pintada y viva tras Inicio, giro,
  pantalla apagada (solo emulador), modo oscuro, toques, Atrás y actividad recreada; sin ANR ni
  fallos, y sin gastar CPU en reposo.
- Casos negativos del guion: con un texto y un color que no están, y con una app que hace
  `panic`, sale con error.

Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- `-Abi x86_64,arm64-v8a` llegaba como un solo texto: se separa por comas.
- El guion decía «OK» aunque el arranque no fuera en frío (5 de 6 veces al reinstalar con la
  app abierta): se cierra la app antes de instalar y se exige `LaunchState: COLD`. Después, 8
  de 8 en frío.
- En el móvil no salía el log de la app (`log.tag=S` de fábrica): se activan las etiquetas
  necesarias mientras dura la prueba.
- En una pasada del móvil, un vídeo en ventana flotante tapaba un punto de la pantalla. La
  prueba no se cambió: se repitió sin el vídeo y pasó.

## Veredicto

✅ Se fusiona con `main`.

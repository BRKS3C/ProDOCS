# Informe de tests — feat/actualizarse-sola

- **Fecha**: 2026-12-26
- **Rama**: `feat/actualizarse-sola`
- **Commit**: `53522e6`
- **Qué cambia**: la app busca, descarga e instala sola la versión nueva publicada.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | también para `arm64-v8a` |
| `cargo test --workspace` | ✅ | 456 tests, 456 pasan, 0 fallan |
| Tests en Android (`tests/android/`) | ✅ | emulador `ProDOCS_API37`: `open-with`, `pick-file` y `edit-save` |
| Prueba manual en la app | ✅ | emulador, ver abajo; en el móvil no se ha probado |

Con una 0.1.9 compilada para la prueba, contra la 0.2.0 publicada:

- Con confirmación: pide el permiso, al darlo pregunta «¿Actualizar?», instala y vuelve a abrirse.
- Rechazada: no vuelve a preguntar por esa versión.
- Sin confirmación: con la app a la vista no hace nada; al salir se instala sin mostrar nada.
- Con un archivo abierto no instala; al cerrarlo y salir, sí.
- Sin red: abre igual y el motivo queda en el registro.

## Tests nuevos o modificados

- `prodocs_core::update`: comparar versiones, leer la respuesta de GitHub (y desconfiar de ella),
  comprobar lo descargado, cuándo instalar y cuándo no insistir, y qué actividad manda.

Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- Android bloqueaba el aviso del instalador («BAL blocked»): se autoriza al crear el
  `PendingIntent`.
- Un «Abrir con» estando en el inicio instalaba la versión nueva y cerraba la app recién abierto el
  archivo. Reproducido en el emulador; test `the_previous_activity_stopping_is_not_leaving_the_app`
  y arreglo.

## Veredicto

✅ Se fusiona con `main`.

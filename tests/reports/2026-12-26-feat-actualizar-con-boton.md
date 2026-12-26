# Informe de tests — feat/actualizar-con-boton

- **Fecha**: 2026-12-26
- **Rama**: `feat/actualizar-con-boton`
- **Commit**: `4fda662` (código)
- **Qué cambia**: la app nunca se actualiza sola. Al abrirse solo pregunta por la última versión;
  descargar e instalar, solo al tocar «Actualizar». El orden pasa de la app (solo Android) a
  `prodocs_core::update::Updater`, para probarlo en el PC.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | |
| `cargo test --workspace` | ✅ | 758 tests, 758 pasan (251 de la app, 353 del núcleo, 100 de integración y 54 de ida y vuelta) |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API36`, Android 16 (el móvil no estaba conectado), a mano: no hay guion de la actualización. Clippy de Android, sin avisos |
| Prueba manual en la app | ✅ | El código nuevo compilado como 0.12.0 contra la 0.13.0 publicada (abajo). Sin cierres en `logcat` |

## Probado en el emulador

- Con el permiso de instalar ya dado (antes se instalaba sola al salir): abrir, ver el botón,
  salir y volver, dos veces. Sigue la 0.12.0 y no se descarga nada.
- Sin red, al tocar el botón: «No se ha podido descargar».
- Con la red de vuelta y sin el permiso: descarga y Android pregunta. Al cancelar no sale ningún
  mensaje, el botón sigue, salir y volver no reintenta, y otro toque vuelve a preguntar.
- Con el permiso: tocar, ver la barra y abrir el selector mientras descarga. No instala con el
  selector delante; al volver instala la 0.13.0.

## Tests nuevos o modificados

Todos en `prodocs-core`, `update.rs`. Nuevos:

- `with_a_newer_version_nothing_is_downloaded_or_installed_by_itself`: con una versión mayor sale
  el botón y no se instala en ninguna situación.
- `tapping_the_button_downloads_and_then_installs`: descarga, instala y no lo hace dos veces.
- `leaving_the_app_after_tapping_does_not_forget_it`
- `if_the_download_fails_it_is_said_and_can_be_tried_again`
- `cancelling_androids_confirmation_leaves_the_button_working`: cancelar no se repite solo.
- `a_confirmation_left_halfway_is_abandoned_and_asked_again`
- `if_handing_it_over_fails_the_button_works_again`
- `a_question_that_cannot_be_asked_now_waits_for_the_home_screen`
- `a_withdrawn_version_is_not_installed`
- `each_opening_starts_from_scratch`: la vez siguiente tampoco se descarga ni se instala.

Se adapta el programa a los tests, no los tests al programa. **Tests que exigían que la app se
instalara sola**, cambiados para exigir lo contrario (pedido en el prompt 23):

- `when_android_must_ask_it_asks_with_the_app_in_view` y
  `when_it_needs_not_ask_it_waits_until_the_app_is_left` → `with_a_newer_version_nothing_…`.
- `a_declined_version_is_not_offered_again_but_the_next_one_is` y
  `it_asks_only_once_per_version` → `cancelling_androids_confirmation_…` y
  `each_opening_starts_from_scratch`.
- `if_installing_without_asking_did_not_work_it_asks` → `if_handing_it_over_fails_…`.

**Quitados con el código que probaban**, que solo servía para instalar sola:

- `what_was_tried_is_remembered`: el historial de lo ya intentado (`History`), para no insistir.
  Sin instalar sola no se insiste.
- `it_opens_again_if_it_was_asked_for_or_done_in_view`: distinguía la instalación pedida de la
  hecha al salir (`reopens`). Ahora todas son pedidas y todas piden volver a abrirse.

**Mismo nombre y misma exigencia**, expresada sobre `Updater` porque `next_step` ya no existe:
`the_same_or_an_older_version_is_never_installed` (ahora además sin botón) y
`nothing_is_installed_while_something_could_be_lost` (ahora con la actualización ya pedida).

Los demás tests no se han tocado.

## Fallos y cómo se resolvieron

- (ninguno)

## Veredicto

✅ Se fusiona con `main`

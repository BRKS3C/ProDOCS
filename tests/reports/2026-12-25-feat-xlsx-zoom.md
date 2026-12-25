# Informe de tests — feat/xlsx-zoom

- **Fecha**: 2026-12-25
- **Rama**: `feat/xlsx-zoom`
- **Commit**: `76ad25d`
- **Qué cambia**: la hoja de Excel se amplía y se reduce con dos dedos, del 50 % al 200 %.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También `cargo ndk -t x86_64 … clippy` |
| `cargo test --workspace` | ✅ | 330 tests, 330 pasan, 0 fallan (119 de la app, 157 del núcleo, 36 de integración y 18 de ida y vuelta) |
| `tests/android/zoom.ps1` | ✅ | Emulador `ProDOCS_API37`, 4 de 4: 50 %, 200 %, 144 % entre medias y sigue en marcha |
| `tests/android/view-xlsx.ps1` | ✅ | Emulador, 9 de 9, como antes |
| Prueba manual en la app | ✅ | Capturas del emulador al 100, 50 y 200 %. En el nubia (APK de release), un pellizco de `monkey` dejó la hoja al 50 % (registro) |

**No probado**: `zoom.ps1` en el móvil (se estaba usando y no se le quitó la pantalla) ni el
pellizco con dedos de verdad.

## Tests nuevos o modificados

Todos nuevos, en `crates/prodocs-app/src/ui_tests/book/zoom.rs`, con toques dedo a dedo como los
de Android:

- `closing_the_fingers_shows_more_of_the_sheet_and_opening_them_less`: reducida caben más
  columnas y filas; ampliada, menos, sin huecos.
- `the_zoom_stays_between_half_and_double`: límites del 50 % y el 200 %, sin tramo muerto.
- `the_zoom_is_as_much_as_the_fingers_open_however_many_steps_they_take`: la razón exacta.
- `what_is_between_the_fingers_does_not_jump`: también si los dedos se desplazan.
- `the_zoom_belongs_to_the_workbook_and_another_one_starts_at_100`.
- `searching_and_leaving_the_search_keep_the_zoom_and_the_place`.
- `frozen_rows_and_merged_blocks_stay_in_their_place_at_any_zoom`.
- `a_frozen_column_stays_when_zoomed_unless_it_leaves_no_room`.
- `pinching_over_the_frozen_column_does_not_scroll_the_rest`.
- `closing_the_fingers_at_the_end_of_a_sheet_leaves_no_gap`.
- `a_sheet_left_at_its_end_has_no_gap_after_zooming_out_in_another`.
- `a_pinch_after_a_flick_leaves_the_sheet_still`.
- `one_finger_still_drags_the_sheet_after_a_pinch`.

`tests/android/zoom.ps1` es nuevo. Ningún test existente se ha cambiado.

Cuatro de los tests nuevos estaban mal planteados al escribirlos y se corrigieron antes de su
primer commit, sin bajar lo que piden: contaban columnas y filas con la hoja en sitios distintos
(ahora, desde el principio), usaban un libro demasiado estrecho para desplazarlo (ahora, uno
propio) y buscaban una columna que el arrastre ya había sacado de la vista.

## Fallos y cómo se resolvieron

- **Inercia**: si un dedo lanzaba la hoja y se apoyaba el otro, seguía moviéndose bajo ellos.
  Asignar el desplazamiento sobre sí mismo no la paraba; `scroll-to`, sí.
- **Ampliación exagerada** (de Slint 1.19.1): su `scale` llegaba a 23 con los dedos abiertos unas
  4 veces. Se reconstruye la razón real (ver `SKILLS.md`).
- **Guion de Android**: `sendevent` no puede escribir en la pantalla del móvil y `monkey` manda
  los pasos de golpe (se quedaba en 135 %). Se usa `uinput`.

## Veredicto

✅ Se fusiona con `main`.

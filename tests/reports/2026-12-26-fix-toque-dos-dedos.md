# Informe de tests — fix/toque-dos-dedos

- **Fecha**: 2026-12-26
- **Rama**: `fix/toque-dos-dedos`
- **Commit**: `141ad27`
- **Qué cambia**: apoyar dos dedos ya no abre el editor de una línea (ni el aviso de solo
  lectura), ni el de una celda de Excel.

## La causa

- Al apoyar el segundo dedo, Slint finge que se suelta el primero y, al levantar uno, que el que
  queda se apoya. El visor de texto usaba `clicked`, que contaba las dos cosas como un toque.
- El mismo fallo estaba en la hoja de Excel con dos dedos quietos (sin pellizco): los tests solo
  probaban el pellizco.
- El toque de un solo dedo pasa a `ui/tap.slint`, que usan las dos vistas.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | |
| `cargo test --workspace` | ✅ | 459 tests, 459 pasan |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API37`: `zoom.ps1` (4 de 4) |
| Prueba manual en la app | ✅ | Emulador: ver abajo |

A mano, en el emulador, con una pantalla táctil virtual (`uinput`, como en `zoom.ps1`): cinco
gestos de dos dedos quietos sobre un texto (a la vez y separados 150 ms, levantados en los dos
órdenes) no abren nada; después, un solo dedo abre el aviso de solo lectura.

El móvil no estaba conectado: sin probar en él.

## Tests nuevos o modificados

- `two_fingers_on_a_text_open_no_line`: dos dedos, con y sin permiso para escribir, en todas las
  combinaciones de retraso, separación, orden y pausa. Fallaba antes del arreglo.
- `two_fingers_on_a_sheet_open_no_cell`: lo mismo sobre la hoja. Fallaba antes del arreglo.
- `after_two_fingers_one_finger_still_opens_the_line`: después sigue funcionando un dedo.

Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- El primer arreglo no bastaba: el toque del primer dedo llega retrasado, después del segundo, y
  el número del dedo del gesto anterior quedaba guardado. Lo cazaron los tests nuevos.

## Veredicto

✅ Se fusiona con `main`

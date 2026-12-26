# Informe de tests — feat/abrir-archivos

- **Fecha**: 2026-12-25
- **Rama**: `feat/abrir-archivos`
- **Commit**: `52f11a6` (código probado; después solo cambian documentos)
- **Qué cambia**: la app recibe archivos con «Abrir con» y con el selector de Android (botón
  «Abrir archivo» del inicio), los lee enteros y muestra su nombre y tamaño. Entra la única clase
  Java propia, `MainActivity`.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También para Android (`cargo ndk … clippy`), y sin avisos de Slint |
| `cargo test --workspace` | ✅ | 88 tests, 88 pasan (49 de la app y 39 de `prodocs-core`) |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API37`, APK *release* `x86_64`: `pick-file.ps1` y `open-with.ps1` |
| Prueba manual en la app | ✅ | Ver abajo |

El móvil no estaba conectado. «Abrir con» se probó antes en él (parte 1 del prompt, `PROGRESS.md`);
**el selector todavía no se ha probado en el móvil**.

**Selector** (`pick-file.ps1`, 8 de 8):

- Cuatro archivos con sus bytes exactos: uno con «ñ» en el nombre, uno vacío, un binario de
  100 MB (190 ms) y uno de texto. Atrás vuelve al inicio.
- Cancelar el selector no abre nada.
- Ir a Inicio y volver no lee el archivo otra vez.
- Con el selector abierto se mata el proceso (`am kill`): el archivo llega igual al proceso nuevo,
  y Atrás vuelve al inicio y después sale.

**«Abrir con»** (`open-with.ps1`): cinco archivos (uno de 100 MB) con sus bytes exactos, una sola
actividad viva y aviso para uno que no existe. Android ofrece ProDOCS para texto y para un tipo
desconocido.

**A mano**: el inicio en vertical, con el teclado abierto, y en apaisado con modo oscuro (el botón
se ve entero y abre el selector). Capturas en `tests/android/out/05-*`, que no se suben.

## Tests nuevos o modificados

Del selector:

- `the_start_screen_has_a_button_that_asks_for_a_file`
- `system_back_on_a_picked_file_returns_to_the_start_screen`
- `a_file_from_another_app_after_a_picked_one_still_returns_to_that_app`
- `a_file_still_being_read_does_not_come_back_after_leaving_its_screen`
- `only_the_last_requested_file_is_shown`
- `if_the_file_picker_cannot_be_shown_the_screen_says_so`
- `in_landscape_the_open_button_is_still_fully_on_screen`
- `with_a_query_it_does_not_deny_that_files_can_be_opened`

De «Abrir con» (parte 1): los de `document.rs` y los de la pantalla del archivo en `ui_tests.rs`.

Ningún test existente se ha cambiado. En los guiones de Android solo cambia el nombre de la
actividad.

## Fallos y cómo se resolvieron

- **Atrás no llegaba a la app si nada había recibido el foco**: con el proceso recién arrancado
  tras el selector, habría cerrado la app en vez de volver al inicio. Lo detectaron dos tests;
  ahora la pantalla tiene el foco desde el principio.
- **En apaisado el botón quedaba cortado**: lo detectó un test; con poca altura el inicio
  prescinde del dibujo.
- **Bucle de cálculo en el arreglo anterior** (aviso de Slint): roto dando posición propia al
  contenedor.
- **El guion del selector no encontraba el binario**: Android no pone en «Recientes» lo que no
  reconoce. El guion navega hasta Descargas; la app no cambia.

## Decisiones tomadas al implementar

- Con poca altura (menos de 480 dp útiles) el inicio no muestra el dibujo.
- El mensaje de buscar sin archivo pasa a «Esta versión todavía no abre archivos para buscar en
  ellos»: el anterior decía que no abría archivos, y ya los abre.

## Veredicto

✅ Se fusiona con `main`.

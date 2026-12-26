# Informe de tests — feat/buscar-movil

- **Fecha**: 2026-12-26
- **Rama**: `feat/buscar-movil`
- **Commit**: el que añade este informe.
- **Qué cambia**: buscar en todo el teléfono desde la lupa del inicio (`prompts/25` y `26`): el
  permiso, los resultados bajo «Recientes» y abrir, editar y guardar lo encontrado.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | en el PC y para `x86_64-linux-android` |
| `cargo test --workspace` | ✅ | 852 tests, 852 pasan, 0 fallan, 0 ignorados |
| `tests/android/view-phone-search.ps1` | ✅ 25 de 25 | `ProDOCS_API37` (emulador; el móvil no estaba conectado) |
| Android 10 (permiso de almacenamiento) | ✅ a mano | emulador de API 29, creado para esto y borrado después |
| Prueba manual en la app | ✅ | capturas revisadas |

Lo que hace el guion: sin permiso no se recorre nada; el botón explica para qué es y abre la
página de ajustes de la app; con permiso salen los archivos por nombre y por extensión; se abren
por su ruta un texto, un XLSX, un CSV, un DOCX, un PDF, un PNG y uno en una carpeta honda
(inventados) y un XLSX, un XLS, un CSV de 3,2 MB, un DOCX, un PDF, un JPG y un ZIP **reales**,
buscados en el navegador y no subidos al repositorio; se edita uno, se guarda y se compara byte a
byte; se reabre desde «Recientes»; lo que aparece con la app en segundo plano sale al volver; y
ningún nombre llega al registro.

Además, a mano en el emulador:

- **30.000 archivos** en 100 carpetas: recorrerlos, 1,5 s; la primera letra, 30.003 resultados en
  2,6 ms; la app ocupa 57 MB.
- El teclado en pantalla escribe «cuadrante.xlsx» sin correcciones. Con el teclado abierto se
  desplaza la lista, se abre un resultado (el teclado se cierra) y Atrás vuelve al mismo sitio.

En **Android 10**, a mano: el aviso propio y el de Android; negar, negar «y no volver a
preguntar» y que el botón lleve entonces a los ajustes de la app; activarlo allí y que al volver
se encuentren los archivos; concederlo desde el aviso; abrir un texto por su ruta, editarlo y
guardarlo (comprobado byte a byte, con sus `CRLF`). Android 8 y 9 usan el mismo camino y no se
han probado.

El guion de Android 16/17 se pasó antes de añadir el hueco de 8 dp bajo la caja; el hueco se ha
mirado después en Android 10.

## Tests nuevos o modificados

Nuevos en esta sesión (con los 28 de la lógica, `prompts/25`):

- `ui_tests/phone.rs` (22): el botón sin permiso y su explicación; Atrás la cierra; los
  resultados por nombre y extensión con su carpeta; la lista se llena mientras se recorre; los
  recientes van primero; tocar y volver; un recorrido nuevo no hace parpadear y uno anulado no
  cuenta; sin permiso se olvida; 50.000 resultados preparan solo las filas que se ven; barras,
  teclado y botones de 48 dp; un archivo del teléfono en «Recientes».
- `local.rs` (5): leer y escribir por ruta sin crear lo que ya no está.
- `recent.rs` (2): la ruta se recuerda; una ruta que no es absoluta se descarta.

Se adapta el programa a los tests, no los tests al programa (`CLAUDE.md`, "Regla de oro").
Ningún test que existiera antes de esta rama se ha cambiado.

## Fallos y cómo se resolvieron

- La lista no se refrescaba con lo que llegaba mientras se recorría (temporizador de la interfaz
  arrancado un paso tarde): el temporizador pasa a Rust. El test no cambió.
- En el emulador, lo que teclea `adb` se autocorregía («-notas» quedaba en « not as»): es la
  corrección del teclado físico; con el teclado en pantalla no pasa. Los archivos del guion (nuevo)
  llevan números en vez de palabras.
- El guion (nuevo) esperaba una comprobación menos de las que hace.
- Al desplazar, las filas quedaban pegadas a la caja de búsqueda y parecían meterse debajo: hueco
  de 8 dp.
- En Android 10 salió un recorrido de 0 archivos: lo causaba la prueba (`pm grant` después de «no
  volver a preguntar» deja `appops` en `ignore`). Concediéndolo como una persona, desde el aviso o
  los ajustes, encuentra los archivos. No se cambió el programa.

## Veredicto

✅ Se fusiona con `main`.

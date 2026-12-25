# Informe de tests — feat/visor-basico

- **Fecha**: 2026-12-25
- **Rama**: `feat/visor-basico`
- **Commit**: `f697d4a`
- **Qué cambia**: los archivos se ven. El tipo se decide por el contenido; el texto se muestra
  con sus líneas partidas y lo demás en hexadecimal, con búsqueda con enfoque en los dos.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También `cargo ndk … clippy` para Android |
| `cargo test --workspace` | ✅ | 151 tests (88 del núcleo y 63 de la app), 151 pasan |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API37`: `view-files.ps1` 13 de 13, `open-with.ps1` y `pick-file.ps1` (8 de 8) |
| Prueba manual en la app | ✅ | Capturas revisadas; giro y Atrás con búsqueda |
| Móvil | no aplica | No estaba conectado |

## Medidas (emulador, archivos sintéticos)

| Archivo | Leer | Preparar | Filas | Letra más lenta al buscar | Memoria |
| --- | --- | --- | --- | --- | --- |
| Registro de 53,8 MB | 125 ms | 424 ms | 1.394.100 | 266 ms (la primera; luego ≤ 83) | 118 MB; 171 buscando |
| JSON de una línea, 5,2 MB | 20 ms | 51 ms | 116.509 | 49 ms | 58 MB |
| Binario de 52,4 MB | 85 ms | 0 ms | 6.553.600 | 93 ms | 54 MB; 98 buscando |

La primera letra en un archivo enorme tarda porque prepara el índice. En el móvil está sin
medir.

## Tests nuevos o modificados

- Nuevos: detección (`detect.rs`), vista de texto (`text.rs`), hexadecimal (`hex.rs`), vista
  común (`view.rs`), visor en la interfaz (`ui_tests.rs`, desde «El visor») y
  `tests/android/view-files.ps1`.

Tests que ya existían y cambian, **aprobados por el usuario el 2026-12-25** antes de tocarlos,
porque exigían algo que este cambio hace falso:

- `home.rs`, `a_query_is_quoted_as_written_with_accents_and_enie` y
  `with_a_query_it_does_not_deny_that_files_can_be_opened` (ahora
  `with_a_query_it_says_to_open_a_file_to_search_in_it`): el inicio dice «Abre un archivo para
  buscar en él.» en vez de que la app todavía no busca en archivos.
- `ui_tests.rs`, `an_opened_file_shows_its_name_and_size_and_says_it_cannot_be_seen_yet` (ahora
  `an_opened_file_shows_its_name_size_and_content`): exige ver el contenido. Su primera versión
  nueva daba por hecho que todo cabía en una pantalla; antes de subirla pasó a mirar las filas
  visibles y, aparte, todas las del modelo.
- `document.rs`, `the_summary_says_the_size_and_that_the_content_cannot_be_seen_yet`: se quita
  con su función; lo cubre `a_text_document_shows_its_content_its_size_and_that_it_is_read_only`.

Dos errores en pruebas escritas hoy, corregidos **con permiso del usuario**:

- `hex.rs`, `as_many_bytes_as_fit_on_the_screen`: medía bytes (`len()`) y no caracteres; el «·»
  ocupa dos.
- `view-files.ps1`: esperaba 250 filas al buscar «error»; son 250 líneas, o sea 500 filas.

## Fallos y cómo se resolvieron

- Un archivo que llegaba con el teclado puesto dejaba en blanco su hueco (ya pasaba antes del
  visor). Se piden los márgenes al recibir el foco; `view-files.ps1` lo comprueba, y se vio
  fallar en las capturas de la pasada anterior al arreglo.
- La primera letra buscada en el registro de 53 MB tardaba 702 ms: ahora, 266.

## Veredicto

✅ Se fusiona con `main`

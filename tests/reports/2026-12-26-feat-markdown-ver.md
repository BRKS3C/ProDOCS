# Informe de tests — feat/markdown-ver

- **Fecha**: 2026-12-26
- **Rama**: `feat/markdown-ver`
- **Commit**: `4ccb663`
- **Qué cambia**: un Markdown se ve con su formato, un botón pasa al texto para editarlo y
  guardarlo, y la búsqueda deja solo las secciones que coinciden.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | también para `x86_64-linux-android` |
| `cargo test --workspace` | ✅ | 669 tests, 669 pasan, 0 fallan |
| Tests en Android (`tests/android/`) | ✅ | `view-markdown.ps1`, 12 de 12, en el emulador `ProDOCS_API37` (el móvil no estaba conectado) |
| Prueba manual en la app | ✅ | capturas revisadas: formato, búsqueda, texto, edición, guardado, uno de 8,3 MB y uno que pasa del límite |

En el emulador: uno de 1,5 MB (80.120 piezas) se prepara en 0,3 s y ocupa 90 MB; uno de 8,3 MB
(437.040 piezas), en 0,9 s y 239 MB, y cada letra que se busca tarda como mucho 29 ms. Uno de
8,5 MB se ve como texto.

## Tests nuevos o modificados

- `markdown.rs` (núcleo): títulos, aspectos, enlaces, listas y tareas, citas, código, rayas,
  imágenes, tablas, HTML, metadatos, notas al pie, finales de línea, lo enorme y lo muy anidado.
- `rich.rs`: en un bloque de código, dos líneas antes y después, sin salir del bloque.
- `content.rs`: qué es un Markdown (nombre o tipo, y que sea texto) y el límite de tamaño.
- `doc.rs`: cualquier mezcla de negrita, cursiva, código, tachado y enlace se entiende y no
  cambia el texto (`cualquier_mezcla_de_aspectos_se_entiende_y_no_cambia_el_texto`).
- `ui_tests/markdown.rs`: la vista, el botón, Atrás, editar y guardar, la copia, la búsqueda al
  cambiar de vista, volver al mismo sitio, el vacío, el enorme y que un Word no tenga botón.
- `integration/markdown.rs` con `fixtures/documents/markdown/notas-sinteticas.md`.
- `android/view-markdown.ps1`: en el dispositivo.

**Tests que ya existían**: no se ha cambiado ninguno. Para no tocarlos, un Markdown es un
`Content::Rows` con la vista con formato dentro, no una variante nueva de `Content` (habría
obligado a cambiar los `match` de varios).

**Tests nuevos corregidos mientras se escribían** (de esta misma rama):
- `un_markdown_enorme_solo_crea_lo_que_se_ve` contaba cada fila 9 veces (la consulta de elementos
  las repite): ahora cuenta las distintas, que son 20, y el tope baja de 80 a 40.
- `view-markdown.ps1` esperaba 11 comprobaciones y hace 12.

## Fallos y cómo se resolvieron

- En el emulador, las casillas de las tareas («☑ ☐») salían como cuadros vacíos: la letra de
  Android no las tiene. Se dibujan (`doc.slint`) y se repitió la prueba. Los tests del PC no lo
  pueden ver.

## Veredicto

✅ Se fusiona con `main`.

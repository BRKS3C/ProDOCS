# Informe de tests — feat/docx-ver

- **Fecha**: 2026-12-26
- **Rama**: `feat/docx-ver`
- **Commit**: PENDIENTE
- **Qué cambia**: un DOCX se ve con sus títulos, párrafos, listas y tablas, de solo lectura, y
  se busca en él con enfoque.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | PENDIENTE | |
| `cargo clippy --workspace --all-targets -- -D warnings` | PENDIENTE | |
| `cargo test --workspace` | PENDIENTE | |
| Tests en Android (`tests/android/`) | PENDIENTE | |
| Prueba manual en la app | PENDIENTE | |

## Tests nuevos o modificados

- `docx.rs` (núcleo): texto, negrita y cursiva (directas y por estilo), títulos, listas, tablas,
  envoltorios, lo borrado y lo oculto, cuadros de texto e imágenes, y archivos que no se leen.
- `rich.rs`: qué queda al buscar (títulos de la sección, cabecera y bloque de una tabla) y la
  descripción de solo lectura.
- `content.rs`: un Word se reconoce por dentro; cortado o dañado, lo dice.
- `doc.rs`: el texto se ve tal cual aunque lleve signos de las marcas, con sus saltos de línea,
  su negrita y su cursiva.
- `ui_tests/docx.rs`: la pantalla, la búsqueda, volver al mismo sitio y el archivo dañado.
- `integration/docx.rs`: los fixtures sintéticos de principio a fin.
- `android/view-docx.ps1`: en el dispositivo.

**Tests que ya existían**: ninguno cambia lo que espera. Cuatro ayudas suyas hacen `match` sobre
`Content` y tienen un caso más para compilar (`ui_tests/book/csv.rs` y `edit.rs`,
`integration/csv.rs`, `roundtrip/csv.rs`; también la de `content.rs`).

**Tests nuevos corregidos mientras se escribían** (de esta misma rama):
- `al_salir_de_la_busqueda_se_vuelve_a_todo_donde_se_estaba` bajaba tres pasos y con dos ya se
  llega a la nota que mira: el tercero la sacaba de la pantalla. Lo que exige no cambia.
- `la_negrita_y_la_cursiva_...` (en `doc.rs`, antes de guardarlo en git) pedía perder el espacio
  del final de una línea y otra de sus comprobaciones pedía conservarlo: se conserva.

## Fallos y cómo se resolvieron

- El test que ya existía `a_zip_or_an_old_file_that_is_not_a_workbook_...` abre un paquete de Word
  sin cuerpo (`<document/>`) y pide verlo como bytes: sin `body` no se trata como documento.
- Las líneas vacías y los finales de línea cambiaban al pasar por las marcas de `StyledText`:
  arreglado en `doc.rs`.

## Veredicto

PENDIENTE

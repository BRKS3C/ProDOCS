# Informe de tests — feat/xlsx-guardar-celda

- **Fecha**: 2026-12-25
- **Rama**: `feat/xlsx-guardar-celda`
- **Commit**: `4407e06`
- **Qué cambia**: `prodocs-core` cambia el valor de una celda de un XLSX y da los bytes del
  archivo nuevo, en el que solo cambia lo imprescindible. Todavía sin interfaz.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También `cargo ndk -t x86_64 … clippy` |
| `cargo test --workspace` | ✅ | 359 tests, 359 pasan, 0 fallan (119 de la app, 172 del núcleo, 36 de integración y 32 de ida y vuelta) |
| Tests en Android (`tests/android/`) | no aplica | No cambia la interfaz ni la integración con Android |
| Lector independiente (`openpyxl`) | ✅ | Sintéticos: lee lo escrito, también en celdas y filas nuevas |
| Copias de los cuatro cuadrantes reales | ✅ | Aceptar lo que hay no cambia ninguna celda; 43 cambios de prueba, ninguna otra celda distinta (ni su formato); `openpyxl` los abre. Solo se imprimieron números y las copias se borraron |

**No probado**: abrirlo con Excel (este PC no lo tiene), así que no se ha visto que lo abra sin
avisos ni que recalcule; se ha comprobado que el archivo lo pide.

## Tests nuevos o modificados

- `tests/roundtrip/xlsx.rs` (14, nuevos): sin cambios, los bytes originales; horas, fechas,
  números y texto según el formato de la celda; libros con las horas como texto; solo cambian la
  hoja y el aviso de recalcular; la tabla de textos no se toca; celdas y filas nuevas;
  combinadas; fórmulas cerradas.
- `crates/prodocs-core/src/xlsx/edit.rs` (10, nuevos): atributos y extensiones de la celda,
  prefijos de XML, `calcPr`, texto con caracteres especiales y su límite, fórmulas de matriz,
  tablas, UTF-16 y la cuenta de 1904.
- `crates/prodocs-core/src/xlsx/input.rs` (5, nuevos): cómo se entiende lo tecleado y que lo
  ofrecido para editar se vuelve a entender igual.

Se adapta el programa a los tests, no los tests al programa. Ningún test existente se ha
cambiado: en `tests/roundtrip/main.rs` solo se añade el módulo nuevo y se corrige un comentario.

## Fallos y cómo se resolvieron

- `aceptar_lo_que_ya_habia_no_cambia_ni_un_byte`: aceptar sin cambios una celda tapada por un
  bloque combinado habría **borrado** el texto del bloque. Se arregló el programa: lo que se
  ofrece para editar es lo de la primera celda del bloque.

## Veredicto

✅ Se fusiona con `main`

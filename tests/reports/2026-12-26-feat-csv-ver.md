# Informe de tests — feat/csv-ver

- **Fecha**: 2026-12-26
- **Rama**: `feat/csv-ver`
- **Commit**: `d82e974` (fusión `73e0383`)
- **Qué cambia**: los CSV y TSV se ven como tabla en la rejilla de Excel, con la primera fila
  fija, búsqueda con enfoque por filas y «Solo lectura». Lo decidido está en `PLANS.md`, «Ver CSV
  y TSV».

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También la app para `x86_64-linux-android` |
| `cargo test --workspace` | ✅ | 503 tests, 503 pasan |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API37`: ver abajo |
| Prueba manual en la app | ✅ | Capturas revisadas en el emulador |

En el emulador, con `tests/android/view-csv.ps1` (nuevo, 8 de 8):

- CSV con punto y coma y TSV en UTF-16 como tabla; el tipo `text/comma-separated-values` llega
  desde Android.
- Tocar una celda dice que de momento solo se puede ver.
- Buscar deja la cabecera y la fila; Atrás quita la búsqueda.
- Un CSV con unas comillas sin cerrar se ve como texto, con su aviso.
- 200.000 filas × 5 (8 MB): leer 85 ms, preparar la tabla 71 ms, 58 MB de memoria; el índice de
  búsqueda 192 ms y la letra más lenta 204 ms.

Regresión, porque cambian el toque, la estructura del libro y la lectura en Android (todo en
verde): `open-with.ps1`, `pick-file.ps1` (8 de 8), `edit-save.ps1` (9 de 9), `edit-xlsx.ps1`,
`view-xlsx.ps1` y `view-files.ps1`; `zoom.ps1`, con el arreglo de los dos dedos. `pick-file` y
`edit-save` fallaron la primera vez por la coordenada del botón, que con «Recientes» está abajo.

El móvil no estaba conectado: **sin probar en él**.

## Tests nuevos o modificados

- `prodocs-core`, `csv` (18): reconocimiento, separador, comillas, finales de línea, filas de
  distinto largo, codificaciones, lo que no es tabla y que un archivo enorme no se descifra
  entero para pintar.
- `prodocs-core`, `book/table` (7) y `content` (4): la tabla como libro, la búsqueda y la
  detección.
- `prodocs-app`, `ui_tests/book/csv.rs` (11): la pantalla.
- `tests/integration/csv.rs` (4), con los fixtures de `tests/fixtures/data/csv/`.

Ningún test existente se ha cambiado. En los nuevos, antes de guardarlos, se corrigió un
recuento mío: el fixture de turnos tiene como mucho 5 celdas por fila, no 6.

## Fallos y cómo se resolvieron

- El guion de Android escribía con `adb shell input text`, que corta en los espacios: la
  búsqueda del archivo grande solo recibía «persona». Se escriben como `%s`.

## Veredicto

✅ Se fusiona con `main`

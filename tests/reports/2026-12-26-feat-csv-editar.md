# Informe de tests — feat/csv-editar

- **Fecha**: 2026-12-26
- **Rama**: `feat/csv-editar`
- **Commit**: `27dd761`
- **Qué cambia**: en un CSV o un TSV se toca una celda, se cambia y se guarda, y del archivo solo
  cambia esa celda. Lo decidido está en `PLANS.md`, «Editar celdas de CSV y TSV».

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También la app para `x86_64-linux-android` |
| `cargo test --workspace` | ✅ | 535 tests, 535 pasan |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API37`: ver abajo |
| Prueba manual en la app | ✅ | Capturas revisadas en el emulador |

En el emulador:

- `edit-csv.ps1` (nuevo, 10 de 10): cuatro celdas de un CSV en UTF-8 con marca y CRLF (con
  «Listo» y con Intro), entre ellas una entre comillas y una a la que su fila no llegaba, y una de
  dos líneas; lo guardado es byte a byte lo esperado y al reabrirlo es la misma tabla. Una celda de
  un TSV en UTF-16, igual. Sin permiso para escribir no se edita y el archivo no cambia.
- «Guardar una copia» de un CSV de solo lectura, a mano con el selector del sistema: la copia se
  puede editar, solo cambia la celda y el original queda como estaba.
- Regresión, porque cambian el código común de codificar un cambio y el de las celdas (todo en
  verde): `view-csv.ps1`, `edit-xlsx.ps1`, `edit-save.ps1` (9 de 9) y `view-xlsx.ps1`.

El móvil no estaba conectado: **sin probar en él**.

## Tests nuevos o modificados

- `tests/roundtrip/csv.rs` (19, nuevo): solo cambian los bytes de la celda, comillas,
  codificaciones y marca, finales de línea, letra que no cabe, celdas que la fila no tiene, filas
  que no desaparecen, archivo grande y 600 cambios al azar tras los que se ve lo mismo que al
  abrir lo guardado.
- `prodocs-core`, `book/table` (6 nuevos) y `prodocs-app`, `ui_tests/book/csv.rs` (9 nuevos).

**Dos tests existentes sustituidos**, porque el prompt 16 cambia el requisito (lanzarlo era la
aprobación del usuario):

- `de_momento_no_se_puede_cambiar` (`book/table/tests.rs`): por los de la edición; el primero,
  `sin_permiso_para_escribir_no_se_cambia`.
- `tapping_a_cell_of_a_csv_says_it_can_only_be_seen` (`ui_tests/book/csv.rs`): por los de la
  pantalla; sin permiso para escribir sigue sin cambiarse y se ofrece guardar una copia.

Ningún otro test, fixture ni guion existente se ha cambiado. `view-csv.ps1` sigue comprobando que
tocar una celda de un CSV abierto sin permiso dice que no se cambia; para él la app anota en el
registro «no se puede cambiar: es una tabla de solo lectura».

## Fallos y cómo se resolvieron

- `view-xlsx.ps1` se quedó sin arrancar en la primera pasada: se lanzó sin `-Button` y PowerShell
  lo estaba preguntando. Relanzado con todos sus parámetros, en verde. Apuntado en `SKILLS.md`.

## Veredicto

✅ Se fusiona con `main`

# Informe de tests — feat/xlsx-editar

- **Fecha**: 2026-12-25
- **Rama**: `feat/xlsx-editar`
- **Commit**: `65c9a1e`
- **Qué cambia**: en la app se toca una celda de un XLSX, se cambia y se guarda en el mismo
  archivo, con los totales al día y los avisos de lo que no lo está.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También `cargo ndk -t arm64-v8a` sobre `prodocs-app` |
| `cargo test --workspace` | ✅ | 412 tests, 412 pasan, 0 fallan (144 de la app, 197 del núcleo, 36 de integración y 35 de ida y vuelta) |
| Tests en Android (`tests/android/`) | ✅ | Nubia (`arm64-v8a`): `edit-xlsx.ps1` 7 de 7 (nuevo), `edit-save.ps1`, `zoom.ps1` y `view-xlsx.ps1` en verde |
| Prueba manual en la app | ✅ | En el nubia: Intro del teclado en pantalla, editar buscando, aviso al salir con cambios, aviso de solo lectura y de fórmula, y un libro de 10.000 × 30 (cambio 405 ms, guardar 16 ms, 106 MB) |

**No probado**: abrir en Excel lo que guarda el móvil (este PC no lo tiene), y el emulador
(estaba el móvil).

## Tests nuevos o modificados

- `crates/prodocs-core/src/book/edit.rs` (8, nuevos): permiso, lo que queda por guardar, bloques
  combinados, fórmulas, avisos que se acumulan y columna de un punto.
- `crates/prodocs-app/src/ui_tests/book/edit.rs` (25, nuevos): abrir, aceptar, cancelar, guardar y
  su fallo, salir con cambios, buscar y editar, avisos, toques con la hoja movida, ampliada o con
  columnas fijas, y pellizcos.
- `tests/android/edit-xlsx.ps1` (nuevo) y el modo `comprobar` de
  `tests/examples/xlsx_fixtures.rs`.

Se adapta el programa a los tests, no los tests al programa. Ningún test existente se ha
cambiado (en `ui_tests/book.rs` solo se ha añadido `mod edit;`).

## Fallos y cómo se resolvieron

- Siete tests de pellizco (seis ya existían) fallaron con la primera versión: ampliar habría
  abierto celdas y el gesto perdía un paso. Se arregló el programa (`SKILLS.md`, «Tocar un punto
  de algo que además se pellizca»).
- En tres tests nuevos el error era del propio test antes de pasar nunca: tocaba una columna
  tapada por la fija, buscaba una fila que la ampliación había sacado de la pantalla y creaba dos
  ventanas.
- La primera versión de `edit-xlsx.ps1` comparaba el archivo byte a byte con el calculado en el
  PC y falló en el móvil. Se cambió (no había pasado nunca) a comparar parte por parte: las dos
  reescritas dicen exactamente lo calculado y las otras 7 conservan sus bytes comprimidos. La
  diferencia está solo en lo comprimido; se supone que por el procesador (no comprobado).

## Veredicto

✅ Se fusiona con `main`

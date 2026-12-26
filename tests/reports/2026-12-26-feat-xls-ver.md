# Informe de tests — feat/xls-ver

- **Fecha**: 2026-12-26
- **Rama**: `feat/xls-ver`
- **Commit**: `dee16c8` (código)
- **Qué cambia**: los Excel antiguos (`.xls`, Excel 97-2003) se ven como libros, con sus colores,
  combinadas, anchos e inmovilizadas, y se busca en ellos igual que en un `.xlsx`. Son de solo
  lectura y la app lo dice. El APK `arm64-v8a` pasa de 21.926.622 a 22.012.638 bytes (+86 kB).

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | |
| `cargo test --workspace` | ✅ | 755 tests, 755 pasan (251 de la app, 350 del núcleo, 100 de integración y 54 de ida y vuelta) |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API37` (el móvil no estaba conectado): `view-xls.ps1` (7 comprobaciones) y `view-xlsx.ps1`, los dos OK |
| Prueba manual en la app | ✅ | Tres `.xls` reales de Internet (de 7, 1 y 98 hojas; 11.300 filas el mayor): colores, pestañas y apertura en 7-15 ms, sin cierres |

## Contra lectores independientes

- **21 `.xls` reales** buscados con *dorks* (organismos públicos, plantillas; unas 196.000
  celdas): valores, hojas, combinadas, filas y columnas ocultas, anchos e inmovilizadas
  **iguales que con `xlrd`**, sin ninguna diferencia. El mayor (82.576 celdas) abre en 29 ms.
- **Los cuadrantes reales del usuario**, convertidos a `.xls` en el scratchpad con `xlwt` (solo
  recuentos; las copias, borradas): texto, negrita, alineación, anchos, filas, combinadas e
  inmovilizadas idénticos a los de los `.xlsx`. No hay ningún `.xls` real suyo.
- Los fixtures `.xls` los lee `xlrd` igual que `openpyxl` sus `.xlsx` gemelos.

## Tests nuevos o modificados

- `tests/integration/xls.rs` (9): cada libro `.xls` se ve celda a celda como su `.xlsx` y se
  busca igual; solo lectura aunque se permita guardar; se reconoce por el contenido; cortado,
  con contraseña o de antes de 1997, como bytes con aviso; estropeado de 1.500 maneras no hace
  fallar nada.
- `prodocs-core`, `xlsx/biff/tests.rs` (15): cadenas partidas en `CONTINUE`, `RK`, fórmulas de
  texto, gráficos incrustados, hojas ocultas y de gráfico, 1904, paneles desplazados, ancho por
  defecto y archivos dañados.
- `prodocs-app`, `ui_tests/book/xls.rs` (3): la línea «Excel antiguo · … · Solo lectura», tocar
  una celda lo dice y la búsqueda con enfoque.
- `tests/android/view-xls.ps1`: la pantalla y la búsqueda del `.xls`, iguales píxel a píxel que
  las del `.xlsx`.

Se adapta el programa a los tests, no los tests al programa: **ningún test que ya existiera se ha
cambiado**.

## Fallos y cómo se resolvieron

Todos, en tests y guiones escritos en esta misma rama, por partir de algo que no era cierto:

- El test de archivo cortado daba por hecho que quitar un byte lo estropea. Ese byte era relleno
  del último sector y el libro está entero. Se cambió por uno más exigente: cortado por cualquier
  sitio, o se ve idéntico al entero o como bytes con su aviso, nunca a medias.
- En los unitarios, la ayuda que escribía textos ponía la «é» en UTF-8 donde va un byte por
  letra, y la cifra esperada del ancho por defecto estaba mal calculada.
- `view-xls.ps1` comparaba desde demasiado arriba (incluía la línea «Excel antiguo», que debe
  ser distinta) y contaba 8 comprobaciones cuando son 7.

## Veredicto

✅ Se fusiona con `main`

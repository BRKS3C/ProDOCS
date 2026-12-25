# Informe de tests — feat/xlsx-formatos

- **Fecha**: 2026-12-25
- **Rama**: `feat/xlsx-formatos`
- **Commit**: `f9e234e`
- **Qué cambia**: `prodocs-core` da de cada celda de un XLSX el texto que enseñaría un Excel en
  español y su aspecto, los anchos, las filas y columnas ocultas, los paneles inmovilizados y la
  tabla para la rejilla. La app todavía no lo usa.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También `cargo ndk` en `x86_64` (API 26) |
| `cargo test --workspace` | ✅ | 248 tests: 248 pasan, 0 fallan |
| Tests en Android (`tests/android/`) | no aplica | No cambia la interfaz |
| Prueba manual en la app | no aplica | La app todavía no abre XLSX |

## Cuadrantes reales

Con un programa temporal, borrado después, se dio formato a todas las celdas de los cuatro
cuadrantes del usuario. Solo se imprimieron recuentos, dibujos (`99:99`) y colores: **ningún
valor se ve vacío** (las celdas en blanco con valor son textos vacíos), las horas salen como
`7:00` y los fondos son los de la paleta de Excel. No hay Excel en este PC, así que no se han
comparado celda a celda con él.

## Tiempos

Hoja de 10.000 filas × 30 columnas, en release, **en el PC**, mediana de 5
(`cargo run --release -p prodocs-tests --example xlsx_fixtures -- medir`):

| Contenido | Leer | Dar formato a toda la hoja |
| --- | --- | --- |
| Números, textos compartidos y una fórmula por fila | 137 ms | 41 ms |
| Todo como texto en línea | 159 ms | 7 ms |

En el móvil no se ha medido: se hará cuando la app abra XLSX.

## Tests nuevos o modificados

Escritos antes que el código (commit `59161f4`, en rojo):

- `tests/integration/formats.rs` (14): horas, totales de más de 24 h, horas como texto, cada
  formato de número, colores, negrita y alineación, color de fila y columna enteras, anchos,
  ocultas, paneles, fechas desde 1904, estilos rotos o ausentes y el tamaño de la tabla.
- `prodocs-core`, `xlsx/format.rs` (14) y `xlsx/styles.rs` (5): códigos de formato, redondeo,
  calendario de Excel, matices de tema, paleta y códigos rotos.
- Fixture nuevo `data/xlsx/formatos.xlsx` (datos inventados); `openpyxl` lo abre con los mismos
  formatos, colores, fila y columna ocultas y paneles. Los dos anteriores no cambian ni un byte.

Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- Al repasar, un número enorme con formato de porcentaje habría cerrado la app al desbordar. Se
  añadió el caso al test, que falló, y después el arreglo.

## Veredicto

✅ Se fusiona con `main`

# Informe de tests — feat/xlsx-lectura

- **Fecha**: 2026-12-25
- **Rama**: `feat/xlsx-lectura`
- **Commit**: `880f1ef`
- **Qué cambia**: `prodocs-core` lee un XLSX (hojas, valores, fórmulas con su resultado guardado,
  celdas combinadas e índice de formato de cada celda). La app todavía no lo usa.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También `cargo ndk` en `x86_64` y `arm64-v8a` (API 26) |
| `cargo test --workspace` | ✅ | 215 tests: 215 pasan, 0 fallan |
| Tests en Android (`tests/android/`) | no aplica | No cambia la interfaz |
| Prueba manual en la app | no aplica | La app todavía no abre XLSX |

## Cuadrantes reales

Con un programa temporal fuera del repositorio se compararon los cuatro cuadrantes reales del
usuario (de 1 a 6 hojas), celda a celda, con una lectura independiente en Python: posición,
formato, tipo, valor, fórmula y combinadas. **0 diferencias** (unas 50.000 entradas). No se
guardó ni se mostró ningún dato; solo recuentos.

## Tiempo de lectura

Hoja de 10.000 filas × 30 columnas (300.000 celdas), en release, **en el PC** (Windows 11), mediana
de 5 lecturas (`cargo run --release -p prodocs-tests --example xlsx_fixtures -- medir`):

| Contenido | Tiempo | Archivo |
| --- | --- | --- |
| Números, textos compartidos y una fórmula por fila | 137 ms | 1,1 MB |
| Todo como texto en línea | 162 ms | 1,1 MB |

En el móvil no se ha medido: se hará cuando la app abra XLSX.

## Tests nuevos o modificados

- `tests/integration/xlsx.rs` (19, escritos antes que el lector): sobre los dos cuadrantes
  sintéticos, nombres y orden de las hojas, cada tipo de valor, celdas vacías con formato,
  combinadas, fórmulas propias y compartidas con su resultado, textos en línea y compartidos,
  bytes intactos y los errores de lo que no es un XLSX (no es un ZIP, cortado, `.xls` o con
  contraseña, ZIP sin libro, parte dañada o ausente, `.xlsb`).
- `prodocs-core`, `xlsx` (8): referencias y rangos, celdas sin referencia, desordenadas o
  repetidas, entidades, tramos y escapes `_xHHHH_`, prefijos de espacio de nombres, UTF-16,
  hojas ocultas y de gráfico, y referencias a nada.
- Fixtures: `data/xlsx/cuadrante-sintetico.xlsx` y `cuadrante-horas-texto.xlsx` (datos
  inventados). Un lector independiente (`openpyxl`) los abre con las mismas hojas, combinadas y
  fórmulas.

Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- Al repasar los errores, un `.xlsb` habría salido como «el libro está dañado». Se añadió un
  test, que falló, y después el error propio.

## Veredicto

✅ Se fusiona con `main`

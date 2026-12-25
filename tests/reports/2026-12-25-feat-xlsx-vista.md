# Informe de tests — feat/xlsx-vista

- **Fecha**: 2026-12-25
- **Rama**: `feat/xlsx-vista`
- **Commit**: `a378911`
- **Qué cambia**: la app enseña los XLSX como hoja de cálculo (pestañas, combinadas, colores,
  filas y columnas inmovilizadas), solo lectura, y dice por qué no puede enseñar uno roto.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | Y `cargo ndk -t x86_64 … clippy` |
| `cargo test --workspace` | ✅ | 280 tests, 280 pasan |
| Tests en Android (`tests/android/view-xlsx.ps1`) | ✅ | Emulador `ProDOCS_API37`; 7 de 7 comprobaciones |
| Prueba manual en la app | ✅ | Capturas: tema claro y oscuro, apaisado, cortado y hoja grande |

**Medidas** (emulador x86_64, release): el cuadrante sintético se abre en 1-3 ms y la app ocupa
45-46 MB. Una hoja de 10.000 × 30 (1,1 MB) tarda 17-27 ms en leerse y 217-222 ms en prepararse
(la rejilla, 1 ms); ocupa 68 MB al abrir y 61 MB tras desplazarla.

No se ha probado en el móvil del usuario: no estaba conectado.

## Tests nuevos o modificados

- `ui_tests::book` (17): reconocimiento por contenido, texto de las celdas, colores y
  alineación, combinadas (también a medio desplazar), pestañas, inmovilizadas, ocultas, solo lo
  visible, final de la hoja, «Solo lectura», libro roto, ZIP que no es libro, Atrás y barras.
- `prodocs_core::book` (11): anchos, ocultas, inmovilizadas, combinadas y tramo de columnas.
- `prodocs_core::content` (4): qué se reconoce como libro y qué aviso lleva lo que no.

Se escribieron antes que la vista. Ningún test que ya existía se ha cambiado.

## Fallos y cómo se resolvieron

- Las celdas tapadas por un bloque combinado perdían su aspecto: se arregló el programa (solo
  pierden el texto).
- **Errores de montaje en los tests nuevos**, corregidos en el propio test sin cambiar lo que
  esperan: el gesto caía fuera de las ventanas redimensionadas; la primera hoja casi cabe en
  800 dp y no había qué desplazar; se contaban las celdas sin haberlas leído; la ayuda que quita
  repetidos no los quitaba con dos celdas en el mismo sitio; dos índices de fila iban
  desplazados uno (hay una oculta); las columnas de `formatos.xlsx` cabían en 320 dp; y la
  leyenda C:G no cabía en 400 dp.
- El guion de Android contaba 8 comprobaciones y hay 7.
- El aviso de un libro cortado decía «No es un libro de Excel»; ahora dice que está incompleto.

## Veredicto

✅ Se fusiona con `main`.

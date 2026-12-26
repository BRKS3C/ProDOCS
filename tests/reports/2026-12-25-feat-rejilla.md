# Informe de tests — feat/rejilla

- **Fecha**: 2026-12-25
- **Rama**: `feat/rejilla`
- **Commit**: `563d2ed` (código probado; después solo cambian el guion de medidas y documentos)
- **Qué cambia**: «Hoja de ejemplo» en el menú: 10.000 filas × 30 columnas de datos inventados en
  una rejilla que solo dibuja lo visible, con cabeceras fijas. En `prodocs-core`, la tabla
  compacta, los datos y el cálculo de lo visible.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También para Android (`cargo ndk … clippy`) |
| `cargo test --workspace` | ✅ | 40 tests, 40 pasan (25 de interfaz y 15 de lógica) |
| Tests en Android (`tests/android/`) | ✅ | Móvil nubia NX769J (Android 16, pantalla a 120 Hz); APK *release* |
| Prueba manual en la app | ✅ | Abrir la hoja, desplazar en los dos sentidos hasta la última columna y capturar en plena inercia: sin celdas en blanco |

## Medidas (`PLANS.md`, "Interfaz: Slint")

Tres repeticiones en el móvil, con `tests/android/measure-sheet.ps1`. Cada tanda son 13 gestos
(abajo, izquierda, derecha y arriba).

| Medida | 1 | 2 | 3 |
| --- | --- | --- | --- |
| Arranque en frío (ms) | 135 | 136 | 168 |
| Crear las 300.000 celdas (ms) | 59 | 30 | 37 |
| Memoria en el inicio (PSS, MB) | 55,9 | 55,8 | 55,8 |
| Con la hoja abierta (PSS, MB) | 61,8 | 62,0 | 61,7 |
| Tras los gestos (PSS, MB) | 82,2 | 82,3 | 82,1 |
| Fotogramas / perdidos | 890 / 0 | 887 / 0 | 885 / 0 |
| Fotogramas a 16 ms (los demás, a 8 ms = 120 Hz) | 3 | 3 | 4 |
| Teclado al tocar la caja | sale | sale | sale |

- **Tamaño del APK *release***: 25,5 MB con las dos arquitecturas (la librería `arm64-v8a`,
  12,4 MB). Antes, 25,3 MB.
- **Teclado**: «ñ» y «á» (pulsación larga) entran en la caja.
- **Tiempo de filtrado**: todavía no hay filtrado; llega con el prompt 04.

### Lo que va mal o hay que vigilar

- **La memoria sube unos 20 MB al desplazarse** por primera vez. Es memoria gráfica del motor de
  dibujo (48 MB según `dumpsys meminfo`), no los datos (abrir la hoja suma 6 MB). No sigue
  creciendo: con cinco veces más gestos queda en 83,2 MB. Volver al inicio no la libera.
- **Columnas de ancho fijo** (128 dp): un texto más largo se corta con «…». Los anchos propios
  llegarán con los archivos reales.
- La primera ejecución del guion no midió nada (las coordenadas llegaban mal desde
  `powershell -File`) y la siguiente se detuvo sin abrir la hoja, probablemente porque la
  anterior aún tocaba el móvil. No se ha repetido; el guion ahora se para si la hoja no se abre.

## Tests nuevos o modificados

- `prodocs-core`, `table` (3), `sample` (4) y `grid` (5): la tabla guarda cada celda tal cual;
  datos reproducibles, horas `hh:mm` válidas, tildes y ñ; el tramo visible cubre siempre la
  ventana y no crece.
- `prodocs-app`, `ui_tests` (9): abrir la hoja desde el menú; solo existe lo visible; sin celdas
  en blanco al desplazar y con las cabeceras fijas; arrastre con el dedo; última fila y columna;
  cambio de tamaño; Atrás y volver; al reabrir empieza arriba; barras, 48 dp y sin nombrar
  herramientas.

Ningún test que ya estuviera en `main` se ha cambiado. Dos de los nuevos se corrigieron antes de
estar en verde, porque el error era del test (**aprobado por el usuario el 2026-12-25**, antes de
fusionar):

1. La herramienta de test lista cada elemento de la rejilla 7 veces: se quitan los repetidos al
   leer. Para que una duplicación real no pase desapercibida, `only_what_is_visible_is_drawn`
   cuenta las veces que se pide el texto de una celda (72 peticiones para 72 celdas).
2. `scrolling_leaves_no_blank_cells_and_the_headers_stay` exigía que tras desplazar 91 px
   cambiara la primera columna a la vista, imposible con columnas más anchas; ahora exige que la
   cabecera se mueva exactamente 91 px.

## Fallos y cómo se resolvieron

- Los nombres se cortaban en columnas de 112 dp: se ensancharon a 128 dp.

## Veredicto

✅ Se fusiona con `main`.

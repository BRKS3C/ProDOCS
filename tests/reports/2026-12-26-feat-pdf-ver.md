# Informe de tests — feat/pdf-ver

- **Fecha**: 2026-12-26
- **Rama**: `feat/pdf-ver`
- **Commit**: `1cbbe11`
- **Qué cambia**: un PDF se abre y se recorre página a página, con ampliación, número de página y
  «Solo lectura». El que no se puede abrir se ve como bytes y dice por qué.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También el de Android (`cargo ndk -t x86_64`) |
| `cargo test --workspace` | ✅ | 562 tests, 562 pasan |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API37`: `view-pdf.ps1` 8 de 8, `view-csv.ps1` y `zoom.ps1` |
| Prueba manual en la app | ✅ | Dos PDF reales y públicos (documentación del NDK, 21 páginas, y de zlib, 29): letras, imágenes, dibujos y enlaces se ven |
| Móvil | no aplica | No estaba conectado: **pendiente** |

## Medidas (emulador, pantalla de 1080 × 2400)

| Qué | Medida |
| --- | --- |
| PDF de 300 páginas (3,6 MB, una de cada cinco escaneada): leer y preparar | 63-114 ms y 2-10 ms |
| Dibujo de una página (lo más lento visto) | 51 ms |
| Memoria (`TOTAL PSS`): 3 páginas ampliado / 300 páginas tras desplazar / al 500 % | 68 / 82-88 / 83-90 MB |
| APK `arm64-v8a` | de 14,2 MB (0.5.0) a 20,0 MB |

## Tests nuevos o modificados

- `tests/integration/pdf.rs` (11): páginas y tamaños, descripción, lo que se dibuja (página entera
  y trozos), dañado, con contraseña, solo con restricciones, detección por contenido y 1.500
  variantes estropeadas sin fallos.
- `prodocs-core/src/pdf/layout.rs` (7): dónde va cada página, cuáles se ven, en cuál se está y qué
  dibujar.
- `prodocs-app/src/ui_tests/pdf.rs` (8): número de página, «Solo lectura», sin caja de búsqueda,
  desplazar, solo las páginas cercanas, pellizco con detalle y topes, Atrás y abrir otro archivo.
- `tests/integration/notices.rs`: `los_avisos_llevan_las_letras_y_tablas_que_dibujan_los_pdf`.
- `tests/android/view-pdf.ps1` (con `pinch.ps1`).

Ningún test que ya existiera ha cambiado lo que espera. A seis `match` de tests anteriores sobre
`Content` se les ha añadido la rama `Content::Pdf`, que hace fallar el test (sin ella no compilan).

## Fallos y cómo se resolvieron

- `view-pdf.ps1`, nuevo, falló en su primera pasada (7 de 8): esperaba una línea de registro al
  llegar a la tercera página, pero la app ya la había dibujado por adelantado, y la captura
  mostraba «Página 3 de 3» con su contenido. El error era del guion: ahora mira en la captura el
  color de cada página, que es más exigente. No se ha cambiado la app.
- Al revisar el código antes de probarlo: una página enorme pedía su detalle sin fin al 100 %.
  Arreglado.

## Veredicto

✅ Se fusiona con `main`

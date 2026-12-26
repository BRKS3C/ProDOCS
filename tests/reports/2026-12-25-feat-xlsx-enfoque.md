# Informe de tests — feat/xlsx-enfoque

- **Fecha**: 2026-12-25
- **Rama**: `feat/xlsx-enfoque`
- **Commit**: `7484ac2`
- **Qué cambia**: la búsqueda con enfoque (R2) en los libros XLSX: de cada hoja quedan las
  cabeceras y los bloques o filas con coincidencias; las pestañas las cuentan y se salta entre
  hojas.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | Y `cargo ndk -t x86_64 … clippy` |
| `cargo test --workspace` | ✅ | 317 tests, 317 pasan |
| Tests en Android (`tests/android/view-xlsx.ps1`) | ✅ | Emulador `ProDOCS_API37` sin ventana; 9 de 9 comprobaciones |
| Prueba manual en la app | ✅ | Capturas: resultados, segunda hoja, salida, hoja grande y «sin coincidencias en esta hoja» en claro y oscuro |

**Medidas** (emulador x86_64, release). Hoja de 10.000 × 30, 3 repeticiones: preparar el índice en
la primera letra, 89-96 ms; filtrar con cada letra, 3-11 ms; 66 MB de memoria. El cuadrante
sintético: índice en 0,8 ms.

Abrir la hoja grande ha tardado hoy unos 450 ms, el doble que en el informe anterior. Medido en el
mismo emulador y alternando, `main` da 381-482 ms y la rama 400-573 ms: los rangos se solapan y
no se aprecia que la rama lo empeore.

**Con los cuadrantes reales** (cuatro libros, solo lectura, imprimiendo solo números): al buscar
lo que hay en un bloque quedan las filas 1-2 y ese bloque en cada hoja donde está.

No se ha probado en el móvil del usuario: no estaba conectado.

## Tests nuevos o modificados

- `prodocs_core::book::focus` (20): cabecera, bloques, columna de etiquetas, filas sueltas, lo
  oculto y lo tapado, sin acentos, sin resultados, la rejilla reducida y el resumen.
- `ui_tests::book` (13): caja de búsqueda, bloque con su total, pestañas y resumen, salto entre
  hojas, vista vacía, volver al mismo sitio (botón y Atrás), empezar por el primer resultado, hoja
  sin combinadas, nada que guardar, otro libro y teclado.
- `tests/integration/xlsx.rs` (3): el enfoque sobre los cuadrantes sintéticos.
- `tests/roundtrip` (1): buscar en un XLSX no cambia ni un byte.
- `tests/android/view-xlsx.ps1`: dos comprobaciones más (buscar en el cuadrante y en la hoja
  grande) y el parámetro `-Search`.

Se escribieron antes que el código. Ningún test que ya existía se ha cambiado.

## Fallos y cómo se resolvieron

- **Error de montaje en un test nuevo**, corregido antes de implementar: el de la combinada que
  no está en la columna de etiquetas usaba una hoja sin columna de etiquetas.
- La interfaz no compilaba: tres propiedades declaradas de entrada se asignaban al cerrar el
  libro.

## Veredicto

✅ Se fusiona con `main`.

# Informe de tests — feat/recientes

- **Fecha**: 2026-12-26
- **Rama**: `feat/recientes`
- **Commit**: `76a632c`
- **Qué cambia**: el inicio enseña los archivos abiertos hace poco y se vuelven a abrir sin
  elegirlos otra vez.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | también para `arm64-v8a` |
| `cargo test --workspace` | ✅ | 438 tests, 438 pasan, 0 fallan |
| Tests en Android (`tests/android/`) | ✅ | emulador `ProDOCS_API37`: `open-with`, `pick-file` y `edit-save`; móvil: `open-with` y `pick-file` |
| Prueba manual en la app | ✅ | la lista sigue tras cerrar la app; uno de «Abrir con» se abre desde su copia; uno elegido se vuelve a leer del original, con lo cambiado después; el aspa lo quita |

## Tests nuevos o modificados

- `prodocs_core::recent`: orden, sin repetidos, tope de 10, búsqueda sin tildes, guardado y
  lectura, lista estropeada y nombres de copia que no salen de su carpeta.
- `ui_tests::recents`: lo anterior visto desde la pantalla, permisos y copias que se sueltan,
  huecos de barras y teclado y el botón de abrir siempre a la vista.

Ningún test existente se ha cambiado. En uno nuevo se corrigió cómo abría la app por segunda vez
(la herramienta de pruebas solo se inicia una), no lo que comprueba.

## Fallos y cómo se resolvieron

- Con la lista, «Abrir archivo» baja: a los guiones se les pasa su posición nueva con `-Button`.
- Una prueba suelta en el móvil, sin la protección de `input.ps1`, dio un toque fuera de la app.
  Toda prueba que toque el móvil usa `Send-Input`.

## Veredicto

✅ Se fusiona con `main`.

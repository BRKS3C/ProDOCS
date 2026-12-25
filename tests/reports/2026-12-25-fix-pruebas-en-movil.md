# Informe de tests — fix/pruebas-en-movil

- **Fecha**: 2026-12-25
- **Rama**: `fix/pruebas-en-movil`
- **Commit**: `11598d9` (lo probado en el móvil es `bdc35df`; los dos commits siguientes solo
  cambian comentarios de dos guiones y `SKILLS.md`)
- **Qué cambia**: los guiones de `tests/android` solo tocan la pantalla si delante está
  ProDOCS o el selector de archivos. La app no cambia. Con esta rama se han probado en el
  móvil las funciones que solo se habían probado en el emulador (prompt 11b).

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | |
| `cargo test --workspace` | ✅ | 317 tests, 317 pasan, 0 fallan |
| Tests en Android (`tests/android/`) | ❌ una comprobación | Móvil nubia NX769J (Android 16, 1116 × 2480); APK *release* `arm64-v8a` (13,6 MB) |
| Prueba manual en la app | ✅ | Nombre con tildes y tamaño en la cabecera; Atrás con la búsqueda puesta, en un texto y en Excel |

| Guion | Resultado |
| --- | --- |
| `run-on-emulator.ps1 -Device` | ✅ arranque en frío en 202 ms |
| `view-xlsx.ps1` | ✅ 9 de 9 |
| `pick-file.ps1` | ✅ 8 de 8 |
| `open-with.ps1` | ✅ 5 de 5 archivos, una sola actividad viva y aviso si el archivo no existe |
| `edit-save.ps1` | ✅ 9 de 9, byte a byte |
| `view-files.ps1` | ❌ 12 de 13 |

Medidas en el móvil: hoja de 10.000 × 30, 168 ms en abrir el libro, 135 MB y 4,21 ms la letra
más lenta al filtrar; registro de 53,8 MB, 67 ms en leer, 558 ms en preparar, 210 ms la letra
más lenta al buscar y 284 MB buscando.

Atrás con la búsqueda puesta: con el teclado abierto, la primera pulsación lo cierra y la
segunda quita la búsqueda; el archivo sigue abierto.

## Tests nuevos o modificados

- Ningún test existente ha cambiado lo que espera. En `open-with.ps1` y `pick-file.ps1` solo
  se han corregido comentarios: decían que la franja central de la captura enseña el nombre y
  el tamaño, y ahora van arriba.

## Fallos y cómo se resolvieron

- **`view-files.ps1`: «se esperaban 500 filas y hay 700»** al buscar «error» en el registro
  grande. **Sin cambiar, pendiente de permiso del usuario.** La app hace lo correcto: por cada
  MB deja la línea con «ERROR» y dos a cada lado, como se ve en la captura. El guion cuenta
  filas **de pantalla** y da por hecho dos por línea, que es lo que pasa en el emulador
  (411 dp de ancho). En el nubia (372 dp, 36 letras por fila) las líneas INFO ocupan tres y la
  de ERROR dos: 14 filas × 50 = 700. En el emulador no se ha vuelto a pasar en esta sesión.
  El mismo número está en `main`: no lo trae esta rama.

## Veredicto

✅ Se fusiona con `main`: la rama solo cambia guiones y documentación, pasa `fmt`, `clippy` y
`test`, y no toca la interfaz ni la integración con Android. El fallo de `view-files.ps1` en
el móvil es anterior a ella y queda anotado en `PROGRESS.md`.

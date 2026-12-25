# Informe de tests — fix/editar-da-error

- **Fecha**: 2026-12-26
- **Rama**: `fix/editar-da-error`
- **Commit**: `a1ec2e0`
- **Qué cambia**: lo que no se puede escribir (Proton Drive, «Abrir con» de solo lectura, un
  guardado que falla) se puede guardar en una copia y seguir editando en ella.

## La causa

- Los cuadrantes no tienen la culpa: en copias de los cuatro libros del usuario (en el PC,
  borradas al acabar), cambiar celdas con valor y vacías no dio ningún error.
- El proveedor de documentos de **Proton Drive solo deja leer** (su código público: rechaza
  cualquier modo que no sea `r`, no declara que se pueda escribir y no deja crear archivos).
- El selector de Android concede permiso de escritura igualmente, así que la app ponía
  «Editable», dejaba cambiar la celda y fallaba al guardar. Con «Abrir con», según quien envía,
  salía «No se puede cambiar» sin ninguna salida.
- **No reproducido con Proton Drive**: el móvil no estaba conectado.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También para `x86_64-linux-android` |
| `cargo test --workspace` | ✅ | 424 tests, 424 pasan |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API37`: `open-with`, `pick-file`, `edit-save`, `edit-xlsx` (7 de 7), `view-files` y `view-xlsx` |
| Prueba manual en la app | ✅ | Emulador: ver abajo |

A mano, en el emulador:

- Guardar desde «Documentos», que declara no admitir escritura y la admite: «Editable» y se
  guarda.
- «Abrir con» solo para leer: aviso, «Guardar una copia», la copia es idéntica byte a byte, se
  edita y se guarda, y el original no cambia.
- Cancelar el selector de la copia: todo sigue igual.
- Android mata la app con el selector abierto: se dice que no se ha podido hacer la copia.

## Tests nuevos o modificados

- `ui_tests/book/edit/copy.rs` (7): el aviso ofrece la copia; la copia de un libro es idéntica
  y se edita; un guardado que falla se salva en una copia con los cambios; una copia que falla
  dice por qué y no cambia nada (con y sin cambios pendientes); la que acaba cuando ya se ha
  salido no hace nada; una fórmula no la ofrece.
- `ui_tests/copy.rs` (2): una línea de un texto de solo lectura dice por qué y la copia se
  edita; en un binario no sale nada.
- `prodocs-core/src/save.rs` (3): cuándo se puede escribir (permiso, lo que declara el proveedor
  y lo que de verdad deja).

Ningún test existente se ha cambiado (solo se han declarado los módulos nuevos).

## Fallos y cómo se resolvieron

- El primer arreglo se fiaba de lo que declara el proveedor. En el emulador, «Documentos» de
  Android 17 declara que no y deja escribir: se habría marcado como solo lectura algo que se
  guardaba bien. Ahora se comprueba abriéndolo sin tocarlo.
- `edit-xlsx.ps1` falló la primera vez («una fórmula se edita») porque se le dio una coordenada
  equivocada (`AJ5`, vacía, en vez de `AH5`). Repetido con la buena: 7 de 7. El guion no se ha
  cambiado.

## Sin probar

- En el móvil, y con Proton Drive de verdad.

## Veredicto

✅ Se fusiona con `main`

# Informe de tests — feat/buscar-movil

- **Fecha**: 2026-12-26
- **Rama**: `feat/buscar-movil`
- **Commit**: el que añade este informe.
- **Qué cambia**: la lógica del buscador de archivos del teléfono (`prodocs_core::finder`): lo
  escrito, el orden, lo resaltado y el recorrido de las carpetas. Todavía no se ve en la app.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | |
| `cargo test --workspace` | ✅ | 823 tests, 823 pasan, 0 fallan, 0 ignorados |
| Tests en Android (`tests/android/`) | no aplica | nada de esto está conectado a la app |
| Prueba manual en la app | no aplica | se probará con `prompts/26` |

Además, en el PC (`tests/examples/finder_bench.rs`, `release`):

- 100.000 nombres inventados: la letra más lenta, 8 ms; preparar el índice, 165 ms.
- Recorrido de la carpeta `target/` del repositorio: 90.657 archivos en 1,1 s, el mismo número
  que un recuento aparte hecho con .NET (saltando los 37 nombres que empiezan por punto).

## Tests nuevos o modificados

28 nuevos:

- `finder.rs` (20): varias palabras en cualquier orden; mayúsculas y tildes; la extensión, a
  medias, con varias y combinada con palabras; el orden y el desempate por fecha; los trozos
  resaltados en el nombre original; añadir por tandas; la ruta del archivo.
- `finder/walk.rs` (8): nombre, carpeta, tamaño y fecha; lo oculto; `Android/data` y
  `Android/obb`; enlaces en círculo; una carpeta que no se deja leer y otra que no existe;
  tandas y cancelación.

Se adapta el programa a los tests, no los tests al programa (`CLAUDE.md`, "Regla de oro").
Ningún test que existiera antes de esta rama se ha cambiado.

## Fallos y cómo se resolvieron

- «Peña» y «.PDF» salían resaltados en un solo trozo y el test los esperaba separados: se cambió
  el programa (la extensión se resalta aparte, salvo que se solape con una palabra).
- El test de los enlaces no llegaba a crearlos: `mklink` tomaba por una opción la `/` de la ruta
  que le pasaba la preparación del test (nuevo de esta rama). Se compone la ruta con un `join`
  por nivel; lo que el test espera no cambió.

## Veredicto

⏳ Los tests del PC pasan. No se fusiona todavía: lo hace `prompts/26`, cuando se vea en la app.

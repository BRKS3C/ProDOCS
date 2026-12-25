# Informe de tests — feat/guardado-fiel

- **Fecha**: 2026-12-25
- **Rama**: `feat/guardado-fiel`
- **Commit**: código en `4ad0392`; el commit siguiente solo cambia el guion de Android y la
  documentación
- **Qué cambia**: tocar una línea de un texto la abre en un editor, y «Guardar» escribe sobre el
  archivo sin alterar lo que no se ha tocado.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También `cargo ndk -t x86_64 … clippy` |
| `cargo test --workspace` | ✅ | 188 tests: 76 de la app, 95 del núcleo y 17 de ida y vuelta |
| Tests en Android (`tests/android/`) | ✅ | Emulador `ProDOCS_API37` (el móvil no estaba conectado): `edit-save.ps1` 9 de 9, `view-files.ps1`, `open-with.ps1` y `pick-file.ps1` bien |
| Prueba manual en la app | ✅ | Aviso de cambios sin guardar y «Descartar»; archivos grandes (abajo) |

Archivos grandes en el emulador, comparando después los bytes del archivo (solo cambia la letra
añadida):

| Archivo | Preparar | Aplicar el cambio | Guardar | Memoria |
| --- | --- | --- | --- | --- |
| 50 MB, 1.087.000 líneas | 424 ms | 51 ms | 94 ms | 116-120 MB |
| 5 MB en una sola línea (se edita un trozo) | 57 ms | 51 ms | 17 ms | 50-57 MB |

## Tests nuevos o modificados

- `tests/roundtrip/` (17, crate nuevo `prodocs-tests`): abrir y guardar da los mismos bytes;
  editar una línea no toca las demás, la marca de orden ni los finales de línea; UTF-16 y
  Windows-1252; bytes que no son letras; líneas nuevas y borradas; letra que la codificación no
  tiene; archivo vacío, sin permiso, de más de 16 MB y con una línea enorme; tras 500 cambios al
  azar se ve lo mismo que al reabrir; búsqueda tras editar; si falla la escritura se restaura.
- `prodocs-core`: cambiar bytes en memoria y en disco, emparejar los bytes que se conservan,
  codificar Windows-1252, descripción «Editable / Sin guardar / Guardado» y textos de error.
- Interfaz (13): editar y guardar, cursor al final e Intro, solo lectura, cancelar, borrar línea,
  archivo vacío, error de codificación, aviso al salir (también hacia otra app), fallo al
  guardar, mientras se guarda, editar desde una búsqueda y archivo que llega al editar.
- `tests/android/edit-save.ps1`, nuevo.

Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- Precaución sin fallo reproducido: según el código de Slint, lo que el teclado tenga en
  composición no está en el texto hasta perder el foco, así que «Listo» suelta el foco antes de
  leerlo. En el emulador (Gboard) **no se ha reproducido**: una versión sin esa línea también
  pasa el caso «teclado en pantalla» de `edit-save.ps1`, que por tanto no la vigila. Los tests
  del PC no pueden probarlo (ese código de Slint es solo de Android).
- «Listo» y «Guardar» quedaban pegados al borde derecho: separados.

## Veredicto

✅ Se fusiona con `main`.

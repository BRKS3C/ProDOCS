# Informe de tests — feat/zip-ver

- **Fecha**: 2026-12-26
- **Rama**: `feat/zip-ver`
- **Commit**: `de2194a`
- **Qué cambia**: un `.zip` enseña la lista de lo que lleva, se busca por nombre, cada archivo se
  abre con su vista (de solo lectura) y Atrás vuelve a la lista.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También el de Android (`cargo ndk … clippy`) |
| `cargo test --workspace` | ✅ | 795 tests (app 266, núcleo 375, integración 100, ida y vuelta 54), 795 pasan |
| Tests en Android (`tests/android/view-zip.ps1`) | ✅ | 17 de 17 en el emulador `ProDOCS_API37` (el móvil no estaba conectado). 20.000 entradas: lista en 79 ms y 60 MB de memoria; una letra, 2 ms. Archivo de 50 MB: sale en 76 ms, 119 MB de memoria |
| Prueba manual en la app | ✅ | capturas del guion revisadas: lista, búsqueda, cada tipo de archivo y los avisos |

**Con archivos reales** (hecho el mismo día, ya publicada la versión: debió hacerse antes de
fusionar): 17 ZIP de Zenodo, de 4 kB a 3,8 MB. Las 17 listas coinciden con las de otro lector y
todo lo de dentro se saca y se abre sin fallos. Solo en el PC, con la lógica de la app.

## Tests nuevos o modificados

- `prodocs-core`, `archive/tests.rs`: la lista (orden, carpetas, tamaños, nombres en UTF-8 y
  CP437), la búsqueda, sacar un archivo, contraseña, dañado, compresión que no se admite, enorme
  (declarado y mintiendo), a disco lo grande, 20.000 entradas, más de 100.000, vacío, roto y
  cuándo se ve como lista.
- `prodocs-app`, `ui_tests/archive.rs`: la lista en pantalla, buscar, abrir y volver (con la
  búsqueda y en el mismo sitio), solo lectura, ZIP dentro de ZIP, «Abrir con», contraseña,
  dañado, cortado, vacío, 10.000 entradas y abrir otro archivo después.
- `tests/android/view-zip.ps1`: nuevo.

Se adapta el programa a los tests, no los tests al programa (`CLAUDE.md`, "Regla de oro").
Ningún test existente ha cambiado lo que espera. Al añadir el tipo «ZIP» a `Content`, cinco
`match` de tests existentes dejaban de compilar y llevan una rama más que falla si sale un ZIP
(`content.rs`, `ui_tests/book/csv.rs`, `ui_tests/book/edit.rs`, `tests/integration/csv.rs` y
`tests/roundtrip/csv.rs`).

**Queda uno por decidir**: el paso 7 de `tests/android/view-xlsx.ps1` abre un `.zip` y espera
verlo como bytes, que era lo correcto antes de este cambio. Ahora sale su lista, que es lo que
pide el prompt, así que ese paso fallará. No se ha tocado: cambiarlo necesita tu permiso.

## Fallos y cómo se resolvieron

- Dos tests nuevos fallaron con la primera versión: un ZIP que miente sobre un tamaño salía como
  «dañado» y uno comprimido con bzip2, como «no se ha podido leer». Se arregló el programa.
- En el emulador, el toque sobre el archivo con contraseña caía en el aviso rojo, que empuja la
  lista: se corrigió dónde toca el guion (lo que comprueba es lo mismo).

## Veredicto

✅ Se fusiona con `main`

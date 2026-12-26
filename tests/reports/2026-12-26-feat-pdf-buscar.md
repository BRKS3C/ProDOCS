# Informe de tests — feat/pdf-buscar

- **Fecha**: 2026-12-26
- **Rama**: `feat/pdf-buscar`
- **Commit**: `0554a91` (fusión: `29b1d84`)
- **Qué cambia**: se busca en los PDF con enfoque: solo quedan a la vista las franjas de cada página
  que coinciden, con su número, y en cuántas páginas está. La caja se abre con una lupa.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También con `cargo ndk` para `x86_64` |
| `cargo test --workspace` | ✅ | 584 tests, 584 pasan |
| Tests en Android (`tests/android/view-pdf.ps1`) | ✅ | Emulador `ProDOCS_API37`, 14 de 14; el móvil no estaba conectado |
| Prueba manual en la app | ✅ | Capturas revisadas: lo encontrado, sin coincidencias, escaneo, vuelta y 300 páginas |

Medidas en el emulador con el PDF de 300 páginas: el texto se lee en 660-672 ms la primera vez que
se busca; cada dibujo, 20 ms como mucho al desplazarse por lo encontrado; memoria, 92 MB como
mucho. El APK `x86_64` pesa 22,3 MB.

## Tests nuevos o modificados

- `tests/integration/pdf.rs` (10 nuevos): texto línea a línea, palabras partidas, mayúsculas y
  acentos, párrafo con su título, frase en dos líneas y en columnas, varios trozos, tabla larga con
  su cabecera, página girada, texto oculto de un escaneo y PDF sin letras.
- `crates/prodocs-core/src/pdf/layout.rs` (3 nuevos): colocación de las franjas y su dibujo.
- `crates/prodocs-app/src/ui_tests/pdf.rs` (9 nuevos): lupa, vista reducida con lo dibujado, volver
  donde se estaba, empezar por el primer resultado, Atrás, sin coincidencias, sin texto, 300
  páginas, pellizco y cambio de archivo.
- `tests/android/view-pdf.ps1`: 6 comprobaciones de búsqueda más (de 8 a 14) y un parámetro nuevo,
  `-Lens`; las 8 que ya había no cambian.
- Fixtures nuevos: `busqueda.pdf` y `sin-texto.pdf`. Los que había no cambian ni un byte.

Ningún test que ya existiera se ha cambiado. El test que exige que un PDF recién abierto no tenga
caja de búsqueda sigue igual y pasa: por eso la caja se abre con una lupa.

## Fallos y cómo se resolvieron

- `de_una_tabla_larga_quedan_las_filas_de_alrededor_y_su_cabecera` (nuevo en esta rama) falló la
  primera vez por un error al escribirlo: su comentario pedía «la fila y dos a cada lado», pero las
  alturas enumeradas estaban corridas una fila. Se corrigieron las alturas (la de la fila tercera
  por debajo pasó de «se ve» a «no se ve» y se añadió la segunda por encima); el programa no cambió.
- `view-pdf.ps1`, dos fallos del guion y no de la app: `-Lens 986,205` llegaba como un número, y al
  desplazar lo encontrado el dedo pasaba por encima del teclado.

## Veredicto

✅ Se fusiona con `main`.

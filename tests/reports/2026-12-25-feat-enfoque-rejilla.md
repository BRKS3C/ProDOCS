# Informe de tests — feat/enfoque-rejilla

- **Fecha**: 2026-12-25
- **Rama**: `feat/enfoque-rejilla`
- **Commit**: `3762492` (código probado; después solo cambian `.gitignore`, el guion de medidas y
  documentos)
- **Qué cambia**: caja de búsqueda en «Hoja de ejemplo». Al escribir quedan solo las filas que
  coinciden, con su número de fila, o «Sin coincidencias». El botón de borrar o Atrás devuelven la
  vista completa en la misma posición. En `prodocs-core`, el índice de búsqueda.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También para Android (`cargo ndk … clippy`) |
| `cargo test --workspace` | ✅ | 65 tests, 65 pasan (37 de la app y 28 de `prodocs-core`) |
| Tests en Android (`tests/android/`) | ✅ | Móvil nubia NX769J (Android 16, 120 Hz); APK *release* `arm64-v8a` (12,6 MB). Arranque en frío y sin fallos |
| Prueba manual en la app | ✅ | Ver abajo |

**Probado en el móvil** (capturas en `tests/android/out/04-enfoque/`, que no se suben):

- Desplazar hasta la fila 127 y buscar «lucia pena»: salen 39 filas, todas de «Lucía Peña».
- Botón de borrar: vuelve a la fila 127 con las mismas columnas.
- Con el teclado en pantalla, «zz»: «Sin coincidencias». Borrando las dos letras, vuelve todo.
- Tecla «buscar» del teclado y después Atrás: quita el filtro sin salir de la hoja. Otro Atrás
  lleva al inicio.

## Medidas: filtrado de 10.000 filas × 30 columnas

Tres repeticiones con `tests/android/measure-sheet.ps1 -Search`, escribiendo «lucia pena» (diez
filtrados por repetición). Tiempos tomados de logcat.

| Medida | 1 | 2 | 3 |
| --- | --- | --- | --- |
| Filtrado medio (ms) | 1,61 | 1,52 | 1,58 |
| Filtrado más lento (ms) | 2,92 | 3,41 | 3,36 |
| Preparar el índice, solo en la primera letra (ms) | 17,0 | 18,5 | 23,6 |
| Arranque en frío (ms) | 137 | 140 | 153 |
| Memoria en el inicio (PSS, MB) | 55,8 | 55,7 | 55,6 |
| Con la hoja abierta (PSS, MB) | 62,6 | 62,2 | 62,2 |
| Tras los gestos (PSS, MB) | 82,8 | 82,4 | 82,6 |
| Buscando (PSS, MB) | 87,9 | 87,5 | 87,7 |
| Fotogramas al desplazar / perdidos | 839 / 0 | 849 / 0 | 840 / 0 |

- El tiempo de filtrado es el de buscar y cambiar las filas a la vista; no incluye el dibujo.
- La primera letra suma el índice (unos 20 ms, dos o tres fotogramas a 120 Hz). Se prepara ahí
  para que abrir una hoja sin buscar no lo pague.
- Buscar suma unos 5 MB, con el teclado abierto.

## Tests nuevos o modificados

- `prodocs-core`, `search` (13): mayúsculas y acentos en los dos sentidos; ñ y diéresis; letra y
  acento sueltos; coincidencia parcial; filtro vacío; sin resultados; una coincidencia no pasa de
  una celda a otra; las cabeceras no se buscan; la hoja de 10.000 filas.
- `prodocs-app`, `ui_tests` (12): la caja entre la barra y la rejilla; solo las filas que
  coinciden, con su número; sin tildes; «Sin coincidencias» y vuelta de todo; misma posición al
  borrar (con el botón y letra a letra); cada búsqueda empieza arriba; Atrás quita la búsqueda
  antes de cerrar la hoja, también tras la tecla «buscar»; cerrar la hoja la olvida; la del inicio
  no filtra la hoja; el texto se sigue cambie como cambie; resultados sobre el teclado.

Todos se escribieron antes que el código y se vieron fallar. Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- **Atrás cerraba la app tras la tecla «buscar» del teclado**: la caja soltaba el foco y las
  teclas ya no llegaban. Lo detectó un test; ahora el foco vuelve a la pantalla.
- **Borrar todo con el teclado de Android no habría quitado el filtro**: en ese caso Slint no
  llama a `edited`. Visto en su código antes de usarlo; se filtra con `changed`, y se comprobó en
  el móvil.

## Decisiones tomadas al implementar

- «munoz» encuentra «Muñoz», y «guemes», «Güemes»: se ignoran también la virgulilla de la ñ y la
  diéresis (anotado en `PLANS.md`, R2; se puede cambiar).
- La unidad de enfoque es la fila: la hoja de ejemplo no tiene celdas combinadas. Los bloques
  llegan con XLSX (fase 4).

## Veredicto

✅ Se fusiona con `main`.

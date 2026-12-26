# fixtures/ — Archivos de prueba

Archivos de entrada que usan los tests. Se organizan como
`<categoría>/<formato>/<descripción>.<ext>`, con categorías como `documents`, `data`, `code`,
`images`, `media`, `archives` y `other`. Las carpetas se crean según se necesiten.

Reglas:
- Solo archivos creados para el proyecto o con licencia libre. **Nunca archivos personales.**
- Archivos pequeños: lo justo para cubrir el caso que se prueba.
- Git no toca sus bytes (`.gitattributes` marca esta carpeta como `-text`), así que los
  finales de línea y la codificación se conservan tal cual.

## Origen y licencia

| Archivo | Origen | Licencia | Qué caso cubre |
| --- | --- | --- | --- |
Todos los de `other/` son datos inventados, generados para el proyecto (bytes exactos escritos
con un script). Sirven a `roundtrip/`.

| Archivo | Origen | Licencia | Qué caso cubre |
| --- | --- | --- | --- |
| `other/txt/finales-mezclados-utf8-bom.txt` | Del proyecto | Del proyecto | UTF-8 con BOM; finales `\r\n`, `\n` y `\r`, línea vacía y última sin salto |
| `other/txt/utf8-con-bytes-rotos.txt` | Del proyecto | Del proyecto | UTF-8 con bytes que no son ninguna letra |
| `other/txt/utf16le-bom.txt`, `utf16be-bom.txt` | Del proyecto | Del proyecto | UTF-16 en los dos órdenes, con una letra de dos unidades |
| `other/txt/utf16le-sin-bom.txt` | Del proyecto | Del proyecto | UTF-16 sin marca |
| `other/txt/windows-1252.txt` | Del proyecto | Del proyecto | Windows-1252 con un byte (`0x81`) sin letra |
| `other/txt/vacio.txt`, `solo-marca.txt` | Del proyecto | Del proyecto | Vacío, con y sin marca |
| `other/bin/todos-los-bytes.bin` | Del proyecto | Del proyecto | Binario con todos los valores de un byte |

Los de `data/xlsx/` y `data/xls/` los genera `cargo run -p prodocs-tests --example xlsx_fixtures`
(`examples/xlsx_fixtures.rs`), con nombres y turnos inventados; su estructura imita la de un
cuadrante de trabajo. Sirven a `integration/`.

| Archivo | Origen | Licencia | Qué caso cubre |
| --- | --- | --- | --- |
| `data/xlsx/cuadrante-sintetico.xlsx` | Del proyecto | Del proyecto | 3 hojas, días en las filas 1-2 (repetidas antes de la leyenda), bloques de 3 filas con el nombre combinado (con y sin número), horas como fracción de día, códigos, un texto partido, turnos de noche, `SUM` en AH, totales con fórmulas compartidas y leyenda de colores |
| `data/xlsx/cuadrante-horas-texto.xlsx` | Del proyecto | Del proyecto | Una persona: 1 hoja, todo el texto en línea y las horas como texto |
| `data/xls/cuadrante-sintetico.xls`, `cuadrante-horas-texto.xls`, `formatos.xls` | Del proyecto | Del proyecto | Los mismos libros que los de `data/xlsx/`, como Excel 97-2003 (BIFF8), con lo que escribe Excel: textos en tabla común partida en `CONTINUE` (o en la celda), `MULRK`, `MULBLANK`, fórmulas con su resultado guardado, combinadas, paleta propia, `FORMAT`, fuentes, filas y columnas ocultas, anchos y paneles |
| `data/xlsx/formatos.xlsx` | Del proyecto | Del proyecto | Un formato de número por fila (horas, fechas, enteros, decimales, importe, porcentaje y uno que no se sabe), colores de tema con matiz, de la paleta y directos, fila y columna ocultas, color de fila y de columna enteras, anchos y paneles inmovilizados |

Los de `documents/pdf/` los genera `cargo run -p prodocs-tests --example pdf_fixtures`
(`examples/pdf_fixtures.rs`), con textos inventados y bloques de color en sitios conocidos. Sirven a
`integration/`.

| Archivo | Origen | Licencia | Qué caso cubre |
| --- | --- | --- | --- |
| `documents/pdf/tres-paginas.pdf` | Del proyecto | Del proyecto | A4 de pie, A4 tumbada y A4 girada 90°, cada una con un bloque de color |
| `documents/pdf/danado.pdf` | Del proyecto | Del proyecto | Cabecera y catálogo, sin ninguna página |
| `documents/pdf/con-contrasena.pdf` | Del proyecto | Del proyecto | Cifrado de 40 bits que pide contraseña (`secreto`) |
| `documents/pdf/solo-restricciones.pdf` | Del proyecto | Del proyecto | Cifrado sin contraseña para abrirlo, solo limita lo que se puede hacer |
| `documents/pdf/busqueda.pdf` | Del proyecto | Del proyecto | Para buscar: títulos, párrafos y una tabla; palabras partidas y dos columnas; una página girada y un escaneo con su texto oculto |
| `documents/pdf/sin-texto.pdf` | Del proyecto | Del proyecto | Dos páginas sin ninguna letra: un escaneo y un rectángulo |

Los de `images/` los genera `cargo run -p prodocs-tests --example image_fixtures`
(`examples/image_fixtures.rs`): dibujos de colores lisos, sin nada real. El de «cuatro cuartos»
es de 60 × 40: arriba rojo y verde, abajo azul y blanco. Sirven a `integration/` y a los tests de
la interfaz.

| Archivo | Origen | Licencia | Qué caso cubre |
| --- | --- | --- | --- |
| `images/png/colores.png`, `jpeg/colores.jpg`, `gif/colores.gif`, `webp/colores.webp`, `bmp/colores.bmp` | Del proyecto | Del proyecto | Los cuatro cuartos en cada formato que se ve |
| `images/jpeg/girada.jpg` | Del proyecto | Del proyecto | Los cuartos guardados de lado, con la orientación en sus datos (EXIF) |
| `images/gif/animada.gif` | Del proyecto | Del proyecto | Dos fotogramas: rojo y azul |
| `images/png/transparente.png` | Del proyecto | Del proyecto | Mitad roja y mitad transparente |
| `images/png/grande.png` | Del proyecto | Del proyecto | 4200 × 4200 en gris: se ve reducida |
| `images/png/enorme.png` | Del proyecto | Del proyecto | Dice medir 40.000 × 40.000 (cabecera y poco más) |
| `images/png/rota.png`, `jpeg/rota.jpg` | Del proyecto | Del proyecto | Cortadas a medias |

Los de `documents/docx/` los genera `cargo run -p prodocs-tests --example docx_fixtures`
(`examples/docx_fixtures.rs`), con textos y nombres inventados. Sirven a `integration/` y a los
tests de la interfaz.

| Archivo | Origen | Licencia | Qué caso cubre |
| --- | --- | --- | --- |
| `documents/docx/informe-sintetico.docx` | Del proyecto | Del proyecto | Título y títulos de sección por el nombre del estilo, negrita y cursiva, una tabla con cabecera, una lista con viñetas y otra numerada, y párrafos para desplazarse |
| `documents/docx/danado.docx` | Del proyecto | Del proyecto | El mismo, con `word/document.xml` cortado a la mitad |

El de `documents/markdown/` está escrito a mano, con textos y nombres inventados. Sirve a
`integration/` y a los tests de la interfaz.

| Archivo | Origen | Licencia | Qué prueba |
| --- | --- | --- | --- |
| `documents/markdown/notas-sinteticas.md` | Del proyecto | Del proyecto | Títulos, negrita, cursiva, código, un enlace, una tabla, listas (viñetas, números y tareas), una cita, un comentario HTML, una raya, un bloque de código y una imagen |

Los de `data/csv/` son datos inventados, escritos byte a byte con un script. Sirven a
`integration/`.

| Archivo | Origen | Licencia | Qué caso cubre |
| --- | --- | --- | --- |
| `data/csv/turnos-punto-y-coma-utf8-bom.csv` | Del proyecto | Del proyecto | Punto y coma, UTF-8 con BOM, CRLF, comillas con separador y salto dentro, decimales con coma y filas de distinto largo |
| `data/csv/ciudades-coma-utf8.csv` | Del proyecto | Del proyecto | Comas, UTF-8 sin marca, `\n` |
| `data/csv/precios-windows-1252.csv` | Del proyecto | Del proyecto | Windows-1252, como lo guarda Excel en Windows |
| `data/csv/inventario-utf16le-bom.tsv` | Del proyecto | Del proyecto | TSV en UTF-16 con marca y una coma dentro de una celda |

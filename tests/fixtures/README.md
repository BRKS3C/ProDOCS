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

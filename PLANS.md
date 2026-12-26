# PLANS.md — Requisitos, hoja de ruta y decisiones

## Objetivo

**ProDOCS**: una app Android escrita **totalmente en Rust** que abra y edite prácticamente
cualquier archivo en el propio dispositivo. Debe ser muy rápida y ligera, y tener una
**búsqueda con enfoque** que muestra solo lo que buscas.

## Requisitos

| # | Requisito | Prioridad | Estado |
| --- | --- | --- | --- |
| R1 | **Todo en Rust**, interfaz incluida, para que sea muy rápida y consuma pocos recursos (nativa, sin WebView ni JavaScript) | P0 | Decidido (2026-12-18) |
| R2 | **Búsqueda con enfoque**: al buscar, la vista muestra solo lo que coincide (ver especificación abajo) | P0 | Funciona en los libros XLSX (bloques combinados), en el visor de texto y hexadecimal (2026-12-25), en las tablas CSV y TSV, por filas, y en los PDF, por párrafos (2026-12-26) |
| R3 | El nombre de la app es **ProDOCS** | P0 | Hecho: repositorio renombrado |
| R4 | **Catálogo completo de formatos** (tabla abajo), por fases | P1 | Pendiente de ordenar |
| R5 | **Buscar en todo el teléfono** desde la lupa del inicio, por nombre o extensión, con un buscador muy moderno («Buscar en todo el teléfono») | P1 | Pedido el 2026-12-26; desde la 0.16.0 se busca y se abre; falta el aspecto muy moderno (`prompts/27`) |
| R6 | **Cambiar el nombre** de cualquier archivo desde la app («Cambiar el nombre de un archivo») | P1 | Pedido el 2026-12-26; sin hacer (`prompts/28`) |
| R7 | **Rellenar PDF** y otros formularios («Rellenar formularios») | P1 | Pedido el 2026-12-26; sin hacer (`prompts/29` a `32`) |

Prioridades: P0 imprescindible para la v1, P1 importante, P2 deseable.

## R2 — Búsqueda con enfoque (especificación)

### Idea

Cuando el usuario busca algo dentro de un documento, la app no se limita a resaltar las
coincidencias: **oculta todo lo demás** y deja a la vista solo las partes que contienen lo
buscado, más el contexto mínimo para entenderlas, como las cabeceras. Al salir del enfoque
vuelve todo. Es solo una vista: **nunca modifica el archivo**.

### Caso real que lo motiva: cuadrante de trabajo en Excel

El usuario tiene cuadrantes mensuales en XLSX con esta estructura (analizada el 2026-12-18
sobre un archivo real; **el archivo no se sube al repositorio** porque contiene datos
personales):

- Varias hojas (por servicio o zona) con la misma rejilla.
- La fila 1 tiene los días del mes y la fila 2, la inicial del día de la semana. Ambas se
  repiten más abajo, antes de la leyenda.
- **Cada persona es un bloque de 3 filas**, con su nombre en una celda **combinada
  verticalmente** en la columna A (por ejemplo `A6:A8`). Las filas son: hora de entrada, hora
  de salida y horas trabajadas. El total del mes está en la columna AH con una fórmula `SUM`.
- Las horas se guardan como fracción de día (`0.2916…` = 07:00), así que hay que respetar el
  formato de número de cada celda. También hay códigos de texto como `V`, `B`, `CUR` o `PK`.
- Al final hay filas de totales y una leyenda de colores.
- Vistos otros cuatro archivos el 2026-12-25 (tampoco se suben). Además de lo anterior:
  - La celda del nombre suele llevar delante el número de empleado; en algunas hojas, solo el
    nombre.
  - Un texto puede ir partido entre la celda de entrada y la de salida del mismo día.
  - Los libros llegan a 6 hojas; la rejilla ocupa hasta la columna AK y la fila 180.
  - La exportación de una sola persona tiene una hoja y **guarda las horas como texto**
    (`23:00:00`), no como fracción de día.

**Comportamiento esperado**: al buscar un nombre (o parte de él), cada hoja muestra solo:

1. Las filas de cabecera (días y días de la semana).
2. El bloque completo de 3 filas de esa persona, con su total.

Las demás personas, los totales y la leyenda quedan ocultos. Las hojas donde la persona no
aparece se ocultan o se marcan como "sin coincidencias".

### Reglas generales (todas las categorías de archivo)

- **Unidad de enfoque**: la búsqueda no muestra celdas o líneas sueltas, sino la *unidad
  lógica* que contiene la coincidencia.

  | Formato | Unidad de enfoque |
  | --- | --- |
  | Hoja de cálculo | Bloque de registro: las filas que abarca una celda combinada verticalmente en la columna de etiquetas. Si no hay combinadas, la fila. |
  | CSV | Fila, más la cabecera |
  | Documento (DOCX, Markdown, HTML…) | Párrafo o fila de tabla, con el título de su sección |
  | PDF | Bloque de texto o región de la página |
  | Código o texto | Línea con N líneas de contexto, o la función o bloque que la contiene |

- **Contexto que siempre se conserva**: cabeceras de hoja (filas superiores o inmovilizadas),
  cabeceras de columna y títulos de sección.
- **Coincidencias**: sin distinguir mayúsculas ni acentos ("estefania" encuentra
  "ESTEFANÍA") y por coincidencia parcial. Tampoco la diéresis ni la virgulilla: "munoz"
  encuentra "Muñoz" (concretado al implementarlo, 2026-12-25; se puede cambiar). Los espacios
  de los lados no cuentan y una coincidencia no pasa de una celda a otra. Las cabeceras de
  columna no se buscan: son contexto. Por decidir: búsqueda de varios términos a la vez.
- **Libros XLSX** (concretado al implementarlo, 2026-12-25; se puede cambiar):
  - La **cabecera** son las filas anteriores al primer bloque de registro, aunque solo esté
    inmovilizada la primera (así son los cuadrantes reales). Sin bloques en las primeras 10 filas,
    las inmovilizadas o, si no hay, la primera fila. Se queda fija al desplazar los resultados.
  - La **columna de etiquetas** es, entre las tres primeras, la que más combinadas verticales
    tiene. Lo que queda fuera de los bloques va por filas.
  - Se busca **lo que se ve**: ni filas, columnas u hojas ocultas ni lo que tapa una combinada.
  - Una coincidencia solo en la cabecera deja la cabecera. Si no hay ninguna, la hoja queda
    vacía, sin cabecera.
  - Las pestañas dicen cuántas unidades coinciden en cada hoja (las de 0, atenuadas) y la línea
    bajo la caja, en cuántas hojas. No se cambia de hoja solo: desde una sin coincidencias hay un
    botón por cada hoja que las tiene.
  - Al salir se sigue en la hoja que se estaba mirando, donde estaba antes de buscar.
- **Texto** (concretado al implementarlo, 2026-12-25; se puede cambiar): cada línea que coincide
  se ve con **2 líneas** antes y después, y una raya separa los bloques. De una línea que ocupa
  más de 12 filas de pantalla solo se ven las filas de lo encontrado, con 2 alrededor.
- **Binario** (igual, se puede cambiar): solo las filas con la coincidencia. Se busca el texto,
  sin distinguir mayúsculas (las letras con tilde, tal cual), y también los bytes si lo escrito
  es hexadecimal (`ff d8`).
- **Varias hojas o páginas**: un resumen indica en cuáles hay coincidencias y permite saltar
  entre ellas.
- **Salida**: un toque (el botón de borrar, o Atrás) vuelve a la vista completa, en la misma
  posición. Mientras se busca, cada cambio del texto empieza por el primer resultado.
- **Rendimiento**: el filtrado debe ser instantáneo mientras se escribe, también en hojas de
  decenas de miles de filas, porque indexar en Rust es barato.

### Criterios de aceptación (tests)

- Fixture **sintético** `tests/fixtures/data/xlsx/cuadrante-sintetico.xlsx` con la misma
  estructura que el real y nombres inventados.
- Al buscar a la persona B, cada hoja deja visibles las filas 1-2 y el bloque de 3 filas de B,
  con su total. El resto se oculta.
- Buscar sin acentos encuentra nombres con acentos.
- Buscar un término que no existe deja la vista vacía con el mensaje "sin coincidencias", sin
  errores.
- El archivo guardado después de usar el enfoque es idéntico en bytes al original (test de ida
  y vuelta).

## Catálogo de formatos (R4)

Todo lo que ProDOCS debe abrir y editar a largo plazo. Falta decidir el orden.

| Categoría | Formatos principales | Orden en ProDOCS |
| --- | --- | --- |
| Documentos | PDF, DOCX/DOC, ODT, Markdown, AsciiDoc, HTML, LaTeX (vista previa), RTF, PowerPoint, EPUB, pases de Apple Wallet | por decidir |
| Hojas de cálculo y datos | XLSX, XLSB, ODS, XLS, XLSM (macros), CSV, JSON, SQLite, Parquet, Power BI (.pbix, solo lectura), Jupyter | **primero** (caso real de R2) |
| Código y configuración | Unos 70 lenguajes con resaltado; diagramas Mermaid y Graphviz | por decidir |
| Partituras | MusicXML/MXL, MuseScore, Guitar Pro 3–7, MIDI, ABC; reproducción y edición | por decidir |
| Imágenes | PNG, JPEG, GIF, WebP, AVIF, JXL, HEIC, RAW, TIFF, PSD, SVG (editor vectorial); OCR | ver PNG, JPEG, GIF, WebP y BMP, hecho (2026-12-26) |
| Audio y vídeo | Formatos web más MKV, MOV, AVI y otros; subtítulos; listas de reproducción | por decidir |
| Contraseñas | KeePass (.kdbx): desbloquear, editar y guardar, códigos TOTP | por decidir |
| Contactos y calendarios | VCF e ICS, editados en formulario | por decidir |
| Mapas | GeoJSON, KML/KMZ, GPX con editor de mapa | por decidir |
| Química | Molfile, SDF, RXN, SMILES | por decidir |
| Subtítulos | SRT, WebVTT, ASS/SSA con forma de onda | por decidir |
| Trazas y perfiles | Perfetto, systrace, pprof, perf y otros (línea de tiempo y gráfico de llama) | por decidir |
| Archivos comprimidos | ZIP, TAR, 7z, RAR: explorar, abrir y editar dentro | ver ZIP, hecho (2026-12-26) |
| Resto | Texto desconocido como texto y binario desconocido como hexadecimal | **primero** (garantía básica): visor y edición de texto hechos (2026-12-25) |
| Transversal | Edición colaborativa P2P, 12 idiomas, autoguardado del trabajo en curso, archivos con contraseña | por decidir |

El catálogo es muy amplio y es un objetivo a largo plazo, así que se avanza por fases y se
publica cada una cuando está probada.

## Interfaz: Slint

Decisión del usuario (2026-12-25): la interfaz es **moderna y se hace con Slint**, sin
comparar antes con otros frameworks.

- La interfaz se escribe en `.slint`, el lenguaje declarativo de Slint, y la lógica en Rust.
- **Aspecto moderno**: tema claro y oscuro según el sistema, márgenes de las barras del sistema
  y zonas táctiles de al menos 48 dp.
- La licencia "royalty-free" sirve para apps móviles con la condición de **mostrar una
  atribución**: el widget `AboutSlint` dentro de la app **o** la insignia en la página web
  pública de descarga. Decisión del usuario (2026-12-25): **la app no dice con qué está
  hecha**, así que irá en la página de descarga cuando se publique (ver "Antes de publicar").
- Se usa Slint 1.19 con el estilo `material`. En Android, Slint trae un pequeño ayudante en
  Java (teclado, barras del sistema) que se compila al construir el APK. Es código de la
  dependencia, no nuestro, así que no es una excepción a "Todo en Rust".
- **Medidas de rendimiento** (R1 y R2), en Android, con 3 repeticiones:
  1. Tamaño del APK en release.
  2. Arranque en frío: `TotalTime` de `adb shell am start -W` (lo da `run-on-emulator.ps1`).
  3. Memoria: el "TOTAL PSS" de `adb shell dumpsys meminfo <paquete>` con la rejilla cargada.
  4. Fluidez: varios `adb shell input swipe` seguidos, midiendo los fotogramas lentos.
  5. Teclado de Android: aparece al tocar la caja y las tildes y la ñ funcionan.
  6. Tiempo de filtrado sobre 10.000 filas × 30 columnas, tomado de logcat.

## Visor de texto y hexadecimal

Hecho el 2026-12-25 (garantía de «nada deja de abrirse»). El binario es de solo lectura, y la app
lo dice; el texto se puede editar (ver abajo).

- **Qué es un archivo** se decide por su contenido, no por su nombre (`detect.rs`): con marca de
  orden, UTF-8 o UTF-16; sin ella, binario si tiene un cero o más de un 1 % de caracteres de
  control que un texto no lleva (salvo que sea UTF-16 en letras latinas); si no, UTF-8, o
  Windows-1252 cuando lo que no es UTF-8 abunda. UTF-32 se ve como binario.
- **Texto**: las líneas largas se parten entre palabras al ancho de la pantalla, con su número
  de línea. **Binario**: posición, bytes en hexadecimal y letras; 8 bytes por fila con el móvil
  de pie y 16 tumbado.
- Solo se escriben las filas que se ven.
- **Falta** (no pedido todavía): una barra para saltar a cualquier punto de un archivo enorme,
  y seleccionar y copiar texto.

## Editar texto y guardar

Hecho el 2026-12-25. La forma de editar se concretó al implementarlo (se puede cambiar).

- **Editar**: tocar una línea abre su editor a pantalla completa. «Listo» aplica el cambio; la
  ✕ o Atrás lo dejan como estaba; «Borrar línea» la quita. Intro parte la línea en dos, con el
  mismo fin de línea. De una línea de más de 4 kB se edita un trozo (13 filas alrededor de la
  tocada). Se puede editar también lo que deja una búsqueda.
- **Guardar**: nada se escribe hasta pulsar «Guardar». Salir con cambios pregunta antes.
- **Fidelidad**: solo se codifica lo que cambia; lo demás conserva sus bytes (marca de orden,
  finales de línea y bytes que no forman ninguna letra). Una letra que la codificación del
  archivo no tiene (un emoji en Windows-1252) se rechaza y se dice: no se convierte el archivo.
- **Permiso**: solo se edita si quien entrega el archivo deja escribir («Abrir con», según la
  app que lo envía). El selector del sistema concede el permiso aunque el proveedor no deje
  escribir (Proton Drive solo deja leer), así que además se mira lo que declara el documento
  (`Document.FLAG_SUPPORTS_WRITE`) y, si dice que no, se comprueba abriéndolo para escribir sin
  tocarlo (Android 17 deja escribir en sus «Documentos» sin declararlo). Si no, pone «Solo
  lectura».
- **Guardar una copia** (hecho el 2026-12-25; se puede cambiar): tocar una línea o una celda de
  un archivo de solo lectura dice por qué no se cambia y ofrece guardar una copia con el
  selector (`ACTION_CREATE_DOCUMENT`). El aviso de un guardado que falla también. La copia tiene
  exactamente lo que se ve (sin cambios, los mismos bytes), y desde entonces se sigue en ella,
  sin volver a abrir ni perder el sitio; el original no se toca. Las fórmulas, matrices y
  tablas no lo ofrecen: en la copia tampoco se podrían cambiar. Si Android cierra la app con el
  selector abierto, no hay nada que copiar y se dice (queda un archivo vacío donde se eligió).
- **Si la escritura falla**, se intenta dejar lo que había, se dice por qué y los cambios siguen
  en pantalla.
- **Falta** (no pedido todavía): deshacer; conservar los cambios sin guardar si llega otro
  archivo por «Abrir con» o Android cierra la app (hoy se pierden; ver «autoguardado» en el
  catálogo); avisar antes de guardar si otra app ha cambiado el archivo desde que se abrió (hoy
  se sobrescribe); editar binarios.

## Leer XLSX

Hecho el 2026-12-25 (`prodocs-core`, módulo `xlsx`) y visible en la app (ver «Ver XLSX»).

- **Con qué** (decidido al implementarlo): `zip` (deflate con `zlib-rs`) y `quick-xml`, las dos
  en Rust, sin partes en C, y un lector propio encima. Descartado `calamine`: no da el formato
  de cada celda (hace falta para enseñarla) ni deja saber de dónde sale cada cosa (hace falta
  para editar sin alterar el resto).
- **Qué lee**: las hojas en el orden de sus pestañas (las ocultas, marcadas; las de gráfico no
  salen), los valores (número, texto compartido o en línea, sí/no y error), las fórmulas con su
  resultado guardado (las compartidas señalan a la celda que las define), las combinadas, el
  índice de formato de cada celda y si las fechas cuentan desde 1904.
- **Al leer no calcula** fórmulas: se enseña el valor que guardó quien escribió el archivo. Solo
  al cambiar una celda se ponen al día las que dependen de ella (ver «Editar celdas de Excel»).
- **Fidelidad**: leer no toca los bytes, y cada hoja recuerda su entrada del ZIP para que al
  editar se reescriba solo esa y el resto se copie tal cual.
- **Errores** que se pueden explicar: no es un ZIP o está cortado; `.xls` antiguo o con
  contraseña; `.xlsb`; ZIP sin libro; una parte dañada (con su nombre); una parte de más de 512 MB.

**Lo que enseña cada celda** (hecho el 2026-12-25), como un Excel en español:

- **Números**: coma decimal y punto de millares; «General» con hasta once cifras. Secciones
  (positivos, negativos, cero y texto), porcentajes, miles, moneda y texto fijo.
- **Fechas y horas**: meses y días en español, los de serie como en España (`dd/mm/aaaa`), la
  cuenta de 1900 (con su 29 de febrero inexistente) y la de 1904, y `[h]:mm` para más de 24 h.
- **Texto, sí/no y errores**: el texto, tal como está escrito (las horas guardadas como texto se
  ven `23:00:00`); `VERDADERO`/`FALSO` y `#¡DIV/0!`.
- **Lo que no se sabe aplicar** (científica, fracciones, condiciones como `[>100]`) se ve con su
  valor. Una celda solo queda vacía si su formato la oculta a propósito (`0;-0;;@`), como en Excel.
- **Aspecto**: color de fondo (solo rellenos sólidos) y de letra (del tema con su matiz, de la
  paleta o directo, y el `[Red]` de un formato), negrita y alineación; las celdas sin escribir
  toman el de su fila o columna.
- **Hoja**: anchos de columna, filas y columnas ocultas y paneles inmovilizados. La tabla para la
  rejilla llega hasta la última celda con valor o color, o combinada, con un máximo de 5 millones
  de celdas (si no, se dice que es demasiado grande).
- Si `styles.xml` o el tema faltan o están dañados, el libro se abre sin ese aspecto.
- **No se lee**: formato condicional (los cuadrantes vistos no lo usan), bordes, cursiva, tamaño
  de letra ni altura de las filas.

## Editar celdas de Excel

Lógica (`prodocs-core`, `Workbook::change`) y edición en la app (`book/edit.rs`, `book.rs`)
hechas el 2026-12-25. Lo decidido al implementarlo (se puede cambiar):

**En la app**:

- **Tocar una celda** abre el mismo editor que una línea de texto, con su nombre («Celda B3») y
  lo que hay en ella. «Listo» o Intro aceptan (si la celda ya tiene varias líneas, Intro añade
  otra); la ✕ o Atrás la dejan como estaba. Para vaciarla se borra todo y se acepta.
- **Solo cuenta un toque de un dedo** que se levanta donde se apoyó: ampliar con dos dedos,
  desplazar o dejar el dedo quieto y llevárselo no abren nada.
- **Si no se puede cambiar** (fórmula, matriz, tabla o archivo sin permiso para escribir), sale un
  aviso «No se puede cambiar» con el motivo; con un archivo de solo lectura, además ofrece
  «Guardar una copia» (ver «Editar texto y guardar»).
- **Guardar** funciona como en el texto, y la línea de estado dice «Editable», «Sin guardar»,
  «Guardado» o «Solo lectura».
- **Buscando**, tras un cambio se vuelve a buscar lo mismo en lo que hay ahora, sin mover la
  vista: un bloque que deja de coincidir sale de ella.
- **Avisos** en rojo bajo la línea de estado: las fórmulas sin recalcular se acumulan hasta
  volver a abrir el archivo (guardar no las quita), y la de una hora guardada como texto dentro
  de una suma se va al arreglar su celda. Se nombran hasta tres celdas, con su hoja si hay
  varias, y se cuentan las demás.
- **Medido** en el nubia: en un libro de 10.000 × 30, un cambio tarda 0,4 s (se hace en el hilo
  de la interfaz) y guardar, 16 ms; en un cuadrante, 14 ms.
- **Falta** (no pedido todavía): deshacer, y escribir más allá de lo que la hoja ya tiene (una
  hoja vacía no se puede empezar).

**En el archivo**:

- **Lo que se toca del archivo**: en el XML de la hoja, solo la celda, que conserva su formato
  (una celda nueva toma el de su fila o su columna, como en Excel), y el resultado de las
  fórmulas que cambia. El texto va en la propia celda; la tabla de textos compartidos no se
  toca. Las demás partes del ZIP se copian con sus mismos bytes comprimidos.
- **Totales al día**: se recalculan las fórmulas que dependen de la celda, también las de otras
  hojas y los totales de totales, y se guarda su resultado.
  - Se calculan: `SUM` (rangos, celdas sueltas, columnas y filas enteras), `COUNTIF`, `+ - * /`,
    paréntesis y comparaciones, también en fórmulas compartidas, y las copias (`=A1`) de números,
    sí/no y errores. En los cuadrantes vistos solo hay `SUM` y sumas con `+`.
  - **No se calcula**, y conserva su resultado guardado: cualquier otra función u operador (`^`,
    `&`, `%`), un resultado que sería un texto, las fórmulas de matriz y las tablas de datos, las
    referencias en círculo y todo lo que depende de una de estas. Las que no dicen de qué
    dependen (un nombre definido, `INDIRECT`, `OFFSET`, otro libro, una columna de una tabla)
    quedan en duda con cualquier cambio. `Change::stale` dice cuáles son, para avisar.
  - Un criterio o un texto que se lee distinto según el idioma («7,5», una fecha) no se adivina:
    cuenta como no calculado.
  - Lo que sale igual no se toca, byte a byte.
  - **Una hora guardada como texto** (tecleada en una celda sin formato de hora) que entra en un
    `SUM` no cuenta: `Change::uncounted` lo dice. En los cuadrantes vistos lo que se suma son
    números sueltos, no celdas con formato de hora: teclear ahí «8:00» se guarda como texto.
  - Como en Excel, una suma con `+` que lee un texto («V») da `#¡VALOR!`; `SUM` lo salta.
- **Recalcular en Excel**: si el libro tiene alguna fórmula, en `workbook.xml` se le pide además
  que recalcule todo al abrirlo (`fullCalcOnLoad`).
- **Lo tecleado se entiende según la celda**, como en un Excel en español, pero sin cambiar su
  formato: lo que la celda no sabría enseñar se guarda como texto.
  - Horas («7:00», «160:30», «3:00 PM») en celdas de horas. En una celda de horas, **un número
    suelto son horas** («8» es 8:00 y «7,5» es 7:30), no días como en Excel.
  - Fechas («24/12/2026», «1-2-27», con hora o sin ella) en celdas de fechas.
  - Números con coma decimal y puntos de millares. «7.5» es texto. También es texto lo que
    perdería algo como número: ceros delante («007») o más de 15 cifras.
  - En una celda de porcentaje, «7» o «7%» son el 7 %.
  - «VERDADERO» y «FALSO». En una celda de texto (`@`), todo es texto.
  - Lo que ya estaba guardado como texto sigue siendo texto. Y en una hoja que guarda las horas
    como texto, las horas nuevas también.
  - Vacío deja la celda sin valor, con su formato.
- **Lo que se ofrece para editar** es lo que hay, no como se ve («1234567» y no «1.234.567»; la
  fecha entera aunque se vea solo el mes). Aceptarlo sin cambios, o escribir el mismo valor de
  otra forma, no cambia ni un byte.
- **No se puede cambiar**, y se dice por qué: una celda con fórmula, las que ocupa una fórmula de
  matriz o una tabla de datos, y los encabezados y totales de una tabla de Excel (la tabla
  repite lo que dicen y Excel daría el libro por dañado). Tampoco caben más de 32.767
  caracteres.
- **Combinadas**: se escribe en la primera celda del bloque.
- **La protección de hoja de Excel no se respeta**: es un candado de la interfaz de Excel, no del
  archivo, y el archivo es del usuario.
- **Falta**: fórmulas nuevas (lo que empiece por «=» se guarda como texto), cambiar formatos,
  añadir o quitar filas y columnas y editar libros `.xls` o `.xlsb`.

## Ver XLSX

Hecho el 2026-12-25 (`prodocs-core`, módulos `book` y `content`; `prodocs-app`, `book.rs` y
`book.slint`). Lo decidido al implementarlo (se puede cambiar):

- **Reconocerlo**: por el contenido. Un ZIP que no es un libro se ve como binario. Un libro que
  no se puede leer (cortado, dañado, con contraseña, `.xlsb` o demasiado grande) se ve como
  bytes, con un aviso que dice por qué. Los `.xls` se ven como libros (ver abajo).
- **Medidas**: un píxel de Excel es un punto de pantalla (dp), así que se ve como en Excel al
  100 %. Las filas miden todas 28 dp (la altura de cada una no se lee) y el texto va en una línea
  y, si no cabe, acaba en «…».
- **Ocultas** (filas, columnas y hojas): no se ven, como en Excel.
- **Inmovilizadas**: no se mueven, salvo que ocupen tanto que no dejen ver lo demás (queden
  menos de 80 dp a lo ancho o de 3 filas a lo alto); entonces se desplazan con el resto.
- **Colores**: los del archivo. Sin color propio, los de la app; en el tema oscuro, la letra de
  color sobre celdas sin relleno se aclara para que se lea.
- **Pestañas** abajo, como en Excel; cada hoja conserva dónde se dejó.
- **Ampliar y reducir** con dos dedos, del 50 % al 200 % (2026-12-25; se puede cambiar):
  - Cambian el texto, las columnas, las filas y las letras y números de alrededor; las pestañas,
    la barra de arriba y la caja de búsqueda, no.
  - La escala es del libro: vale para todas sus hojas y también al buscar. Otro libro empieza
    al 100 %.
  - Lo que hay entre los dedos se queda bajo ellos, salvo que la hoja no tenga más que enseñar
    por ese lado (no queda hueco) o que lo inmovilizado, al crecer, lo tape.
  - No se enseña el porcentaje ni hay botón para volver al 100 %: se pellizca.
- **Se edita** tocando una celda, si quien entrega el archivo deja escribir (ver «Editar celdas de
  Excel»); si no, es de solo lectura y la pantalla lo dice.
- **Búsqueda con enfoque** (R2, ver arriba): la misma caja que en el visor de texto.

## Ver Excel antiguo (`.xls`)

Hecho el 2026-12-26 (`prodocs-core`, módulo `xlsx::biff`). Lo decidido al implementarlo (se puede
cambiar):

- **Para qué**: el caso real de R2 es un cuadrante y puede llegar en este formato (Excel 97-2003).
- **Con qué**: un lector propio de BIFF8 sobre la crate `cfb`, que abre el archivo compuesto.
  Descartado `calamine`: da las celdas combinadas y distingue las fechas, pero no el formato de
  número de cada celda, ni colores, anchos, filas ocultas o paneles inmovilizados. El coste está
  en las dependencias `cfb`, `uuid`, `fnv` y `web-time`, todas en Rust.
- **Qué se ve**: lo mismo que de un `.xlsx` y con el mismo modelo de libro, así que la rejilla, las
  pestañas, el pellizco y la búsqueda con enfoque son los mismos.
- **Solo lectura, y lo dice**: la línea de arriba pone «Excel antiguo · tamaño · Solo lectura» y
  tocar una celda avisa de que solo se puede ver. No se ofrece «Guardar una copia»: la copia
  tampoco se podría cambiar.
- **Reconocerlo**: por el contenido, se llame como se llame. Un archivo compuesto sin libro dentro
  (un `.doc`, un `.ppt`) se sigue viendo como bytes, sin aviso.
- **Lo que se ve como bytes, con aviso**: cortado o dañado, con contraseña (también la que solo
  impide escribir) y los de antes de 1997 (Excel 5 y 95). Nunca se ve un libro a medias.
- **No se lee**: los colores de tema que Excel 2007 y posteriores añaden aparte (se ven los de la
  paleta, como en Excel 2003), los gráficos, ni las fórmulas en sí (se enseña su resultado
  guardado, igual que en XLSX).
- **Ojo**: algunos programas exportan con la extensión `.xls` una tabla en HTML o XML. Esos no son
  libros y se ven como texto.
- **Falta**: editar y, con ello, «Guardar como `.xlsx`».

## Ver CSV y TSV

Hecho el 2026-12-26 (`prodocs-core`, módulos `csv` y `book/table`). Se ve en la misma rejilla que
un libro de Excel. Lo decidido al implementarlo (se puede cambiar):

- **Reconocerlo**: lo sugiere el nombre (`.csv`, `.tsv`) o el tipo que declara quien lo entrega
  (`text/csv`, `text/comma-separated-values`, `application/csv`, `text/tab-separated-values`…;
  manda el nombre) y lo confirma el contenido. Cualquier otro texto sigue siendo texto, y un
  libro de Excel con nombre `.csv` se ve como libro.
- **Si no se puede leer como tabla** se ve como texto (o como bytes) y se dice por qué: no es un
  texto, es una página web o un XML, tiene unas comillas sin cerrar o más de 16.384 columnas.
  Uno vacío se ve como un texto vacío.
- **Separador**: en un `.tsv`, el tabulador. En un `.csv`, coma, punto y coma o tabulador: el que
  parte en celdas más filas de las primeras 100. En un empate, `;`, tabulador y `,`, porque los
  decimales llevan comas.
- **Comillas**, como Excel: solo envuelven si la celda empieza por ellas; dentro caben
  separadores, saltos de línea y comillas dobladas, y lo que haya tras las de cierre se queda en
  la celda.
- **Codificación**: la del visor de texto (UTF-8 con y sin marca, UTF-16 y Windows-1252).
- **Tabla**: sin formato, con la primera fila fija, letras de columna y números de fila, y sin
  pestañas. El ancho de cada columna sale de las primeras 200 filas (de 4 a 36 letras); lo que no
  cabe acaba en «…» y los saltos de línea se ven como espacios. Se amplía con dos dedos como un
  libro.
- **Archivos grandes**: al abrir se recorren una vez para saber dónde empieza cada fila; las
  celdas se descifran al pintarlas.
- **Búsqueda con enfoque**: por filas, con la primera como cabecera.
- **Se edita** tocando una celda, si quien entrega el archivo deja escribir (ver «Editar celdas
  de CSV y TSV»); si no, es de solo lectura y la pantalla lo dice.
- **Conocido**: un archivo sin `.csv` en el nombre, que se ve como tabla por su tipo, si
  «Recientes» tiene que guardar una copia, al abrirla desde ahí se ve como texto.

## Editar celdas de CSV y TSV

Hecho el 2026-12-26 (`prodocs-core`, `csv/edit.rs`). Lo decidido al implementarlo (se puede
cambiar):

- **En la app**, igual que en Excel: tocar una celda abre su editor («Celda B3»), «Listo» o Intro
  aceptan, se guarda con «Guardar» y la línea de estado y los avisos son los mismos. Sin permiso
  para escribir, se dice y se ofrece «Guardar una copia».
- **En el archivo** solo cambia lo que cambia dentro de la celda: el resto conserva sus bytes.
- **Comillas**: las que había se quedan, aunque dejen de hacer falta, y las de dentro se doblan.
  Solo se ponen otras si sin ellas se leería de otra forma: lleva el separador o un salto de
  línea, empieza por comillas, al vaciarla desaparecería la fila, parecería una página web o el
  archivo parecería separado por otra cosa.
- **Codificación, marca de orden y finales de línea**, como estaban. Una línea nueva dentro de una
  celda acaba como las que ya tiene o, si no tiene, como su fila. Una letra que la codificación no
  tiene se rechaza y se dice.
- **Lo tecleado se escribe tal cual**: no se interpreta (ni números, ni fechas, ni fórmulas:
  «=1+1» es un texto).
- **Una celda a la que su fila no llega** se puede escribir: se añaden delante los separadores
  justos.
- **No se puede cambiar**, y se dice: una celda de más de 32.767 caracteres (el tope de Excel) y la
  última fila de un UTF-16 cortado a media letra.
- **Falta** (no pedido todavía): deshacer, y añadir o quitar filas y columnas.
- **Conocido**: en un archivo de una sola fila separado por `;`, escribir un valor con varias
  comas hace que al volver a abrirlo se lea separado por comas, lleve o no comillas. Lo guardado
  es correcto.

## Ver PDF

Hecho el 2026-12-26 (`prodocs-core`, `pdf.rs` y `pdf/layout.rs`; en la app, `pdf.rs` y
`pdf.slint`). Lo decidido al implementarlo (se puede cambiar):

- **Con qué se dibuja**: [`hayro`](https://github.com/LaurenzV/hayro) 0.10 (Rust entero, sin nada en
  C; Apache-2.0 o MIT). Su intérprete da además cada letra con su posición, que es lo que hará
  falta para buscar. No se ha añadido ninguna biblioteca en C o C++ (PDFium es C++; MuPDF es C y
  con licencia AGPL): no ha hecho falta.
- **Qué es un PDF**: el que empieza por `%PDF-`. Si la marca viene algo después (en el primer KB),
  solo si además se abre.
- **Lo que no se abre** se ve como bytes y dice por qué: con contraseña, con un cifrado que no se
  admite o dañado. El cifrado solo para limitar (imprimir, copiar) sí se abre.
- **Vista**: una página debajo de otra, cada una a lo ancho; con dos dedos, de ese ancho (100 %) a
  cinco veces. Abajo, «Página 3 de 20» (la que más se ve; al final, la última). «Solo lectura».
- **Dibujo**: en un hilo aparte y de una en una: primero las páginas que se ven, luego el trozo
  ampliado, con más detalle, y por último la de antes y la de después. Solo se guardan esas. Una
  página entera ocupa como mucho 4 millones de píxeles.
- **Buscar** (`pdf/letters.rs` y `pdf/text.rs`; concretado al implementarlo, 2026-12-26; se puede
  cambiar):
  - La caja se abre con una **lupa** arriba, y no está siempre puesta como en las demás vistas:
    deja todo el sitio a las páginas, y un test que ya había exige que al abrir un PDF no haya
    caja. Si se prefiere siempre visible, hay que cambiar ese test (pendiente de permiso).
  - Un PDF no dice qué es un párrafo o una fila: se deduce de dónde está cada letra. Las franjas
    van **a todo lo ancho**, para no cortar tablas ni columnas.
  - Se ve el **párrafo** entero con la coincidencia; de uno de más de 8 líneas o de una tabla, la
    línea y 2 a cada lado, más la primera fila de la tabla (la cabecera). Además, el **título**
    más cercano de encima (letra un 25 % mayor o más).
  - Cada página con coincidencias lleva su número encima; arriba, «Coincidencias en 2 de 20
    páginas». Si no hay, «Sin coincidencias»; si el PDF no tiene texto (escaneado), se dice, y
    también cuántas páginas sin texto quedan sin mirar.
  - El texto se lee la primera vez que se busca, página a página, en el hilo que dibuja; los
    resultados van saliendo. La letra oculta de un escaneo reconocido también se encuentra.
  - Borrar o Atrás vuelven a las páginas, donde estaban y con la misma ampliación.
  - **Límites**: la escritura vertical (japonés, chino) no se encuentra por palabras; una frase
    partida con guion entre dos líneas no se junta; la cabecera de una tabla solo se reconoce si
    es su primera fila.
- **Todavía no**: escribir la contraseña, seguir enlaces, seleccionar texto ni saltar a una
  página.
- **Tamaño** (APK `arm64-v8a`): de 14,2 MB (0.5.0) a 20,0 MB. De los 5,8 MB, unos 4,4 son código
  de `hayro`, 0,5 las letras y tablas que lleva dentro y 0,9 el poder atrapar un fallo suyo
  (`panic = "unwind"`: un PDF que lo haga fallar se avisa en vez de cerrar la app; 18.000
  variantes estropeadas al azar no encontraron ninguno). Compilar para tamaño (`opt-level = "s"`)
  ahorraba 1 MB dibujando un 10-20 % más despacio: descartado.
- **Tiempo por página** a 1116 píxeles de ancho, en el PC: texto, 4-10 ms; un dibujo de 4.000
  curvas, 27 ms; un escaneo a 300 puntos por pulgada, 13 ms. En el emulador, un PDF de 300 páginas se
  prepara en menos de 10 ms y la memoria no pasa de 90 MB, ampliado incluido.

## Ver imágenes

Hecho el 2026-12-26 (`prodocs-core`, `picture.rs`; en la app, `picture.rs` y `picture.slint`).
Elegido por Claude al implementarlo (se puede cambiar):

- **Qué se ve**: PNG, JPEG, GIF, WebP y BMP, reconocidos por cómo empiezan (con la cabecera
  entera), se llamen como se llamen. Solo se ven: «Solo lectura», sin caja de búsqueda.
- **Con qué se descodifican**: la crate [`image`](https://github.com/image-rs/image) (Rust; MIT o
  Apache-2.0), que la app ya llevaba por dentro para PNG y JPEG.
- **Vista**: entera y en medio; con dos dedos, hasta que cada punto de la imagen ocupe dos de la
  pantalla (entre 5 y 40 veces), y con un dedo se desplaza. Debajo del nombre, formato, medidas y
  tamaño. Lo que deja ver a través va sobre gris claro.
- **Orientación**: la de los datos de la cámara (EXIF).
- **Lo que no se puede ver** se queda en sus bytes y dice por qué: cortada o dañada (un JPEG sin
  su final cuenta como cortado), o demasiado grande: descodificada ocuparía más de 384 MB (unos
  128 megapíxeles en color).
- **Las grandes** (más de 16 megapíxeles o más de 8192 de lado) se ven reducidas y lo dice: así
  la foto a la vista no pasa de 64 MB.
- **Animadas** (GIF, PNG y WebP): solo el primer fotograma, y lo dice.
- **Todavía no**: animarlas, pasar a la imagen de al lado, girar a mano, HEIC, AVIF, TIFF, SVG,
  RAW, y los perfiles de color (una foto en Display P3 se ve algo más apagada).

## Ver Word (DOCX)

Hecho el 2026-12-26 (`prodocs-core`: `docx.rs`, `docx/` y `rich.rs`; en la app, `doc.rs` y
`doc.slint`). Lo decidido al implementarlo (se puede cambiar):

- **Con qué se lee**: un lector propio sobre `zip` y `quick-xml`, como el de XLSX. Se reconoce
  por dentro, se llame como se llame. Lo cortado o dañado se ve como bytes y dice por qué.
- **Solo lectura**, y lo dice: «Word · 12,3 kB · Solo lectura». No hay «Guardar».
- **Qué se ve**:
  - Títulos (estilo «Title» o «heading N», en cualquier idioma, o nivel de esquema) y párrafos,
    con negrita, cursiva, mayúsculas y alineación.
  - Listas con viñetas y números: varios niveles, reinicios y estilos de numeración. También los
    títulos numerados.
  - Tablas al ancho de la pantalla, con las proporciones de Word y las celdas combinadas. Las
    filas que Word marca como cabecera tienen fondo.
  - El texto de los cuadros de texto, detrás de su párrafo; cada imagen, como «[Imagen]».
  - Con control de cambios, lo insertado sí y lo borrado no; lo oculto, no; de los campos (un
    índice, un enlace), el resultado.
- **No se ve**: colores, fuentes y tamaños propios, subrayado, tachado, sangrías y espaciado,
  encabezados y pies de página, notas al pie, comentarios ni el diseño de la página. De las
  ecuaciones, solo sus letras; de los símbolos de fuentes de símbolos, «□»; una tabla dentro de
  otra, como párrafos.
- **Buscar** (R2): la caja está siempre puesta, como en el texto y las hojas.
  - La unidad es el párrafo o la fila de tabla. Se ven además **todos los títulos** de su sección
    y, en una tabla, la cabecera (las filas marcadas en Word; si no hay, la primera). Si la
    primera columna tiene celdas combinadas, el bloque entero, como en Excel.
  - No se buscan las viñetas ni los números de las listas. Una raya separa lo que no va seguido,
    salvo entre filas de una misma tabla.
  - Cada búsqueda empieza por su primer resultado; borrar o Atrás vuelven al documento donde
    estaba.
- **Vista**: una lista que solo coloca lo que se ve. La letra es la del sistema; la de las
  tablas, algo menor.
- **Límites**: un `.doc` antiguo se ve como bytes sin decir que es un Word antiguo (decirlo
  cambia lo que espera un test que ya existe: pendiente de permiso). Una tabla de muchas
  columnas las estrecha; no se desplaza a lo ancho ni se amplía con dos dedos.

## Ver Markdown

Hecho el 2026-12-26 (`prodocs-core`: `markdown.rs` y `rich.rs`; en la app, `doc.rs` y
`doc.slint`). Lo decidido al implementarlo (se puede cambiar):

- **Con qué se lee**: `pulldown-cmark` (CommonMark con tablas, tachado, tareas, notas al pie,
  avisos de GitHub y cabecera de metadatos). La app ya lo llevaba dentro.
- **Qué es un Markdown**: un texto cuyo nombre acaba en `.md`, `.markdown`, `.mdown`, `.mkd` o
  `.mkdn`, o que llega como `text/markdown`. Lo que no es texto se ve como bytes.
- **Se abre con formato.** El botón de arriba pasa al texto, que se edita y se guarda como
  cualquier otro; Atrás vuelve al formato (la flecha de arriba cierra el archivo). El formato se
  vuelve a leer si el texto ha cambiado. Uno que no dice nada se abre como texto.
- **Qué se ve**: títulos, párrafos, negrita, cursiva, tachado y código; listas (también de
  tareas), citas, rayas, tablas y bloques de código línea a línea.
- **Enlaces**: se ven como enlaces y no se abren. La dirección se ve en el texto.
- **Imágenes**: «[Imagen: descripción]».
- **HTML dentro del Markdown**: los comentarios no se ven; de las etiquetas conocidas queda su
  efecto (saltos, negrita, imágenes, títulos) y lo que no se reconoce se ve tal cual.
- **Buscar** (R2): como en Word, se ven el párrafo o la fila de tabla con los títulos de su
  sección y la cabecera de la tabla. En un bloque de código, la línea con **2** antes y después.
  Se busca lo que se ve. Al cambiar de vista, la búsqueda sigue.
- **Archivos enormes**: se colocan solo las piezas que se ven; un párrafo de más de 4.000 letras
  se parte; una tabla de más de 32 columnas se ve línea a línea; uno de más de 8 MB se ve como
  texto, y lo dice.
- **Falta** (no pedido): abrir enlaces, ver las imágenes, colorear el código, saltar de un
  índice a su sección, seleccionar y copiar.

## Ver lo que hay en un ZIP

Hecho el 2026-12-26 (`prodocs-core`: `archive.rs`; en la app, `archive.rs` y `archive.slint`). Lo
decidido al implementarlo (se puede cambiar):

- **Qué es un ZIP**: lo que acaba en `.zip` o llega como `application/zip` **y** no es por dentro
  un libro, un documento, un PDF o una imagen. Uno que dice ser otra cosa (`archivo.xlsx`) se
  sigue viendo como bytes.
- **La lista**: solo archivos (las carpetas salen como texto bajo cada uno), por carpeta y
  nombre; cada uno con su carpeta, su tamaño descomprimido y «con contraseña» si la lleva. Los
  nombres sin marca de UTF-8 se leen como UTF-8 si lo son y, si no, como los escribe Windows.
- **Buscar** (R2): en el nombre y en las carpetas; la unidad es el archivo. Debajo dice cuántos
  de cuántos quedan.
- **Abrir**: cada uno con su vista, como si llegara suelto, incluido otro ZIP. Atrás y la flecha
  vuelven a la lista como estaba (búsqueda y sitio). El ZIP es lo único que va a «Recientes».
- **Solo se ve**: el ZIP no se toca y lo de dentro no se edita; al tocar una línea o una celda,
  lo dice. No hay «Guardar una copia» de lo de dentro.
- **Con contraseña, roto o comprimido de otra forma** (solo se admite sin comprimir y *deflate*):
  se dice al tocarlo y se sigue en la lista. Un ZIP cortado se ve como bytes, con su aviso.
- **Límites**: más de 100.000 archivos, no se hace la lista; uno que descomprimido pasa de 256 MB
  no se saca, aunque el ZIP mienta sobre su tamaño. Lo que no cabe en memoria va a disco.
- **Falta** (no pedido): guardar fuera un archivo de dentro, editar el ZIP, contraseñas, y TAR,
  7z y RAR.

## Integración con Android

- "Abrir con", el selector de archivos y (cuando llegue) compartir se hacen **desde Rust con
  JNI** (crate `jni`). El `AndroidManifest.xml` es configuración y no código.
- **Única clase Java propia** (decisión del usuario, 2026-12-25; excepción a "Todo en Rust"):
  `crates/prodocs-app/java/app/prodocs/MainActivity.java`, una subclase de `NativeActivity` de
  unas 10 líneas. Su único trabajo es recibir lo que devuelve el selector
  (`onActivityResult`: un archivo para abrir o uno nuevo para una copia), que una
  `NativeActivity` sola no puede recibir. Todo lo demás, el
  selector incluido, se pide desde Rust. Desde el 2026-12-26 recoge también el aviso del
  instalador de una versión nueva (`onNewIntent`; ver «Actualizaciones»).
- El selector es el del sistema (`ACTION_OPEN_DOCUMENT`): no pide permisos y llega a los
  proveedores del móvil (tarjeta, Drive…).
- Atrás sobre un archivo elegido vuelve al inicio; sobre uno llegado con "Abrir con", vuelve a
  la app que lo envió.

- **Archivos que tardan o no llegan** (2026-12-26; pasó con un archivo en la nube): a los 6 s de
  estar abriéndose, la pantalla dice que la app que lo guarda puede estar descargándolo; si no
  lo entrega, se dice eso y no que ya no está.

## Archivos recientes

Pedido el 2026-12-26: lo que se abre aparece al volver a entrar, sin elegirlo otra vez.

Elegido por Claude (se puede cambiar):

- El inicio enseña **«Recientes»** (hasta 10, el último arriba) y debajo «Abrir archivo». No se
  abre ninguno solo. La caja de búsqueda del inicio deja los que coinciden por el nombre.
- Del selector (y de «Guardar una copia») se **conserva el permiso** de Android: al tocarlo se lee
  otra vez el archivo de verdad.
- De «Abrir con», quien envía no suele dejar volver a leer: la app guarda una **copia en su
  carpeta privada** (hasta 64 MB por archivo) y la lista lo dice («copia guardada en la app»).
- Cada uno se puede **quitar** con su ✕; se borra su copia o se devuelve el permiso.

## Buscar en todo el teléfono

Pedido por el usuario el 2026-12-26 (R5):

- La lupa del inicio busca también en **todo el teléfono** por el nombre de los archivos.
- Vale escribir el nombre, un trozo o la extensión con su punto (`.xlsx`).
- El buscador tiene que ser **muy moderno**.

Propuesta de Claude (se puede cambiar):

- Android solo deja ver los documentos de otras apps con el permiso **«Acceso a todos los
  archivos»**, que se activa en los ajustes. Se pide al tocar un botón que lo explica, nunca al
  arrancar. Sin él, la app sigue como ahora.
- Nada sale del móvil y los nombres de los archivos no van al registro.
- Las carpetas privadas de otras apps (`Android/data`) no se ven: Android no lo permite.

Cómo busca (elegido por Claude al hacer la lógica, `prodocs_core::finder`; se puede cambiar):

- **Lo escrito**: las palabras, en cualquier orden y todas en el nombre, sin distinguir
  mayúsculas ni tildes. Lo que empieza por punto es la extensión, también a medias (`.xl`, y por
  eso `.xls` enseña también los `.xlsx`); con varias extensiones vale cualquiera. Un punto solo
  no busca nada todavía. Solo se busca en el nombre, no en el de la carpeta.
- **Orden**: primero cuando cada palabra escrita empieza una palabra del nombre y alguna empieza
  el nombre; después, cuando cada una empieza una palabra; al final, cuando alguna solo está
  por dentro. A igualdad, lo modificado hace menos. Una palabra empieza al principio o detrás de
  un espacio o un signo (`_`, `-`, `(`…).
- **Resaltado**: de cada palabra, la aparición que decide el orden; y la extensión, con su punto.
- **Qué se recorre**: se salta lo oculto (nombres que empiezan por punto) y, en cada
  almacenamiento, `Android/data` y `Android/obb` (`Android/media` sí: ahí están, por ejemplo,
  las fotos de las apps de mensajería). No se entra por los enlaces a carpetas. Las carpetas no
  son resultados.
- **Medido** en el PC (2026-12-26, `release`, 100.000 nombres inventados): la letra más lenta,
  8 ms (una sola «a», 91.000 resultados, con su orden y lo resaltado de los 50 primeros); con
  palabras enteras, de 2 a 4 ms; preparar los 100.000 nombres, 165 ms en total, repartidos en
  las tandas del recorrido.

En la app (desde la 0.16.0; lo elegido por Claude se puede cambiar):

- **Permiso**: el botón «Buscar en todo el teléfono», bajo la lupa del inicio, solo sale sin él.
  Primero explica para qué es («Ahora no» / «Continuar») y después lleva a los ajustes (Android 11
  o posterior, `isExternalStorageManager`) o lo pide con el aviso de Android (8 a 10, con
  `requestLegacyExternalStorage`). Si en 8 a 10 ya no se puede preguntar, abre los ajustes de la
  app. Al volver se mira si se tiene.
- **Inicio**: sin nada escrito, como siempre. Al escribir, «Recientes» que coinciden y debajo
  **«En el teléfono»**, con cuántos hay; mientras se recorre, «Buscando… N archivos», y la lista se
  va llenando. «Abrir archivo» se quita mientras se busca, para dejar sitio. Solo se preparan las
  filas que se ven.
- **Recorrido**: en otro hilo cada vez que la app vuelve a primer plano, con las tarjetas SD. Si ya
  había resultados de un recorrido entero, se siguen viendo hasta que acaba el nuevo.
- **Abrir**: por su ruta, sin el selector. Se edita y se guarda en el mismo archivo (si Android
  deja: en 8 a 10 una tarjeta SD solo se lee, y entonces se guarda una copia). Atrás vuelve a los
  resultados, donde se estaba. Queda en «Recientes», que lo vuelve a leer por su ruta.

## Cambiar el nombre de un archivo

Pedido por el usuario el 2026-12-26 (R6): que la app pueda cambiar el nombre de todos los
archivos.

Propuesta de Claude (se puede cambiar): vale para cualquier tipo, **de uno en uno** (cambiar
muchos a la vez no se ha pedido); nunca se pisa otro archivo y el contenido no cambia. Usa el
mismo permiso que buscar en el teléfono.

## Rellenar formularios

Pedido por el usuario el 2026-12-26 (R7): rellenar PDF como una ficha de alta de personal, otros
tipos de PDF y archivos parecidos.

Propuesta de Claude (se puede cambiar):

- **PDF con campos** (AcroForm): escribir en ellos y marcar casillas.
- **PDF sin campos o escaneados**: escribir encima y firmar con el dedo (un dibujo, no una firma
  con certificado).
- **Word** (`.docx`) con huecos. Los Excel ya se rellenan editando sus celdas.
- Al guardar, lo que no se toca conserva sus bytes (en el PDF, los cambios se añaden al final).

## Actualizaciones

Pedido y hecho el 2026-12-26: la app se actualiza desde las *releases*. El mismo día, más tarde, el
usuario cambió cómo: **nunca se actualiza sola**, solo cuando se toca «Actualizar» (sustituye a «la
app se actualiza sola»).

- **De dónde**: de las *releases* del repositorio `BRKS3C/ProDOCS`, que el usuario ha puesto
  público. No hace falta cuenta ni clave, y a GitHub no se le envía nada más que la petición,
  presentándose solo como «ProDOCS» (sin esto, Android mandaría el modelo del móvil).
- **Al abrirse**, una vez, solo pregunta por la última versión; si es mayor, sale el botón. No
  descarga ni instala nada, ni entonces, ni al salir, ni la vez siguiente.
- **Al tocar «Actualizar»** descarga el APK a la carpeta privada (con `HttpsURLConnection`),
  comprueba tamaño y SHA-256 con los que publica GitHub e instala con `PackageInstaller`. Android,
  además, solo acepta la misma firma y un número mayor. Qué hacer lo decide
  `prodocs_core::update::Updater`, probado en el PC.
- **Cuándo instala** (elegido por Claude, se puede cambiar). Instalar cierra la app:
  - Nunca con un archivo abierto, abriéndose o eligiéndose, ni guardando: si se abre algo mientras
    descarga, espera a que se vuelva al inicio.
  - Si se sale de la app antes de que acabe la descarga, se instala ya si Android no tiene que
    preguntar; si tiene que hacerlo, al volver.
  - Si se cancela la pregunta de Android o algo falla, no se repite sola: el botón sigue y al
    tocarlo se vuelve a intentar.
  - Lo pedido no se recuerda si el sistema cierra la app: la vez siguiente sale el botón y no pasa
    nada más. Lo que ya estaba descargado no se vuelve a bajar.
- **Sin preguntar**: desde Android 12, con el permiso «instalar apps desconocidas» ya dado. Con
  Android 8 a 11 pregunta en cada versión.
- **Versiones anteriores**: hasta la 0.13.0 se actualizaban solas; la primera vez que vean una
  versión nueva todavía lo harán, y ahí se acaba.
- **Permisos**: `INTERNET`, `REQUEST_INSTALL_PACKAGES` y `UPDATE_PACKAGES_WITHOUT_USER_ACTION`.
  «Acerca de» dice que Internet es solo para esto.
- **Versión** (elegido el 2026-12-26, se puede cambiar): se escribe solo en `Cargo.toml`; el
  número de Android es mayor·10000 + menor·100 + parche. La app la conoce con
  `env!("CARGO_PKG_VERSION")`.
- **Cada release**: etiqueta `vX.Y.Z`, `ProDOCS.apk` (solo `arm64-v8a`) y
  `THIRD_PARTY_NOTICES.md`. La última se descarga siempre de
  `https://github.com/BRKS3C/ProDOCS/releases/latest/download/ProDOCS.apk`.
- **Java**: `MainActivity.java` se amplió con `onNewIntent`, por donde llega lo que dice el
  instalador; sin una clase no hay cómo recibirlo.

### Botón «Actualizar»

Pedido y hecho el 2026-12-26; los detalles los eligió Claude y se pueden cambiar.

- Sale en el inicio, junto a los tres puntos, **solo si la versión publicada es mayor** que la
  instalada.
- Es lo único que descarga e instala. Si ya se está descargando, lo dice y se instala al terminar;
  si la descarga o la instalación fallan, también lo dice. Cancelar la confirmación no dice nada.
- **Animaciones** (pedidas el 2026-12-26; cuáles las eligió Claude y se pueden cambiar): al salir
  el botón, después cada 5 s y al tocarlo, lo cruza una franja de luz (0,9 s) y de su borde sale
  un aro del color de acento que se apaga. Entre una vez y otra está quieto y no se redibuja nada.
  El botón no cambia de sitio ni de tamaño.
- **Barra de progreso** (pedida el 2026-12-26): en el aviso de la actualización, con el
  porcentaje de la descarga y después el de la entrega al instalador. Mientras Android instala no
  hay porcentaje (no lo dice) y un tramo cruza la barra. El aviso se puede cerrar: al tocar otra
  vez el botón vuelve con lo que lleve.
- **Volver a abrirse sola** (pedido el 2026-12-26) para enseñar las novedades: **solo lo
  consigue Android 17**. Como todo lo que se instala lo ha pedido el botón, la app pide a Android
  que la abra al terminar.
  - Comprobado en emulador: en **Android 16** lo bloquea («Background activity launch
    blocked»), con y sin la pregunta de Android, porque la app cerrada ya no está a la vista.
    Android 17 la reabre él mismo.
  - Por eso el aviso no lo promete: «Si no vuelve a abrirse sola, ábrela».
  - **Pendiente de tu permiso**: hasta Android 16 haría falta el permiso «Mostrar sobre otras
    apps», que se activa a mano en Ajustes y sirve para mucho más que esto. No se ha añadido.
    Según la documentación de Android exime del bloqueo; aquí no se ha podido probar. Una clase
    Java nueva no lo arreglaría.

### Novedades tras actualizarse

Pedido y hecho el 2026-12-26; los detalles los eligió Claude y se pueden cambiar.

- Se escriben en `crates/prodocs-app/novedades.md`, un apartado por versión, **para quien usa la
  app** y sin decir con qué está hecha. Van dentro del APK (se ven sin Internet y también si se
  instala a mano) y de ahí salen las notas de la *release* (`tools/news.ps1`); sin apartado no se
  publica, y un test lo exige.
- El mensaje sale en el inicio, al abrir la app tras actualizarse, con todo lo de las versiones que
  se hayan saltado. Se da por visto al cerrarlo (con «Entendido» o Atrás): si no, vuelve a salir.
  Con «Abrir con» espera a que se vuelva al inicio.
- En una instalación nueva no sale. La última versión vista se apunta en la carpeta propia
  (`novedades-vistas`). Hasta la 0.9.0 no se apuntaba: sin apunte, si Android dice que la app se
  instaló encima de otra, se cuenta lo posterior a la 0.9.0.

## Decisiones abiertas

1. **Versión mínima de Android (`minSdk`) y arquitecturas**: `arm64-v8a` para los móviles
   reales y `x86_64` para el emulador. ¿También `armeabi-v7a`, para móviles antiguos? Por ahora
   `minSdk` 26 (provisional): Slint carga su ayudante Java con `InMemoryDexClassLoader`, que
   existe desde esa versión.
2. **CI en GitHub Actions**: decidir qué se ejecuta en cada push y qué solo antes de fusionar.
3. **Licencia del proyecto**: con el repositorio público y sin licencia, nadie más puede
   reutilizar el código.
4. ~~**Identificador de la app**~~: `app.prodocs`, fijado al publicar la primera versión
   (2026-12-26): con otro, Android la trataría como una app distinta y no se actualizaría.

## Antes de publicar

Hecho el 2026-12-26 (prompt 14d):

- **Licencia de Slint**: su insignia está en `README.md`, la página pública de descarga. La app
  no la muestra, así que es la condición que queda para usar la licencia gratuita.
- **Avisos de terceros**: `THIRD_PARTY_NOTICES.md` lo escribe `tools/third-party-notices.ps1`
  (crates con `cargo-about`, biblioteca estándar de Rust, Skia y lo que lleva dentro, y lo del
  NDK). Un test falla si una crate del APK no sale.
- **Sin rutas del PC**: el guion de empaquetado las sustituye al compilar y falla si el APK
  lleva el nombre de usuario de Windows.
- **Logo e icono** (prompt 14d2; elegido por Claude, se puede cambiar): una hoja de la que sale,
  resaltada, la fila que se busca, sobre el color de acento (`#3451d1`). Dibujo propio en vector:
  icono adaptativo con capa monocroma para los iconos temáticos, y el mismo en `logo.svg`,
  arriba del `README.md`. La variante simétrica (la fila asomando por los dos lados) se descartó
  porque parecía una impresora.

- **Avisos en cada release** (prompt 14e): `tools/publish-release.ps1` adjunta
  `THIRD_PARTY_NOTICES.md` junto al APK.

Falta:

- **Licencia del propio proyecto**: sin elegir; es cosa tuya (ver «Decisiones abiertas»).

## Decisiones tomadas

| Fecha | Decisión | Motivo |
| --- | --- | --- |
| 2026-12-18 | Repositorio privado en GitHub, rama `main` | Que los archivos nunca se pierdan |
| 2026-12-18 | Desarrollo en ramas y fusión a `main` solo con tests verdes | Petición del usuario: testear antes de sacar a la app |
| 2026-12-18 | Documentación y commits en español; código en inglés | Preferencia del usuario y convención habitual en Rust |
| 2026-12-18 | La app se llama **ProDOCS** y el repositorio pasa a `BRKS3C/ProDOCS` | Petición del usuario |
| 2026-12-18 | **Todo en Rust**, interfaz incluida; sin Kotlin ni Java propios | Petición del usuario: rendimiento |
| 2026-12-18 | Antes de dar por buena una función de interfaz, Claude la prueba en el emulador | Petición del usuario: comprobar que no tiene fallos |
| 2026-12-25 | La interfaz se hace con **Slint** y tiene aspecto moderno | Petición del usuario |
| 2026-12-25 | El selector de archivos es el del sistema, con **una clase Java propia** (`MainActivity`), única excepción a "Todo en Rust" | Elegida por el usuario: sin Java no hay forma de recibir lo que devuelve el selector |
| 2026-12-25 | El APK se empaqueta con `cargo-ndk` y las herramientas oficiales (`tools/build-apk.ps1`), sin Gradle | Sin Java ni Kotlin, y sin depender de un empaquetador parado (ver `SKILLS.md`) |
| 2026-12-25 | El XLSX se lee con un lector propio sobre `zip` y `quick-xml` (ver «Leer XLSX») | Rust puro; hace falta el formato de cada celda y, al editar, no alterar lo demás |
| 2026-12-25 | Lo de solo lectura se edita en una **copia** («Guardar una copia»); no se sube ni se escribe en Proton Drive de otra forma | El usuario no podía editar sus documentos: Proton Drive solo deja leer a otras apps y no permite crear archivos (comprobado en su código público) |
| 2026-12-26 | El repositorio pasa a ser **público** | Lo ha puesto así el usuario |
| 2026-12-26 | La app se actualiza desde las *releases* del repositorio (APK propio; ni Google Play ni F-Droid por ahora) | Petición del usuario |
| 2026-12-26 | **Nunca se actualiza sola**: solo al tocar «Actualizar» (sustituye a actualizarse sola) | Petición del usuario |
| 2026-12-26 | El `.xls` se lee con un lector propio sobre `cfb` y es de solo lectura (ver «Ver Excel antiguo») | `calamine` no da el formato de las celdas ni el aspecto, y sin ellos un cuadrante no sirve |
| 2026-12-26 | Cada cambio de la app que llega a `main` se publica como versión nueva, firmada con una clave propia guardada fuera del repositorio | Android solo instala encima lo firmado con la misma clave y con un número mayor |

## Hoja de ruta (borrador)

- [x] **Fase 0. Preparación**: documentación, estructura de tests y repositorio privado.
- [~] **Fase 1. Requisitos y arquitectura**: requisitos R1–R4 recogidos y framework elegido
      (Slint); quedan las decisiones abiertas.
- [x] **Fase 2. Toolchain y esqueleto**: toolchain, emulador, empaquetado, workspace de Cargo
      y esqueleto de la app con Slint, rejilla grande y búsqueda con enfoque por filas, probados
      en Android.
- [x] **Fase 3. Núcleo**: la detección del tipo, la apertura desde «Abrir con» y el
      selector del sistema, el visor de texto y hexadecimal («nada deja de abrirse») y la
      edición de texto con guardado fiel y tests de ida y vuelta.
- [x] **Fase 4. XLSX + búsqueda con enfoque** (propuesta de primera entrega útil): abrir
      cuadrantes como el real, con formatos de hora, celdas combinadas y varias hojas, y R2
      completo sobre XLSX.
- [ ] **Fase 5 en adelante**: R2 en el resto de formatos y nuevos editores por categoría, en el
      orden que marque el usuario. Propuesta (2026-12-25, se puede cambiar; `prompts/19`):
      CSV (hecho: verlo y editarlo), PDF (hecho: verlo y buscar), DOCX (hecho: verlo y buscar) y
      Markdown.

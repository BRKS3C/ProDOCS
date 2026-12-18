# PLANS.md — Requisitos, hoja de ruta y decisiones

## Objetivo

**ProDOCS**: una app Android escrita **totalmente en Rust** que abra y edite prácticamente
cualquier archivo en el propio dispositivo. Debe ser muy rápida y ligera, y tener una
**búsqueda con enfoque** que muestra solo lo que buscas.

## Requisitos

| # | Requisito | Prioridad | Estado |
| --- | --- | --- | --- |
| R1 | **Todo en Rust**, interfaz incluida, para que sea muy rápida y consuma pocos recursos (nativa, sin WebView ni JavaScript) | P0 | Decidido (2026-12-18) |
| R2 | **Búsqueda con enfoque**: al buscar, la vista muestra solo lo que coincide (ver especificación abajo) | P0 | Especificado |
| R3 | El nombre de la app es **ProDOCS** | P0 | Hecho: repositorio renombrado |
| R4 | **Catálogo completo de formatos** (tabla abajo), por fases | P1 | Pendiente de ordenar |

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
  "ESTEFANÍA") y por coincidencia parcial. Por decidir: búsqueda de varios términos a la vez.
- **Varias hojas o páginas**: un resumen indica en cuáles hay coincidencias y permite saltar
  entre ellas.
- **Salida**: un toque vuelve a la vista completa, en la misma posición.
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
| Imágenes | PNG, JPEG, GIF, WebP, AVIF, JXL, HEIC, RAW, TIFF, PSD, SVG (editor vectorial); OCR | por decidir |
| Audio y vídeo | Formatos web más MKV, MOV, AVI y otros; subtítulos; listas de reproducción | por decidir |
| Contraseñas | KeePass (.kdbx): desbloquear, editar y guardar, códigos TOTP | por decidir |
| Contactos y calendarios | VCF e ICS, editados en formulario | por decidir |
| Mapas | GeoJSON, KML/KMZ, GPX con editor de mapa | por decidir |
| Química | Molfile, SDF, RXN, SMILES | por decidir |
| Subtítulos | SRT, WebVTT, ASS/SSA con forma de onda | por decidir |
| Trazas y perfiles | Perfetto, systrace, pprof, perf y otros (línea de tiempo y gráfico de llama) | por decidir |
| Archivos comprimidos | ZIP, TAR, 7z, RAR: explorar, abrir y editar dentro | por decidir |
| Resto | Texto desconocido como texto y binario desconocido como hexadecimal | **primero** (garantía básica) |
| Transversal | Edición colaborativa P2P, 12 idiomas, autoguardado del trabajo en curso, archivos con contraseña | por decidir |

El catálogo es muy amplio y es un objetivo a largo plazo, así que se avanza por fases y se
publica cada una cuando está probada.

## Decisiones abiertas

1. **Framework de interfaz en Rust.** Es la decisión que más condiciona el resto. Se
   decidirá con un **prototipo comparativo** que se ejecutará en el emulador. Las medidas
   serán: tiempo de arranque, fluidez del desplazamiento en una hoja de 10.000 filas, entrada
   de texto con el teclado de Android (IME) y tamaño del APK.
   - **Slint**: interfaz declarativa (`.slint`) con lógica en Rust y soporte oficial para
     Android. Licencia "royalty-free" válida para apps móviles, con la condición de mostrar
     una atribución.
   - **egui**: interfaz inmediata, muy sencilla para widgets a medida como la rejilla de una
     hoja de cálculo. Funciona en Android con `eframe` y `android-activity`. Su punto débil
     es que el aspecto es menos nativo.
   - **Makepad**: renderizado por GPU muy rápido y herramienta propia para Android. Su
     comunidad es más pequeña y su API cambia más.
   **Especificación del prototipo comparativo** (la misma app en los tres frameworks):
   - Una caja de búsqueda arriba y debajo una rejilla de **10.000 filas × 30 columnas** de
     datos sintéticos (textos y horas `hh:mm`). Desplazamiento vertical y horizontal, solo
     dibujando lo visible.
   - Al escribir en la búsqueda se filtran las filas que contienen el texto, sin distinguir
     mayúsculas ni acentos: un "enfoque" en miniatura. La app escribe en logcat cuánto tarda
     cada filtrado.
   - Medidas en el emulador `ProDOCS_API37`, con 3 repeticiones y anotando la media:
     1. Tamaño del APK en release.
     2. Arranque en frío: `TotalTime` de `adb shell am start -W`.
     3. Memoria: el "TOTAL PSS" de `adb shell dumpsys meminfo <paquete>` con la rejilla
        cargada.
     4. Fluidez: varios `adb shell input swipe` seguidos. Se miden los fotogramas lentos con
        la herramienta del framework o con `dumpsys SurfaceFlinger --latency` o
        `dumpsys gfxinfo`.
     5. Teclado de Android: aparece al tocar la caja, `adb shell input text` escribe, y las
        tildes y la ñ funcionan.
     6. Tiempo de filtrado, tomado de logcat.
     7. Observaciones: dificultad, documentación y problemas encontrados.
   - Cada prototipo vive en `prototypes/<framework>/`, en la rama `proto/ui-<framework>`. No
     forma parte de la app.
   - Los resultados van en `prototypes/RESULTADOS.md`, con una columna por framework.
2. **Integración con Android sin Kotlin propio**: "Abrir con", el selector de archivos (SAF)
   y compartir se harán desde Rust mediante JNI (crate `jni`). Android sigue exigiendo un
   `AndroidManifest.xml`, que es configuración y no código.
3. **Versión mínima de Android (`minSdk`) y arquitecturas**: `arm64-v8a` para los móviles
   reales y `x86_64` para el emulador. ¿También `armeabi-v7a`, para móviles antiguos?
4. **Distribución**: APK propio en GitHub Releases, Google Play o F-Droid.
5. **CI en GitHub Actions**: en repos privados los minutos gratuitos son limitados, así que
   hay que decidir qué se ejecuta en cada push y qué solo antes de fusionar.
6. **Identificador de la app** (`applicationId`), por ejemplo `app.prodocs`.

## Decisiones tomadas

| Fecha | Decisión | Motivo |
| --- | --- | --- |
| 2026-12-18 | Repositorio privado en GitHub, rama `main` | Que los archivos nunca se pierdan |
| 2026-12-18 | Desarrollo en ramas y fusión a `main` solo con tests verdes | Petición del usuario: testear antes de sacar a la app |
| 2026-12-18 | Documentación y commits en español; código en inglés | Preferencia del usuario y convención habitual en Rust |
| 2026-12-18 | La app se llama **ProDOCS** y el repositorio pasa a `BRKS3C/ProDOCS` | Petición del usuario |
| 2026-12-18 | **Todo en Rust**, interfaz incluida; sin Kotlin ni Java propios | Petición del usuario: rendimiento |
| 2026-12-18 | Antes de dar por buena una función de interfaz, Claude la prueba en el emulador | Petición del usuario: comprobar que no tiene fallos |

## Hoja de ruta (borrador)

- [x] **Fase 0. Preparación**: documentación, estructura de tests y repositorio privado.
- [~] **Fase 1. Requisitos y arquitectura**: requisitos R1–R4 recogidos; falta elegir el
      framework de interfaz y cerrar las decisiones abiertas.
- [~] **Fase 2. Toolchain y esqueleto**: toolchain en instalación (ver `PROGRESS.md`).
      Pendiente: workspace de Cargo, prototipos de los frameworks en el emulador, decisión, y
      un "hola mundo" con `cargo test` y prueba en el emulador funcionando.
- [ ] **Fase 3. Núcleo**: detección del tipo de archivo, apertura desde "Abrir con" y el
      selector del sistema, visor de texto y hexadecimal ("nada deja de abrirse") y guardado
      fiel con tests de ida y vuelta.
- [ ] **Fase 4. XLSX + búsqueda con enfoque** (propuesta de primera entrega útil): abrir
      cuadrantes como el real, con formatos de hora, celdas combinadas y varias hojas, y R2
      completo sobre XLSX.
- [ ] **Fase 5 en adelante**: R2 en el resto de formatos y nuevos editores por categoría, en el
      orden que marque el usuario.

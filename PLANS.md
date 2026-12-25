# PLANS.md — Requisitos, hoja de ruta y decisiones

## Objetivo

**ProDOCS**: una app Android escrita **totalmente en Rust** que abra y edite prácticamente
cualquier archivo en el propio dispositivo. Debe ser muy rápida y ligera, y tener una
**búsqueda con enfoque** que muestra solo lo que buscas.

## Requisitos

| # | Requisito | Prioridad | Estado |
| --- | --- | --- | --- |
| R1 | **Todo en Rust**, interfaz incluida, para que sea muy rápida y consuma pocos recursos (nativa, sin WebView ni JavaScript) | P0 | Decidido (2026-12-18) |
| R2 | **Búsqueda con enfoque**: al buscar, la vista muestra solo lo que coincide (ver especificación abajo) | P0 | Funciona por filas en la hoja de ejemplo (2026-12-25); bloques combinados y XLSX, en la fase 4 |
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

## Decisiones abiertas

1. **Integración con Android sin Kotlin propio**: "Abrir con", el selector de archivos (SAF)
   y compartir se harán desde Rust mediante JNI (crate `jni`). Android sigue exigiendo un
   `AndroidManifest.xml`, que es configuración y no código.
   **Riesgo** (2026-12-25): una `NativeActivity` no recibe `onActivityResult`
   (`ANativeActivityCallbacks` del NDK no lo tiene), así que el selector no puede devolver el
   archivo sin algo de código Java o sin otra vía.
   **Investigado** (2026-12-25): no hay vía sin Java. «Abrir con» ya está hecho desde Rust.
   Para el selector, **falta que el usuario elija**:
   - **A** (recomendada): subclase propia de `NativeActivity`, de unas 10 líneas. Excepción a
     "Todo en Rust". Probada: recibe el resultado aunque Android mate el proceso.
   - **B**: sin selector por ahora; solo «Abrir con». Sin Java.
   - **C**: explorador propio en Rust con el permiso de acceso a todos los archivos. No es el
     selector del sistema ni llega a proveedores como Drive.
   - Descartadas las librerías de selector: también llevan Java y usan un `Fragment` cargado
     desde memoria, que cierra la app si Android mata el proceso.
2. **Versión mínima de Android (`minSdk`) y arquitecturas**: `arm64-v8a` para los móviles
   reales y `x86_64` para el emulador. ¿También `armeabi-v7a`, para móviles antiguos? Por ahora
   `minSdk` 26 (provisional): Slint carga su ayudante Java con `InMemoryDexClassLoader`, que
   existe desde esa versión.
3. **Distribución**: APK propio en GitHub Releases, Google Play o F-Droid.
4. **CI en GitHub Actions**: en repos privados los minutos gratuitos son limitados, así que
   hay que decidir qué se ejecuta en cada push y qué solo antes de fusionar.
5. **Identificador de la app** (`applicationId`): por ahora `app.prodocs` (provisional; se
   puede cambiar mientras no se publique).

## Antes de publicar

- **Licencia de Slint**: poner su insignia en la página pública de descarga (como la app no
  la muestra, es la condición que queda para usar la licencia gratuita), o cambiar de licencia.
- Generar la lista completa de avisos de terceros para `THIRD_PARTY_NOTICES.md`: todas las
  crates con su texto de licencia y las bibliotecas que Skia lleva dentro (FreeType, libpng,
  zlib…), y publicarla junto a la descarga.
- Quitar las rutas del PC (llevan el nombre de usuario de Windows) que quedan dentro de la
  librería compilada (`--remap-path-prefix`).
- Icono propio de la app (ahora sale el genérico de Android).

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
| 2026-12-25 | El APK se empaqueta con `cargo-ndk` y las herramientas oficiales (`tools/build-apk.ps1`), sin Gradle | Sin Java ni Kotlin, y sin depender de un empaquetador parado (ver `SKILLS.md`) |

## Hoja de ruta (borrador)

- [x] **Fase 0. Preparación**: documentación, estructura de tests y repositorio privado.
- [~] **Fase 1. Requisitos y arquitectura**: requisitos R1–R4 recogidos y framework elegido
      (Slint); quedan las decisiones abiertas.
- [x] **Fase 2. Toolchain y esqueleto**: toolchain, emulador, empaquetado, workspace de Cargo
      y esqueleto de la app con Slint, rejilla grande y búsqueda con enfoque por filas, probados
      en Android.
- [ ] **Fase 3. Núcleo**: detección del tipo de archivo, apertura desde "Abrir con" y el
      selector del sistema, visor de texto y hexadecimal ("nada deja de abrirse") y guardado
      fiel con tests de ida y vuelta.
- [ ] **Fase 4. XLSX + búsqueda con enfoque** (propuesta de primera entrega útil): abrir
      cuadrantes como el real, con formatos de hora, celdas combinadas y varias hojas, y R2
      completo sobre XLSX.
- [ ] **Fase 5 en adelante**: R2 en el resto de formatos y nuevos editores por categoría, en el
      orden que marque el usuario.

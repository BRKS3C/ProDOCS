# PROGRESS.md — Registro de progreso

Diario del proyecto entre sesiones. La entrada más reciente va **arriba** del historial.
Cada entrada indica qué se hizo, el estado de los tests y el siguiente paso.

## Estado actual

- **Fase**: 5 en marcha. La lupa del inicio **busca en todo el móvil** y abre lo encontrado. Los
  CSV y TSV se ven y se editan, los PDF y los Word (DOCX) se ven y se busca en ellos, los Markdown
  se ven con formato y se editan, las imágenes se ven, los Excel antiguos (`.xls`) se ven y se
  busca en ellos, y los ZIP enseñan lo que llevan. La app **solo se actualiza cuando tocas
  «Actualizar»**, con su barra de progreso y las novedades.
- **Último hito**: **publicada la 0.16.0** en las *releases*
  (<https://github.com/BRKS3C/ProDOCS/releases/latest>): buscar en todo el teléfono. Cada cambio
  de la app que llegue a `main` se publica como versión nueva.
- **No se ha podido cumplir**: que la app **se vuelva a abrir sola** tras actualizarse. Android 16
  (el de tu móvil) no deja; solo lo hace Android 17. Ver «Pendiente de tu permiso».
- **Guarda la clave de firma** (`%USERPROFILE%\.prodocs\`, sus dos archivos) en otro sitio, por
  ejemplo un gestor de contraseñas o un USB. Sin ella no habrá más actualizaciones.
- **Móvil**: la última vez que se vio tenía la 0.3.0. Esa versión **todavía se actualizará sola
  una última vez**, hasta la 0.14.0 (la primera vez pide permiso para «instalar apps
  desconocidas»). Desde ahí, solo con el botón.
- **Por probar por ti**:
  - **Buscar en todo el móvil**, sobre todo en el tuyo (no estaba conectado: probado en el
    emulador): toca «Buscar en todo el teléfono», activa el permiso, escribe un trozo de un nombre
    o `.xlsx`, abre alguno y vuelve con Atrás. Allí falta medir cuánto tarda en recorrerlo.
  - **Ver un ZIP** en tu móvil: la lista, buscar por nombre, abrir algo de dentro y Atrás (el
    móvil no estaba conectado: probado en el emulador con ZIP inventados). Con la 0.15.0 sale el
    botón «Actualizar».
  - **Ver un Excel antiguo** (`.xls`) tuyo, si tienes alguno (el móvil no estaba conectado:
    probado en el emulador, con archivos inventados y con `.xls` reales de Internet).
  - **Ver una foto tuya** en tu móvil, desde la galería con «Abrir con» y desde «Abrir archivo»:
    que salga derecha, se amplíe con los dedos y vaya fluida (el móvil no estaba conectado:
    probado en el emulador con imágenes inventadas). Las fotos HEIC todavía no se ven.
  - **Ver un Markdown** (`.md`) en tu móvil: el formato, el botón `< >` de arriba para pasar al
    texto y buscar (el móvil no estaba conectado: probado en el emulador con archivos inventados).
  - **Ver un Word** en tu móvil, sobre todo uno tuyo de verdad (el móvil no estaba conectado:
    probado en el emulador con documentos inventados).
  - **Buscar en un PDF** en tu móvil (la lupa, arriba): el móvil no estaba conectado, probado en
    el emulador. Sobre todo con uno tuyo de verdad: qué es un párrafo o una fila se deduce de
    dónde está cada letra, y los inventados son más ordenados que los reales.
  - **Ver un PDF** en tu móvil: desplazar, ampliar con los dedos y que la letra salga nítida (el
    móvil no estaba conectado: probado en el emulador). Con esto la app pasa de 14 a 20 MB.
  - El botón «Actualizar», la barra y las novedades en tu móvil (comprobado entero en el
    emulador, no en el móvil). El botón lo verás cuando haya una versión posterior a la 0.14.0.
  - **Editar un CSV** y guardarlo (el móvil no estaba conectado: probado en el emulador).
  - El archivo de Proton Drive que no se abría («22 diciembre…»): Proton no llega a entregarlo.
    Mira si se abre en la propia app de Proton Drive y, si es así, márcalo disponible sin
    conexión.
  - El pellizco con tus dedos. En el móvil solo se ha comprobado con toques inyectados que
    reduce al 50 %.
  - **Ver un CSV** y que apoyar dos dedos ya no abra nada (el móvil no estaba conectado: probado
    en el emulador).
- **Por probar en el móvil**: «Guardar una copia» con un cuadrante de Proton Drive (en el
  emulador funciona). Proton Drive no deja escribir desde otras apps: la copia queda en el
  móvil y, si la quieres en Proton Drive, hay que subirla desde su app.
- **Pendiente de tu permiso**: **volver a abrirse sola en Android 16** (tu móvil). Android
  bloquea que una app cerrada por su actualización se abra sola. La única forma es pedirte el
  permiso «Mostrar sobre otras apps», que se activa a mano en Ajustes y sirve para mucho más que
  esto; no lo he añadido. El código ya pide reabrirse, así que con ese permiso solo faltaría
  declararlo y pedírtelo (sin probar). Si no te compensa, se queda así: la abres tú y salen las
  novedades.
- **Pendiente de tu permiso**: el paso 7 de `tests/android/view-xlsx.ps1` abre un `.zip` y
  espera verlo como bytes, como antes. Desde la 0.15.0 enseña su lista, así que ese paso falla.
  Propuesta: que espere «ZIP preparado».
- **Pendiente de tu permiso**: un `.doc` antiguo se ve como bytes sin decir que es un Word
  antiguo. Decirlo cambia lo que espera el test `los_de_office_antiguo_solo_avisan_si_son_de_excel_o_van_cifrados`
  (y `a_zip_or_an_old_file_that_is_not_a_workbook_...`), que piden que no avise. Si quieres el
  aviso, hay que cambiarlos.
- **Pendiente de tu permiso**: en un PDF la búsqueda se abre con una **lupa** y no está siempre
  puesta como en las demás vistas, porque un test que ya había exige que al abrir un PDF no haya
  caja. Con la lupa las páginas tienen más sitio y el test sigue valiendo; si la prefieres
  siempre visible, hay que cambiar esa comprobación.
- **Pendiente de tu permiso**: `tests/android/view-files.ps1` falla en el móvil («se esperaban
  500 filas y hay 700») aunque la app está bien: cuenta filas de pantalla y da por hecho dos por
  línea, como en el emulador; en el nubia son tres. Propuesta: que cuente las **líneas** del
  archivo que deja la búsqueda (5 por MB), que no depende del ancho; para eso la app tendría que
  escribir también ese número en el registro. No se ha cambiado nada.
- **Pendiente de tu permiso**: una fórmula que **copia un texto** (`=A1`) conserva lo que tenía
  y se avisa, porque el test `con_prefijos_de_espacio_de_nombres` espera que esa celda no
  cambie. Si quieres que también quede al día, hay que cambiar lo que espera ese test. En tus
  cuadrantes no hay ninguna.
- **Los fps bajan al alejar la hoja: lo has dejado** (2026-12-26). Medido; lo averiguado está
  en el historial. No se retoma si no lo pides.
- **Repositorio público** desde el 2026-12-26. Comprobado: no hay en él ni en su historial
  nombres de tus documentos, claves, correos ni tu usuario de Windows. Sí se leen notas sobre el PC en `MEMORY.md`,
  `PROGRESS.md`, `CLAUDE.md` y `SKILLS.md`: **pendiente de que digas** si se quitan.
- **Listo para publicar** (2026-12-26): avisos de terceros, página de descarga (`README.md`) y
  APK sin rutas del PC.
- **Pendiente de que elijas**: la **licencia del proyecto** (`PLANS.md`, «Decisiones abiertas»).
- **Logo** (2026-12-26): puesto como icono de la app y en el `README.md`; lo elegí yo y puedes
  pedir cambios.
- **Siguiente paso**: `prompts/27-buscador-moderno.md`. El índice está en `prompts/README.md`.

## Entorno de la máquina

Actualizado el 2026-12-25:

| Herramienta | Estado | Dónde |
| --- | --- | --- |
| git 2.56.1 y GitHub CLI (cuenta `BRKS3C`) | ✅ | — |
| Rust 1.100.1 (`rustup` 1.29.4, toolchain `stable-x86_64-pc-windows-msvc`) | ✅ | `%USERPROFILE%\.cargo`, `%USERPROFILE%\.rustup` |
| Componentes `rustfmt`, `clippy`, `rust-analyzer` y `rust-src` | ✅ | — |
| Targets `aarch64-linux-android`, `armv7-linux-androideabi` y `x86_64-linux-android` | ✅ | — |
| Visual Studio 2022 Build Tools 17.14 (MSVC 14.44, necesario para enlazar en Windows) | ✅ | `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools` |
| `cargo-ndk` 4.1.2 | ✅ | `%USERPROFILE%\.cargo\bin` |
| JDK 21 (Microsoft Build of OpenJDK 21.0.13, portable) | ✅ | `JAVA_HOME` = `%LOCALAPPDATA%\Programs\Java\jdk-21.0.13.1+2` |
| Android cmdline-tools **22.0** (no la 24.0: ver `SKILLS.md`) | ✅ | `ANDROID_HOME` = `%LOCALAPPDATA%\Android\Sdk` |
| platform-tools 37.0.3 (`adb` 1.0.41), emulador 37.3.10, plataforma `android-37.2`, build-tools 37.0.0 | ✅ | `ANDROID_HOME` |
| NDK r30 (30.0.16248370) | ✅ | `ANDROID_NDK_HOME` |
| Imagen `android-37.0;google_apis;x86_64` y AVD `ProDOCS_API37` (Pixel 8, 4 GB de RAM, teclado del PC) | ✅ arranca (2026-12-25) | `%USERPROFILE%\.android\avd` |
| Imagen `android-36;google_apis;x86_64` y AVD `ProDOCS_API36` (Android 16, como el móvil) | ✅ arranca (2026-12-26) | `%USERPROFILE%\.android\avd` |
| Plataforma del hipervisor de Windows (WHPX) | ✅ instalada y usable | — |
| Clave de depuración de Android (la crea `tools\build-apk.ps1`) | ✅ | `%USERPROFILE%\.android\debug.keystore` |
| Clave de firma de las versiones publicadas (creada el 2026-12-26) | ✅ falta una copia fuera del PC | `%USERPROFILE%\.prodocs\` |
| Móvil del usuario para pruebas (nubia, Android 16, `arm64-v8a`; log silenciado de fábrica) | ✅ por USB cuando lo conecta | — |
| Navegador Helium 0.23.3.1 | ✅ | `%LOCALAPPDATA%\imput\Helium` |
| MCP `helium` (`helium-devtools-mcp@1.1.1-helium.1`, ámbito de usuario) | ✅ registrado y usado (2026-12-18, desde ReWALL); se cierra al terminar | `~/.claude.json` |
| Tarea de administrador sin UAC (`\Claude\AdminRunner`) | ✅ instalada y comprobada (2026-12-18) | `C:\ProgramData\ClaudeAdmin` |
| Cortafuegos | ⚠️ simplewall desinstalado, restos de amwall borrados. **El Firewall de Windows está activado** en los tres perfiles (comprobado el 2026-12-18) | copia en `%LOCALAPPDATA%\wfp-backup-2026-12-18` |

`PATH` de usuario: se añadieron `%JAVA_HOME%\bin`, `%ANDROID_HOME%\platform-tools`,
`%ANDROID_HOME%\emulator` y `%ANDROID_HOME%\cmdline-tools\latest\bin`. Copia del anterior en
`%LOCALAPPDATA%\wfp-backup-2026-12-18\user-PATH-antes.txt`.

## Historial

### 2026-12-26 — Prompt 26: buscar en todo el teléfono, en la app

- **Publicada la 0.16.0**. Bajo la lupa del inicio, «Buscar en todo el teléfono» explica para qué
  es el permiso y lleva a concederlo. Con él, lo que escribes enseña «Recientes» y debajo «En el
  teléfono», que se va llenando; se abre por su ruta, se puede editar y guardar, Atrás vuelve a
  los resultados y queda en «Recientes». Lo que he decidido por ti está en `PLANS.md`, «Buscar en
  todo el teléfono».
- **Tests**: 852 pasan (29 nuevos); `fmt` y `clippy`, en verde.
  `tests/android/view-phone-search.ps1`, 25 de 25 en `ProDOCS_API37`, con archivos inventados y
  reales. En Android 10, a mano: el aviso, negar dos veces y darlo desde los ajustes, abrir,
  editar y guardar byte a byte.
- **Medido en el emulador**: 30.000 archivos se recorren en 1,5 s; la primera letra, 30.003
  resultados en 2,6 ms; 57 MB. En tu móvil, por medir.
- **Para el prompt 27**: con el teclado abierto y varios recientes que coinciden, «En el teléfono»
  queda debajo y hay que desplazar.
- **Visto y sin tocar**: en las novedades de versiones antiguas la app enseña las comillas
  invertidas tal cual (`` `.zip` ``).
- **Siguiente**: `prompts/27-buscador-moderno.md`.

### 2026-12-26 — Prompt 25: buscar en el teléfono, la lógica

- Rama `feat/buscar-movil` subida y **sin fusionar**: todavía no se ve nada en la app (lo hace
  el prompt 26).
- `prodocs_core::finder`: lo que se escribe (palabras en cualquier orden y extensiones), el
  orden, los trozos del nombre que se resaltan y el recorrido de las carpetas por tandas,
  cancelable. Lo que he decidido por ti (se puede cambiar) está en `PLANS.md`, «Buscar en todo
  el teléfono», en la rama.
- **Tests**: 823 pasan, 28 de ellos nuevos; `fmt` y `clippy`, en verde. Informe en la rama,
  `tests/reports/2026-12-26-feat-buscar-movil.md`.
- **Medido en el PC**: con 100.000 nombres inventados, la letra más lenta tarda 8 ms;
  recorrer una carpeta real de 90.657 archivos, 1,1 s, con el mismo recuento que otro método.
  En el móvil está por medir.
- **Siguiente**: `prompts/26-buscar-movil-android.md`.

### 2026-12-26 — Prompt 24: ver lo que hay dentro de un ZIP

- Rama `feat/zip-ver` fusionada y **publicada la 0.15.0**.
- Un `.zip` enseña la lista de sus archivos (nombre, carpeta y tamaño), se busca por nombre, cada
  uno se abre con su vista y Atrás vuelve a la lista. Todo de solo lectura. Con contraseña,
  dañado o demasiado grande, se dice. Lo decidido está en `PLANS.md`, «Ver lo que hay en un ZIP».
- **Tests**: 795 pasan. En el emulador, `tests/android/view-zip.ps1`, 17 de 17. Detalle en
  `tests/reports/2026-12-26-feat-zip-ver.md`. Con 17 ZIP reales del navegador (ya publicada):
  las listas coinciden con otro lector y nada falla.
- **Prompts 28 a 32** (a petición tuya): cambiar el nombre de los archivos y rellenar PDF,
  firmar encima y rellenar Word (`PLANS.md`, «Rellenar formularios»). **Se prueba siempre con
  archivos del navegador** (`MEMORY.md`).
- **A petición tuya** se escribieron los prompts 25 a 27: la lupa del inicio buscando en todo el
  teléfono, con un buscador moderno (`PLANS.md`, «Buscar en todo el teléfono»).
- **Siguiente**: `prompts/25-buscar-movil-logica.md`.

### 2026-12-26 — Prompt 23: actualizar solo al tocar el botón

- Rama `feat/actualizar-con-boton` fusionada y **publicada la 0.14.0**.
- Al abrirse, la app solo pregunta por la última versión; descargar e instalar, solo con
  «Actualizar». Cancelar o fallar no se repite solo. Los permisos se quedan.
- El orden de la actualización pasa a `prodocs_core::update::Updater`, probado en el PC. Fuera
  el historial de lo rechazado (`History`), la instalación al salir y `reopens`.
- Elegido por Claude (se puede cambiar): si sales de la app antes de que acabe la descarga, se
  instala si Android no tiene que preguntar y, si tiene que hacerlo, al volver. Lo pedido no se
  recuerda si Android cierra la app.
- **Tests**: 758 pasan. Los que exigían instalar sola se cambiaron para exigir lo contrario; dos
  se quitaron con el código que probaban (`what_was_tried_is_remembered` y
  `it_opens_again_if_it_was_asked_for_or_done_in_view`). Detalle en
  `tests/reports/2026-12-26-feat-actualizar-con-boton.md`.
- **Android**: probado en el emulador `ProDOCS_API36`; el móvil no estaba conectado.
- **Aviso**: un móvil con la 0.13.0 o anterior aún se actualiza solo una última vez, hasta la
  0.14.0 (comprobado en el emulador desde la 0.13.0).
- **Siguiente**: `prompts/24-ver-zip.md`.

### 2026-12-26 — Prompt 22: ver Excel antiguo (`.xls`)

Sin el móvil conectado: probado en el emulador. **Publicada la 0.13.0** (`ProDOCS.apk` de
`arm64-v8a`, 22,0 MB, SHA-256 `0ceccb76…`).

- **Se ven como libros** los `.xls` de Excel 97-2003, con colores, combinadas, anchos e
  inmovilizadas, y se busca en ellos como en un `.xlsx`. Solo lectura, y la app lo dice. Lector
  propio sobre `cfb` (`calamine` no da los formatos de las celdas). Lo decidido, en `PLANS.md`,
  «Ver Excel antiguo».
- **Comprobado** contra lectores independientes: 21 `.xls` reales de Internet y tus cuadrantes
  convertidos a `.xls` (solo recuentos; copias borradas), sin ninguna diferencia.
- **Medido**: un libro de 82.576 celdas se lee en 29 ms; el APK engorda 86 kB.
- **Tests**: 755 en verde. Informe `tests/reports/2026-12-26-feat-xls-ver.md`. No se ha cambiado
  lo que espera ningún test que ya existiera.
- **Pedido tuyo** durante la sesión: probar la app también con archivos reales buscados con
  *dorks* (receta en `SKILLS.md`; Google pide CAPTCHA al navegador, así que se usa Startpage) y
  que la app no se actualice sola (nuevo `prompts/23`; el del ZIP pasa a ser el 24).
- **Siguiente**: `prompts/23-actualizar-solo-con-boton.md`.

### 2026-12-26 — Prompt 21: ver imágenes

Sin el móvil conectado: probado en el emulador. **Publicada la 0.12.0** (`ProDOCS.apk` de
`arm64-v8a`, 21,9 MB, SHA-256 `13bea5d0…`).

- **Se ven** PNG, JPEG, GIF, WebP y BMP, reconocidos por dentro: enteras al abrirlas, con dos
  dedos se amplían y las fotos salen derechas. Solo lectura. La rota y la demasiado grande se
  quedan en bytes y dicen por qué. Lo decidido, en `PLANS.md`, «Ver imágenes».
- **Medido**: una foto de 50 megapíxeles se abre en 785 ms y la app queda en unos 115 MB; el APK
  engorda 0,53 MB, sin ninguna crate nueva.
- **Tests**: 728 en verde. Informe `tests/reports/2026-12-26-feat-imagen-ver.md`. No se ha cambiado
  lo que espera ningún test que ya existiera.
- **Siguiente**: `prompts/22-ver-excel-antiguo.md`.

### 2026-12-26 — Prompt 20b: actualizar con animaciones, barra y reapertura

Sin el móvil conectado: probado en emuladores. **Publicada la 0.11.0** (`ProDOCS.apk` de
`arm64-v8a`, 21,4 MB, SHA-256 `7b8ec51f…`).

- **Botón animado**: franja de luz y aro al salir, cada 5 s y al tocarlo; entre medias no se
  redibuja nada.
- **Barra de progreso** en el aviso: porcentaje de la descarga y de la entrega al instalador, y
  sin porcentaje mientras instala Android.
- **Reapertura: no conseguida en Android 16.** Se creó el emulador `ProDOCS_API36` porque el de
  Android 17 relanza él mismo la app actualizada y lo ocultaba (de ahí el «vuelve a abrirse» del
  informe de `feat-actualizarse-sola`). El aviso ya no la promete.
- **Probado con lo publicado**: una 0.10.9 se actualiza a la 0.11.0. En Android 16 las novedades
  salen una sola vez al abrirla; en Android 17 se abre sola con ellas.
- **Tests**: 709 en verde. Informe `tests/reports/2026-12-26-feat-actualizar-vistoso.md`. No se ha
  cambiado ningún test que ya existiera.
- **Instalado en el PC**: la imagen de Android 16 del emulador (`ProDOCS_API36`).
- **Siguiente**: `prompts/21-ver-imagenes.md`.

### 2026-12-26 — Prompt 20: botón de actualizar y novedades

Sin el móvil conectado: probado en el emulador. **Publicada la 0.10.0** (`ProDOCS.apk` de
`arm64-v8a`, 21,3 MB, SHA-256 `8ff0e736…`).

- **Botón «Actualizar»** (`feat/actualizar-boton`): sale junto a los tres puntos solo si hay una
  versión mayor, e instala al tocarlo aunque antes se rechazara; dice si aún se descarga o si
  falla. La actualización automática no cambia.
- **Novedades**: van en `crates/prodocs-app/novedades.md`, se cuentan una vez al abrir tras
  actualizarse y son también las notas de la *release* (ya no existe `-Notes`; sin apartado no se
  publica). Lo elegido sin preguntarte, en `PLANS.md`, «Actualizaciones».
- **Probado con lo publicado**: la 0.9.0 publicada se actualiza sola y enseña las novedades; una
  anterior con el botón se actualiza al tocarlo, las enseña (las dos versiones saltadas) y no las
  repite. Antes de fusionar, también sin red y rechazando la pregunta de Android.
- **Tests**: 697 en verde. Informe `tests/reports/2026-12-26-feat-actualizar-boton.md`. No se ha
  cambiado ningún test que ya existiera.
- **Prompts**: hechos los de lo que recomiendo después: 21 (imágenes), 22 (`.xls`) y 23 (ZIP). El
  20 se borró también del historial.
- **Siguiente**: `prompts/21-ver-imagenes.md`.

### 2026-12-26 — Prompt 19: ver Markdown

Sin el móvil conectado: probado en el emulador. **Publicada la 0.9.0** (`ProDOCS.apk` de
`arm64-v8a`, 21,2 MB, SHA-256 `290b88b6…`); la publicación comprueba la firma y que lo que se
descarga es lo compilado, pero el APK publicado no se ha instalado aparte.

- **Ver Markdown** (`feat/markdown-ver`, fusión `de17f4c`): se abre con su formato y el botón de
  arriba pasa al texto, que se edita y se guarda como siempre; Atrás vuelve al formato. Al buscar
  quedan las secciones que coinciden. Lo elegido sin preguntarte, en `PLANS.md`, «Ver Markdown»:
  lo principal, los enlaces se ven y no se abren (la dirección se ve en el texto), y por encima
  de 8 MB se ve solo como texto.
- **Visto en el emulador y arreglado antes de fusionar**: las casillas de las tareas salían como
  cuadros vacíos (la letra de Android no las tiene); ahora se dibujan.
- **Medido** (emulador, x86_64): uno de 1,5 MB se prepara en 0,3 s con 90 MB de memoria; uno de
  8,3 MB, en 0,9 s con 239 MB, y la letra más lenta al buscar, 29 ms.
- **Tests**: 669 en verde; `view-markdown.ps1` (nuevo), 12 de 12. Informe
  `tests/reports/2026-12-26-feat-markdown-ver.md`. No se ha cambiado ningún test que ya existiera.
- **Historial**: el prompt 19 se borró también de él; las etiquetas de las versiones se movieron y
  las versiones siguen publicadas. La rama ya fusionada se borró.
- **Siguiente**: `prompts/20-actualizar-boton-y-novedades.md`.

### 2026-12-26 — Prompt 18: ver DOCX

Sin el móvil conectado: probado en el emulador. **Publicada la 0.8.0** (`ProDOCS.apk` de
`arm64-v8a`, 21,0 MB, SHA-256 `1089b722…`); lo descargado se ha instalado en el emulador y abre un
Word.

- **Ver Word** (`feat/docx-ver`, fusión `05b2036`): se reconoce por dentro y se ven títulos, párrafos con negrita,
  cursiva y alineación, listas con viñetas y números, y tablas con celdas combinadas; solo
  lectura. Al buscar quedan los párrafos y filas que coinciden, con los títulos de su sección y,
  en una tabla, la cabecera y su bloque combinado. Lo que no se ve (colores, encabezados,
  notas, imágenes…) y lo elegido sin preguntarte, en `PLANS.md`, «Ver Word (DOCX)».
- **Visto en el emulador y arreglado antes de fusionar**: salían las barras de desplazamiento
  del estilo (una de lado), las líneas de las tablas se doblaban y la raya de «aquí falta algo»
  partía la tabla.
- **Medido** (emulador, x86_64): un documento de 5.100 piezas se lee en 45 ms y se prepara en
  60 ms, con 57 MB de memoria; la letra más lenta al buscar, 7 ms.
- **Tests**: 625 en verde; `view-docx.ps1` (nuevo), 6 de 6. Informe
  `tests/reports/2026-12-26-feat-docx-ver.md`. Ningún test que existiera cambia lo que espera
  (cuatro ayudas tienen un caso más para compilar). Dos tests nuevos se corrigieron mientras se
  escribían; el informe dice cuáles y por qué.
- **Historial**: el prompt 18 se borró también de él; las etiquetas `v0.2.0` a `v0.8.0` se
  movieron y las versiones siguen publicadas. La rama ya fusionada se borró.
- **Siguiente**: `prompts/19-markdown-ver.md`.

### 2026-12-26 — Prompt 17b: buscar en los PDF

Sin el móvil conectado: probado en el emulador. **Publicada la 0.7.0** (`ProDOCS.apk` de
`arm64-v8a`, SHA-256 `fe5b63e4…`).

- **Buscar en PDF** (`feat/pdf-buscar`, fusión `29b1d84`): con la lupa; quedan a la vista solo las
  franjas de cada página que coinciden, con su número y en cuántas está. Borrar o Atrás vuelven
  donde se estaba. Un escaneo sin texto lo dice. El texto se lee la primera vez que se busca: el
  PDF de 300 páginas, en 0,7 s en el emulador.
- **Elegido sin preguntarte** (se puede cambiar; detalle en `PLANS.md`, «Ver PDF»): la lupa; las
  franjas van a todo lo ancho; párrafo entero y, de uno largo o de una tabla, la línea con 2 a
  cada lado y la cabecera; además, el título de encima.
- **Tests**: 584 en verde; `view-pdf.ps1` pasa de 8 a 14 comprobaciones (14 de 14) y pide
  `-Lens`. Informe `tests/reports/2026-12-26-feat-pdf-buscar.md`. Ningún test que existiera se ha
  cambiado. Un test nuevo se corrigió porque enumeraba mal las filas que él mismo pedía.
- **Historial**: el prompt 17b se borró también de él; la etiqueta `v0.6.0` se movió.
- **Siguiente**: `prompts/18-docx-ver.md`.

### 2026-12-26 — Prompt 17: ver PDF

Sin el móvil conectado: probado en el emulador. **Publicada la 0.6.0** (`ProDOCS.apk` de
`arm64-v8a`, SHA-256 `4ad06d97…`).

- **Ver PDF** (`feat/pdf-ver`): página a página, con dos dedos hasta cinco veces, «Página 3 de 20»
  y «Solo lectura». Con contraseña o dañado se ve como bytes y dice por qué. Lo dibuja `hayro`
  (Rust entero); lo decidido y las medidas, en `PLANS.md`, «Ver PDF».
- **Elegido sin preguntarte** (se puede cambiar): la app pesa 5,8 MB más, 0,9 de ellos para que un
  PDF que haga fallar al dibujo se avise en vez de cerrar la app; buscar en PDF queda para
  el prompt 17b, y mientras no hay caja de búsqueda.
- **Tests**: 562 en verde; informe `tests/reports/2026-12-26-feat-pdf-ver.md`. En el emulador,
  `view-pdf.ps1` (nuevo) 8 de 8, `view-csv` y `zoom` en verde, y dos PDF públicos reales.
- **Siguiente**: el prompt 17b, buscar en los PDF.

### 2026-12-26 — Grafo del repositorio (graphify)

Construido con `/graphify .` en `graphify-out/` (no se sube): 2602 nodos, 7402 relaciones y 117
comunidades. Leídos 45 documentos; fuera quedaron las licencias y los `.txt` de fixtures. Coste y
avisos en `SKILLS.md`, «Ahorrar tokens con graphify». No ha cambiado código, así que no se han
pasado tests. Siguiente: el mismo de antes, `prompts/17-pdf-ver.md`.

### 2026-12-26 — Prompt 16: editar celdas de CSV y TSV

Sin el móvil conectado: probado en el emulador. **Publicada la 0.5.0** (`ProDOCS.apk` de
`arm64-v8a`, SHA-256 `929df9dd…`); el APK descargado se instaló en el emulador y editó y guardó
un CSV sin tocar nada más.

- **Editar CSV y TSV** (`feat/csv-editar`): tocar una celda, cambiarla y «Guardar». Solo cambian
  los bytes de esa celda. Lo decidido, en `PLANS.md`, «Editar celdas de CSV y TSV».
- **Tests**: 535 en verde; informe `tests/reports/2026-12-26-feat-csv-editar.md`. Sustituidos los
  dos que decían que un CSV no se editaba, como pedía el prompt. En el emulador, `edit-csv.ps1`
  (nuevo) 10 de 10, «Guardar una copia» a mano y `view-csv`, `edit-xlsx`, `edit-save` y
  `view-xlsx` en verde.
- **Pedido durante el prompt**: botón de actualizar y mensaje de novedades (`prompts/20`), y que
  se consulte el grafo de graphify antes de leer código (`CLAUDE.md`). El grafo lo construirás tú.
- **Siguiente**: `prompts/17-pdf-ver.md`.

### 2026-12-26 — Prompt 15: ver CSV y TSV, y dos dedos que no tocan

El usuario no estaba: hecho sin preguntar, con el emulador, y apagado del PC al acabar.
**Publicada la 0.4.0** (`ProDOCS.apk` de `arm64-v8a`, SHA-256 `69006460…`). El APK publicado se
instaló en el emulador encima del anterior. **`view-csv.ps1` no pasa con él** (0 de 8, dos
veces): al traducir `arm64`, el emulador tarda unos 2,5 s en dibujar la tabla y el guion toca
antes. Comprobado a mano con más espera: tabla, aviso al tocar y búsqueda, sin cierres. Con el
APK `x86_64` de las mismas fuentes (antes de subir el número de versión) pasó 8 de 8.

- **Dos dedos** (`fix/toque-dos-dedos`): apoyarlos ya no abre el editor de una línea ni el de una
  celda (lo de la celda, con dos dedos quietos, no se conocía).
- **CSV y TSV** (`feat/csv-ver`): se ven como tabla con la primera fila fija, búsqueda con
  enfoque por filas y «Solo lectura». Lo decidido, en `PLANS.md`, «Ver CSV y TSV».
- **Tests**: 503 en verde; informes `tests/reports/2026-12-26-fix-toque-dos-dedos.md` y
  `-feat-csv-ver.md`. En el emulador, `view-csv.ps1` (nuevo) 8 de 8 y los demás guiones en verde.
- **Siguiente**: `prompts/16-csv-editar.md`.

### 2026-12-26 — Repositorio creado de nuevo

- A petición del usuario se limpió el historial (también de la ruta con su usuario de Windows) y
  se **borró y volvió a crear** `BRKS3C/ProDOCS`, para que GitHub no conserve nada anterior.
- Mismo nombre, ramas, etiquetas y releases, con los mismos APK (mismo SHA-256): las direcciones
  y la actualización automática siguen valiendo. Los contadores de descargas empiezan de cero.
- **Siguiente**: `prompts/15-csv-ver.md`.

### 2026-12-26 — Prompt 14f: se actualiza sola, recientes y adiós a la hoja de ejemplo

Publicada la **0.3.0**. Pedido por el usuario junto con el prompt:

- **Hoja de ejemplo quitada**: opción, pantalla, sus tests y el guion que la medía.
- **Recientes**: hasta 10 en el inicio. Del selector se conserva el permiso y se relee el
  original; de «Abrir con» se guarda una copia privada. Se quitan con su aspa.
- **Actualización sola** (prompt 14f): busca, descarga, comprueba e instala sin perder nada. Qué
  se eligió, en `PLANS.md`, «Actualizaciones»; cómo probarlo, en `SKILLS.md`.
- **Archivo que no llega** (visto en el móvil): un archivo de Proton Drive se quedaba en
  «Abriendo…» y acababa en «ya no está». Ahora se explica. El fallo de entregarlo es de Proton.
- **Fallos encontrados al probar y arreglados**: el aviso del instalador bloqueado por Android
  («BAL») y, más serio, que un «Abrir con» instalara la versión nueva recién abierto el archivo.
- **Cuidado con el móvil**: un guion improvisado, sin la protección de `input.ps1`, dio un toque
  en la pantalla de inicio. Anotado en `MEMORY.md`. La lista de recientes apareció vacía una vez
  mientras el móvil estaba en uso; en el emulador, con la misma secuencia, se conserva.
- **Tests**: 456 en verde; informes `tests/reports/2026-12-26-*` (quitar la hoja, recientes,
  archivo que no llega y actualizarse sola). En el emulador, la 0.2.9 se actualizó a la 0.3.0
  publicada.
- **Siguiente**: `prompts/15-csv-ver.md`.

### 2026-12-26 — Prompt 14e: las versiones se publican en GitHub

- **Publicada la 0.2.0**: `ProDOCS.apk` (`arm64-v8a`, 14 MB) y `THIRD_PARTY_NOTICES.md`. Se
  descarga sin iniciar sesión y es, byte a byte, el APK compilado (SHA-256 `42896cde…`).
- **`tools/publish-release.ps1`** publica la versión de `Cargo.toml`, que es el único sitio donde
  se escribe (`tools/version.ps1`). Se niega si no es desde `main` limpio y subido, si la versión
  ya existe o no es la mayor, o si la firma no es la de siempre.
- **Clave de firma propia** en `%USERPROFILE%\.prodocs\`, fuera del repositorio. `build-apk.ps1`
  firma con ella si existe.
- **Regla nueva** en `CLAUDE.md`: tras fusionar en `main` un cambio de la app, subir la versión y
  publicarla. La receta de borrar prompts reescribe ahora también las etiquetas de las versiones.
- **Móvil**: se desinstaló la versión de depuración (no guardaba datos) y está la publicada.
- **Tests**: 4 nuevos (`tests/integration/version.rs`), 433 en verde; informe en
  `tests/reports/2026-12-26-feat-publicar-versiones.md`.
- **Siguiente**: el prompt 14f.

### 2026-12-26 — Prompt 14d2: el logo de la app

- **Logo propio**: una hoja de la que sale, resaltada, la fila que se busca, sobre el azul de la
  app. Icono adaptativo (con capa monocroma para los iconos temáticos) y el mismo dibujo en
  `logo.svg`, arriba del `README.md`. Decisión y motivo en `PLANS.md`, «Antes de publicar».
- **Comprobado** en el emulador en círculo, en cuadrado, en un solo color y al arrancar. En el
  móvil está instalado y arranca; su lanzador no se ha capturado.
- **Tests**: dos nuevos (`tests/integration/icon.rs`), 429 en verde; informe en
  `tests/reports/2026-12-26-feat-logo.md`.
- **Siguiente**: `prompts/14e-publicar-versiones.md`.

### 2026-12-26 — Prompt 14d: preparar la app para que se pueda descargar

- **Avisos de terceros** completos en `THIRD_PARTY_NOTICES.md`: crates, biblioteca estándar de
  Rust, Skia con lo que lleva dentro (FreeType, libjpeg-turbo, libpng, zlib, Expat, Wuffs, skcms,
  Vulkan Memory Allocator), cpu-features y libc++. Se rehace con `tools/third-party-notices.ps1`
  (usa `cargo-about`, instalado hoy).
- **`README.md`** nuevo, la página de descarga: qué es, cómo se instala, los avisos y la insignia
  de Slint (lo que pide su licencia gratuita).
- **Rutas del PC**: la librería llevaba más de 400 con el nombre de usuario de Windows. El guion
  de empaquetado las sustituye y `tools/check-apk-paths.ps1` hace fallar la compilación si queda
  alguna.
- **Tests**: tres nuevos sobre los avisos y el README (`tests/integration/notices.rs`); informe en
  `tests/reports/2026-12-26-feat-preparar-publicacion.md`.
- **Pendiente de ti**: la **licencia del propio proyecto** (`PLANS.md`, «Decisiones abiertas»).
  Sin licencia, el código se puede leer pero nadie puede reutilizarlo.
- **Pedido por ti**: un logo para la app, antes de publicar.
- **Siguiente**: el logo (prompt 14d2).

### 2026-12-26 — Fps al alejar la hoja: medido y dejado a medias

- **Medido** en el nubia con la hoja grande inventada, lanzando: al 100 %, 99 % de los
  fotogramas a 8 ms (5-6 ms de CPU cada uno); al 50 %, **1,5 %** (58 fps y 19,6 ms). Con el
  cuadrante inventado, 57 % al 50 %.
- **Probado y borrado** (a petición tuya, con su rama): una línea de rejilla por fila y columna
  y sin recorte por celda dejaban el 50 % en 16,4 ms y 24 % a 8 ms.
- **Causa** (perfil al 50 %): el **61 % es texto**. Cada celda que entra compone su texto y,
  aparte, el «…» de `overflow: elide`. Los rectángulos son un 7 %.
- **Si se retoma**: no usar `elide` cuando el texto cabe seguro, no crear `Text` en las vacías y,
  si no basta, guardar ya pintados trozos de la rejilla (`cache-rendering-hint`).
- **Decisión tuya**: dejarlo. El prompt se ha borrado. En el móvil queda la app de `main`.
- **Siguiente**: `prompts/14d-preparar-publicacion.md`.

### 2026-12-26 — Prompts para que la app se actualice sola

- **Hecho**: escritos `14d` (avisos de licencias y quitar rutas del PC), `14e` (firma, versión y
  publicar) y `14f` (la app se actualiza sola). Van después del 14c. Sin cambios en el código.
- **Siguiente**: `prompts/14c-fps-al-alejar.md`.

### 2026-12-26 — Prompt 14b: editar un XLSX daba error

- **Causa**: Proton Drive solo deja leer a otras apps, pero el selector de Android da permiso de
  escritura igualmente: la app ponía «Editable» y fallaba al guardar. Tus cuadrantes se cambian
  sin problema (probado en copias, borradas). Se ha visto en el código público de Proton Drive,
  no reproducido con su app.
- **Hecho**:
  - La app mira lo que declara el proveedor (y lo comprueba sin tocar el archivo) y pone «Solo
    lectura» cuando toca.
  - «Guardar una copia» en el aviso de solo lectura y en el de un guardado que falla. Lo
    decidido, en `PLANS.md`, «Editar texto y guardar».
  - El registro dice por qué no se puede, sin nombres ni contenido.
  - 424 tests en verde. En el emulador, los guiones y la copia abriendo de las dos formas. En
    `main`.
- **No probado**: en el móvil ni con Proton Drive.
- **Siguiente**: `prompts/14c-fps-al-alejar.md`.

### 2026-12-25 — Prompt 14: editar una celda de Excel en la app

- **Hecho**:
  - Tocar una celda abre su editor; «Listo» o Intro la cambian y «Guardar» escribe en el archivo,
    sin alterar las demás partes. Avisos de fórmulas sin recalcular y de horas que una suma no
    cuenta. Lo decidido, en `PLANS.md`, «Editar celdas de Excel».
  - 412 tests en verde. En el nubia: `edit-xlsx.ps1` 7 de 7 (nuevo), `edit-save.ps1`, `zoom.ps1` y
    `view-xlsx.ps1` en verde. En `main`.
  - Los tests encontraron y ya está arreglado: ampliar con dos dedos habría abierto celdas y el
    gesto perdía un paso (`SKILLS.md`, «Tocar un punto de algo que además se pellizca»).
  - Escritos los prompts 15 a 19 (CSV, PDF, DOCX y Markdown).
- **No probado**: abrir en Excel lo que guarda el móvil (no está en este PC).
- **Siguiente**: `prompts/15-csv-ver.md`.

### 2026-12-25 — Prompt 13b: los totales al día al cambiar una celda

- **Hecho**:
  - `Workbook::change` recalcula lo que depende de la celda (`SUM`, `COUNTIF`, cuentas,
    comparaciones y copias) y dice qué no ha podido y si una hora queda como texto dentro de una
    suma. Lo decidido, en `PLANS.md`, «Editar celdas de Excel».
  - En tus cuadrantes solo hay `SUM` y sumas con `+`. Sobre copias (borradas): 198 cambios,
    todos los totales cuadran, 5 ms como mucho cada uno.
  - 379 tests en verde. En `main`.
- **Siguiente**: `prompts/14-xlsx-editar.md`.

### 2026-12-25 — Prompt 13: cambiar una celda de un XLSX sin alterar lo demás

- **Hecho**:
  - `prodocs-core` da los bytes del libro nuevo (`Workbook::edit`): en la hoja solo cambia la
    celda, lo demás se copia con sus bytes comprimidos y se pide a Excel que recalcule.
  - 359 tests en verde. `openpyxl` abre lo guardado; en copias de tus cuatro cuadrantes, 43
    cambios de prueba sin tocar ninguna otra celda (solo se vieron números; copias borradas).
  - Los tests encontraron y ya está arreglado: aceptar sin cambios una celda tapada por un
    bloque combinado habría borrado el nombre del bloque.
- **Decidido por Claude** (se puede cambiar; todo en `PLANS.md`, «Editar celdas de Excel»): en
  una celda de horas «8» son las 8:00; «7.5» es texto (el decimal es la coma); no se respeta la
  protección de hoja de Excel; no se cambian los encabezados ni los totales de una tabla.
- **No probado**: abrirlo con Excel, que no está en este PC.
- **Siguiente**: `prompts/13b-xlsx-totales.md`.

### 2026-12-25 — Prompt 12: ampliar y reducir la hoja con dos dedos

- **Hecho**:
  - Slint entrega el gesto en Android: no han hecho falta botones «−» y «+». Lo decidido (límites,
    qué se amplía, qué se conserva), en `PLANS.md`, «Ver XLSX»; la receta y sus trampas, en
    `SKILLS.md`, «Ampliar y reducir con dos dedos».
  - 330 tests en verde; en el emulador, `zoom.ps1` 4 de 4 (nuevo) y `view-xlsx.ps1` 9 de 9.
  - En el nubia, un pellizco inyectado deja la hoja al 50 %. El resto de la prueba se hizo en el
    emulador porque estabas usando el móvil (la app pasó delante un par de veces antes de verlo).
  - Dependencia nueva solo para los tests: `i-slint-core`, para mandar toques dedo a dedo.
- **Siguiente**: `prompts/13-xlsx-guardar-celda.md`.

### 2026-12-25 — Prompt 11b: probado en el móvil

- **Hecho**:
  - En el nubia: `view-xlsx.ps1` 9 de 9, `pick-file.ps1` 8 de 8, `open-with.ps1` 5 de 5,
    `edit-save.ps1` 9 de 9 y `view-files.ps1` 12 de 13 (la que falla, arriba). Atrás con la
    búsqueda puesta, comprobado a mano en un texto. No ha hecho falta cambiar la app.
  - Los guiones solo tocan la pantalla con ProDOCS o el selector delante
    (`tests/android/input.ps1`), ya en `main`. Coordenadas del nubia en `SKILLS.md`.
  - En el móvil no queda `Download/prodocs-pruebas` (solo tenía archivos inventados). Las
    etiquetas de registro de la app estaban en `VERBOSE` al acabar y se han vaciado.
- **Visto de paso** (no es un fallo): un archivo grande que llega de otra app se parte en filas
  dos veces, primero a 48 columnas y luego al ancho real de la pantalla.
- **Tests**: 317 en verde, `fmt` y `clippy`. Informe en
  `tests/reports/2026-12-25-fix-pruebas-en-movil.md`.
- **Siguiente**: `prompts/12-zoom.md`.

### 2026-12-25 — Prompt 11: búsqueda con enfoque en XLSX (R2 completo)

- **Hecho**:
  - Al buscar en un libro, cada hoja deja las cabeceras y los bloques de registro (o las filas)
    con coincidencias; las pestañas los cuentan, la línea bajo la caja dice en cuántas hojas y
    desde una sin coincidencias hay un botón a cada una que las tiene. El botón de borrar o
    Atrás devuelven la vista donde estaba. Lo decidido está en `PLANS.md`, «R2» (se puede
    cambiar).
  - `prodocs-core`: `book/focus.rs`. App: `src/book.rs` y `ui/book.slint`.
  - Los cuadrantes reales solo inmovilizan la fila 1: la cabecera se deduce de dónde empieza el
    primer bloque. Comprobado con los cuatro libros, sin escribir ningún texto suyo.
- **Tests**: 317 en verde, `fmt` y `clippy` (PC y Android). En `ProDOCS_API37`, 9 de 9
  comprobaciones; sobre 10.000 × 30, 89-96 ms la primera letra y 3-11 ms las siguientes. Informe
  en `tests/reports/2026-12-25-feat-xlsx-enfoque.md`. El móvil no estaba conectado.
- **Por mejorar** (no se pidió): sigue pendiente ampliar y reducir con dos dedos (la columna de
  nombres ocupa media pantalla); las cuentas de más de mil salen sin punto («10000»).
- **Siguiente paso**: el orden de la fase 5.

### 2026-12-25 — Prompt 10: ver un XLSX en la app

- **Hecho**:
  - Un XLSX abierto con el selector o con «Abrir con» se ve como hoja de cálculo: pestañas
    abajo, celdas con su formato y colores, combinadas, filas y columnas inmovilizadas y ocultas,
    y «Solo lectura». Se reconoce por el contenido; el que no se puede leer se ve en hexadecimal
    con el motivo. Lo decidido está en `PLANS.md`, «Ver XLSX» (se puede cambiar).
  - `prodocs-core`: módulos `book` (la rejilla de cada hoja) y `content` (qué enseñar de un
    archivo). App: `src/book.rs` y `ui/book.slint`.
  - `tests/android/view-xlsx.ps1` y, en el generador de fixtures, `-- grande <ruta>`.
- **Tests**: 280 en verde, `fmt` y `clippy` (PC y Android). En `ProDOCS_API37`, 7 de 7
  comprobaciones; una hoja de 10.000 × 30 se abre en unos 250 ms y ocupa 68 MB. Informe en
  `tests/reports/2026-12-25-feat-xlsx-vista.md`. El móvil no estaba conectado.
- **Por mejorar** (no se pidió): en un móvil de pie la columna de nombres de un cuadrante ocupa
  más de media pantalla; ampliar y reducir con dos dedos lo resolvería.
- **Siguiente paso**: `prompts/11-xlsx-enfoque.md`.

### 2026-12-25 — Prompt 09: XLSX, lo que enseña cada celda

- **Hecho**:
  - `Sheet` (módulo `xlsx`) da `text(fila, columna)`, `look(fila, columna)` (fondo, color de
    letra, negrita y alineación), `column_width`, `column_hidden`, `row_hidden`, `frozen()` y
    `table()` (la `Table` de la rejilla, con las ocultas dentro). Todo desde 0.
  - Se leen `styles.xml` y el tema. Cómo se ve cada cosa, en `PLANS.md`, «Leer XLSX».
  - Decidido al implementarlo (se puede cambiar): números y fechas como un Excel en español, y
    las horas guardadas como texto, tal como están escritas (`23:00:00`).
  - Fixture nuevo `data/xlsx/formatos.xlsx`.
- **Para el prompt 10**: en los cuadrantes reales la fila 1 va inmovilizada, casi todo va
  centrado y la tabla queda en 122 × 36 (lo demás hasta la fila 180 no tiene valor ni color;
  los bordes no se leen).
- **Tests**: `fmt`, `clippy` (PC y Android) y 248 tests en verde. Dar formato a 10.000 × 30
  celdas tarda 41 ms en el PC, además de los 137 ms de leerlas. Sin cambios de interfaz. Informe
  en `tests/reports/2026-12-25-feat-xlsx-formatos.md`.
- **Siguiente paso**: el prompt 10.

### 2026-12-25 — Prompt 08: leer XLSX (hojas, celdas y combinadas)

- **Hecho**:
  - `prodocs-core`, módulo `xlsx`: `xlsx::read(&bytes)` da un `Workbook` con sus hojas; cada
    `Sheet` tiene `cell(fila, columna)`, `cells()` y `merges()` (posiciones desde 0), y cada celda
    su valor, su fórmula y `style` (índice en `cellXfs`). `styles.xml` **aún no se lee**.
    Decisiones en `PLANS.md`, «Leer XLSX».
  - Dos cuadrantes sintéticos con su generador (`tests/examples/xlsx_fixtures.rs`) y los
    primeros tests de `tests/integration/`.
  - Comprobado contra los cuadrantes reales (solo recuentos): 0 diferencias.
- **Tests**: `fmt`, `clippy` (PC y Android) y 215 tests en verde. Leer 10.000 × 30 celdas tarda
  137 ms en el PC. Sin cambios de interfaz. Informe en
  `tests/reports/2026-12-25-feat-xlsx-lectura.md`.
- **Siguiente paso**: `prompts/09-xlsx-formatos.md`.

### 2026-12-25 — Prompt 07: editar texto y guardar sin alterar lo que no se toca

- **Hecho**:
  - `prodocs-core`: edición (`edit.rs`) que solo codifica lo que cambia, partido en filas solo
    de las líneas tocadas, y restauración si falla la escritura (`save.rs`).
  - App: tocar una línea abre su editor (`ui/editor.slint`), botón «Guardar», aviso al salir con
    cambios, y escritura en el archivo si quien lo entrega deja. Cómo se comporta, en
    `PLANS.md`, «Editar texto y guardar» (la forma de editar se decidió al implementarlo).
  - Crate `prodocs-tests` con `tests/roundtrip/`, y guion `tests/android/edit-save.ps1`.
  - Prompts 08 a 11 escritos para la fase 4.
- **Tests**: `fmt`, `clippy` (PC y Android) y 188 tests en verde. Emulador: `edit-save.ps1` 9 de
  9, los guiones anteriores bien y archivos de 50 MB y de 5 MB en una línea. El móvil no estaba
  conectado. Informe en `tests/reports/2026-12-25-feat-guardado-fiel.md`.
- **Siguiente paso**: `prompts/08-xlsx-lectura.md`.

### 2026-12-25 — Prompt 06: ver los archivos como texto o en hexadecimal

- **Hecho**:
  - `prodocs-core`: detección por el contenido (`detect.rs`), texto partido en filas (`text.rs`),
    hexadecimal (`hex.rs`) y la vista que los une (`view.rs`).
  - App: visor que solo dibuja lo visible, con búsqueda con enfoque (`ui/viewer.slint`,
    `src/viewer.rs`). Cómo se comporta, en `PLANS.md`, «Visor de texto y hexadecimal».
  - Arreglado: un archivo que llegaba con el teclado puesto dejaba su hueco en blanco.
  - Guion `tests/android/view-files.ps1`.
  - El usuario aprobó cambiar cuatro tests que describían el estado provisional y corregir dos
    errores en pruebas nuevas (detalle en el informe).
- **Tests**: `fmt`, `clippy` (PC y Android) y 151 tests en verde. Emulador: archivos de 50 MB de
  texto y de binario, `view-files.ps1` 13 de 13, `open-with.ps1` y `pick-file.ps1` bien. El
  móvil no estaba conectado. Informe en `tests/reports/2026-12-25-feat-visor-basico.md`.
- **Siguiente paso**: `prompts/07-guardado-fiel.md`.

### 2026-12-25 — Prompt 05 (parte 2): selector de archivos, y fusión con `main`

- **Decisión del usuario**: opción A, una clase Java propia (`MainActivity`), única excepción a
  "Todo en Rust".
- **Hecho**:
  - Botón «Abrir archivo» en el inicio, que abre el selector del sistema. Atrás sobre lo elegido
    vuelve al inicio; una lectura que ya no se espera no se muestra.
  - `tools/build-apk.ps1` compila las clases de `java/` (`javac` y `d8`).
  - `tests/android/pick-file.ps1`, con cancelar, volver de Inicio y proceso cerrado a media
    elección.
- **Tests**: `fmt`, `clippy` (PC y Android) y 88 tests en verde. Emulador: `pick-file.ps1` 8 de 8
  y `open-with.ps1` bien. El móvil no estaba conectado. Informe en
  `tests/reports/2026-12-25-feat-abrir-archivos.md`.
- **Siguiente paso**: `prompts/06-visor-texto-y-hex.md`.

### 2026-12-25 — Prompt 05 (parte 1): «Abrir con»; selector pendiente de decisión

- **Hecho** (rama `feat/abrir-archivos`):
  - `prodocs-core`: documento abierto con su nombre y sus bytes; lo que pasa de 16 MiB va a
    una copia privada mapeada (`document.rs`; dependencias nuevas, `memmap2` y `tempfile`).
  - App: «Abrir con» para `content://` por JNI (`android.rs`), leyendo en otro hilo, y pantalla
    con nombre y tamaño. Solo queda una actividad viva: al llegar otro archivo se cierra la
    anterior (**al editar habrá que guardar antes los cambios**).
  - `tests/android/open-with.ps1`.
  - Selector: probado con un prototipo desechable que sin una clase Java no se recibe el
    resultado (`SKILLS.md`, "Recibir el resultado de otra pantalla").
- **Tests**: `fmt`, `clippy` (PC y Android) y 80 tests en verde. Móvil, en `release`: 5 archivos
  (uno de 300 MB, leído en 175 ms) con su tamaño exacto; sumas de bytes iguales a las del PC en
  una compilación de prueba; teclado y Atrás bien. Emulador: «Abrir con» desde la app de
  archivos. Falta el informe en `tests/reports/`, que se escribe al fusionar.
- **Siguiente paso**: la decisión del selector, hacerlo, informe, fusionar y borrar el prompt.

### 2026-12-25 — Prompt 04: búsqueda con enfoque sobre la rejilla

- **Hecho**:
  - `prodocs-core`: índice de búsqueda sin distinguir mayúsculas, acentos, diéresis ni la ñ
    (`search.rs`; dependencia nueva, `unicode-normalization`).
  - App: caja de búsqueda en la hoja; quedan las filas que coinciden, con su número, o «Sin
    coincidencias». El botón de borrar o Atrás vuelven a la vista completa en la misma posición.
  - `measure-sheet.ps1 -Search` mide el filtrado.
  - En la raíz de la carpeta local aparecieron cuatro XLSX sin seguimiento (parecen cuadrantes
    reales). No se han abierto ni subido; `.gitignore` excluye las hojas sueltas de la raíz.
- **Tests**: `fmt`, `clippy` (PC y Android) y 65 tests en verde. En el móvil: índice en 17-24 ms
  con la primera letra, filtrado de 1,5-1,6 ms de media (3,4 como mucho), arranque en frío
  137-153 ms y 0 fotogramas perdidos. Informe en
  `tests/reports/2026-12-25-feat-enfoque-rejilla.md`.
- **Siguiente paso**: `prompts/05-abrir-archivos.md`.

### 2026-12-25 — Prompt 03: rejilla grande y medidas

- **Hecho**:
  - `prodocs-core`: tabla compacta en memoria, cuadrante inventado reproducible y cálculo de lo
    visible.
  - App: «Hoja de ejemplo» en el menú; rejilla con cabeceras fijas que solo crea las celdas a la
    vista (`ui/sheet.slint`, `src/sheet.rs`). Todavía sin caja de búsqueda (prompt 04).
  - Guion `tests/android/measure-sheet.ps1` (arranque, memoria y fotogramas).
  - El usuario enseñó más cuadrantes reales: lo nuevo de su estructura está en `PLANS.md`, R2.
- **Tests**: `fmt`, `clippy` (PC y Android) y 40 tests en verde. En el móvil: arranque en frío
  135-168 ms, 62 MB con la hoja y 82 MB tras desplazar, 0 fotogramas perdidos, APK 25,5 MB.
  Informe en `tests/reports/2026-12-25-feat-rejilla.md`. El usuario aprobó corregir dos tests
  nuevos de la rama.
- **Siguiente paso**: `prompts/04-busqueda-con-enfoque.md`.

### 2026-12-25 — Prompt 02: la app con Slint en el móvil

- **Hecho**:
  - Workspace de Cargo: `crates/prodocs-core` (lógica) y `crates/prodocs-app` (Slint 1.19).
  - Pantalla de inicio: barra superior con menú, «Acerca de», caja de búsqueda y estado
    vacío; tema claro y oscuro; `THIRD_PARTY_NOTICES.md`.
  - Guiones: recursos de Android y `ANDROID_JAR` en `build-apk.ps1`; compilación rápida
    `-Fast` (4 s tras un cambio, frente a ~40 s por arquitectura en *release*);
    `run-on-emulator.ps1` ya no se queda sin terminar con el emulador abierto.
  - Decisiones del usuario: sin pruebas de seguridad en ProDOCS; la app no dice con qué está
    hecha (la atribución de Slint irá en la página de descarga); un hook cierra Helium.
  - Fallo arreglado: en el móvil un Atrás por tecla llega dos veces y cerraba la app.
- **Tests**: `fmt`, `clippy` (PC y Android) y 19 tests en verde; APK *release* probado en el
  móvil (arranque en frío 152 ms) y en el emulador. Informe en
  `tests/reports/2026-12-25-feat-esqueleto-slint.md`.
- **Siguiente paso**: `prompts/03-rejilla.md`.

### 2026-12-25 — Prompt 01: emulador, primera app en Rust, móvil y decisión de usar Slint

- **Hecho**:
  - Emulador `ProDOCS_API37` comprobado (WHPX).
  - `prototypes/hola-android/` en la rama `proto/hola-android`: `NativeActivity` en Rust que
    pinta la pantalla y escribe «ProDOCS hola», con su prueba de ciclo de vida.
  - `tools/build-apk.ps1` y `tests/android/run-on-emulator.ps1` (emulador y móvil), en `main`.
  - Decisiones del usuario: la interfaz es moderna y con **Slint**; puede conectar su móvil
    para probar ahí; los comandos de shell, a segundo plano.
  - Prompts: hecho el 01; los de comparar frameworks (02 a 05) se sustituyen por los nuevos
    02 a 07.
- **Tests**: `fmt`, `clippy` (PC y Android) y `test` en verde; ciclo de vida en verde en el
  emulador y en el móvil. Informe en `tests/reports/2026-12-25-feat-guion-emulador.md`.
- **No hecho**: la revisión con `security-audit` y la consulta de avisos de dependencias, por
  petición del usuario en esta tarea. La regla de `CLAUDE.md` sigue igual.
- **Siguiente paso**: `prompts/02-app-slint.md`.

### 2026-12-20 — Reglas: borrar prompts sin esperar y seguridad con `security-audit` (desde una sesión de ReWALL)

- **Hecho**: dos decisiones del usuario, aquí y en ReWALL:
  - Cada prompt se borra en cuanto deja de servir, sin esperar a nada, y `prompts/README.md`
    dice siempre cuál es el siguiente (`CLAUDE.md`, reglas 4 y 6; `MEMORY.md`).
  - Todas las búsquedas de vulnerabilidades y auditorías, con la skill `security-audit` de
    Cloudflare, instalada en `~\.claude\skills\` (`CLAUDE.md`, "Herramientas de Claude";
    `MEMORY.md`; `SKILLS.md`, que remite a la receta de ReWALL).
- **Tests**: no aplica (solo documentación).
- **Siguiente paso**: sin cambios, `prompts/01-emulador-y-primera-app.md`.

### 2026-12-18 — Regla: subir a GitHub cada cambio (desde una sesión de ReWALL)

**Hecho**
- Petición del usuario: cada cambio se sube a GitHub en cuanto se hace (commit y push, también
  en las ramas de trabajo), aquí y en ReWALL. Sección nueva en `CLAUDE.md` ("Todo se sube a
  GitHub, cada cambio") y línea en `MEMORY.md`.

### 2026-12-18 — Administrador sin UAC y cerrar el navegador del MCP (desde una sesión de ReWALL)

**Hecho**
- Petición del usuario: no tener que aceptar avisos de UAC, aquí y en ReWALL. Instalada la
  tarea programada `\Claude\AdminRunner` (`C:\ProgramData\ClaudeAdmin`), compartida por los dos
  proyectos. Ejecuta sin aviso los scripts de `%LOCALAPPDATA%\ClaudeAdmin\jobs\` y
  `tests\admin\`, rechaza los demás y lo registra todo. Receta en `SKILLS.md`; regla en
  `CLAUDE.md` y `MEMORY.md`.
- Petición del usuario: cerrar el navegador del MCP en cuanto no haga falta. Receta en
  `SKILLS.md` ("Navegador Helium"), regla en `CLAUDE.md` y `MEMORY.md`.
- Corregido un dato: el Firewall de Windows está **activado** en los tres perfiles (`MEMORY.md`
  y "Entorno de la máquina").

**Tests**: no aplica (solo documentación). La tarea se comprobó desde ReWALL.

**Siguiente paso**: ver "Estado actual".

### 2026-12-18 — Regla: borrar los prompts que ya no sirven (desde una sesión de ReWALL)

**Hecho**
- Petición del usuario: un prompt terminado u obsoleto se borra sin dejar rastro (del PC, de
  GitHub y del historial de git), siempre, en ProDOCS y en ReWALL. Solo lo innecesario. Queda
  en la regla 6 de "Prompts por partes" (`CLAUDE.md`), en `MEMORY.md`, en
  `prompts/README.md` y, la receta, en `SKILLS.md` ("Git y GitHub"). Ningún prompt de ProDOCS
  está terminado todavía, así que no se borró ninguno ni se reescribió el historial.
- `MEMORY.md`: la carpeta local ya es `%USERPROFILE%\Desktop\A\VM\ProDOCS`.

**Tests**: no aplica (solo documentación).

**Siguiente paso**: ver "Estado actual".

### 2026-12-18 — Sesión 1 (parte 3): organización para ahorrar tokens

**Hecho**
- Regla **"Prompts por partes"** en `CLAUDE.md`, con lectura mínima al empezar. Prompts
  01–05 creados en `prompts/`.
- Nuevo `MEMORY.md`, con preferencias, decisiones y datos fijos; `CLAUDE.md` lo importa con
  `@MEMORY.md`.
- Creado el proyecto hermano **ReWALL** (`..\ReWALL`, repositorio privado `BRKS3C/ReWALL`),
  con la misma organización.

**Tests**: no aplica.

### 2026-12-18 — Sesión 1 (parte 2): requisitos, ProDOCS y toolchain

**Requisitos del usuario** (detalle en `PLANS.md`)
- R1: todo en Rust, interfaz incluida, por rendimiento.
- R2: búsqueda con enfoque. Al buscar, solo se ve la unidad que coincide; por ejemplo, el
  bloque de una persona en un cuadrante de Excel.
- R3: la app se llama ProDOCS.
- R4: catálogo completo de formatos, por fases.

**Hecho**
- Analizada la estructura de un cuadrante real (XLSX, 6 hojas y bloques de 3 filas por
  persona con el nombre en una celda combinada) para especificar R2. **El archivo no se ha
  subido ni copiado**: los tests usarán un fixture sintético.
- Repositorio de GitHub renombrado a `BRKS3C/ProDOCS` (sigue privado).
- `CLAUDE.md`, `PLANS.md`, `SKILLS.md` y `tests/README.md` actualizados: todo en Rust, R2,
  pruebas en emulador, graphify, Helium y la regla sobre datos personales.
- Toolchain instalado (tabla de arriba). Problemas resueltos por el camino:
  1. **Red bloqueada para programas nuevos** (error 10013). Causa: filtros persistentes del
     WFP de **amwall**, ya desinstalado, en modo lista blanca, además de **simplewall**.
     Por indicación del usuario se desinstaló simplewall. Los 472 filtros de amwall se
     borraron con la API de WFP (detalle en `SKILLS.md`).
  2. **cmdline-tools 24.0** ya no trae el `sdkmanager` clásico: depende de un nuevo "Android
     CLI". Se usa la 22.0.
  3. Scripts de PowerShell 5.1 con caracteres no ASCII sin BOM se leen mal: los scripts de
     instalación son ASCII.
- MCP de Helium revisado (diff contra el `chrome-devtools-mcp` oficial), con la versión fijada
  y registrado a nivel de usuario.

**Verificación del toolchain** (crate desechable en el scratchpad, fuera del repositorio):
`cargo fmt --check`, `cargo clippy -D warnings` y `cargo test` (1/1) en verde en Windows.
Además, `cargo ndk -t x86_64 -t arm64-v8a build --release` generó dos `.so` ELF64
(AArch64 y x86-64), comprobados con `llvm-readelf`, que exportan su símbolo.

**Tests del proyecto**: no aplica (todavía no hay código).

**Siguiente paso**: ver "Estado actual".

### 2026-12-18 — Sesión 1: arranque del proyecto

**Hecho**
- Creados `CLAUDE.md`, `PROGRESS.md`, `PLANS.md` y `SKILLS.md`.
- Creada la estructura de tests: `tests/` con `integration/`, `roundtrip/`, `android/`,
  `fixtures/`, `golden/` y `reports/`, más una plantilla de informe.
- Añadidos `.gitignore` (Rust, Android, secretos) y `.gitattributes`. Los fixtures quedan
  excluidos de la conversión de finales de línea para que los tests de bytes exactos sean
  fiables.
- Repositorio Git inicializado (rama `main`) y subido a GitHub como privado.

**Tests**: no aplica (todavía no hay código).

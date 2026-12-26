# SKILLS.md — Recetario del proyecto

Cómo se hacen las cosas en ProDOCS: comandos, técnicas, crates elegidas y lecciones
aprendidas. Solo entra lo que se ha **comprobado** en este proyecto. Lo que está sin probar se
marca con ⚠️.

Plantilla para cada receta nueva:

```
### <Título: qué se consigue>
- **Cuándo**: situación en la que se usa
- **Cómo**: comandos o pasos
- **Ojo**: trampas conocidas
- **Comprobado**: fecha y contexto
```

---

## Claude: herramientas para trabajar mejor

### Ahorrar tokens con graphify
- **Cuándo**: cuando el código ya sea grande y haya que responder preguntas sobre su
  estructura ("¿dónde se define X?", "¿quién llama a Y?", "¿cómo fluye Z?").
- **Cómo**:
  - Primera vez: `/graphify .` genera `graphify-out/` con `graph.json`, un informe y un HTML.
  - Consultas, en la terminal (no cargan la skill, que es larga):
    `graphify query "<pregunta>" --budget 1500`, `graphify path "A" "B"` y
    `graphify explain "X"`.
  - Tras cambiar código: `graphify update .` (solo código, sin modelo; la 0.9.127 ya no admite
    `--no-label`). Los documentos solo se releen con `/graphify . --update`, que sí gasta.
- **Ojo**: si existe `graphify-out/graph.json`, se consulta el grafo **antes** de leer
  archivos a mano. Para una búsqueda puntual en poco código, `grep` sale más barato.
  `graphify-out/` está en `.gitignore` porque se puede regenerar.
- **Coste**: el grafo del código es gratis; los documentos, no. La primera vez (2026-12-26)
  fueron unos 544 000 tokens con 4 subagentes, sin contar los textos de licencias ni los `.txt`
  de `tests/fixtures/`, que no aportan nada: dejarlos fuera también al reconstruir.
- **Ojo**: las relaciones `INFERRED` entre archivos se deducen por el nombre y pueden ser falsas
  (una función privada de otro crate que se llama igual).
- **Comprobado**: ✅ 2026-12-26: grafo de 2602 nodos; `graphify explain "CellRef"` da sus
  conexiones con archivo y línea.

### Comandos de shell a segundo plano sin pulsar Ctrl+B
- **Cuándo**: siempre (preferencia del usuario).
- **Cómo**: en `~/.claude/settings.json`,
  `"env": { "CLAUDE_CODE_AUTO_BACKGROUND_TIMEOUT_MS": "2000" }` pasa solo a segundo plano todo
  comando de Bash o PowerShell que dure más. Vale para todos los proyectos. Además, Claude los
  lanza con `run_in_background`.
- **Ojo**: 2000 ms es el mínimo; lo que dura menos termina antes. No se usa un hook
  `PreToolUse` que cambie `run_in_background`: según la documentación, en el modo `auto` puede
  denegar la llamada modificada.
- **Comprobado**: 2026-12-25. Una espera de 8 s lanzada en primer plano pasó a segundo plano a
  los 2 s, sin reiniciar la sesión.

### Navegador Helium (MCP `helium`)
- **Cuándo**: cualquier tarea web (documentación, capturas, probar una página). Se usa en vez
  de Chrome.
- **Cómo**: está registrado a nivel de usuario, así que vale para todos los proyectos:
  ```powershell
  claude mcp add helium --scope user -- cmd /c npx -y helium-devtools-mcp@1.1.1-helium.1
  ```
  Las herramientas aparecen como `mcp__helium__*` **después de reiniciar Claude Code**.
- **Ojo**:
  - Es un fork no oficial de `chrome-devtools-mcp` (Google). Se comprobó con un diff contra el
    oficial 1.1.1: solo cambia la ruta del navegador, desactiva la telemetría y desactiva la
    comprobación de actualizaciones. La versión está **fijada**; si se cambia, hay que repetir
    la revisión.
  - Lanza Helium con un perfil propio (`~/.cache/chrome-devtools-mcp/`), no con el perfil
    personal. Con `--autoConnect` se conectaría al Helium abierto del usuario; no está activado.
  - **Se cierra solo al acabar cada turno**: un hook `Stop` de `~/.claude/settings.json` lanza
    `~/.claude/hooks/cerrar-helium.ps1` (vale para todos los proyectos; comprobado el
    2026-12-25 con el comando del hook). Si otra sesión lo estaba usando, se le cierra también y
    su siguiente herramienta lo reabre.
  - Helium vive en `%LOCALAPPDATA%\imput\Helium\Application\chrome.exe`.
  - **Al terminar, cerrarlo** (preferencia del usuario: que no se quede en segundo plano; dejaba
    9 procesos y unos 600 MB). `close_page` no cierra la última pestaña y el MCP no tiene
    herramienta para cerrar el navegador, así que se termina su proceso principal,
    identificado por su perfil propio para no tocar un Helium personal:
    ```powershell
    Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'chrome.exe' -and $_.CommandLine -like '*chrome-devtools-mcp\chrome-profile*' -and $_.CommandLine -notlike '*--type=*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
    ```
    La siguiente herramienta `mcp__helium__*` lo vuelve a abrir sola.
- **Comprobado**: 2026-12-18. Registro correcto y paquete en caché de `npx`. Usado de verdad en
  el prompt 02 de ReWALL (documentación de Microsoft); también se comprobó cerrarlo y que
  `list_pages` lo vuelva a abrir.

### Revisión de seguridad con la skill `security-audit`
- **Cuándo**: **solo si el usuario la pide**. En ProDOCS no se hacen pruebas de seguridad
  (`CLAUDE.md`, "Herramientas de Claude").
- **Cómo**: la receta completa está en el `SKILLS.md` de ReWALL ("Revisión de seguridad con la
  skill `security-audit`"): instalación, *diff review* con `build-packet.cjs` y `gate.cjs`,
  dependencias con `scan-deps.cjs` y auditoría completa. Aquí, con `OUT` en
  `%LOCALAPPDATA%\security-audit\ProDOCS\`.
- **Comprobado**: 2026-12-20, en ReWALL. En ProDOCS aún no hay código que revisar.

### Ejecutar como administrador sin aviso de UAC
- **Cuándo**: cualquier cosa que necesite administrador. El usuario no quiere aceptar avisos de
  UAC: **no usar `Start-Process -Verb RunAs`**. Vale igual en ProDOCS y en ReWALL.
- **Cómo**: la tarea programada `\Claude\AdminRunner` (privilegios máximos, solo bajo demanda)
  ejecuta scripts sin aviso. Desde una consola normal:
  1. Escribir un script `.ps1` (solo ASCII) en `%LOCALAPPDATA%\ClaudeAdmin\jobs\` o en
     `tests\admin\` del repositorio. Lo que haya que conservar, que lo deje en archivos.
  2. Lanzarlo:
     ```powershell
     powershell -NoProfile -ExecutionPolicy Bypass -File C:\ProgramData\ClaudeAdmin\Invoke-Admin.ps1 -Script <ruta.ps1> -TimeoutSec 600
     ```
     Imprime la salida del script y devuelve su código de salida (126 si se rechaza, 124 si se
     agota el tiempo). Los resultados quedan en `%LOCALAPPDATA%\ClaudeAdmin\results\`.
  3. Al terminar, borrar el script de `jobs\`.
- **Ojo**:
  - Solo acepta `.ps1` de las carpetas de `C:\ProgramData\ClaudeAdmin\allowed-roots.txt`
    (`jobs\` y `tests\admin\` de ReWALL y ProDOCS); el resto se rechaza. Todo queda en
    `C:\ProgramData\ClaudeAdmin\audit.log`.
  - Esa carpeta solo la pueden modificar los administradores. Para cambiar el ejecutor, se hace
    con un trabajo de la propia tarea. Ahí están también `install.ps1` y un `README.md`.
  - El trabajo se ejecuta con el mismo usuario (mismo `%LOCALAPPDATA%` y PATH), elevado y sin
    ventana: no puede pedir nada por pantalla. Uno a la vez.
  - **Riesgo**: cualquier programa que se ejecute con este usuario podría escribir un script en
    esas carpetas y lanzar la tarea para conseguir administrador sin aviso.
  - Desinstalar (como administrador, por ejemplo con un último trabajo):
    `Unregister-ScheduledTask -TaskPath '\Claude\' -TaskName 'AdminRunner' -Confirm:$false` y
    borrar `C:\ProgramData\ClaudeAdmin`.
- **Comprobado**: 2026-12-18 (desde ReWALL). Instalada con un único aviso de UAC. Un script de
  `jobs\` se ejecutó como administrador sin aviso; uno de fuera se rechazó, y el ejecutor no se
  pudo modificar sin elevar.

## Entorno Windows: trampas

### Git Bash convierte `/c` en `C:/`
- **Cuándo**: al pasar argumentos que empiezan por `/` a programas de Windows desde Git Bash,
  por ejemplo `cmd /c …`.
- **Cómo**: ejecutar ese comando desde PowerShell, o anteponer `MSYS_NO_PATHCONV=1`.
- **Comprobado**: 2026-12-18. Registrar el MCP desde Bash guardó `cmd C:/ npx …` y no
  arrancaba.

### PowerShell 5.1: `$ErrorActionPreference = 'Stop'` y el stderr de programas nativos
- **Ojo**: con `Stop`, cualquier línea que un programa nativo escriba en stderr (`java
  -version`, `sdkmanager`) se vuelve un error fatal si se redirige con `2>&1`. En los scripts
  de instalación se usa `Continue` y se comprueban los resultados a mano.
- **Comprobado**: 2026-12-18.

### PowerShell convierte `$null` en `""` al llamar a funciones nativas (P/Invoke)
- **Ojo**: si una API de Windows espera `NULL` en un parámetro de texto, se declara como
  `IntPtr` y se pasa `[IntPtr]::Zero`. Con `string` y `$null`, la API recibe `""` y falla
  (`FwpmEngineOpen0` devolvía `0x32`).
- **Comprobado**: 2026-12-18.

### Error de red 10013 ("acceso a un socket no permitido")
- **Síntoma**: unos programas tienen red (`curl`, `node`, `winget`) y otros recién instalados
  no (`java`, `rustup`, el instalador de Visual Studio).
- **Causa en este equipo**: filtros persistentes del Windows Filtering Platform (WFP) que
  dejaron cortafuegos de lista blanca (**amwall** y simplewall) incluso después de
  desinstalarlos.
- **Diagnóstico** (PowerShell como administrador):
  ```powershell
  netsh wfp show netevents file=netevents.xml   # qué filtro descartó cada conexión
  netsh wfp show filters   file=filters.xml     # filtros con su proveedor y su clave
  netsh wfp show state     file=state.xml       # proveedores, subcapas, capas de descarte
  ```
  Los XML traen basura al final: hay que recortarlos tras la etiqueta de cierre de la raíz
  antes de analizarlos.
- **Solución aplicada**: borrar los filtros por clave con `FwpmFilterDeleteByKey0`, y después
  la subcapa y el proveedor. Hay que incluir los filtros sin `providerKey` que están en la
  subcapa del cortafuegos y los de las capas `*_DISCARD`, que solo aparecen en `show state`.
- **Copia de seguridad** del estado original: `%LOCALAPPDATA%\wfp-backup-2026-12-18\`.
- **Comprobado**: 2026-12-18.

## Rust

### Instalación del toolchain (válida para cualquier proyecto Rust de este PC)
- **Cómo**:
  - Compilador C++ de MSVC: `winget install Microsoft.VisualStudio.2022.BuildTools` con la
    carga de trabajo `Microsoft.VisualStudio.Workload.VCTools` y `--includeRecommended`.
  - `rustup-init.exe -y --default-toolchain stable --profile default`, desde
    `static.rust-lang.org`.
  - `rustup component add rust-analyzer rust-src`
  - `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`
  - `cargo install cargo-ndk --locked`
- **Ojo**:
  - Rust en Windows necesita el enlazador de MSVC (`link.exe`) aunque se compile para
    Android, porque los build scripts y las macros se compilan para el PC.
  - Con la edición 2024 (la que pone `cargo new`), exportar una función C se escribe
    `#[unsafe(no_mangle)]`; `#[no_mangle]` a secas ya no compila.
- **Comprobado**: 2026-12-18. Rust 1.100.1, MSVC 14.44 y cargo-ndk 4.1.2.

### Compilar una librería Rust para Android
- **Cómo** (con `ANDROID_NDK_HOME` definido; el crate necesita
  `crate-type = ["cdylib"]` en `[lib]`):
  ```bash
  cargo ndk -t x86_64 -t arm64-v8a -o jniLibs build --release
  # comprobar arquitectura y símbolos exportados:
  "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64/bin/llvm-readelf.exe" -h jniLibs/arm64-v8a/lib<x>.so
  ```
- **Comprobado**: 2026-12-18 (crate de prueba: dos `.so` ELF64, AArch64 y x86-64).

## Android

### SDK sin Android Studio
- **Dónde**: `%LOCALAPPDATA%\Android\Sdk` (`ANDROID_HOME`). JDK 21 portable de Microsoft en
  `%LOCALAPPDATA%\Programs\Java\jdk-21.*` (`JAVA_HOME`).
- **Ojo**: **cmdline-tools 23.0 y 24.0** convierten `sdkmanager` en un envoltorio del nuevo
  "Android CLI" (`android.exe`), que descarga otro binario la primera vez. Usamos
  **cmdline-tools 22.0**, la última con el `sdkmanager` clásico en Java.
- **Cómo**:
  ```powershell
  sdkmanager --list
  sdkmanager --install "platform-tools" "emulator" "platforms;android-NN" "build-tools;X" "ndk;X" "system-images;android-NN;google_apis;x86_64"
  avdmanager create avd -n ProDOCS_APINN -k "system-images;android-NN;google_apis;x86_64" -d pixel_8
  ```
- **Ojo**:
  - Para aceptar licencias o confirmar, las respuestas `y` se pasan **desde un archivo con
    `cmd`** (`cmd /c "sdkmanager.bat --licenses < yes.txt"`). Canalizarlas desde PowerShell
    a un `.bat` no llega a su entrada.
  - Dentro de `cmd`, los nombres de paquete van **entre comillas**, porque el `;` separa
    argumentos.
  - El error de `avdmanager` "Could not load devices from …devices.xml" es inofensivo: el AVD
    se crea igual. Se comprueba en `%USERPROFILE%\.android\avd\<nombre>.avd\config.ini`.
  - `emulator -accel-check` dice "hypervisor driver is not installed" hasta reiniciar tras
    activar WHPX.
- **Comprobado**: 2026-12-18. Instalados la plataforma 37.2, build-tools 37.0.0, el NDK
  30.0.16248370, la imagen `android-37.0;google_apis;x86_64` y el AVD `ProDOCS_API37`. El
  2026-12-26 se añadieron la imagen `android-36;google_apis;x86_64` y el AVD `ProDOCS_API36`.

### Emulador y adb
- **Requisito**: la "Plataforma del hipervisor de Windows" (WHPX) activada. Se comprueba con
  `emulator -accel-check`, que debe decir "WHPX … is installed and usable".
- **Cómo**: `tests\android\run-on-emulator.ps1` hace todo (arrancar, esperar, instalar, lanzar
  en frío, capturar, guardar logcat y buscar fallos):
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\run-on-emulator.ps1 `
      -Apk <app.apk> -ExpectLog '<texto>' -ExpectColor RRGGBB
  ```
  A mano: `emulator -avd ProDOCS_API37 -no-snapshot-save`, `adb wait-for-device`,
  `adb shell getprop sys.boot_completed`, `adb install -r`, `adb shell am start -W -n …`.
- **Ojo**:
  - Un programa que se deja abierto (el emulador) y que hereda las tuberías del guion hace que
    el comando no termine nunca para quien lo llamó, aunque el guion ya haya acabado. Por eso
    el guion lo arranca dentro de `cmd` y sin `-RedirectStandard*` en `Start-Process`.
  - En PowerShell 5.1, `adb exec-out screencap -p > x.png` corrompe el PNG: usar
    `screencap -p /sdcard/x.png` y `adb pull`. En Git Bash la redirección sí funciona.
  - Instalar encima con la app en primer plano hace que el siguiente `am start` no sea en frío
    (`LaunchState: UNKNOWN` o `WARM`, `TotalTime: 0`). Antes de instalar hay que ir a Inicio y
    hacer `am force-stop`, y comprobar que sale `LaunchState: COLD`.
- **Comprobado**: 2026-12-25. Arranca en unos 20-60 s; 8 de 8 arranques en frío.

### Probar en el móvil
- **Cómo**: el móvil con "Depuración por USB", conectado y desbloqueado. El mismo guion con
  `-Device`, y el ciclo de vida de `prototypes/hola-android/test-lifecycle.ps1 -Device`.
- **Ojo**:
  - El móvil del usuario (nubia, Android 16, `arm64-v8a`) trae el log silenciado
    (`log.tag=S`): no sale nada de las apps nativas. Se activan solo las etiquetas necesarias
    con `adb shell setprop log.tag.<etiqueta> VERBOSE` y se restauran (lo hacen los guiones).
    La etiqueta propia de una app se pasa con `-LogTag`.
  - Es un móvil personal: no borrar su logcat, guardar solo las líneas de la app y capturar
    solo con la app en primer plano.
  - No apagar la pantalla desde una prueba: se bloquea y no se puede seguir.
  - Una captura puede recoger una notificación que salga encima de la app: recortar y guardar
    solo la parte que se quiere comprobar.
  - Los guiones de `tests/android` piden las coordenadas de la pantalla. En el nubia
    (1116 × 2480, densidad 480), para `view-xlsx.ps1`, `pick-file.ps1`, `view-files.ps1` y
    `edit-save.ps1`: `-Button 558,1688 -Tab 496,2347 -Search 558,356 -Line 300,548
    -Done 951,181 -Save 951,181 -Delete 198,1571 -Keys "335,2173 608,1872 223,2173"` (cada
    guion, solo las suyas). `open-with.ps1` no pide ninguna.
    Para `edit-xlsx.ps1`: `-CellOne 962,812 -CellTwo 962,980 -Done 953,183 -Save 951,181
    -Total 610,979`.
  - Con archivos en «Recientes», «Abrir archivo» está abajo y `-Button` es otro: `558,2300`
    en el nubia y `540,2231` en `ProDOCS_API37`. La lista se llena antes con `open-with.ps1`.
    Vale también para `edit-save.ps1`, que usa el botón en su último paso.
  - Lanzarlos con `powershell -NonInteractive`: si falta un parámetro fallan al momento; sin
    él, PowerShell se queda preguntándolo sin decir nada hasta que vence el tope.
  - En `ProDOCS_API37` (1080 × 2400): `view-xlsx.ps1` `-Button 540,1610 -Tab 378,2230
    -Search 500,357` (con «Recientes», `-Button` es el de abajo);
    `edit-xlsx.ps1` `-CellOne 840,756 -CellTwo 840,903 -Done 940,205 -Save 910,205
    -Total 640,903`; `view-files.ps1` `-Search 500,330`; `view-csv.ps1`
    `-Search 500,357 -Cell 250,683`; `edit-csv.ps1` `-CellHours 692,683 -CellShift 535,756
    -CellNote 900,830 -CellShort 692,903 -CellStock 398,756 -Done 940,205 -Save 910,205`;
    `view-zip.ps1` `-Search 500,357 -Row 400,583 -Step 168`.
  - Pasan uno detrás de otro, nunca a la vez: todos usan la pantalla y la misma carpeta del
    móvil, y la borran al acabar.
- **Comprobado**: 2026-12-25 (los cinco guiones).

### Medir arranque, memoria y fluidez
- **Cómo**: arranque en frío, `adb shell am start -W`; memoria, `adb shell dumpsys meminfo
  app.prodocs`; fotogramas, ver abajo. Para Excel, `tests\android\view-xlsx.ps1`.
- **Ojo**:
  - `dumpsys gfxinfo` no ve lo que pinta una app nativa. Los fotogramas salen de
    `dumpsys SurfaceFlinger --timestats -clear -enable`, `-dump` y `-disable`: en la capa de la
    app, el histograma `present2present` (8 ms = 120 Hz sin saltos). No fiarse de `averageFPS`: cuenta también las pausas entre gestos.
- **Comprobado**: 2026-12-25.

### Ver en qué se va la CPU (perfil en el móvil, sin root)
- **Cómo**: temporalmente, `<profileable android:shell="true" />` dentro de `<application>` y
  compilar con `CARGO_PROFILE_RELEASE_STRIP=false` (nada de esto se guarda). Instalar y, con la
  app abierta y mientras se hacen los gestos:
  ```bash
  adb shell simpleperf record --app app.prodocs -g -f 1000 --duration 12 -o /data/local/tmp/p.data
  adb shell "simpleperf report -i /data/local/tmp/p.data --children --sort symbol | head -130"
  ```
- **Ojo**: al acabar, borrar `p.data` e instalar otra vez la app normal.
- **Comprobado**: 2026-12-26 (nubia).

### Ver el icono en el lanzador del emulador
- **Cuándo**: al cambiar el icono (`crates/prodocs-app/res/`). Además, `aapt2 dump badging <apk>`
  debe nombrarlo.
- **Cómo** (Git Bash, con `export MSYS_NO_PATHCONV=1` y siempre `adb -s emulator-5554`):
  - Cajón de apps: `adb shell am start -a android.intent.action.ALL_APPS` (el gesto de deslizar
    con `input swipe` no lo abre).
  - Ponerlo en inicio: `adb shell input draganddrop <desde> <hasta> 2500`.
  - Forma e iconos temáticos, como root (`adb root`, luego `adb unroot`), con
    `G=content://com.google.android.apps.nexuslauncher.grid_control`:
    `content update --uri $G/shape --bind shape_key:s:square` (o `circle`) y
    `content update --uri $G/icon_themed --bind boolean_value:b:true`; después
    `am force-stop com.google.android.apps.nexuslauncher`. Se ven en la pantalla de inicio. Al
    acabar, dejarlo como estaba.
  - Pantalla de arranque: poner a 10 las tres `settings put global *_animation_scale` /
    `animator_duration_scale`, y `adb shell "input tap <icono>; sleep 0.7; screencap -p …"`.
    Después, a 1.
- **Comprobado**: 2026-12-26 (`ProDOCS_API37`).

### Empaquetar un APK sin Gradle
- **Cómo**: `tools\build-apk.ps1 -CrateDir <carpeta> [-Abi x86_64,arm64-v8a]`. La carpeta lleva
  `Cargo.toml` (`cdylib`) y `AndroidManifest.xml` (sin `versionCode` ni `versionName`: salen de
  `Cargo.toml`). Usa `cargo ndk`, `aapt2 link`, `jar --no-compress`, `zipalign -P 16` y
  `apksigner`: firma con la clave propia (`%USERPROFILE%\.prodocs\`) si existe y, si no, con la
  de depuración (`~\.android\debug.keystore`, que crea si falta). Si la carpeta tiene `java\`,
  además compila esas clases (`javac` y `d8`) y mete el `classes.dex`; el manifiesto necesita
  entonces `android:hasCode="true"`.
- **Firma distinta**: si lo instalado va firmado con otra clave, `adb install -r` falla con
  `INSTALL_FAILED_UPDATE_INCOMPATIBLE`: hay que desinstalar antes.
- **Por qué así** (2026-12-25): `cargo-apk` no publica desde 2023 y `xbuild`, desde 2022;
  `cargo-apk2` está activo pero es de un solo autor; Gradle obliga a escribir configuración en
  Kotlin o Groovy. `cargo-ndk` se mantiene y ya estaba instalado, y el resto son herramientas
  oficiales: el manifiesto queda bajo control (lo necesitará «Abrir con»).
- **Ojo**:
  - `cargo ndk` busca el `Cargo.toml` en la carpeta actual aunque se le pase `--manifest-path`.
  - Con `powershell -File`, una lista como `x86_64,arm64-v8a` llega como un solo texto.
  - El `.so` va sin comprimir y con `android:extractNativeLibs="false"`; el NDK r30 ya alinea
    los segmentos a 16 KB.
- **Comprobado**: 2026-12-25. `hola-android` (725 KB, `x86_64`) en el emulador y `arm64-v8a` en
  el móvil.

### Publicar una versión
- **Cuándo**: tras fusionar en `main` un cambio de la app (regla en `CLAUDE.md`).
- **Cómo**: subir `version` en el `Cargo.toml` de la raíz (parche para un arreglo, menor para una
  función), `cargo update --workspace` (pone al día `Cargo.lock`), escribir el apartado
  `## X.Y.Z` en `crates/prodocs-app/novedades.md` (un test lo exige), commit y push en `main`, y:
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File tools\publish-release.ps1
  ```
  Exige `main` limpio y subido, compila el APK de `arm64-v8a`, comprueba firma, versión y rutas,
  crea la etiqueta y la *release* `vX.Y.Z` con `ProDOCS.apk` y `THIRD_PARTY_NOTICES.md`, y
  comprueba que lo que se descarga sin iniciar sesión es lo compilado. El texto de la *release*
  sale de `tools\release-notes.md`, y lo que cambia, del apartado de la versión en `novedades.md`
  (`tools\news.ps1`), el mismo que la app enseña tras actualizarse: se escribe para quien la usa y
  sin decir con qué está hecha.
- **La clave de firma** está en `%USERPROFILE%\.prodocs\` (`release.keystore` y
  `release.password`), **nunca en el repositorio**. Si se pierde, no habrá más actualizaciones:
  hay que tener una copia fuera del PC. No se crea otra: su huella está en
  `publish-release.ps1`, que se niega a publicar con una distinta. En otro PC se copia la carpeta.
- **Ojo**: el APK solo lleva `arm64-v8a`; el emulador `x86_64` de Android 37 lo ejecuta igual,
  pero traduciéndolo: el primer dibujo tarda unos 2,5 s más y los guiones de `tests/android`, que
  tocan enseguida, fallan con él. Para comprobar lo publicado, hacerlo a mano con esperas largas
  (los guiones, con el APK `x86_64`).
- **Comprobado**: 2026-12-26.

### Que el APK no lleve rutas del PC
- **Qué pasaba**: la librería llevaba ~400 rutas como `C:\Users\<usuario>\.cargo\…`, de los
  mensajes de `panic` de las crates, de la biblioteca estándar (con `rust-src` instalado) y del
  código que genera Slint. `strip = true` no las quita: están en los datos, no en los símbolos.
- **Cómo**: `tools\build-apk.ps1` compila con `--remap-path-prefix` para la carpeta del
  usuario, `.cargo`, `.rustup` y el proyecto (en `CARGO_ENCODED_RUSTFLAGS`), y después
  `tools\check-apk-paths.ps1` abre el APK y busca el nombre de usuario y la carpeta del
  proyecto en cada archivo, en UTF-8 y UTF-16. Si aparecen, borra el APK y falla.
- **Ojo**: un `cargo ndk build` a mano no lleva esas opciones: lo que se publica sale siempre
  del guion.
- **Comprobado**: 2026-12-26.

### Avisos de terceros (`THIRD_PARTY_NOTICES.md`)
- **Cuándo**: al cambiar las dependencias o la versión de Rust (el test
  `cada_crate_del_apk_sale_en_los_avisos_de_terceros` falla si falta una crate).
- **Cómo**: `powershell -NoProfile -ExecutionPolicy Bypass -File tools\third-party-notices.ps1`.
  Necesita `cargo install cargo-about --locked --features cli` y el componente `rust-src`. El
  texto fijo está en `tools\notices\notices.md`. Al cambiar la versión de `skia-bindings`
  descarga solo las licencias de la Skia que toca (con `-Fetch`, siempre).
- **Ojo**:
  - `cargo about` no lista las crates de Slint en los textos (no traen archivo de licencia): la
    suya se copia de la crate `slint`.
  - Qué bibliotecas lleva Skia dentro se ve con `llvm-ar t libskia.a` (en
    `target\aarch64-linux-android\release\build\skia-bindings\…\out\skia\`). Si al actualizar
    aparece otra (HarfBuzz, ICU, libwebp…), añadirla en el guion y en `notices.md`.
- **Comprobado**: 2026-12-26.

### NativeActivity en Rust (crate `android-activity`)
- **Cómo**: `android-activity` 0.6 con la característica `native-activity`, un
  `#[unsafe(no_mangle)] fn android_main(app: AndroidApp)` y el meta-data
  `android.app.lib_name`. Ejemplo en `prototypes/hola-android/` (rama `proto/hola-android`).
- **Ojo**:
  - `android_main` se vuelve a llamar en el mismo proceso si Android recrea la actividad (por
    ejemplo, al cambiar el tamaño de la letra).
  - Hay que consumir los eventos de entrada aunque no se usen, o sale un ANR.
  - `cargo clippy` en el PC no ve el código con `cfg(target_os = "android")`: pasar también
    `cargo ndk -t x86_64 -P 26 clippy --all-targets -- -D warnings`.
  - Un `panic` sale en logcat como `RustStdoutStderr` y en el *tombstone* (`Abort message`).
- **Comprobado**: 2026-12-25. Inicio, giro, pantalla apagada, modo oscuro, toques, Atrás y
  actividad recreada; 0 ticks de CPU en reposo.

### Recibir el resultado de otra pantalla (selector de archivos, permisos…)
- **Cuándo**: hace falta `startActivityForResult` o `onNewIntent` en una `NativeActivity`.
- **Lo que no se puede**: sin una clase Java no hay forma. El resultado solo llega sobrescribiendo
  `onActivityResult` de `Activity` o de `Fragment`; en `android.jar` (API 37) la única interfaz
  parecida, `PreferenceManager.OnActivityResultListener`, se registra con una API oculta.
- **Probado con un prototipo** (2026-12-25, emulador API 37):
  - Subclase de `NativeActivity` en el manifiesto, cuyo `onActivityResult` solo hace
    `setIntent(data)`; Rust lee `getIntent()` en `Resume`. Funciona, **también si Android mata el
    proceso con el selector abierto** (`adb shell am kill <paquete>`).
  - `Fragment` cargado con `InMemoryDexClassLoader` (lo que hacen las librerías de selector):
    funciona en el caso normal, pero al matar el proceso la app se cierra con
    `ClassNotFoundException`.
  - `robius-file-picker` 0.3.1 además toma la actividad de `ndk-context`, donde
    `android-activity` 0.6 guarda la `Application`.
- **Cómo quedó** (selector de archivos, con la subclase):
  - `java/app/prodocs/MainActivity.java` hace `setIntent(data.setAction(ACTION_OPEN_DOCUMENT))`;
    la acción distingue lo elegido de lo que llega con «Abrir con».
  - Rust escucha `MainEvent::Resume` (`slint::android::init_with_event_listener`), lee el
    *intent* y lo cambia por uno vacío para no abrirlo dos veces. `onActivityResult` llega
    siempre antes: `android-activity` no deja seguir al hilo de Java hasta que la app procesa
    cada cambio de estado.
  - El selector se abre con `startActivityForResult` en el hilo de Java
    (`run_on_java_main_thread`), limpiando la excepción si falla.
  - Si Android mata el proceso, la app vuelve recién arrancada: la pantalla necesita el foco
    desde el principio (`forward-focus`) o Atrás no llega y se cierra.
  - Probarlo: `tests\android\pick-file.ps1 -Serial <serie> -Button x,y`.
- **Ojo al probar el selector**:
  - «Recientes» no lista lo que Android no reconoce (un `.bin`): se llega desde «Descargas».
  - `am force-stop` de la app deja el selector abierto en su tarea, y el siguiente `am start` lo
    trae delante: arrancar con `am start --activity-clear-task`.
- **Comprobado**: 2026-12-25 (emulador API 37).

### «Abrir con» desde Rust (JNI)
- **Cómo**: `crates/prodocs-app/src/android.rs`. `intent-filter` de `VIEW` para `content://` y
  `*/*`; `getIntent().getDataString()`, nombre con `ContentResolver.query`
  (`_display_name`) y bytes con `openFileDescriptor(uri, "r").detachFd()` como `File`.
- **Ojo**:
  - Se usa la `jni` 0.22 (la de Slint). El puntero de la actividad de `android-activity` se
    convierte con `env.as_cast_raw`; `run_on_java_main_thread` ejecuta en el hilo de Java.
  - Una excepción de Java queda pendiente: hay que limpiarla (`exception_clear`) antes de seguir.
  - `android_main` se llama una vez por actividad, también con dos vivas a la vez; Slint manda
    los avisos de Java (teclado, barras) a la última creada: se cierra la anterior.
  - Probarlo sin otra app: `tests\android\open-with.ps1 -Serial <serie>`.
  - `am start`: `-f` **sustituye** los indicadores y borra `--grant-read-uri-permission`; y no
    deja conceder permiso sobre una dirección que no existe.
  - PowerShell 5.1 se come las comillas internas de un argumento para `adb shell`: escaparlas
    como `\`"`. Un guion de prueba debe contar lo que ha comprobado y fallar si no es todo.

### Guardar en el archivo que entrega otra app
- **Cómo**: `crates/prodocs-app/src/android.rs`. Saber si deja:
  `checkCallingOrSelfUriPermission(uri, 2 /* FLAG_GRANT_WRITE_URI_PERMISSION */) == 0`. Escribir:
  `openFileDescriptor(uri, "wt")`, `getFd()` (no `detachFd`), copiar el descriptor, escribir,
  `set_len`, `sync_data` y `close()` desde Java, que es como quien da el archivo se entera de que
  se ha terminado. Si falla, se reescribe lo que había (`prodocs_core::save`).
- **Ojo**:
  - El selector (`ACTION_OPEN_DOCUMENT`) da permiso de escritura **aunque el proveedor no deje
    escribir**; «Abrir con», según quien envía (con `am start`: añadir
    `--grant-write-uri-permission`).
  - **Proton Drive solo deja leer** (su código es público, `ProtonDriveApps/android-drive`,
    `OpenDocument.kt`: rechaza cualquier modo que no sea `r`), no declara
    `FLAG_SUPPORTS_WRITE` y no deja crear archivos: la copia va al móvil.
  - Lo que declara un documento (columna `flags`) no basta: en Android 17, «Documentos»
    (`com.android.providers.media.documents`) declara que no y deja escribir. Se comprueba
    abriéndolo en `rw`, que no lo vacía (`w` y `wt` sí).
  - La app anota en el registro el proveedor y lo que puede hacer («proveedor …: permiso de
    escritura sí, declara admitirla no, se puede escribir sí»), y la clase de la excepción de
    Java si algo falla, sin nombres ni rutas.
  - Probarlo: `tests\android\edit-save.ps1`; en `ProDOCS_API37`:
    `-Button 540,1610 -Line 300,525 -Done 940,205 -Save 910,205 -Delete 173,1442
    -Keys "325,2025 593,1715 218,2025"`.
  - La copia, a mano: `am start` con solo `--grant-read-uri-permission` sobre
    `content://media/external/file/<id>`, tocar una celda y «Guardar una copia».
  - `adb shell cat` en Windows convierte cada `\n` en `\r\n`: para comparar bytes, `adb pull`.
- **Comprobado**: 2026-12-25 (emulador API 37, sobre MediaStore y «Documentos»).

### Un archivo en la nube que no llega
- **Síntoma**: se queda en «Abriendo el archivo…» y, minutos después, `FileNotFoundException`. Es
  `openFileDescriptor`, que espera a que el proveedor lo descargue.
- **Cómo mirarlo** sin abrir nada: `adb shell top -H -b -n 1 -p <pid>` de la app (0 % = está
  esperando, no calculando) y de la app que guarda el archivo (si trabaja, lo está intentando).
- **Probarlo** sin ella: un registro de MediaStore con nombre y sin archivo, `adb shell content
  insert --uri content://media/external/downloads --bind _display_name:s:fantasma.txt --bind
  relative_path:s:Download/`, y abrirlo con `am start -a android.intent.action.VIEW -d
  content://media/external/downloads/<id> --grant-read-uri-permission`.
- **Comprobado**: 2026-12-26 (emulador API 37).

### Probar la actualización
- **Cómo**: en el emulador, con una versión menor compilada sin guardarla: bajar `version` en el
  `Cargo.toml` de la raíz, `build-apk.ps1 -Fast -Abi arm64-v8a -Out <fuera del repo>` y
  `git checkout -- Cargo.toml Cargo.lock`. Instalarla (`adb uninstall` antes: es anterior) y
  abrirla: sale el botón «Actualizar» y **no pasa nada más**, ni al salir ni al volver. Al tocarlo
  (`ProDOCS_API36` y `37`: `input tap 773 205`) se instala la publicada.
  - Sin confirmación: `adb shell appops set app.prodocs REQUEST_INSTALL_PACKAGES allow`. Con
    confirmación, sin esa orden.
  - Volver a empezar: `adb shell pm clear app.prodocs`.
  - Sin red: `adb shell cmd connectivity airplane-mode enable`.
  - Las novedades salen al instalar encima (`install -r`) un APK de versión mayor.
  - **Capturar la barra**: la descarga dura unos 4 s. Todo en una sola orden en el aparato
    (`am start …; sleep 2; input tap 773 205;` y un bucle de `screencap -p` sin esperas hasta que
    cambie el `pidof app.prodocs`). El freno de red del emulador no sirve: con wifi no actúa y con
    datos móviles casi no pasa nada.
- **Ojo** (visto en Android 16 y 17):
  - **La reapertura se prueba en Android 16** (`ProDOCS_API36`): Android 17 relanza él mismo
    cualquier app actualizada a la vista (`PackageUpdateActivity`) y parece que funciona lo que en
    el móvil no. En el 16 el registro dice «Background activity launch blocked».
  - `appops set app.prodocs SYSTEM_ALERT_WINDOW allow` no vale para probar: al actualizarse vuelve
    a `default` porque la app no declara ese permiso.
  - En Git Bash, las órdenes con rutas `/sdcard/…` necesitan `MSYS_NO_PATHCONV=1`.
  - Al dar el permiso en Ajustes, Android sigue solo con «¿Actualizar?»: un «atrás» de más la
    cancela y la versión queda rechazada.
  - El `PendingIntent` del instalador necesita, desde Android 14,
    `setPendingIntentCreatorBackgroundActivityStartMode`: sin él, sale «BAL blocked».
  - Con un «Abrir con», la actividad anterior se detiene **después** de que la nueva esté a la
    vista: ningún aviso de una que ya no manda puede contar (`prodocs_core::update::Front`).
- **Comprobado**: 2026-12-26 (emuladores API 36 y 37).

### Permiso para ver todo el teléfono, y probarlo
- **Cómo** (`src/android/storage.rs`, sin Java): Android 11 o posterior,
  `Environment.isExternalStorageManager()` y los ajustes con
  `ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` + `package:`; 8 a 10, `requestPermissions` y
  `android:requestLegacyExternalStorage="true"`. No hace falta la respuesta: al volver llega
  `Resume` y se mira otra vez.
- **Desde `adb`**, para dar y quitar el permiso:
  ```bash
  adb shell appops set --uid app.prodocs MANAGE_EXTERNAL_STORAGE allow   # y "default" (11+)
  adb shell pm grant app.prodocs android.permission.READ_EXTERNAL_STORAGE # y "revoke" (8 a 10)
  ```
- **Probarlo**: `tests\android\view-phone-search.ps1`; en `ProDOCS_API37`:
  `-Search 500,357 -Clear 970,357 -Offer 540,498 -Continue 803,1423 -Row 540,640
  -Line 300,525 -Done 940,205 -Save 910,205`, y `-RealDir` con archivos reales.
- **Ojo**:
  - `adb shell pm clear` hace que al abrir salgan las novedades (la app estaba actualizada y ya
    no sabe cuáles vio): Atrás las cierra.
  - En el emulador, `input text` pasa por la corrección del teclado físico y cambia palabras
    («-notas» quedó en « not as»). Con el teclado en pantalla no pasa. En los guiones, buscar
    por números (`prodocs-prueba-07`).
  - En Android 8 a 10, `pm grant` después de «no volver a preguntar» deja `appops` en `ignore`:
    el permiso figura concedido y el recorrido da **0 archivos**. No es la app: conceder desde
    el aviso o los ajustes, o antes `pm reset-permissions` (solo en un emulador).
  - `pm grant`/`appops` sin `-s` fallan si hay dos emuladores abiertos.
- **Android 10**: imagen `system-images;android-29;google_apis;x86_64`, con `sdkmanager` y
  `avdmanager`; arrancarla con `-port 5556`. Se borra al acabar (ocupa varios GB).
- **Comprobado**: 2026-12-26 (API 37 con el guion; API 29 a mano: aviso, negar dos veces,
  ajustes, abrir, editar y guardar).

## Slint en Android

### La app: compilar, comprobar y empaquetar
- **Cómo** (Git Bash, en la raíz):
  ```bash
  cargo test --workspace
  cargo clippy --workspace --all-targets -- -D warnings
  export ANDROID_JAR="$(cygpath -w "$ANDROID_HOME/platforms/android-37.2/android.jar")"
  cargo ndk -t x86_64 -P 26 clippy --all-targets -- -D warnings
  ```
  El APK: `tools\build-apk.ps1 -CrateDir crates\prodocs-app -Abi x86_64,arm64-v8a` (unos 4 min
  en limpio y ~40 s por arquitectura tras un cambio; ~13 MB por arquitectura).
- **Para probar mientras se desarrolla**: añadir `-Fast` (perfil `dev-apk`, sin LTO, solo
  `arm64-v8a`): **4 s tras un cambio** (76 s la primera vez). Después
  `adb install -r ...\prodocs-fast.apk` (con `-Out`, para no pisar el de release). Lo que se
  fusiona, se mide y se publica se compila sin `-Fast`.
- **Descartado** (2026-12-25): Cranelift (solo *nightly*, sin soporte documentado para Android)
  y el enlazador Wild (solo Linux).
- **Ojo**:
  - Slint compila un ayudante Java con la crate `android-build`, que no entiende
    `android-37.2`: sin `ANDROID_JAR` falla con "No Android platforms found". El guion de
    empaquetado ya la fija.
  - Los binarios de Skia se descargan de GitHub la primera vez que se compila para Android.
  - `[lib]` solo `cdylib`: con `rlib` además no se hace LTO. Los tests de interfaz van dentro
    del crate (`src/ui_tests.rs`).
- **Comprobado**: 2026-12-25, con Slint 1.19.1.

### Tests de interfaz sin pantalla
- **Cómo**: dev-dependency `i-slint-backend-testing` (misma versión exacta que `slint`),
  `init_no_event_loop()` en cada test y `build.rs` con `with_debug_info(true)` fuera de
  release. Los elementos se buscan por su texto o su rol accesible (`ElementHandle`,
  `ElementQuery`), se tocan con `mock_single_click` y se miden con `size()` y
  `absolute_position()`.
- **Ojo**:
  - `init_no_event_loop()` falla la segunda vez en el mismo test: para «reabrir» la app, se crea
    otra ventana sin volver a llamarlo (`ui_tests/update.rs`).
  - `dispatch_event_with_result` dice si la interfaz ha usado una tecla.
  - Para simular barras del sistema y teclado, la ventana expone `inset-top`, `inset-bottom`…
    como propiedades propias (las de Slint son de solo lectura).
  - Slint no calcula lo que nadie mira: para contar llamadas (un *callback* espía), antes hay
    que leer los elementos.
  - La repetición de `placed` no queda seguida si hay dos elementos en el mismo sitio: ordenar
    por posición **y** texto antes de quitar repetidos.
  - Un gesto en una ventana redimensionada va al centro de esa ventana (`ui.window().size()`),
    no al de la pantalla de siempre: si cae fuera, no pasa nada y el test engaña.
- **Comprobado**: 2026-12-25.

### Atrás, teclado y barras del sistema
- **Atrás** llega como `Key.Back` a un `FocusScope` que envuelva la pantalla. Si no lo usa,
  Slint cierra la actividad.
  - **Ojo**: en el móvil, una sola pulsación por tecla (botones de navegación o `adb shell input
    keyevent KEYCODE_BACK`) **llega dos veces** (tecla nativa y `OnBackInvokedCallback`):
    pulsada, pulsada, soltada, soltada. Hay que aceptar las cuatro y retroceder una sola vez
    (contador `back-held` en `ui/main.slint`); si no, la segunda cierra la app. Los tests del
    PC no lo ven: hay que mandar esa secuencia a mano.
  - Para ver qué llega: `debug()` en el `.slint` sale en logcat como `RustStdoutStderr`.
- **Teclado**: para una búsqueda, `input-type: InputType.search` y
  `input-method-hints: { capitalization: CapitalizationMode.none, auto-correct: false,
  auto-complete: false }`, para que cada letra llegue al momento. La altura tapada está en
  `virtual-keyboard-size.height`.
- **Barras**: `safe-area-insets` de `Window`. El color de `Window.background` decide si los
  iconos de la barra de estado salen claros u oscuros.
- **Tema**: `Palette.color-scheme` sigue al sistema. El color del arranque lo pone el tema de
  `res/values` y `res/values-night`.
- **Comprobado**: 2026-12-25.

### Rejilla grande que solo dibuja lo visible
- **Cómo**: `ui/book.slint`. Un `Flickable` con `content-width`/`content-height` del total,
  repetidores sobre el `count` que devuelve `prodocs_core::grid::visible_span` y cada hueco
  reutilizado con `first + Math.mod(slot - first, count)` (al avanzar una fila solo cambia una).
  Las cabeceras van fuera del `Flickable` y siguen a `content-x`/`content-y`.
- **Ojo**:
  - En Slint 1.19 son `content-x`, `content-width`… (`viewport-*` está obsoleto).
  - En un componente con propiedad `text`, `accessible-role: text` se refiere a ella: escribir
    `AccessibleRole.text`.
  - Tests: `PointerScrolled` más `mock_elapsed_time` desplaza. `ElementQuery` con
    `match_descendants` **repite** los elementos de la rejilla (7 veces aquí) y no lista los que
    quedan fuera de la vista: quitar repetidos y contar instancias de verdad con un *callback*
    espía.
- **Comprobado**: 2026-12-25 (10.000 × 30 en el móvil).

### Lista de millones de filas con letra de ancho fijo
- **Cuándo**: el visor de texto y hexadecimal (`ui/viewer.slint`, `src/viewer.rs`).
- **Cómo**: las filas son un `Model` de Slint escrito en Rust (`row_data` solo se pide para las que
  se dibujan) y las líneas partidas, en `prodocs-core`. Un `Flickable` vacío con el alto total
  recibe los gestos; las filas van **fuera**, en `(fila - primera) * alto + first-y`.
- **Ojo**:
  - Dentro del `Flickable`, con `y = fila * alto`, a partir de unos 16 millones de dp el `f32`
    avanza de 2 en 2 y las filas quedan desiguales. Fuera, la separación siempre es exacta.
  - `font-family: "monospace"` **no existe** para Slint en Android (busca por el nombre que lleva
    dentro la fuente): es «Droid Sans Mono» (`/system/fonts/DroidSansMono.ttf`).
  - El ancho en caracteres se mide con un `Text` oculto. El backend de tests usa las fuentes del
    PC, así que en los tests caben menos caracteres que en el móvil: no dar por hecho el ancho.
- **Comprobado**: 2026-12-25 (emulador; 53 MB de texto y 52 MB de binario).

### Hueco del teclado en una ventana nueva
- **Síntoma**: llega un archivo con el teclado puesto y la pantalla nueva deja en blanco el sitio
  del teclado.
- **Cómo**: pedir los márgenes otra vez en `MainEvent::GainedFocus`
  (`getWindow().getDecorView().requestApplyInsets()`, `android::refresh_insets`).
- **Comprobado**: 2026-12-25 (emulador; lo vigila `view-files.ps1`).

### Leer un `TextInput` al tocar un botón
- **Cuándo**: un botón usa lo que se acaba de teclear con el teclado de Android.
- **Cómo**: llamar antes a `input.clear-focus()` (ver `ui/editor.slint`). En Android, Slint
  guarda la composición del teclado aparte (`preedit`) y solo la mete en `text` al perder el
  foco (`items/text.rs`, 1.19.1).
- **Ojo**:
  - Es precaución: en `ProDOCS_API37` (Gboard) **no se ha reproducido** que falte nada sin esa
    línea.
  - `adb shell input text` manda teclas sueltas y no pasa por el teclado: para eso hay que
    tocar las teclas en pantalla (`x` 325,2025, `y` 593,1715, `z` 218,2025).
- **Comprobado**: 2026-12-25 (lo de Slint, leyendo su código; las teclas, en el emulador).

### Ampliar y reducir con dos dedos
- **Cuándo**: un pellizco sobre algo que se desplaza (`ui/book.slint`).
- **Cómo**: `ScaleRotateGestureHandler` como hermano **encima** del `Flickable` (los toques de un
  dedo pasan de largo hasta él). Las medidas siguen al 100 % en Rust y la vista las multiplica por
  `zoom`; los sitios guardados van sin escala y, al volver a uno, se recortan a la hoja. En Android
  los dedos llegan sueltos y el núcleo de Slint saca de ellos el gesto.
- **Ojo** (Slint 1.19.1):
  - `scale` **no** es cuánto se han abierto los dedos: acumula `scale *= 1 + delta` con `delta`
    sumando, así que abrirlos al doble en muchos pasos da unas 2,7 veces. Se reconstruye con
    `spread += self.scale / anterior - 1`.
  - Al apoyar el segundo dedo, el núcleo suelta el primero y el `Flickable` puede salir lanzado.
    Asignar el desplazamiento sobre sí mismo no lo para: `body.scroll-to(…,
    ScrollBehavior.instant)`.
  - El gesto se reconoce cuando la distancia cambia 8 dp.
  - Tests con toques de verdad: `WindowEvent::internal(InternalEvent::Touch { … })` con
    `i-slint-core` (misma versión exacta, solo de desarrollo). La característica `internal` de
    `i-slint-backend-testing` cambia la firma de `mock_elapsed_time` y rompe los demás tests.
  - En Android, `adb input` no pellizca y `sendevent` da `Permission denied` en el móvil (aunque
    `shell` esté en el grupo `input`). Sirve el `PinchZoom` de un guion de `monkey`, sin root:
    `tests\android\zoom.ps1 -Serial <serie>`.
- **Comprobado**: 2026-12-25 (tests; el nubia, con `monkey`).

### Tocar un punto de algo que además se pellizca
- **Cuándo**: un toque abre algo de algo que se desplaza (`ui/book.slint`, `ui/viewer.slint`).
- **Cómo**: `TapArea` (`ui/tap.slint`) dentro del `Flickable`, nunca `clicked`; sus coordenadas
  son las del contenido, y con `content-x`/`content-y` se sabe si el toque cae en lo
  inmovilizado. El toque se decide en `pointer-event` (`kind` `up`).
- **Ojo** (Slint 1.19.1, `input.rs`):
  - Al apoyar el segundo dedo, Slint **finge que se suelta el primero** y salta `clicked`. Esa
    suelta lleva el `touch-finger-id` del segundo: se compara con el del `down`.
  - Con dos dedos quietos (sin pellizco) no hay gesto, pero al levantar uno finge que el otro se
    apoya. Si el segundo llega antes de 100 ms, el `down` retrasado del primero llega **después**
    de la suelta fingida. Por eso `TapArea` recuerda que hubo dos dedos hasta que se levanta el
    último, y olvida el número del dedo al soltar (si no, la suelta fingida del gesto siguiente
    parece la suya).
  - Tras un pellizco, si un dedo se levanta antes que el otro, **finge que el que queda se apoya**:
    al levantarlo sería un toque. Se ignora el primer toque tras el gesto.
  - La suelta fingida no anula el toque que el `Flickable` retrasa 100 ms (lleva otro número de
    dedo): llega al `TouchArea` a mitad del pellizco y este pierde un paso. Por eso
    `enabled: !gesture.active`.
  - `mock_single_click` no ve nada de esto: los tests usan toques de verdad (ver arriba; las
    combinaciones de dos dedos, en `ui_tests/two_fingers.rs`).
  - En el emulador, `uinput` (como en `zoom.ps1`) sirve también para dos dedos quietos.
- **Comprobado**: 2026-12-26 (tests y emulador); el pellizco, el 2026-12-25 en el nubia.

### Buscar mientras se escribe
- **Cuándo**: algo tiene que reaccionar al texto de una caja.
- **Cómo**: un `changed` sobre la propiedad unida a la caja (`changed sheet-query => { … }`),
  que salta con teclas, teclado de Android, botón de borrar o código. La posición de un
  `Flickable` se guarda y se repone desde fuera uniéndola a una propiedad global
  (`content-y <=> SheetData.offset-y`).
- **Ojo** (Slint 1.19.1):
  - **No usar `edited`**: al borrar lo último que queda con el teclado de Android no se llama
    (visto en `items/text.rs` de Slint).
  - **Tras `clear-focus()` no llega ninguna tecla, tampoco Atrás**, y el sistema cierra la app:
    al pulsar «buscar» en el teclado hay que dar el foco a un `FocusScope`.
  - Los callbacks `pure` se recuerdan: si cambia lo que devuelven, tienen que leer una
    propiedad que cambie (aquí, `row-map`, qué fila de la tabla es cada fila a la vista).
  - Tests: los `changed` corren con `mock_elapsed_time`. `set_accessible_value` cambia el texto
    sin pasar por las teclas.
- **Comprobado**: 2026-12-25 (tests y móvil).

### Manejar la app en el móvil desde `adb`
- **Cómo** (Git Bash, con `MSYS_NO_PATHCONV=1`): antes de cada acción, comprobar que
  `dumpsys activity activities` tiene `ResumedActivity` de `app.prodocs` (es un móvil
  personal); `adb shell input tap|swipe|text`; captura con `adb exec-out screencap -p > x.png`.
- **Ojo**: `input text` manda teclas sueltas y **no prueba el teclado de Android**. Para eso hay
  que tocar las teclas en pantalla (en el nubia, a 1116 × 2480: `z` 225,2173 y borrar
  1025,2173). Y **corta en los espacios**: un espacio se escribe `%s`.
- **Comprobado**: 2026-12-25.

### Escribir tildes en el móvil desde `adb`
- `adb shell input text` no admite «ñ» ni tildes: hay que tocar las teclas del teclado en
  pantalla (coordenadas sacadas de una captura).
- En Gboard la pulsación larga elige por defecto el número de la tecla: se mantiene pulsada,
  se captura el menú y se arrastra a la letra:
  ```bash
  adb shell input motionevent DOWN x y   # esperar ~1 s y capturar para ver el menú
  adb shell input motionevent MOVE x2 y2 && adb shell input motionevent UP x2 y2
  ```
- **Comprobado**: 2026-12-25 (nubia, Android 16, Gboard en español).

### Ver un PDF
- **Cuándo**: `prodocs-core/src/pdf.rs`, `pdf/layout.rs`, `pdf/letters.rs` y `pdf/text.rs`; en la
  app, `src/pdf.rs` y `ui/pdf.slint`.
- **Cómo**: `hayro` 0.10. `PdfFile::open` comparte los bytes del documento sin copiarlos; el
  `Renderer` toma prestado el archivo, así que vive en su propio hilo (con 8 MB de pila) y atiende
  los dibujos de uno en uno. Dónde va cada página y qué dibujar lo dice `Layout`, que se prueba en
  el PC. En los tests de la interfaz, `pdf::finish_renders(&ui)` espera a los dibujos.
- **Ojo**:
  - Un trozo ampliado se dibuja trasladando la página:
    `translate(-x, -y) * scale(s) * page.initial_transform(true)` con `render_into`.
  - Las letras (Foxit), las tablas CMap (Adobe) y los perfiles de color que `hayro` lleva dentro
    tienen licencias propias que `cargo about` no ve: las copia `third-party-notices.ps1`.
  - El grande para medir: `cargo run -p prodocs-tests --example pdf_fixtures -- grande <archivo>`.
  - En Android, `tests\android\view-pdf.ps1 -Serial <serie> -Lens x,y` (la lupa: `986,205` en
    `ProDOCS_API37`, `1008,182` en el nubia; pellizca con `pinch.ps1`, que usa `uinput`).
- **Buscar**: las letras salen de un `Device` propio de `hayro_interpret` sin dibujar nada
  (`draw_glyph_run`; `Glyph::as_unicode`; el avance, en milésimas, con `advance_width`; el sitio,
  `props.transform * glyph.transform()`, que con `page.initial_transform(true)` da puntos tal como
  se ve la página). `text.rs` las ordena en líneas, celdas, columnas y bloques. En la app el texto
  llega página a página por el mismo canal que los dibujos; lo dibujado para otra disposición se
  descarta con `generation`. En los tests, `pdf::finish_renders` espera también al texto.

### Texto con negrita y cursiva en Slint (`StyledText`)
- **Cuándo**: aspecto distinto dentro de un mismo párrafo (`src/doc.rs`, `ui/doc.slint`).
- **Cómo**: el elemento `StyledText` y `slint::StyledText::from_markdown`. No hay otra forma
  pública de construirlo: el aspecto son marcas (`**`, `*`) y todo lo demás va escapado con `\`
  (cada signo ASCII). Para comprobarlo en un test:
  `i_slint_core::styled_text::get_raw_text`.
- **Ojo** (Slint 1.19.1):
  - Solo admite de HTML `<u>` y `<font color>`; lo demás de Markdown que no conoce es un error.
  - Una marca pegada a un signo no se entiende (reglas de CommonMark): entre las dos va U+034F,
    que no se ve.
  - Los espacios de los extremos de una línea se pierden (y cuatro delante la hacen código): van
    como U+00A0. Un salto de línea es `\` al final; si la última línea queda vacía, se pone
    `<u></u>`, o la barra se ve.
  - U+E541 es el hueco de interpolación del lector: se quita del texto.
- **Comprobado**: 2026-12-26 (tests).

### Lista de piezas de distinta altura
- **Cuándo**: un documento de párrafos y tablas (`ui/doc.slint`).
- **Cómo**: `ListView` de `std-widgets` con un `for` sobre un `Model` escrito en Rust: solo crea
  lo que se ve. Para volver al mismo sitio tras buscar, dos listas: la entera se oculta con
  `visible: false` y la de los resultados sube al principio con cada búsqueda
  (`changed searches => { self.content-y = 0px; }`).
- **Ojo**:
  - `row` es una propiedad reservada (la de la rejilla): no sirve como nombre.
  - El `ListView` del estilo `material` reserva 12 px a la derecha y abajo para sus barras aunque
    se apaguen (`always-off`), y sin fijar `content-width` sale la horizontal: se hace la lista
    ese tanto más grande y se recorta. Los tests del PC no ven que se desplace de lado, pero sí
    las barras (`match_type_name("ScrollBar")`).
- **Comprobado**: 2026-12-26 (tests).

### Un Markdown con formato (`pulldown-cmark`)
- **Cuándo**: `prodocs-core/src/markdown.rs` (lector) y `src/doc.rs` (marcas de `StyledText`).
- **Cómo**: es un `Content::Rows` cuyo `View` lleva además la vista con formato
  (`take_formatted`): así se edita y se guarda como cualquier texto, y los `match` sobre `Content`
  no cambian. `pulldown-cmark` ya venía con Slint: no suma nada al APK ni a los avisos.
- **Ojo** (Slint 1.19.1):
  - El código va entre comillas invertidas **sin escapar**; los enlaces, como `[texto](#)`: se ven
    como enlaces y, sin `link-clicked`, no hacen nada. Entre marcas distintas va U+034F.
  - Si `from_markdown` no entiende una mezcla, el párrafo sale sin aspecto y sin avisar: lo cubre
    el test que cruza todos los aspectos.
  - La letra de Android no tiene «☑ ☐» (salen como cuadros vacíos): las casillas se dibujan. Los
    tests del PC no lo ven, solo las capturas.
  - En los tests, `match_inherits` devuelve cada elemento varias veces: para contarlos, quitar los
    repetidos por su posición.
- **Comprobado**: 2026-12-26 (tests y emulador).

### Ver una imagen
- **Cuándo**: `prodocs-core/src/picture.rs`; en la app, `src/picture.rs` y `ui/picture.slint`.
- **Cómo**: la crate `image` (solo `bmp`, `gif`, `jpeg`, `png`, `webp`). La imagen va dentro de la
  `View` de sus bytes (`set_picture`/`take_picture`), como el Markdown con formato; así
  `Content` no cambia. Antes de reservar memoria se miran `dimensions()` y `total_bytes()` del
  descodificador; la orientación de la cámara la da `decoder.orientation()`.
- **Ojo** (`image` 0.25.10):
  - Un JPEG cortado **se descodifica a medias sin error** (`zune-jpeg` no es estricto): se
    comprueba que tenga su final (`0xFF 0xD9`) después del comienzo de los datos.
  - Reducir con `thumbnail_exact` (no `resize`, que reserva otra imagen de `f32`), y girar
    después, sobre la pequeña.
  - Con solo la marca («BM», «GIF89a») un texto pasaría por imagen, y un PNG de 16 bytes es el
    ejemplo de binario de varios tests: `sniff` pide la cabecera entera.
  - En Android, `tests\android\view-image.ps1 -Serial <serie> -Button x,y` (el botón de abrir
    **con «Recientes» a la vista**). La foto grande se genera con
    `cargo run --release -p prodocs-tests --example image_fixtures -- foto <archivo> [ancho alto]`.
- **Comprobado**: 2026-12-26 (tests y emulador).

## Git y GitHub

### Flujo de trabajo de una función nueva (regla de oro)
- **Cuándo**: cualquier función nueva, arreglo o refactorización.
- **Cómo**:
  ```bash
  git switch main && git pull
  git switch -c feat/<nombre>
  # ... implementar + tests ...
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  # registrar el resultado en tests/reports/AAAA-MM-DD-<rama>.md
  git push -u origin feat/<nombre>
  # todo en verde → fusionar con main
  git switch main && git merge --no-ff feat/<nombre> && git push
  ```
- **Comprobado**: 2026-12-25.

### Renombrar el repositorio
- **Cómo**: `gh repo rename <nuevo> -R <dueño>/<viejo> --yes` y después
  `git remote set-url origin https://github.com/<dueño>/<nuevo>.git`.
- **Comprobado**: 2026-12-18 (al renombrar el repositorio a ProDOCS).

### Borrar un prompt que ya no sirve sin dejar rastro en el historial
- **Cuándo**: al terminar un prompt o cuando queda obsoleto (regla 6 de "Prompts por partes"
  en `CLAUDE.md`). Solo para archivos innecesarios, nunca para archivos vivos.
- **Cómo** (Git Bash, en la raíz del repositorio, con `main` limpio y al día):
  ```bash
  P=prompts/NN-nombre.md
  S=<scratchpad de la sesión>
  git pull && git fetch --tags && OLD=$(git rev-parse origin/main)
  git bundle create "$S/backup.bundle" --all    # copia temporal por si algo sale mal
  git bundle verify -q "$S/backup.bundle"       # sin copia buena no se sigue
  git rm -q "$P"    # y quitar su fila de prompts/README.md y los enlaces a él
  git commit -F "$S/msg.txt"                    # docs(prompts): borrar prompt NN (...)
  PRE=$(git rev-parse main)
  FILTER_BRANCH_SQUELCH_WARNING=1 git filter-branch --index-filter \
    "git rm --cached --ignore-unmatch -q $P" --tag-name-filter cat --prune-empty -- main --tags
  git log main --tags --oneline -- "$P"   # debe salir vacío
  git diff "$PRE" main --stat        # debe salir vacío: los archivos actuales no cambian
  git push --force-with-lease=main:$OLD origin main
  git push --force origin --tags     # las releases siguen publicadas con su etiqueta movida
  rm -rf .git/refs/original
  git reflog expire --expire=now --all && git gc --prune=now --aggressive -q
  rm "$S/backup.bundle"              # cuando todo esté comprobado
  ```
- **Ojo**:
  - Reescribir solo `main` y las etiquetas (`-- main --tags`). Con `-- --all` también se
    reescribe `origin/main` y `--force-with-lease` falla.
  - Las etiquetas de las versiones apuntan a commits que llevan el prompt: sin reescribirlas,
    seguiría en el historial. Nunca se borran (la *release* pasaría a borrador): se mueven. La
    *release* sigue publicada y con sus archivos, pero GitHub conserva en ella el SHA antiguo
    (`target_commitish`) y no deja cambiarlo (comprobado el 2026-12-26).
  - Si otra rama viva contiene el prompt, se nombra también (`-- main proto/…`) y se sube con
    su `--force-with-lease`; las ramas ya fusionadas se borran, o el prompt seguiría en ellas.
  - `git merge -F -` no lee la entrada estándar, ni `-F <(…)` funciona en Windows: el mensaje
    va en un archivo.
  - Cambian los SHA de todos los commits: otra copia del repositorio hay que volver a
    clonarla.
  - GitHub sigue sirviendo los commits huérfanos a quien conozca su SHA hasta su limpieza
    interna. Para borrarlos en el acto: soporte de GitHub o recrear el repositorio.
  - `git filter-repo` no está instalado; `filter-branch` basta para repositorios pequeños.
  - `git bundle create` puede caerse (*segmentation fault*, 2026-12-26) sin que `set -e` pare el
    guion: comprobar que la copia existe y vale antes de reescribir.
  - En PowerShell 5.1, `git commit -m` con comillas dobles en el mensaje se rompe, aunque
    vaya en un here-string: usar `git commit -F <archivo>` o Git Bash.
- **Comprobado**: 2026-12-18 en ReWALL (prompt 01).

### Borrar de GitHub también lo que guarda en su servidor
- **Cuándo**: tras reescribir el historial, GitHub sigue sirviendo los commits viejos por su SHA,
  los enlaza en la página de actividad y redirige el nombre antiguo del repositorio. Solo se quita
  borrando el repositorio: **no tiene vuelta atrás, preguntar antes**.
- **Cómo**: permiso con `gh auth refresh -h github.com -s delete_repo` (lo aprueba el usuario en
  <https://github.com/login/device>; lanzado en segundo plano, el código sale en la salida).
  Guardar antes las releases (`gh release download` y sus notas) y comprobar que no hay PR,
  issues, claves, webhooks ni secretos. Después: `gh repo delete --yes`, `gh repo create --public`,
  `git push` de `main` (primero: será la rama principal), ramas y etiquetas, y
  `gh release create --verify-tag`, la más nueva con `--latest`.
- **Ojo**: comprobar que la descarga pública da el mismo SHA-256 que antes.
- **Comprobado**: 2026-12-26.

## Tests

### Buscar archivos reales para probar
- **Cuándo**: **siempre** que se pruebe algo que abra o guarde archivos (decisión del usuario,
  2026-12-26). Los
  inventados siguen siendo los de los tests; los reales destapan lo que hacen otros programas.
- **Cómo**: con *dorks* de Google: `filetype:xls`, `filetype:xlsx`,
  `filetype:csv`, `filetype:pdf`, `filetype:docx`, combinados con lo que se quiera (`cuadrante
  turnos`, `calendario laboral`, `presupuesto`) y con `site:gob.es`, `site:edu` u otros. Se
  descargan con `curl`, cada uno en una carpeta nueva del scratchpad, y se compara lo que lee la
  app con lo que lee otro lector (`xlrd`, `openpyxl`…).
- **Dónde**: Google pide un CAPTCHA al navegador Helium automatizado (no se resuelve ni se
  esquiva). Las mismas *dorks* funcionan en **Startpage**, que sirve resultados de Google
  (`https://www.startpage.com/sp/search?query=filetype%3Axls+…`); Bing y la búsqueda integrada
  no respetan `filetype:`. La página tarda: los enlaces se leen unos segundos después.
- **ZIP**: los buscadores no filtran `filetype:zip`. Sirve Zenodo, desde el navegador:
  `/api/records?q=…&file_type=zip` da la dirección y el tamaño de cada uno.
- **Ojo**:
  - Se eligen documentos publicados a propósito (datos abiertos, plantillas, ejemplos). Si uno
    trae datos de personas concretas, se descarta.
  - **Nunca se suben al repositorio** (es público y no tienen licencia libre), ni se copia en la
    documentación lo que dicen. Si uno destapa un fallo, se reproduce con un archivo inventado.
  - Son archivos de desconocidos: solo se leen; no se abren con nada que ejecute macros. Python,
    con `-I`. Al acabar, se borran.
- **Comprobado**: 2026-12-26.

### Añadir un archivo de prueba (fixture)
- **Cómo**: copiarlo en `tests/fixtures/<categoría>/<formato>/` y anotar su origen y
  licencia en `tests/fixtures/README.md`.
- **Ojo**:
  - `.gitattributes` marca `tests/fixtures/**` y `tests/golden/**` como `-text`, para que Git
    no cambie sus finales de línea. Sin eso, los tests de "mismos bytes al guardar" fallarían
    en Windows.
  - Nunca se usan documentos reales del usuario: se generan fixtures sintéticos con la misma
    estructura.
- **Comprobado**: 2026-12-18 (configuración creada).

### Inspeccionar un XLSX sin dependencias
- **Cómo**: un `.xlsx` es un ZIP. Con `zipfile` y `xml.etree` de Python se leen
  `xl/workbook.xml` (hojas), `xl/sharedStrings.xml` (textos), `xl/worksheets/sheetN.xml`
  (celdas y `mergeCell`) y `xl/styles.xml` (formatos).
- **Ojo**: las horas son fracciones de día (`0.2916…` = 07:00) y su formato está en
  `styles.xml`.
- **Comprobado**: 2026-12-18 (análisis del cuadrante para R2).

### Probar el visor con archivos grandes
- **Cómo**: con el APK instalado, `tests\android\view-files.ps1 -Serial <serie> -Search x,y`
  (en `ProDOCS_API37`: `-Search 500,357`). Genera y borra los archivos; imprime tiempos y memoria.
- **Ojo**: deja capturas en las que hay que mirar lo que el guion no puede comprobar.
- **Comprobado**: 2026-12-25.

## Formatos

Notas de cada formato: crates usadas, rarezas, casos límite.

### XLSX: leerlo, generar los de prueba y medir
- **Cómo** (en la raíz):
  ```bash
  cargo run -p prodocs-tests --example xlsx_fixtures                    # escribe los fixtures
  cargo run --release -p prodocs-tests --example xlsx_fixtures -- medir # hoja de 10.000 × 30
  ```
- **Ojo**:
  - `quick-xml` 0.43 entrega `&amp;` y `&#10;` como un evento aparte (`GeneralRef`), no dentro
    del texto; y un documento cortado no da error al llegar al final: hay que contar los
    elementos abiertos (`xlsx/xml.rs`).
  - Los colores de tema se numeran con los fondos primero (0 = `lt1`, 1 = `dk1`), al revés de
    como van en `theme1.xml`. Los cuadrantes reales usan sobre todo tema con matiz y paleta
    indexada, casi nada `rgb` suelto.
  - El `topLeftCell` de `<pane>` es por dónde va el desplazamiento, no dónde acaba lo
    inmovilizado: eso lo dicen `xSplit` e `ySplit`.
  - Una celda sin escribir puede tener color: el de su `<row customFormat>` o su `<col style>`.
  - Este PC no tiene Excel. Para comprobar con un lector independiente que un XLSX generado es
    válido: `openpyxl` en un entorno temporal (`python -m venv <scratchpad>/oracle` y
    `pip install openpyxl`).
  - Para reescribir sin alterar lo demás: `ZipWriter::raw_copy_file` copia una entrada con sus
    mismos bytes comprimidos, y con `quick-xml` una etiqueta empieza en el último `<` antes de
    `buffer_position()` (así se cambia solo un trozo del XML, `xlsx/write.rs`).
  - Con `openpyxl`, lo guardado se comprueba comparando con el original el `value` y el
    `style_id` de cada celda: solo deben diferir las cambiadas.
- **Comprobado**: 2026-12-25.

### XLS: leerlo y generar los de prueba
- **Cómo**: `prodocs-core/src/xlsx/biff.rs` y `biff/` (registros, cadenas y hojas) sobre la crate
  `cfb`, al mismo modelo que XLSX. Los de prueba los escribe a la vez que los XLSX
  `cargo run -p prodocs-tests --example xlsx_fixtures` (`xlsx_fixtures/xls.rs`, escrito a mano).
- **Comprobarlo con un lector independiente**: `xlrd` en un entorno temporal (`python -m venv
  <scratchpad>/oracle`, `pip install xlrd xlwt openpyxl`), comparando con `openpyxl` el `.xlsx`
  gemelo. Y para probar con los cuadrantes reales sin tocarlos: convertirlos a `.xls` con `xlwt`
  (otro escritor) en el scratchpad y comparar lo que enseña la app de cada uno, imprimiendo solo
  recuentos; borrar las copias al acabar.
- **Ojo**:
  - La fuente número 4 no existe: a partir de ella, la posición de una fuente es su número menos 1.
  - La negrita la dice el grosor (≥ 600), no el bit del `FONT`; `xlrd` la saca del bit
    (`font.bold`), así que al compararla se mira `font.weight`.
  - Una cadena partida en `CONTINUE` repite al principio si va en uno o dos bytes por letra, y el
    ancho puede cambiar de un trozo a otro.
  - `PANE` cuenta desde donde estaba desplazada la primera vista (`WINDOW2`), como en XLSX.
  - Un corte de pocos bytes puede caer en el relleno del último sector: el libro está entero.
- **Comprobado**: 2026-12-26.

### DOCX: leerlo y generar los de prueba
- **Cómo**: `prodocs-core/src/docx.rs` y `docx/` sobre el paquete ZIP y el lector de XML de
  `xlsx` (`Package`, `Xml`); el modelo y el enfoque, en `rich.rs`, que sirve para otros
  formatos con texto seguido. Los de prueba:
  `cargo run -p prodocs-tests --example docx_fixtures` (con `-- grande <archivo>`, uno largo
  para medir).
- **Ojo**:
  - En el XML de Word los atributos llevan prefijo (`w:val`): `prefixed_attribute`, no
    `attribute`.
  - El nombre del estilo (`heading 1`, `Title`) no cambia con el idioma; el identificador
    (`Ttulo1`), sí.
  - Lo mismo puede venir dos veces (`mc:AlternateContent`): se lee solo la primera.
- **Comprobado**: 2026-12-26.

### Buscador de archivos del teléfono: medirlo y probarlo en el PC
- **Cómo** (en la raíz):
  ```bash
  cargo run --release -p prodocs-tests --example finder_bench              # cada letra, 100.000 nombres
  cargo run --release -p prodocs-tests --example finder_bench -- <carpeta> # recorrerla: solo recuentos
  ```
- **Ojo**:
  - Los tests de `finder/walk.rs` hacen en Windows una unión (`mklink /J`, sin permisos) y
    quitan el permiso de listar con `icacls` a una carpeta temporal suya.
  - `mklink` toma una `/` dentro de una ruta por una opción: componerlas con un `join` por cada
    nivel.
- **Comprobado**: 2026-12-26.

### Comprobar la lógica contra documentos reales sin exponer sus datos
- **Cuándo**: algo debe valer para los cuadrantes del usuario y los sintéticos no bastan para
  saberlo (así se vio que solo inmovilizan la primera fila).
- **Cómo**: una crate suelta en el scratchpad, fuera del repositorio, con `[workspace]` vacío y
  `prodocs-core = { path = "…/crates/prodocs-core" }`; `cargo run --offline --release -- *.xlsx`.
  El programa toma del propio archivo lo que vaya a buscar y **solo imprime números** (filas,
  recuentos, combinadas), nunca textos de celdas. Para la estructura en bruto basta `zipfile` de
  Python, con la misma regla.
- **Lo que guardó Excel sirve de oráculo** para las fórmulas: cambiar celdas en copias (en el
  scratchpad) y, con un guion de Python aparte, rehacer cada total y compararlo con lo guardado.
  Borrar las copias al acabar.
- **Comprobado**: 2026-12-25 (cuatro libros).

### ZIP: listar lo que lleva y sacar uno sin agotar la memoria
- **Cómo**: `prodocs-core/src/archive.rs`. La lista sale del directorio central (`by_index_data`,
  sin descomprimir); cada archivo se saca con `Document::read`, que manda a disco lo que pasa de
  16 MB.
- **Ojo**:
  - La crate `zip` lee tantas entradas como **declare** el final del ZIP y reserva memoria por
    cada una: el número se mira antes (`declared_entries`; con más de 65.535 está en el registro
    ZIP64).
  - Un ZIP que miente sobre un tamaño no lo desborda: `zip` falla con «…declared uncompressed
    size» en cuanto sale más de lo dicho.
  - Los nombres sin la marca de UTF-8 salen como CP437 aunque estén en UTF-8 (Android, macOS):
    se prueba primero como UTF-8.
  - Con una compresión no activada (bzip2…) `by_index` no falla: se mira `compression()` antes.
  - `.NET` no cifra ZIP: para probar uno «con contraseña» se marca el bit 0 de las banderas en el
    directorio central.
- **Comprobado**: 2026-12-26, con `zip` 9.10.

### Texto: codificación
- Se decide en `prodocs-core/src/detect.rs` mirando el archivo entero, sin crates.
- Windows-1252 es Latin-1 salvo de `0x80` a `0x9F`. Un UTF-8 con algún byte roto sigue siendo
  UTF-8 si tiene al menos el doble de letras acentuadas que de errores.
- Descomponer con `nfd` una línea entera solo porque lleva una tilde es caro: `fold_into`
  descompone solo los tramos que no son ASCII (índice de 53 MB: de 700 a 260 ms).

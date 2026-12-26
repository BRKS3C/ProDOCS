# CLAUDE.md — ProDOCS

Instrucciones para Claude Code en este repositorio. Claude Code carga este archivo
automáticamente al empezar cada sesión.

## Qué es este proyecto

**ProDOCS** es una app Android escrita **totalmente en Rust** que abre y edita prácticamente
cualquier archivo en el propio dispositivo, sin servidor, sin cuenta y sin rastreo. Sus señas
de identidad son:

1. **Velocidad y bajo consumo**, gracias a Rust nativo, sin WebView ni JavaScript.
2. Una **búsqueda con enfoque**: al buscar, solo se ve la parte del documento que
   coincide. La especificación completa está en `PLANS.md`, en "R2".

Los requisitos y su estado están en `PLANS.md`.

## Memoria del proyecto (se carga sola)

@MEMORY.md

## Documentos del proyecto

| Archivo | Para qué sirve | Cuándo se actualiza |
| --- | --- | --- |
| `CLAUDE.md` | Reglas y convenciones del proyecto (este archivo) | Cuando cambia una regla o convención |
| `MEMORY.md` | Memoria duradera: cómo quiere trabajar el usuario, qué ha decidido o rechazado y datos fijos. Se importa en este archivo | Cuando el usuario expresa una preferencia o toma una decisión que hay que recordar |
| `PROGRESS.md` | Diario: qué se hizo, en qué estado quedó y cuál es el siguiente paso | **Al final de cada sesión** y tras cada avance relevante |
| `PLANS.md` | Requisitos, especificaciones, hoja de ruta y decisiones | Cuando se decide algo o cambia el alcance |
| `SKILLS.md` | Recetario: comandos, técnicas y lecciones aprendidas y **comprobadas** | Cuando se aprende cómo hacer algo en este proyecto |
| `tests/README.md` | Política y estructura de los tests | Cuando cambia la forma de testear |
| `prompts/README.md` | Índice de los prompts pendientes y su estado | Al crear un prompt o al borrarlo |

`SKILLS.md` es documentación del proyecto. No tiene relación con las "skills" de Claude Code
(`.claude/skills/`).

## Al empezar cada sesión (leyendo lo mínimo)

1. Si el usuario pasa un prompt de `prompts/`, leer **solo** lo que ese prompt indique.
2. Si no, leer la sección "Estado actual" de `PROGRESS.md` (no el historial entero) y, de
   `PLANS.md` y `SKILLS.md`, solo las secciones que hagan falta para la tarea.
3. Ejecutar `git status` y `git pull` para confirmar que la copia local coincide con GitHub.
4. Mirar `prompts/`: si queda alguno terminado, obsoleto o sustituido, borrarlo antes de
   seguir (regla 6 de "Prompts por partes").
5. **Si existe `graphify-out/graph.json`, preguntar al grafo antes de abrir código**, también el
   que nombre «Lee solo» (decisión del usuario, 2026-12-26, para ahorrar tokens):
   `graphify query "<pregunta>" --budget 1500`, `graphify explain "X"` o `graphify path "A" "B"`,
   como órdenes de terminal, sin cargar la skill. Después se lee solo el trozo que haga falta.

## Prompts por partes (ahorro de tokens)

El usuario trabaja así para que las sesiones duren más: pasa un prompt, Claude lo termina, el
usuario hace `/clear` y pasa el siguiente. Por eso:

1. **Cuando Claude escriba prompts para sesiones futuras, los divide en varios prompts
   pequeños**, uno por tarea. Se guardan en `prompts/NN-nombre.md` y se listan con su estado
   en `prompts/README.md`. Una tarea grande se parte en varias, y cada prompt debe caber con
   holgura en una sesión.
2. **Cada prompt es autocontenido**: funciona justo después de un `/clear`, sin nada de la
   conversación anterior. Lo que tenga que pasar de un prompt a otro se guarda en archivos
   (`PROGRESS.md`, `PLANS.md`, `SKILLS.md`), nunca en la memoria de la sesión.
3. **Cada prompt dice qué leer, y solo eso** (secciones concretas, no documentos enteros, y
   graphify si el código es grande), qué hacer y cuándo está terminado, con criterios
   comprobables.
4. **Al terminar un prompt**: borrarlo (regla 6), actualizar `PROGRESS.md` anotando qué
   prompt se hizo (y `MEMORY.md` si hubo alguna preferencia o decisión duradera), hacer commit
   y push, y decir al usuario: *"Prompt NN terminado. Haz
   `/clear` y pásame `prompts/<siguiente>.md`."* Antes de decirlo, comprobar que en
   `prompts/` solo quedan prompts pendientes, que la tabla de `prompts/README.md` los lista en
   el orden en que se hacen, que su línea **Siguiente** apunta al primero y que es ese mismo
   el que se le dice al usuario.
5. Plantilla:
   ```
   # Prompt NN — <título>
   Objetivo: …
   Lee solo: …
   Haz: 1. … 2. …
   Terminado cuando: …
   Al acabar: regla 4 de "Prompts por partes" (CLAUDE.md). Siguiente: prompts/…
   ```
6. **Un prompt que ya no sirve se borra sin dejar rastro (del PC, de GitHub y del historial
   de git), siempre y sin preguntar** (decisión del usuario, 2026-12-18; vale igual en ProDOCS
   y en ReWALL). Ya no sirve cuando está terminado o cuando un cambio de plan lo deja
   obsoleto o sustituido. **Se borra en ese momento, sin esperar a nada** (decisión del
   usuario, 2026-12-20: si se quedan prompts viejos, no sabe cuál toca en la siguiente
   sesión):
   - Un prompt hecho se borra aunque su rama aún no esté fusionada. Lo que falte va a un
     prompt nuevo (`NNb`, `NNc`…) que se baste solo, y el viejo se borra ya, no cuando
     termine el nuevo.
   - Si un prompt se parte en varios o se sustituye, el original se borra al crear los
     nuevos.
   - En `prompts/` solo quedan prompts pendientes, y `prompts/README.md` dice cuál es el
     siguiente.

   Cómo (receta en `SKILLS.md`, "Git y GitHub"):
   - Antes, lo que haya que conservar de él pasa a `PROGRESS.md`, `PLANS.md`, `SKILLS.md` o
     al prompt que lo continúa.
   - `git rm prompts/NN-nombre.md`, quitar su fila de `prompts/README.md`, corregir los
     enlaces que apuntaban a él y hacer commit
     `docs(prompts): borrar prompt NN (terminado|obsoleto)`.
   - Sacarlo del historial de `main` y de las etiquetas de las versiones con
     `git filter-branch`, subirlo con `git push --force-with-lease` y limpiar los objetos viejos
     del PC con `git gc`.
   - **Solo para lo innecesario**: nunca se reescribe el historial para quitar archivos que
     siguen vivos ni sus versiones antiguas.

## Al terminar cada sesión (o tras un avance relevante)

1. Añadir una entrada arriba del historial de `PROGRESS.md` con la fecha, lo que se hizo, el
   estado de los tests y el siguiente paso.
2. Si se aprendió una receta o un comando nuevo, apuntarlo en `SKILLS.md`. Si cambió el plan,
   actualizar `PLANS.md`. Si el usuario expresó una preferencia o tomó una decisión duradera,
   apuntarla en `MEMORY.md`.
3. Comprobar que todo está en GitHub (ver "Todo se sube a GitHub, cada cambio"). Nada debe
   quedarse solo en local.
4. Comprobar `prompts/`: ningún prompt terminado, obsoleto ni sustituido, y la línea
   **Siguiente** de `prompts/README.md` al día (reglas 4 y 6 de "Prompts por partes").
5. Si existe `graphify-out/` y ha cambiado código, ponerlo al día con
   `graphify update .` (solo relee el código y no gasta modelo).

## Todo se sube a GitHub, cada cambio

Decisión del usuario (2026-12-18), aquí y en ReWALL: **cada cambio se sube a GitHub en cuanto
se hace**, no solo al final de la sesión.

- Cada cambio con sentido propio se guarda en un commit al terminarlo (no se acumulan cambios
  sin commit) y ese commit se sube con `git push` en el momento.
- Vale para `main` y para las ramas de trabajo (`feat/…`, `fix/…`, `refactor/…`): la rama se
  publica con su primer commit (`git push -u origin <rama>`). Subir una rama no es fusionarla:
  la regla de oro sigue igual.
- Antes de dar algo por terminado, `git status -sb` debe mostrar la rama igual que `origin`,
  sin commits pendientes de subir ni cambios sin commit.
- Lo que no debe subirse sigue sin subirse: secretos y datos personales sin anonimizar (ver
  "Convenciones").

## Regla de oro: nada llega a `main` sin tests

`main` es la aplicación "oficial". Todo lo que entra ahí ha pasado sus tests.

1. Cada función nueva o modificación se desarrolla en su propia rama: `feat/<nombre>`,
   `fix/<nombre>` o `refactor/<nombre>`.
2. La función se entrega con sus tests: tests unitarios junto al código y, si toca
   abrir o guardar archivos, tests de integración o de ida y vuelta en `tests/`.
3. Antes de fusionar con `main` deben pasar todas estas comprobaciones:
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
   - **prueba en Android** (ver "Probar en Android"), si el cambio afecta a la interfaz
     o a la integración con Android: en el móvil del usuario si está conectado y, si no, en
     el emulador. Claude la hace él mismo: instala el APK, usa la función y revisa capturas y
     `logcat`.
4. El resultado se registra en `tests/reports/` con la plantilla `tests/reports/_PLANTILLA.md`.
5. Si algo falla, no se fusiona. Nunca se borra, se ignora (`#[ignore]`) ni se debilita un
   test para que pase sin que el usuario lo apruebe explícitamente.
6. Para arreglar un bug, primero se escribe un test que lo reproduzca y después el arreglo.
7. **Se adapta el programa a los tests, no los tests al programa** (ver abajo).

### Se adapta el programa a los tests, no los tests al programa

Decisión del usuario (2026-12-19), aquí y en ReWALL: para que los tests sean **efectivos y
reales**, el programa se adapta a ellos, y nunca al revés.

- Un test describe lo que la app **debe** hacer, sacado de los requisitos (`PLANS.md`) y de
  los "Principios del producto", y no de lo que el código hace en ese momento. Se escribe
  antes que el código o sin mirarlo para decidir qué esperar.
- Si un test falla, **se arregla el programa**. No se cambia lo que
  el test espera, no se rebaja su exigencia (comparaciones más laxas, casos quitados, límites
  más altos, tolerancias nuevas, aceptar bytes distintos en un test de ida y vuelta) y no se
  reescribe para que coincida con la salida actual.
- Lo mismo con los datos de prueba: los fixtures y los golden no se retocan para que la app
  los abra o los acierte. Es la app la que tiene que tratar bien el archivo.
- Lo mismo en el emulador: si una prueba en Android falla, se arregla la app, no el guion ni
  lo que se da por bueno en las capturas o en `logcat`.
- Si Claude cree que el que está mal es el test (porque espera algo que no es lo correcto), lo
  explica al usuario con el motivo y solo lo cambia con su aprobación explícita (punto 5). El
  cambio y su motivo se anotan en el informe de `tests/reports/`.

## Cada cambio de la app en `main` se publica

La app ofrece actualizarse desde las *releases* del repositorio, con el botón «Actualizar»
(`PLANS.md`, «Actualizaciones»). Por eso, **tras fusionar en `main` un cambio de la app** (lo que va dentro del APK: `crates/` o
sus dependencias; no la documentación ni los tests), se sube la versión en `Cargo.toml` (parche
para un arreglo, menor para una función), se escribe en `crates/prodocs-app/novedades.md` qué
cambia para quien usa la app (lo enseña al actualizarse) y se publica con
`tools\publish-release.ps1` (receta en `SKILLS.md`, "Publicar una versión").

## Todo en Rust

- Todo el código propio se escribe en Rust, **interfaz incluida**. No se escribe Kotlin ni
  Java propios, salvo la única excepción aprobada: `MainActivity.java`, para recibir lo que
  devuelve el selector de archivos (`PLANS.md`, "Integración con Android") y, solo si no hay
  forma de hacerlo en Rust, lo mínimo para instalar una actualización (aprobado el 2026-12-26).
- La integración con Android ("Abrir con", el selector de archivos, compartir, permisos) se
  hace desde Rust mediante JNI.
- `AndroidManifest.xml` y los recursos (iconos) son configuración que Android exige y sí se
  permiten.
- Cualquier excepción a esta regla necesita la aprobación explícita del usuario y se anota en
  `PLANS.md`.
- La lógica (formatos, búsqueda, enfoque) va en crates sin dependencias de Android, para que
  se pueda testear en el PC con `cargo test` sin emulador.

## Probar en Android

- **Primero el móvil** (decisión del usuario, 2026-12-25): si está conectado, las pruebas se
  hacen en él, con `-Device`. Es su móvil personal: ver `SKILLS.md`, "Probar en el móvil".
- **Emulador**, cuando no esté el móvil: un AVD x86_64 llamado `ProDOCS_API<nivel>` (el nombre
  exacto se consulta con `emulator -list-avds`). Necesita la "Plataforma del hipervisor de
  Windows" (WHPX), que ya está activada.
- **Herramientas**: `adb`, `emulator` y `avdmanager`, en el PATH. Las recetas concretas están
  en `SKILLS.md`, en "Android".
- **Cómo se verifica** una función de interfaz: con `tests/android/run-on-emulator.ps1`
  (instala, lanza en frío, captura y revisa `logcat`), y después reproducir el caso.

## Herramientas de Claude en este proyecto

- **graphify**: **para ahorrar tokens**. El grafo del repositorio lo construye el usuario con
  `/graphify`; si existe, se consulta antes de leer archivos y se mantiene al día (pasos 5 de
  «Al empezar» y «Al terminar»). `graphify-out/` se puede regenerar, así que no se sube.
- **Navegador**: usar el MCP **`helium`** (navegador Helium) en lugar de Chrome para cualquier
  tarea web: documentación, pruebas o capturas. Lanza Helium con un perfil aislado, no con el
  perfil personal del usuario. **En cuanto deje de hacer falta, se cierra** (preferencia del
  usuario): el MCP no tiene herramienta para cerrarlo, así que se termina su proceso, solo el
  del perfil `.cache\chrome-devtools-mcp`. Receta en `SKILLS.md`.
- **Administrador sin UAC**: lo que necesite administrador se lanza con la tarea
  `\Claude\AdminRunner`, nunca con `Start-Process -Verb RunAs` (ver "Entorno").
- **Sin pruebas de seguridad** (decisión del usuario, 2026-12-25, solo en ProDOCS): no se
  hacen revisiones de vulnerabilidades, auditorías ni consultas de avisos de dependencias, ni
  antes de fusionar ni al cerrar fases. **Solo se prueba que las funciones de la app
  funcionan bien** (ver "Regla de oro"). Si algún día el usuario pide una, se hace con la
  skill `security-audit`.

## Principios del producto

Se mantienen salvo que el usuario diga lo contrario.

- **Privacidad**: los archivos no salen del dispositivo. Sin telemetría, sin cuenta y sin
  anuncios. Cualquier descarga opcional (modelos, sonidos, mapas) se pide primero al usuario.
- **Fidelidad al guardar**: lo que el usuario no ha tocado conserva sus bytes originales,
  incluidas la codificación y los finales de línea.
- **Nada deja de abrirse**: el texto desconocido se abre como texto y el binario desconocido,
  como vista hexadecimal.
- **Honestidad**: si un formato solo se puede ver y no editar, la app lo dice.

## Convenciones

- **Idioma**: documentación, mensajes de commit y comentarios en español. Los identificadores
  de código (funciones, tipos, crates) van en inglés.
- **Commits**: `tipo(ámbito): descripción`, con tipo `feat`, `fix`, `test`, `docs`,
  `refactor`, `chore` o `ci`. Ejemplo: `feat(xlsx): enfoque por bloques combinados`.
- **Licencias**: si se porta código o lógica sustancial de cualquier proyecto de terceros o
  dependencia, se conserva su aviso de copyright en `THIRD_PARTY_NOTICES.md`. Ese archivo no
  se edita a mano: lo escribe `tools/third-party-notices.ps1`, que se ejecuta al cambiar las
  dependencias (su texto fijo está en `tools/notices/`).
- **Secretos**: nunca se suben keystores (`*.jks`, `*.keystore`), `local.properties`, `.env`
  ni credenciales. `.gitignore` ya los excluye.
- **Datos personales**: los documentos reales del usuario (por ejemplo, sus cuadrantes de
  trabajo) **nunca se suben** al repositorio ni se copian en la documentación. Para los tests
  se crean fixtures sintéticos con la misma estructura y datos inventados, y se anotan en
  `tests/fixtures/README.md`.

## Estructura del repositorio

```
ProDOCS/
├── CLAUDE.md  MEMORY.md  PROGRESS.md  PLANS.md  SKILLS.md
├── README.md              La página pública de descarga (con la insignia que pide Slint)
├── logo.svg               El logo del README; el mismo dibujo que el icono de la app
├── THIRD_PARTY_NOTICES.md Avisos y licencias de lo que va dentro del APK
├── .gitignore  .gitattributes
├── Cargo.toml             Workspace de Cargo
├── crates/
│   ├── prodocs-core/      La lógica, sin nada de Android (se testea en el PC)
│   └── prodocs-app/       La app: interfaz (ui/), manifiesto, recursos y tests de interfaz
├── prompts/               Prompts por partes para sesiones futuras (ver prompts/README.md)
├── tools/                 Guiones de compilación, empaquetado (APK), publicación y avisos
└── tests/                 Tests y material de pruebas (ver tests/README.md)
    ├── integration/       Tests de integración entre módulos
    ├── roundtrip/         Abrir y guardar sin cambios produce los mismos bytes
    ├── android/           Tests en emulador o dispositivo (UI e integración con el sistema)
    ├── fixtures/          Archivos de entrada de ejemplo, por categoría
    ├── golden/            Salidas esperadas para comparar
    └── reports/           Informe de cada ejecución de tests antes de fusionar
```

La interfaz se hace con Slint (`PLANS.md`, "Interfaz: Slint").

## Entorno

- Windows 11 Pro. Shells disponibles: PowerShell y Git Bash. En Git Bash, los argumentos tipo
  `/c` se convierten en rutas: para `cmd /c …` usar PowerShell o `MSYS_NO_PATHCONV=1`.
- GitHub: repositorio **público** `BRKS3C/ProDOCS` (desde el 2026-12-26), rama principal `main`.
  Todo lo que se sube lo puede leer cualquiera: nada personal en el código, la documentación ni
  los commits.
- La carpeta local conserva un nombre provisional. Se puede renombrar a `ProDOCS` con Claude
  Code cerrado; Git no se ve afectado.
- Toolchain (Rust, Android SDK/NDK, JDK, emulador): rutas y estado en `PROGRESS.md`, en
  "Entorno de la máquina".
- **Administrador**: Claude Code no se ejecuta elevado, y el usuario **no quiere tener que
  aceptar avisos de UAC**. Lo que necesite administrador se escribe como script `.ps1` (solo
  ASCII) en `%LOCALAPPDATA%\ClaudeAdmin\jobs\` o en `tests\admin\` y se lanza, sin aviso, con
  `C:\ProgramData\ClaudeAdmin\Invoke-Admin.ps1 -Script <ruta>`, que usa la tarea programada
  `\Claude\AdminRunner` (instalada el 2026-12-18, compartida con ReWALL). Receta en
  `SKILLS.md`, "Ejecutar como administrador sin aviso de UAC".

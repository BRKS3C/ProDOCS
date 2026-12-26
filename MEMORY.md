# MEMORY.md — Memoria del proyecto

Hechos y preferencias duraderas que Claude debe tener siempre presentes. `CLAUDE.md` importa
este archivo, así que se carga solo en cada sesión. Debe ser **breve**: una línea por hecho,
con su fecha.

**Lo que no va aquí**: el progreso (`PROGRESS.md`), los requisitos y decisiones de producto
(`PLANS.md`) y las recetas técnicas (`SKILLS.md`). Si un hecho deja de ser cierto, se corrige o
se borra.

## El usuario y cómo quiere trabajar

- Habla en español. La documentación y los commits, en español. (2026-12-18)
- Trabaja con **prompts por partes** y hace `/clear` entre uno y otro para ahorrar tokens.
  Prefiere que Claude lea lo mínimo. (2026-12-18)
- **Un prompt que ya no sirve (terminado u obsoleto) se borra sin dejar rastro**: del PC, de
  GitHub y del historial de git, siempre, aquí y en ReWALL. Solo lo innecesario (regla 6 de
  "Prompts por partes" en `CLAUDE.md`). (2026-12-18)
- **En ProDOCS no quiere pruebas de seguridad** (ni revisiones, ni auditorías, ni avisos de
  dependencias): **solo pruebas de que las funciones de la app funcionan bien**. Regla en
  `CLAUDE.md`, "Herramientas de Claude". Sustituye aquí a la del 2026-12-20 (que sigue en
  ReWALL mientras no diga otra cosa). (2026-12-25)
- **Y se borra en cuanto deja de servir, sin esperar**: aunque su rama no esté fusionada o lo
  que falte pase a otro prompt. Si quedan prompts viejos, el usuario se lía y no sabe cuál
  toca en la siguiente sesión; `prompts/README.md` dice siempre cuál es el siguiente. Aquí y
  en ReWALL. (2026-12-20)
- Todo se prueba antes de llegar a `main`, y Claude prueba la app él mismo en el emulador.
  (2026-12-18)
- **Todo se sube a GitHub, cada cambio**: commit y push en cuanto se hace, también en las
  ramas de trabajo; nada se queda solo en local. Aquí y en ReWALL. Regla en `CLAUDE.md`.
  (2026-12-18)
- **Que Claude no se quede esperando sin avanzar** (2026-12-25; pasó al aguardar el fin de un
  guion que dejaba el emulador abierto). El fin de un comando en segundo plano avisa solo: no
  se monta otra espera sobre él. Si algo deja un proceso vivo (emulador, servidor), se
  comprueba su resultado con un tope de tiempo, no su final. Y si hay que esperar, se dice a
  qué y cuánto.
- **Los comandos de shell van siempre a segundo plano**, sin que tenga que pulsar Ctrl+B:
  Claude los lanza con `run_in_background` y, además, `~/.claude/settings.json` pasa solo a
  segundo plano los que duren más de 2 s (receta en `SKILLS.md`). (2026-12-25)
- **Con su móvil conectado por adb, se prueba en el móvil**; el emulador, solo cuando no esté.
  Dio vía libre. Es personal: solo lo de la app. (2026-12-25)
- **Puede estar usando el móvil mientras Claude prueba en él**: cada toque, solo tras comprobar
  qué hay delante (`Send-Input` de `tests/android/input.ps1`); ningún guion improvisado sin esa
  protección (uno tocó su pantalla de inicio). (2026-12-26)
- Para tareas web usa el navegador **Helium** (MCP `helium`), no Chrome. (2026-12-18)
- **SIEMPRE se prueba con archivos reales buscados en el navegador** (PDF, XLSX, XLS, CSV, Word,
  imágenes, ZIP…), con *dorks* (`filetype:`, `site:`…), además de los inventados: en cada función
  que abra o guarde archivos, sin excepción. Lo insistió. Receta en `SKILLS.md`, «Buscar
  archivos reales para probar». (2026-12-26)
- **Para ahorrar tokens, graphify** (2026-12-18): él construye el grafo con `/graphify`; si existe
  `graphify-out/`, se pregunta al grafo antes de leer código, en todas las sesiones (`CLAUDE.md`,
  «Al empezar cada sesión»). (2026-12-26)
- **No quiere aceptar avisos de UAC** (quiere poder no estar delante del PC): lo que necesite
  administrador va por la tarea `\Claude\AdminRunner`, aquí y en ReWALL. (2026-12-18)
- **El navegador del MCP se cierra en cuanto deja de hacer falta**, para que no se quede en
  segundo plano; aquí y en ReWALL. (2026-12-18) Lo volvió a pedir y ahora además lo cierra solo
  un hook `Stop` (receta en `SKILLS.md`). (2026-12-25)
- Hará más proyectos en Rust en este PC. El otro, por ahora, es **ReWALL** (`..\ReWALL`).
  (2026-12-18)
- **Se adapta el programa a los tests, no los tests al programa**, para que los tests sean
  efectivos y reales. Si fallan, se arregla el programa; un test solo se cambia con su
  aprobación. Aquí y en ReWALL. Regla en `CLAUDE.md`, "Regla de oro". (2026-12-19)

- **Los prompts no le hacen preguntas**: los lanza y se va. Claude elige lo que más
  recomienda, lo hace y lo anota; lo que de verdad necesite su permiso se deja sin hacer y
  anotado. (2026-12-25)

## Lo que ha decidido o rechazado

- La interfaz es **moderna y se hace con Slint**. (2026-12-25)
- **Los fps al alejar la hoja los ha dejado** («olvídalo»): no retomarlo si no lo pide. Lo
  averiguado está en `PROGRESS.md`. (2026-12-26)
- Para el selector de archivos eligió **una clase Java propia** (opción A): única excepción a
  "Todo en Rust"; cualquier otra necesita volver a preguntarle. (2026-12-25)
- **La app no dice en ningún sitio con qué está hecha** (ni Slint ni otras herramientas): ni
  en sus pantallas ni en sus mensajes. Los documentos privados del repositorio sí lo anotan.
  (2026-12-25)
- ProDOCS es un **proyecto propio**: la documentación lo presenta como tal, sin referencias a otros proyectos.
  (2026-12-18)
- Desinstalar simplewall fue petición suya. **No quiso activar el Firewall de Windows**; aun
  así, el 2026-12-18 (prompt 02 de ReWALL) estaba activado en los tres perfiles. Su estado no
  se toca sin que lo pida. (2026-12-18)
- No quiso que Claude escribiera en su `CLAUDE.md` global (`~/.claude/CLAUDE.md`).
  (2026-12-18)
- Sus documentos reales (cuadrantes de trabajo con nombres de personas) **nunca se suben ni se
  copian**; en los tests se usan fixtures sintéticos. (2026-12-18)

- **La app no debe actualizarse sola**: enseña el botón «Actualizar» y solo al tocarlo se
  descarga e instala, desde las *releases* del repositorio (cambia lo que pidió antes ese día;
  hecho en la 0.14.0). Para instalarla se puede ampliar `MainActivity.java` lo mínimo.
  (2026-12-26)

## Datos fijos

- **El repositorio es público** (lo puso el usuario): no escribir en él rutas con su nombre de
  usuario, datos de su PC o de su móvil ni datos de nadie. (2026-12-26)
- GitHub: cuenta `BRKS3C`, repositorio `BRKS3C/ProDOCS`, rama `main`. Los commits
  usan el email *noreply* de GitHub, configurado solo en este repositorio.
- Carpeta local: `%USERPROFILE%\Desktop\A\VM\ProDOCS`.

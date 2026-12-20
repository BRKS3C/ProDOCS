# prompts/ — Prompts por partes

Cada prompt es una tarea que cabe en una sesión y funciona justo después de un `/clear`. Las
reglas están en `CLAUDE.md`, en "Prompts por partes".

**Siguiente**: [`01-emulador-y-primera-app.md`](01-emulador-y-primera-app.md).

**Cómo usarlos**: abre Claude Code en esta carpeta y escribe *"Haz prompts/NN-nombre.md"*
con el de la línea **Siguiente**, que es siempre el primero de la tabla. Cuando Claude diga
que ha terminado, haz `/clear` y pásale el siguiente.

**Solo hay prompts pendientes**: en cuanto uno termina, queda obsoleto o se sustituye, Claude
lo borra sin dejar rastro (del PC, de GitHub y del historial de git) y quita su fila, sin
esperar a nada: tampoco a que se fusione su rama ni a que acabe el prompt que lo continúa
(regla 6 de "Prompts por partes" en `CLAUDE.md`). Lo que se hizo queda en `PROGRESS.md`.

| # | Prompt | Estado |
| --- | --- | --- |
| 01 | [Emulador funcionando y primera app Rust en Android](01-emulador-y-primera-app.md) | pendiente (requiere haber reiniciado el PC) |
| 02 | [Prototipo de interfaz con Slint](02-prototipo-slint.md) | pendiente |
| 03 | [Prototipo de interfaz con egui](03-prototipo-egui.md) | pendiente |
| 04 | [Prototipo de interfaz con Makepad](04-prototipo-makepad.md) | pendiente |
| 05 | [Comparar y decidir el framework (y crear los prompts siguientes)](05-decidir-framework.md) | pendiente |

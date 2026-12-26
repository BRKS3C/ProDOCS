# Prompt 28 — Cambiar el nombre de los archivos

**Objetivo**: desde ProDOCS se puede cambiar el nombre de cualquier archivo del teléfono, sea del
tipo que sea (`PLANS.md`, «Cambiar el nombre de un archivo»).

**Sin preguntas**: el usuario no está para responder. No usar `AskUserQuestion` ni esperar su
respuesta: elegir lo que más recomiendes, hacerlo y anotarlo en `PLANS.md` (lo podrá cambiar).
Lo que de verdad necesite su permiso (cambiar un test que ya existe, borrar o tocar algo que no
es de la app) no se hace: se anota en `PROGRESS.md` y se sigue con el resto.

**Lee solo**:
- `PLANS.md`: «Cambiar el nombre de un archivo», «Buscar en todo el teléfono» y «Archivos
  recientes».
- `SKILLS.md`: «Guardar en el archivo que entrega otra app», «Emulador y adb», «Probar en el
  móvil» y «Publicar una versión».
- Del código, preguntando antes a graphify: lo que hizo el prompt 26 (el permiso y abrir por
  ruta), `recents.rs` y la parte de «Recientes» de `ui/main.slint`.

**Haz**:
1. En la rama `feat/renombrar`, tests primero:
   - **Dónde**: «Cambiar nombre» en cada resultado de la búsqueda, en «Recientes» y en el archivo
     abierto. Se escribe en un cuadro con el nombre actual, seleccionado sin la extensión.
   - **Nunca se pisa otro**: si ya hay uno con ese nombre, se dice. Cambiar solo mayúsculas
     (`a.txt` a `A.txt`) sí funciona, aunque Android no las distinga.
   - **Nombres que no valen** (vacío, `.`, `..`, con `/ \ : * ? " < > |` o demasiado largos): se
     dice antes de intentarlo. Cambiar la extensión pide confirmarlo.
   - **El contenido no cambia**: los mismos bytes. La lista, «Recientes» y el archivo abierto
     pasan al nombre nuevo, y guardar va a él, sin perder cambios sin guardar.
   - **Lo que no se puede** se dice y no se intenta: sin permiso (se ofrece activarlo), lo de
     dentro de un ZIP, lo que está en la nube o en `Android/data` y las copias de «Abrir con».
2. Implementarlo: por ruta con «Acceso a todos los archivos»; lo abierto con el selector, con
   `DocumentsContract.renameDocument` si quien lo guarda lo admite. Desde Rust, sin Java nuevo, y
   avisando a Android para que las demás apps vean el nombre nuevo.
3. Probarlo con `tests/android/rename.ps1`, **solo sobre archivos de la prueba** (reales,
   buscados en el navegador, con nombres `prodocs-prueba-…`) en `Download/prodocs-pruebas`: nunca
   se renombra un archivo del usuario. Comparar los bytes de antes y después.

**Terminado cuando**: se busca un archivo inventado, se le cambia el nombre, sale con el nuevo y
otras apps lo ven; está en `main` y publicado, con su apartado en `novedades.md`.

**Al acabar**: regla 4 de "Prompts por partes" (`CLAUDE.md`). Siguiente:
`prompts/29-pdf-rellenar-logica.md`.

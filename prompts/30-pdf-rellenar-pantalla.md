# Prompt 30 — Rellenar formularios PDF: en pantalla

**Objetivo**: tocar un campo de un PDF, escribir o marcar, y guardar (`PLANS.md`, «Rellenar
formularios»).

**Sin preguntas**: el usuario no está para responder. No usar `AskUserQuestion` ni esperar su
respuesta: elegir lo que más recomiendes, hacerlo y anotarlo en `PLANS.md` (lo podrá cambiar).
Lo que de verdad necesite su permiso (cambiar un test que ya existe, borrar o tocar algo que no
es de la app) no se hace: se anota en `PROGRESS.md` y se sigue con el resto.

**Lee solo**:
- `PLANS.md`: «Rellenar formularios», «Ver PDF» y «Editar texto y guardar».
- `SKILLS.md`: «Ver un PDF», «Tocar un punto de algo que además se pellizca», «Guardar en el
  archivo que entrega otra app», «Buscar archivos reales para probar», «Probar en el móvil» y
  «Publicar una versión».
- Del código, preguntando antes a graphify: `ui/pdf.slint`, `src/pdf.rs` de la app y lo que hizo
  el prompt 29.

**Haz**:
1. En la rama `feat/pdf-rellenar` (ya existe), tests primero:
   - Los campos se notan en la página; tocar uno de texto abre el editor, con «siguiente» para ir
     al que sigue; tocar una casilla la marca o desmarca.
   - Lo escrito se ve en su sitio; «Guardar» y «Guardar una copia» como en lo demás; Atrás con
     cambios sin guardar pregunta antes.
   - Ampliar y buscar siguen igual, y los tests de PDF que ya hay siguen valiendo.
2. Probarlo en el móvil o, si no está, en el emulador, con **formularios reales del navegador** y
   el ejemplo del usuario; comprobar en el navegador lo guardado.

**Terminado cuando**: se rellena un formulario real y al abrirlo en otra app se ve relleno; está
en `main` y publicado, con su apartado en `novedades.md`.

**Al acabar**: regla 4 de "Prompts por partes" (`CLAUDE.md`). Siguiente:
`prompts/31-pdf-escribir-firmar.md`.

# Prompt 31 — Escribir y firmar encima de cualquier PDF

**Objetivo**: en un PDF sin campos (o escaneado), poner texto, marcas y una firma hecha con el
dedo; también en el recuadro de firma de un formulario (`PLANS.md`, «Rellenar formularios»).

**Sin preguntas**: el usuario no está para responder. No usar `AskUserQuestion` ni esperar su
respuesta: elegir lo que más recomiendes, hacerlo y anotarlo en `PLANS.md` (lo podrá cambiar).
Lo que de verdad necesite su permiso (cambiar un test que ya existe, borrar o tocar algo que no
es de la app) no se hace: se anota en `PROGRESS.md` y se sigue con el resto.

**Lee solo**:
- `PLANS.md`: «Rellenar formularios» y «Ver PDF».
- `SKILLS.md`: «Ver un PDF», «Tocar un punto de algo que además se pellizca», «Buscar archivos
  reales para probar», «Probar en el móvil» y «Publicar una versión».
- Del código, preguntando antes a graphify: lo que hicieron los prompts 29 y 30.

**Haz**:
1. En la rama `feat/pdf-firmar`, tests primero:
   - Un botón para **escribir encima**: tocar donde sea pone texto, una X o una marca; se cambia
     el tamaño, se mueve y se borra antes de guardar.
   - **Firma**: se dibuja con el dedo, se guarda solo en el móvil para volver a usarla (se puede
     borrar) y se coloca y ajusta donde se quiera. Es un dibujo, no una firma digital con
     certificado, y la app lo dice.
   - Guardar añade al final: los bytes originales quedan igual.
2. Probarlo en el móvil o, si no está, en el emulador, con **PDF reales sin campos y escaneados
   buscados en el navegador**; comprobar en el navegador lo guardado.

**Terminado cuando**: se escribe y se firma un PDF real y se ve igual en otra app; está en `main`
y publicado, con su apartado en `novedades.md`.

**Al acabar**: regla 4 de "Prompts por partes" (`CLAUDE.md`). Siguiente:
`prompts/32-word-rellenar.md`.

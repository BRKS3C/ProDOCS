# Prompt 23 — Ver lo que hay dentro de un ZIP

**Objetivo**: un `.zip` enseña la lista de lo que lleva (nombre, carpeta y tamaño), se busca por
nombre con enfoque y al tocar uno se abre con la vista que le toque. Atrás vuelve a la lista.
Solo se ve, y la app lo dice.

**Sin preguntas**: el usuario no está para responder. No usar `AskUserQuestion` ni esperar su
respuesta: elegir lo que más recomiendes, hacerlo y anotarlo en `PLANS.md` (lo podrá cambiar).
Lo que de verdad necesite su permiso (cambiar un test que ya existe, borrar o tocar algo que no
es de la app) no se hace: se anota en `PROGRESS.md` y se sigue con el resto.

**Lee solo**:
- `PLANS.md`: «R2 — Búsqueda con enfoque» y «Catálogo de formatos (R4)».
- `SKILLS.md`: «Lista de millones de filas con letra de ancho fijo», «Atrás, teclado y barras del
  sistema» y «Publicar una versión».
- Del código, preguntando antes a graphify: `prodocs_core::content` y `prodocs_core::document`.

**Haz**:
1. En la rama `feat/zip-ver`, tests primero: la lista, la búsqueda, abrir uno de dentro, Atrás,
   uno cifrado o roto (se dice) y uno con miles de entradas o que al descomprimirse sea enorme
   (no agota la memoria). El test que ya hay sigue valiendo: un ZIP que dice ser otra cosa
   (`archivo.xlsx`) y no lo es se sigue viendo como bytes; la lista es para lo que dice ser ZIP.
2. Implementarlo con la crate `zip` que ya está. Lo de dentro se abre en solo lectura.
3. Probarlo en el móvil o, si no está, en el emulador, con su guion en `tests/android`.

**Terminado cuando**: se abre un ZIP inventado, se busca un archivo y se ve; está en `main` y
publicado, con su apartado en `novedades.md`.

**Al acabar**: regla 4 de "Prompts por partes" (`CLAUDE.md`). Si no queda ninguno en
`prompts/README.md`, escribir los de lo que más recomiendes del catálogo (`PLANS.md`).

# Prompt 32 — Rellenar formularios de Word

**Objetivo**: rellenar un `.docx` que sea un formulario (`PLANS.md`, «Rellenar formularios»).

**Sin preguntas**: el usuario no está para responder. No usar `AskUserQuestion` ni esperar su
respuesta: elegir lo que más recomiendes, hacerlo y anotarlo en `PLANS.md` (lo podrá cambiar).
Lo que de verdad necesite su permiso (cambiar un test que ya existe, borrar o tocar algo que no
es de la app) no se hace: se anota en `PROGRESS.md` y se sigue con el resto.

**Lee solo**:
- `PLANS.md`: «Rellenar formularios», «Ver Word (DOCX)» y «Editar celdas de Excel» (cómo se
  guarda sin tocar lo demás).
- `SKILLS.md`: «DOCX: leerlo y generar los de prueba», «Buscar archivos reales para probar» y
  «Publicar una versión».
- Del código, preguntando antes a graphify: `prodocs_core::docx` y `src/doc.rs` de la app.

**Haz**:
1. En la rama `feat/word-rellenar`, tests primero:
   - Se rellenan los **huecos**: controles de contenido, casillas, campos de formulario antiguos y
     celdas en blanco de las tablas.
   - Guardar solo cambia lo escrito: las demás partes del archivo quedan byte a byte.
   - En pantalla, como en el PDF: tocar, escribir, «siguiente», guardar o guardar una copia.
2. Probarlo en el móvil o, si no está, en el emulador, con **formularios de Word reales buscados
   en el navegador**.

**Terminado cuando**: se rellena un Word real, y al abrirlo con otro lector se ve relleno y con
el mismo aspecto; está en `main` y publicado, con su apartado en `novedades.md`.

**Al acabar**: regla 4 de "Prompts por partes" (`CLAUDE.md`). Si no queda ninguno en
`prompts/README.md`, escribir los de lo que más recomiendes del catálogo (`PLANS.md`).

# Prompt 29 — Rellenar formularios PDF: la lógica

**Objetivo**: leer los campos rellenables de un PDF y guardarlo relleno sin tocar lo demás
(`PLANS.md`, «Rellenar formularios»). Todo en `prodocs-core`, probado en el PC.

**Sin preguntas**: el usuario no está para responder. No usar `AskUserQuestion` ni esperar su
respuesta: elegir lo que más recomiendes, hacerlo y anotarlo en `PLANS.md` (lo podrá cambiar).
Lo que de verdad necesite su permiso (cambiar un test que ya existe, borrar o tocar algo que no
es de la app) no se hace: se anota en `PROGRESS.md` y se sigue con el resto.

**Lee solo**:
- `PLANS.md`: «Rellenar formularios» y «Ver PDF».
- `SKILLS.md`: «Buscar archivos reales para probar».
- Del código, preguntando antes a graphify: `prodocs_core::pdf`.

**Haz**:
1. En la rama `feat/pdf-rellenar`, tests primero, con un formulario inventado de la forma del
   ejemplo (una página, más de cien campos de texto y quince casillas):
   - **Campos** de texto (una o varias líneas, máximo de letras, alineación, por casillas),
     casillas, opciones y desplegables: nombre, página, recuadro y valor.
   - **Guardar** añade al final del archivo (actualización incremental): los bytes originales
     quedan igual, y sin cambios no se añade nada. Cada campo cambiado lleva dibujado su aspecto
     para que se vea en cualquier lector, con tildes y eñes, ajustado a su recuadro.
   - Con contraseña, XFA o prohibido rellenar: se dice.
2. Implementarlo en Rust puro, con lo que ya lleva la app o una crate que lo permita (mirar su
   documentación antes de elegir).
3. Probarlo con **formularios rellenables reales buscados en el navegador** y con el ejemplo del
   usuario (está en la memoria privada; solo lectura, nunca al repositorio): rellenar todo,
   guardar, abrir el resultado en el navegador y mirar que se ve.

**Terminado cuando**: los tests, `fmt` y `clippy` pasan y la rama está subida. **No se fusiona
todavía** (nada se ve aún): lo hace el prompt 30.

**Al acabar**: regla 4 de "Prompts por partes" (`CLAUDE.md`). Siguiente:
`prompts/30-pdf-rellenar-pantalla.md`.

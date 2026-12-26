# Prompt 27 — El buscador moderno

**Objetivo**: que buscar en el inicio se sienta como un buscador muy moderno (`PLANS.md`, «Buscar
en todo el teléfono»).

**Sin preguntas**: el usuario no está para responder. No usar `AskUserQuestion` ni esperar su
respuesta: elegir lo que más recomiendes, hacerlo y anotarlo en `PLANS.md` (lo podrá cambiar).
Lo que de verdad necesite su permiso (cambiar un test que ya existe, borrar o tocar algo que no
es de la app) no se hace: se anota en `PROGRESS.md` y se sigue con el resto.

**Lee solo**:
- `PLANS.md`: «Buscar en todo el teléfono».
- `SKILLS.md`: «Tests de interfaz sin pantalla», «Atrás, teclado y barras del sistema», «Lista de
  millones de filas con letra de ancho fijo» y «Publicar una versión».
- Del código, preguntando antes a graphify: la parte del inicio de `ui/main.slint`,
  `ui/phone.slint`, `ui/recents.slint` (`FileItem`), `ui/search-box.slint` y `src/phone.rs`.

**Haz**:
1. En la rama `feat/buscador-moderno`, tests primero:
   - **Filtros** en una fila bajo la lupa (Todo, Excel, PDF, Word, Imágenes, Texto y ZIP), que se
     combinan con lo escrito; tocar otra vez el elegido lo quita.
   - **Cada resultado**: icono y color propios de su tipo, lo que coincide resaltado, carpeta,
     tamaño y fecha («hoy», «ayer», «12 mar»).
   - **Secciones** «Recientes» y «En el teléfono», con cuántos hay y el avance del recorrido.
   - **Ordenar** por coincidencia, por fecha o por tamaño.
   - **Sin resultados**: decirlo y ofrecer quitar el filtro.
   - Con el teclado abierto, los recientes que coinciden no deben tapar «En el teléfono»: hoy, con
     diez, hay que desplazar para llegar a lo del teléfono.
2. Animaciones cortas al salir los resultados y al elegir filtro, sin redibujar nada en reposo.
   Claro y oscuro, botones de 48 dp, Atrás quita primero la búsqueda y con 50.000 resultados solo
   se dibuja lo que se ve.
3. Probarlo en el móvil o, si no está, en el emulador, mirando las capturas en los dos temas, con
   `tests/android/view-phone-search.ps1` (receta en `SKILLS.md`, «Permiso para ver todo el
   teléfono»), que en el móvil solo deja a la vista los archivos de la prueba, y con archivos
   reales buscados en el navegador.

**Terminado cuando**: está en `main` y publicado, con su apartado en `novedades.md`.

**Al acabar**: regla 4 de "Prompts por partes" (`CLAUDE.md`). Siguiente:
`prompts/28-cambiar-nombre.md`.

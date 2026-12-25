# Informe de tests — feat/esqueleto-slint

- **Fecha**: 2026-12-25
- **Rama**: `feat/esqueleto-slint`
- **Commit**: `a99dd18` (código probado; después solo cambian el guion de Android y documentos)
- **Qué cambia**: primer workspace de Cargo (`prodocs-core` y `prodocs-app`), pantalla de inicio
  con Slint (barra superior, menú «Acerca de», caja de búsqueda y estado vacío; tema claro y
  oscuro), empaquetado con recursos de Android y compilación rápida para probar.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | También para Android (`cargo ndk … clippy`) |
| `cargo test --workspace` | ✅ | 19 tests, 19 pasan |
| Tests en Android (`tests/android/`) | ✅ | Móvil nubia NX769J (Android 16) y emulador `ProDOCS_API37`; APK *release* de 25,3 MB (dos arquitecturas); arranque en frío en el móvil: 152 ms |
| Prueba manual en la app | ✅ | Ver abajo |

Probado en el móvil, con el teclado real (Gboard en español):

- El teclado sale al tocar la caja; se escribió «canción ñandú» (tildes con pulsación larga).
- Intro cierra el teclado; ✕ borra y vuelve a abrirlo.
- Menú → «Acerca de ProDOCS».
- Atrás: con el menú o en «Acerca de» vuelve sin salir; con el teclado abierto solo lo
  cierra; en el inicio sale de la app.
- Tema oscuro, barra de estado y barra de gestos respetadas.

En el emulador: tema claro y cambio a oscuro con la app abierta.

No se han hecho pruebas de seguridad (decisión del usuario, 2026-12-25).

## Tests nuevos o modificados

- `prodocs-core`, `home`: el mensaje sin búsqueda, con solo espacios y citando una búsqueda con
  tildes y ñ.
- `prodocs-app`, `ui_tests` (16): pantalla de inicio; escribir tildes y ñ; borrar; llegar a
  «Acerca de» desde el menú; ningún texto nombra las herramientas; Atrás (menú, «Acerca de»,
  inicio, suelta, entrega doble y suelta perdida); botón de volver; zonas táctiles de 48 dp;
  nada bajo las barras del sistema ni el teclado; contraste en los dos temas.

Un test existente se cambió **a petición del usuario** (2026-12-25, "no pongas con qué está
hecha la apk"): el que exigía el logotipo de Slint en «Acerca de»
(`the_slint_attribution_is_reachable_from_the_top_menu`) se sustituyó por
`about_with_the_version_is_reachable_from_the_top_menu` y
`the_app_does_not_say_what_it_is_made_with`; los de Atrás reconocen «Acerca de» por su botón
«Volver» en vez de por el logotipo. Nada más se ha rebajado.

## Fallos y cómo se resolvieron

- Con el menú o «Acerca de», un Atrás cerraba la app. En el móvil una pulsación por tecla llega
  dos veces (pulsada, pulsada, soltada, soltada); ahora se usan las cuatro y solo se retrocede
  una vez. Tests `regresion_*` en rojo antes del arreglo.
- La compilación para Android no encontraba la plataforma `android-37.2`: se fija
  `ANDROID_JAR`.
- El guion de empaquetado, al añadir `-Fast`, partía `--release` en letras: corregido y
  comprobadas las dos formas.
- `run-on-emulator.ps1` no terminaba para quien lo llamaba mientras el emulador siguiera
  abierto (heredaba sus tuberías): ahora lo arranca dentro de `cmd`. Comprobado: sale con 0 y
  el emulador queda abierto.

## Veredicto

✅ Se fusiona con `main`.

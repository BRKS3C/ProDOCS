# Informe de tests — feat/actualizar-vistoso

- **Fecha**: 2026-12-26
- **Rama**: `feat/actualizar-vistoso`
- **Commit**: `90e15c9`
- **Qué cambia**: el botón «Actualizar» brilla a ratos, el aviso de la actualización lleva una
  barra de progreso y la app pide a Android que la vuelva a abrir al terminar.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | también `cargo ndk -t x86_64` |
| `cargo test --workspace` | ✅ | 709 tests, 709 pasan, 0 fallan |
| Tests en Android (`tests/android/`) | no se han pasado | los cambios no tocan abrir ni guardar |
| Prueba manual en la app | ✅ salvo la reapertura | emuladores Android 16 y 17; el móvil no estaba conectado |

Con la rama compilada como 0.9.9, contra la 0.10.0 publicada, en Android 16 (`ProDOCS_API36`):

- El botón brilla al salir y cada 5 s; entre brillos las capturas son idénticas byte a byte.
- La barra avanza al descargar (capturas al 27 % y al 69 %) y pasa a «Instalando» sin porcentaje.
- Tema claro y oscuro.
- Cancelar la pregunta de Android cierra el aviso.
- Al abrirla después de actualizarse salen las novedades.
- **La app no se reabre sola**, ni sin preguntar ni tras aceptar «¿Actualizar?»: Android lo
  bloquea («Background activity launch blocked», resultado 102).

En Android 17 (`ProDOCS_API37`), con el código anterior a la rama, la app sí se reabre: la relanza
el propio sistema. De ahí que el informe de `feat-actualizarse-sola` dijera que volvía a abrirse.

## Tests nuevos o modificados

- `prodocs_core::update`: porcentaje, aviso del progreso al leer y al escribir, y cuándo pedir que
  se reabra.
- `ui_tests/update.rs`: la barra con y sin porcentaje, cómo se rellena y se vacía, el aviso
  cerrado, y que el botón brilla a ratos sin moverse.

Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- Al pasar a «sin porcentaje» el relleno se encogía poco a poco: test
  `what_was_filled_is_gone_at_once_when_the_percentage_is_no_longer_known` y arreglo.
- La reapertura en Android 16 no tiene arreglo sin un permiso nuevo, que es cosa del usuario
  (`PLANS.md`, «Botón "Actualizar"»). El aviso ya no la promete.

## Veredicto

✅ Se fusiona con `main`. Queda sin cumplir que la app se reabra sola hasta Android 16.

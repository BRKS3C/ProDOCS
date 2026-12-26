# Informe de tests — feat/actualizar-boton

- **Fecha**: 2026-12-26
- **Rama**: `feat/actualizar-boton`
- **Commit**: ver la fusión
- **Qué cambia**: botón «Actualizar» junto al menú cuando hay versión nueva, y mensaje con las
  novedades, una vez, tras actualizarse. Las notas de cada versión publicada salen del mismo
  archivo.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | también para `x86_64-linux-android` |
| `cargo test --workspace` | ✅ | 697 tests, 697 pasan, 0 fallan |
| Tests en Android (`tests/android/`) | no aplica | ningún guion cubre la actualización |
| Prueba manual en la app | ✅ | emulador `ProDOCS_API37`, ver abajo; el móvil no estaba conectado |

En el emulador, con APK `arm64-v8a` de prueba (`-Fast`) y la 0.9.0 publicada:

- 0.9.0 publicada y, encima, el código nuevo como 0.10.0: sale «Novedades de la versión 0.10.0»;
  cerrada, al volver a abrir no sale.
- El código nuevo como 0.8.0, recién instalado: sin novedades; botón junto a los tres puntos.
- Rechazada la pregunta automática de Android, el botón sigue y al tocarlo vuelve a pedirla; con
  el permiso dado y «Update», queda la 0.9.0.
- Rechazada, reabierta y sin red: al tocar el botón dice que no se ha podido descargar.
- Con el permiso ya dado: al tocarlo avisa de la descarga e instala sin preguntar, con la app a la
  vista.

Lo publicado (la 0.10.0 compilada para publicar) se prueba después de publicar: el resultado va
en `PROGRESS.md`.

## Tests nuevos o modificados

- `prodocs_core::update`: qué hacer al tocar el botón.
- `prodocs_core::news`: qué novedades tocan según la versión vista, la instalada y si es una
  actualización.
- `ui_tests/update.rs`: el botón solo con versión nueva y junto al menú, el aviso sobre la
  actualización, las novedades una vez y en el inicio, y que muchas no sacan el botón de la
  pantalla.
- `tests/integration/news.rs`: la versión actual tiene sus novedades y son las que se publican.

Ningún test que ya existiera se ha cambiado.

## Fallos y cómo se resolvieron

Los dos eran del montaje de tests nuevos, corregidos sin cambiar lo que esperan:

- Los tests de pantalla que abren la app dos veces preparaban dos veces la plataforma de pruebas.
- El test de integración pedía las novedades «sin nada apuntado», que empieza después de la 0.9.0
  y dejaba fuera la propia 0.9.0; uno de pantalla pasaba sin enseñar nada por lo mismo.

## Veredicto

✅ Se fusiona con `main`.

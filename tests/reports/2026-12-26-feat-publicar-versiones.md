# Informe de tests — feat/publicar-versiones

- **Fecha**: 2026-12-26
- **Rama**: `feat/publicar-versiones`
- **Commit**: `21e39b2`
- **Qué cambia**: la versión sale de `Cargo.toml` (0.2.0), el APK se firma con la clave propia y
  `tools/publish-release.ps1` publica cada versión como *release*.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | y en Android (`x86_64`) |
| `cargo test --workspace` | ✅ | 433 tests, 433 pasan |
| Tests en Android (`tests/android/`) | ✅ | `run-on-emulator.ps1` en `ProDOCS_API37`: el APK `arm64-v8a` instala y arranca en frío |
| Prueba manual en la app | ✅ | captura del inicio |

El APK: 14 MB, `versionCode` 200, `versionName` 0.2.0, firmado (v2 y v3) con la clave propia y
sin rutas del PC.

## Tests nuevos o modificados

- `el_manifiesto_no_repite_la_version`: la versión solo está en `Cargo.toml`.
- `el_numero_de_version_siempre_crece`: mayor·10000 + menor·100 + parche.
- `no_vale_una_version_que_romperia_el_orden`: tramos de tres cifras y formas raras.
- `sin_decirle_ninguna_toma_la_de_cargo_toml`.

Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- El primer lanzamiento en el emulador dio «color central E8EAF2, se esperaba FFFFFF»: el color
  se lo pedí yo al guion sin haberlo mirado. La captura muestra la app bien; no se ha cambiado
  ni la app ni ningún test.

## Publicación

Se comprueba tras fusionar (`PROGRESS.md`). En la rama, `publish-release.ps1` se niega a
publicar, como debe: «Se publica desde main».

## Veredicto

✅ Se fusiona con `main`.

# Informe de tests — feat/imagen-ver

- **Fecha**: 2026-12-26
- **Rama**: `feat/imagen-ver`
- **Commit**: el de la rama al fusionar
- **Qué cambia**: PNG, JPEG, GIF, WebP y BMP se ven como imágenes (antes, en hexadecimal), de
  solo lectura.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | |
| `cargo test --workspace` | ✅ | 728 tests, 728 pasan, 0 fallan |
| Tests en Android (`tests/android/view-image.ps1`) | ✅ | emulador `ProDOCS_API37`, 10 de 10; el móvil no estaba conectado |
| Prueba manual en la app | ✅ | capturas miradas; además, una foto de 50 megapíxeles |

Medido en el emulador:

- Foto de 4000 × 3000 guardada de lado: 130-170 ms hasta tenerla derecha; la app, en 97 MB.
- Foto de 8160 × 6120 (50 megapíxeles): 785 ms, se ve reducida a 4618 × 3464; la app queda en
  unos 115 MB.
- APK `arm64-v8a`: de 21,40 MB (0.11.0) a 21,93 MB (**+0,53 MB**). Ninguna crate nueva:
  `THIRD_PARTY_NOTICES.md` se ha regenerado y no cambia.

## Tests nuevos o modificados

- `tests/integration/picture.rs` (10): cada formato se reconoce aunque el nombre mienta; un texto
  que empieza como una imagen sigue siendo texto; las ocho orientaciones de la cámara; las rotas
  se quedan en bytes y lo dicen; lo que va detrás de un JPEG no lo estropea; la enorme no se
  descodifica; la grande y la alargada se ven reducidas; de la animada, el primer fotograma; la
  transparencia se conserva.
- `crates/prodocs-app/src/ui_tests/picture.rs` (9): entera al abrirla y de solo lectura, sin caja
  de búsqueda; pellizcar, desplazar sin salirse y topes; una grande se amplía hasta sus puntos;
  al girar el móvil; Atrás y abrir otro archivo la sueltan; los avisos.
- `tests/android/view-image.ps1`: «Abrir con» y selector, ampliar, desplazar, rota y enorme.

Ningún test existente se ha cambiado.

## Fallos y cómo se resolvieron

- (ninguno)

## Veredicto

✅ Se fusiona con `main`.

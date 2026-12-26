# Informe de tests — refactor/quitar-hoja-de-ejemplo

- **Fecha**: 2026-12-26
- **Rama**: `refactor/quitar-hoja-de-ejemplo`
- **Commit**: `e2f1cd1`
- **Qué cambia**: se quita la «Hoja de ejemplo» (opción del menú y pantalla), a petición del
  usuario.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | también para `arm64-v8a` |
| `cargo test --workspace` | ✅ | 417 tests, 417 pasan, 0 fallan |
| Tests en Android (`tests/android/`) | no aplica | los guiones no usaban la hoja, salvo el que la medía, borrado |
| Prueba manual en la app | ✅ | móvil: la app arranca y el menú ya no la ofrece |

## Tests nuevos o modificados

- `the_menu_has_no_sample_sheet`: el menú no ofrece la hoja. Falló antes de quitarla.
- `the_search_follows_the_text_however_it_changes`,
  `the_search_of_the_start_screen_does_not_filter_a_file`,
  `each_change_of_the_search_of_a_file_starts_at_its_first_match` y
  `the_results_of_a_file_are_above_the_keyboard`: lo que se comprobaba sobre la hoja y no sobre
  el visor, ahora sobre el visor.

**Tests quitados**: los de la pantalla que se quita (`ui_tests.rs`, «La hoja» y «La búsqueda con
enfoque sobre la hoja»), porque el usuario pidió quitarla (2026-12-26). Ningún otro test cambia
lo que espera.

## Fallos y cómo se resolvieron

- (ninguno)

## Veredicto

✅ Se fusiona con `main`.

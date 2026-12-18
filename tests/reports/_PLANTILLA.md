# Informe de tests — <rama>

- **Fecha**: AAAA-MM-DD
- **Rama**: `feat/<nombre>`
- **Commit**: `<hash corto>`
- **Qué cambia**: una o dos frases sobre la función o la modificación.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ / ❌ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ / ❌ | |
| `cargo test --workspace` | ✅ / ❌ | N tests, N pasan, N fallan |
| Tests en Android (`tests/android/`) | ✅ / ❌ / no aplica | dispositivo o emulador usado |
| Prueba manual en la app | ✅ / ❌ / no aplica | qué se probó |

## Tests nuevos o modificados

- `nombre_del_test`: qué comprueba

## Fallos y cómo se resolvieron

- (ninguno)

## Veredicto

✅ Se fusiona con `main` / ❌ No se fusiona: motivo

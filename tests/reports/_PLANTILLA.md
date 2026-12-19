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

Se adapta el programa a los tests, no los tests al programa (`CLAUDE.md`, "Regla de oro"). Si
se cambió lo que espera un test existente, o un fixture o un golden: cuál, por qué estaba mal
y cuándo lo aprobó el usuario. Si no, "ningún test existente se ha cambiado".

## Fallos y cómo se resolvieron

- (ninguno)

## Veredicto

✅ Se fusiona con `main` / ❌ No se fusiona: motivo

# tests/ — Pruebas de ProDOCS

Toda función nueva o modificación se testea aquí **antes** de fusionarse con `main`, la
aplicación oficial. La política completa está en `CLAUDE.md`, en "Regla de oro".

Los tests comprueban que **las funciones de la app funcionan bien**. No se hacen pruebas de
seguridad (decisión del usuario, 2026-12-25).

**Se adapta el programa a los tests, no los tests al programa** (decisión del usuario,
2026-12-19), para que los tests sean efectivos y reales:

- Lo que espera cada test sale de los requisitos (`PLANS.md`), no de lo que el código hace en
  ese momento.
- Si un test falla, se arregla el programa. No se cambia lo que espera ni se rebaja su
  exigencia para que pase (por ejemplo, aceptar bytes distintos en un test de ida y vuelta).
- Los fixtures y los golden no se retocan para que la app los acierte.
- Un test que se crea erróneo solo se cambia con la aprobación explícita del usuario, y el
  motivo se anota en el informe de `reports/`.

Detalle en `CLAUDE.md`, "Se adapta el programa a los tests, no los tests al programa".

## Estructura

| Carpeta | Qué contiene | Cómo se ejecuta |
| --- | --- | --- |
| `integration/` | Tests que combinan varios módulos (detectar formato → abrir → editar → guardar) | `cargo test --workspace` |
| `roundtrip/` | Tests de ida y vuelta: abrir y guardar sin tocar nada debe producir los **mismos bytes**; editar una parte no debe alterar el resto | `cargo test --workspace` |
| `android/` | Tests en emulador: UI, "Abrir con", selector de archivos, permisos. Guiones con `adb` que instalan el APK, ejecutan el caso, toman capturas y revisan `logcat` | emulador AVD `ProDOCS_API<nivel>` (ver `SKILLS.md`, "Android") |
| `fixtures/` | Archivos de entrada de ejemplo, organizados por categoría | los usan los tests de arriba |
| `examples/` | Programas que generan fixtures y miden tiempos | `cargo run -p prodocs-tests --example <nombre>` |
| `golden/` | Salidas esperadas (texto extraído, árbol del documento, render) para comparar | los usan los tests de arriba |
| `reports/` | Un informe por cada ejecución de tests previa a una fusión | se escriben a mano o con un script |

Los **tests unitarios** no van aquí. En Rust viven junto al código que prueban, en un módulo
`#[cfg(test)] mod tests` dentro del mismo archivo.

`integration/` y `roundtrip/` son destinos del crate `prodocs-tests` (`Cargo.toml` de esta
carpeta), miembro del workspace: `cargo test --workspace` los ejecuta junto a todo lo demás.
Una carpeta nueva se añade allí como otro `[[test]]`.

## Convenciones

- **Nombres de los tests**: describen el comportamiento.
  Ejemplo: `csv_con_punto_y_coma_se_detecta_el_separador`.
- **Fixtures**: `fixtures/<categoría>/<formato>/<descripción>.<ext>`.
  Ejemplo: `fixtures/data/csv/punto-y-coma-utf8-bom.csv`. Su origen y licencia se anotan en
  `fixtures/README.md`.
- **Golden**: misma ruta que el fixture del que salen, con la extensión de la salida.
  Ejemplo: `golden/data/csv/punto-y-coma-utf8-bom.json`.
- **Informes**: `reports/AAAA-MM-DD-<rama>.md`, a partir de `reports/_PLANTILLA.md`.
- **Bugs**: cada bug arreglado deja un test que lo reproduce, con el nombre
  `regresion_<descripción>`.

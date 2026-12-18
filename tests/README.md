# tests/ — Pruebas de ProDOCS

Toda función nueva o modificación se testea aquí **antes** de fusionarse con `main`, la
aplicación oficial. La política completa está en `CLAUDE.md`, en "Regla de oro".

## Estructura

| Carpeta | Qué contiene | Cómo se ejecuta |
| --- | --- | --- |
| `integration/` | Tests que combinan varios módulos (detectar formato → abrir → editar → guardar) | `cargo test --workspace` |
| `roundtrip/` | Tests de ida y vuelta: abrir y guardar sin tocar nada debe producir los **mismos bytes**; editar una parte no debe alterar el resto | `cargo test --workspace` |
| `android/` | Tests en emulador: UI, "Abrir con", selector de archivos, permisos. Guiones con `adb` que instalan el APK, ejecutan el caso, toman capturas y revisan `logcat` | emulador AVD `ProDOCS_API<nivel>` (ver `SKILLS.md`, "Android") |
| `fixtures/` | Archivos de entrada de ejemplo, organizados por categoría | los usan los tests de arriba |
| `golden/` | Salidas esperadas (texto extraído, árbol del documento, render) para comparar | los usan los tests de arriba |
| `reports/` | Un informe por cada ejecución de tests previa a una fusión | se escriben a mano o con un script |

Los **tests unitarios** no van aquí. En Rust viven junto al código que prueban, en un módulo
`#[cfg(test)] mod tests` dentro del mismo archivo.

Cuando exista el workspace de Cargo, `integration/` y `roundtrip/` se compilarán como un crate
miembro del workspace (por ejemplo `prodocs-tests`), para que `cargo test --workspace` los
ejecute junto a todo lo demás.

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

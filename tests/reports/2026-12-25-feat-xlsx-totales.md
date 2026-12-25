# Informe de tests — feat/xlsx-totales

- **Fecha**: 2026-12-25
- **Rama**: `feat/xlsx-totales`
- **Commit**: `eadfea5`
- **Qué cambia**: al cambiar una celda, `prodocs-core` pone al día las fórmulas que dependen de
  ella y dice lo que no ha podido calcular (`Workbook::change`). Todavía sin interfaz.

## Resultados

| Comprobación | Resultado | Notas |
| --- | --- | --- |
| `cargo fmt --all -- --check` | ✅ | |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | |
| `cargo test --workspace` | ✅ | 379 tests, 379 pasan, 0 fallan (119 de la app, 189 del núcleo, 36 de integración y 35 de ida y vuelta) |
| Tests en Android (`tests/android/`) | no aplica | No cambia la interfaz ni la integración con Android |
| Copias de los cuadrantes reales | ✅ | 198 celdas cambiadas. Todos los totales cuadran con una cuenta aparte en Python: 606 `SUM` y 596 sumas con `+`; otras 56 dan `#¡VALOR!`, como en Excel, porque leen una «V» escrita en la prueba. Ninguna fórmula sin calcular; 5 ms como mucho por cambio. Solo se imprimieron números y las copias se borraron |

**No probado**: abrirlo con Excel (este PC no lo tiene).

## Tests nuevos o modificados

- `crates/prodocs-core/src/xlsx/calc.rs` (17, nuevos): `SUM`, operadores, totales de totales y
  cadenas largas, fórmulas compartidas, `COUNTIF`, otras hojas, columnas y filas enteras, lo que
  no se sabe calcular, matrices y tablas de datos, círculos, lo que sale igual, horas como
  texto, errores, textos y lo que conserva la celda recalculada.
- `tests/roundtrip/xlsx.rs` (3, nuevos): en el cuadrante sintético quedan al día el total de la
  persona, el del día, el de todos y el recuento de vacaciones, y no cambia nada más.

Se adapta el programa a los tests, no los tests al programa. Ningún test existente se ha
cambiado.

## Fallos y cómo se resolvieron

- `con_prefijos_de_espacio_de_nombres` (ya existía): la primera versión copiaba también los
  textos (`=A1` pasaba a decir «hola») y el test espera que esa celda conserve su valor. Se
  cambió el programa: los textos no se calculan y se avisa. El borrador de un test nuevo, aún
  sin guardar, pedía lo contrario y se sustituyó por
  `los_textos_no_se_calculan_y_lo_que_los_copia_se_avisa`.

## Veredicto

✅ Se fusiona con `main`

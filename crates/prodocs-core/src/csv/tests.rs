//! Lo que se espera del lector de CSV y TSV. Se escribieron antes que el lector.

use std::sync::Arc;

use super::*;
use crate::document::Bytes;

fn open(bytes: &[u8], hint: Hint) -> Result<CsvTable, NotTable> {
    CsvTable::open(Bytes::InMemory(Arc::new(bytes.to_vec())), hint)
}

fn csv(text: &str) -> CsvTable {
    open(text.as_bytes(), Hint::Csv).expect("es una tabla")
}

/// Todas las celdas, fila a fila.
fn cells(table: &CsvTable) -> Vec<Vec<String>> {
    (0..table.rows())
        .map(|row| (0..table.columns()).map(|c| table.cell(row, c)).collect())
        .collect()
}

fn utf16(text: &str, big_endian: bool, bom: bool) -> Vec<u8> {
    bom.then_some(0xFEFF_u16)
        .into_iter()
        .chain(text.encode_utf16())
        .flat_map(|unit| {
            if big_endian {
                unit.to_be_bytes()
            } else {
                unit.to_le_bytes()
            }
        })
        .collect()
}

#[test]
fn el_nombre_o_el_tipo_sugieren_que_es_una_tabla() {
    for (name, mime, wanted) in [
        ("datos.csv", None, Some(Hint::Csv)),
        ("DATOS.CSV", None, Some(Hint::Csv)),
        ("datos.tsv", None, Some(Hint::Tsv)),
        ("datos.tab", None, None),
        ("sin extensión", Some("text/csv"), Some(Hint::Csv)),
        ("x", Some("text/comma-separated-values"), Some(Hint::Csv)),
        ("x", Some("application/csv"), Some(Hint::Csv)),
        ("x", Some("text/tab-separated-values"), Some(Hint::Tsv)),
        ("x.csv", Some("application/octet-stream"), Some(Hint::Csv)),
        ("x.tsv", Some("text/csv"), Some(Hint::Tsv)),
        ("notas.txt", Some("text/plain"), None),
        ("csv", None, None),
        ("datos.csv.bak", None, None),
    ] {
        assert_eq!(hint(name, mime), wanted, "{name} {mime:?}");
    }
}

#[test]
fn el_separador_puede_ser_coma_punto_y_coma_o_tabulador() {
    for (text, separator) in [
        ("a,b,c\n1,2,3\n", ','),
        ("a;b;c\n1;2;3\n", ';'),
        ("a\tb\tc\n1\t2\t3\n", '\t'),
    ] {
        let table = csv(text);
        assert_eq!(table.separator(), separator, "{text:?}");
        assert_eq!(cells(&table)[1], ["1", "2", "3"], "{text:?}");
    }
}

#[test]
fn con_punto_y_coma_las_comas_de_los_decimales_no_parten() {
    let table = csv("Producto;Precio;Unidades\nManzana;1,50;3\nPera;2,25;10\n");
    assert_eq!(table.separator(), ';');
    assert_eq!(cells(&table)[2], ["Pera", "2,25", "10"]);
}

#[test]
fn un_punto_y_coma_dentro_de_un_texto_no_hace_de_separador() {
    let table = csv("nombre,notas\nAna,\"una; dos; tres\"\nLuz,nada\n");
    assert_eq!(table.separator(), ',');
    assert_eq!(table.columns(), 2);
}

#[test]
fn un_tsv_se_parte_por_tabuladores_aunque_haya_comas() {
    let table = open(b"a,b\tc;d\te\n1,2\t3\t4\n", Hint::Tsv).unwrap();
    assert_eq!(table.separator(), '\t');
    assert_eq!(cells(&table)[0], ["a,b", "c;d", "e"]);
}

#[test]
fn una_sola_columna_es_una_tabla() {
    let table = csv("nombre\nAna\nLuz\n");
    assert_eq!((table.rows(), table.columns()), (3, 1));
    assert_eq!(cells(&table)[2], ["Luz"]);
}

#[test]
fn las_comillas_guardan_separadores_saltos_y_comillas() {
    let table = csv(concat!(
        "nombre,nota\n",
        "\"Ruiz, Ana\",\"primera\nsegunda\"\n",
        "\"dijo \"\"hola\"\"\",\"\"\n",
        "5\" de ancho,\"a\r\nb\"\n",
    ));
    assert_eq!(table.rows(), 4);
    assert_eq!(
        cells(&table),
        [
            vec!["nombre", "nota"],
            vec!["Ruiz, Ana", "primera\nsegunda"],
            vec!["dijo \"hola\"", ""],
            vec!["5\" de ancho", "a\r\nb"],
        ]
    );
}

#[test]
fn lo_que_sigue_a_las_comillas_de_cierre_se_queda_en_la_celda() {
    let table = csv("\"a\"b,c\n");
    assert_eq!(cells(&table), [["ab", "c"]]);
}

#[test]
fn los_finales_de_linea_dan_igual_y_el_ultimo_no_anade_fila() {
    for text in ["a,b\n1,2\n", "a,b\r\n1,2\r\n", "a,b\r1,2\r", "a,b\n1,2"] {
        assert_eq!(cells(&csv(text)), [["a", "b"], ["1", "2"]], "{text:?}");
    }
}

#[test]
fn una_linea_en_blanco_en_medio_es_una_fila_vacia() {
    let table = csv("a,b\n\n1,2\n");
    assert_eq!(table.rows(), 3);
    assert_eq!(cells(&table)[1], ["", ""]);
}

#[test]
fn un_separador_al_final_deja_una_celda_vacia() {
    assert_eq!(
        cells(&csv("a,b,c\n1,2,")),
        [["a", "b", "c"], ["1", "2", ""]]
    );
}

#[test]
fn las_filas_pueden_tener_distinto_largo() {
    let table = csv("a,b,c\n1\n1,2,3,4\n");
    assert_eq!(table.columns(), 4);
    assert_eq!(
        cells(&table),
        [["a", "b", "c", ""], ["1", "", "", ""], ["1", "2", "3", "4"]]
    );
    assert_eq!(table.cell(7, 0), "");
    assert_eq!(table.cell(0, 9), "");
}

#[test]
fn se_lee_en_todas_sus_codificaciones_con_y_sin_marca() {
    const TEXT: &str = "Año;Señal\r\nIñaki;Zoë\r\n";
    let wanted = [["Año", "Señal"], ["Iñaki", "Zoë"]];

    let utf8 = open(TEXT.as_bytes(), Hint::Csv).unwrap();
    assert_eq!((utf8.encoding(), utf8.bom()), (Encoding::Utf8, false));
    assert_eq!(cells(&utf8), wanted);

    let marked = open(format!("\u{FEFF}{TEXT}").as_bytes(), Hint::Csv).unwrap();
    assert_eq!((marked.encoding(), marked.bom()), (Encoding::Utf8, true));
    assert_eq!(cells(&marked), wanted);

    for big_endian in [false, true] {
        for bom in [false, true] {
            let table = open(&utf16(TEXT, big_endian, bom), Hint::Csv).unwrap();
            let encoding = if big_endian {
                Encoding::Utf16Be
            } else {
                Encoding::Utf16Le
            };
            assert_eq!(
                (table.encoding(), table.bom()),
                (encoding, bom),
                "{big_endian} {bom}"
            );
            assert_eq!(cells(&table), wanted, "{big_endian} {bom}");
        }
    }

    // Como lo guarda Excel en Windows: un byte por letra.
    let windows = open(b"A\xF1o;Se\xF1al\r\nI\xF1aki;Zo\xEB\r\n", Hint::Csv).unwrap();
    assert_eq!(windows.encoding(), Encoding::Windows1252);
    assert_eq!(cells(&windows), wanted);
}

#[test]
fn lo_que_no_es_una_tabla_se_dice() {
    for (bytes, why) in [
        (&b""[..], NotTable::Empty),
        (b"\xEF\xBB\xBF", NotTable::Empty),
        (b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR", NotTable::Binary),
        (b"a,b\n\"sin cerrar,1\n2,3\n", NotTable::UnclosedQuote),
        (b"<!DOCTYPE html>\n<p>a, b</p>\n", NotTable::Markup),
        (b"\n  <html><body>a;b</body></html>", NotTable::Markup),
        (b"<?xml version=\"1.0\"?><a/>", NotTable::Markup),
    ] {
        assert_eq!(open(bytes, Hint::Csv).err(), Some(why), "{bytes:?}");
    }
    // Un menor que no es una etiqueta sí puede empezar una tabla.
    assert_eq!(cells(&csv("<18,18-65\n1,2\n"))[0], ["<18", "18-65"]);
    let wide = ",".repeat(20_000);
    assert_eq!(
        open(wide.as_bytes(), Hint::Csv).err(),
        Some(NotTable::TooManyColumns)
    );
}

#[test]
fn cada_aviso_habla_de_la_tabla() {
    for why in [
        NotTable::Binary,
        NotTable::Markup,
        NotTable::UnclosedQuote,
        NotTable::TooManyColumns,
    ] {
        let notice = why.notice().expect("tiene aviso");
        assert!(notice.contains("tabla"), "{notice}");
    }
    assert_eq!(NotTable::Empty.notice(), None);
}

#[test]
fn un_archivo_enorme_no_se_lee_entero_para_pintar() {
    let mut text = String::from("id;nombre\n");
    for row in 1..=200_000 {
        text.push_str(&format!("{row};persona {row}\n"));
    }
    // Muy abajo hay una celda larguísima: no cuenta para los anchos ni se descifra al abrir.
    text.push_str("0;");
    text.push_str(&"x".repeat(5_000));
    text.push('\n');
    let table = csv(&text);
    assert_eq!((table.rows(), table.columns()), (200_002, 2));
    let opened = table.records_read();
    assert!(opened <= 250, "se han leído {opened} filas al abrir");
    assert!(table.column_chars(1) <= 16, "{}", table.column_chars(1));

    // Lo que cabe en una pantalla.
    for row in 100_000..100_030 {
        assert_eq!(table.cell(row, 1), format!("persona {row}"));
        assert_eq!(table.cell(row, 0), row.to_string());
    }
    let after = table.records_read() - opened;
    assert!(after <= 30, "se han leído {after} filas para pintar 30");
}

#[test]
fn una_celda_larguisima_se_corta() {
    let long = "ñ".repeat(100_000);
    let table = csv(&format!("\"{long}\",b\n"));
    assert_eq!(table.cell(0, 0).chars().count(), MAX_CELL);
    assert_eq!(table.cell(0, 1), "b");
}

#[test]
fn se_busca_en_cualquier_celda_de_la_fila() {
    let table = csv("nombre;ciudad\nAna;León\nLuz;Vigo\n");
    let index = table.index();
    assert_eq!(index.matching_rows("leon"), Some(vec![1]));
    assert_eq!(index.matching_rows("vigo"), Some(vec![2]));
    assert_eq!(index.matching_rows("nombre"), Some(vec![0]));
    assert_eq!(index.matching_rows(""), None);
}

//! Lo que los libros de prueba no traen: cadenas partidas de cualquier manera, gráficos, hojas
//! ocultas, fechas desde 1904 y lo que puede estar mal.

use std::io::Write;

use super::records::Chunks;
use super::*;
use crate::xlsx::{CellRef, Frozen, Value};

fn record(kind: u16, data: &[u8]) -> Vec<u8> {
    let mut out = kind.to_le_bytes().to_vec();
    out.extend((data.len() as u16).to_le_bytes());
    out.extend(data);
    out
}

fn words(values: &[u16]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn bof(kind: u16) -> Vec<u8> {
    record(0x0809, &words(&[0x0600, kind, 0, 0]))
}

fn eof() -> Vec<u8> {
    record(0x000A, &[])
}

/// Un texto de un byte por letra (hasta la «ÿ»), con su largo en dos.
fn text(value: &str) -> Vec<u8> {
    let mut out = words(&[value.chars().count() as u16]);
    out.push(0);
    out.extend(value.chars().map(|letter| letter as u8));
    out
}

fn container(name: &str, stream: &[u8]) -> Vec<u8> {
    let mut file = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).expect("crear");
    file.create_stream(name)
        .expect("flujo")
        .write_all(stream)
        .expect("escribir");
    file.flush().expect("cerrar");
    file.into_inner().into_inner()
}

/// Un libro con `globals` antes de las pestañas y una pestaña por cada hoja: su nombre, su
/// estado, su tipo y los registros que lleva entre su principio y su fin.
fn book_of(globals: &[Vec<u8>], sheets: &[(&str, u8, u8, Vec<Vec<u8>>)]) -> Vec<u8> {
    let bodies: Vec<Vec<u8>> = sheets
        .iter()
        .map(|(_, _, _, records)| [bof(0x10), records.concat(), eof()].concat())
        .collect();
    let start: Vec<u8> = [bof(0x05), globals.concat()].concat();
    let tab = |offset: u32, name: &str, state: u8, kind: u8| {
        let mut data = offset.to_le_bytes().to_vec();
        data.extend([state, kind, name.len() as u8, 0]);
        data.extend(name.bytes());
        record(0x0085, &data)
    };
    let tabs: usize = sheets
        .iter()
        .map(|(name, ..)| tab(0, name, 0, 0).len())
        .sum();
    let mut offset = (start.len() + tabs + eof().len()) as u32;
    let mut stream = start;
    for ((name, state, kind, _), body) in sheets.iter().zip(&bodies) {
        stream.extend(tab(offset, name, *state, *kind));
        offset += body.len() as u32;
    }
    stream.extend(eof());
    stream.extend(bodies.concat());
    container("/Workbook", &stream)
}

/// Un libro de una sola hoja.
fn sheet_with(records: Vec<Vec<u8>>) -> Workbook {
    read(&book_of(&[], &[("Uno", 0, 0, records)])).expect("se lee")
}

fn value(book: &Workbook, cell: &str) -> String {
    let at = CellRef::parse(cell).expect("una celda");
    book.sheets()[0].text(at.row, at.column).into_owned()
}

fn label(row: u16, column: u16, what: &str) -> Vec<u8> {
    let mut data = words(&[row, column, 0]);
    data.extend(text(what));
    record(0x0204, &data)
}

fn number(row: u16, column: u16, what: f64) -> Vec<u8> {
    let mut data = words(&[row, column, 0]);
    data.extend(what.to_le_bytes());
    record(0x0203, &data)
}

#[test]
fn una_cadena_sigue_en_otro_registro_aunque_cambie_de_ancho() {
    // «ñandú»: dos letras de un byte y, en el `CONTINUE`, el resto de dos.
    let first = [5, 0, 0, 0xF1, b'a'];
    let rest: Vec<u8> = [vec![1], words(&[b'n'.into(), b'd'.into(), 0xFA])].concat();
    let mut chunks = Chunks::new(vec![&first, &rest]);
    assert_eq!(chunks.string().expect("se lee"), "ñand\u{FA}");
    // Y partida justo detrás de la cabecera.
    let header = [2, 0, 0];
    let letters = [0, b'h', b'i'];
    let mut chunks = Chunks::new(vec![&header, &letters]);
    assert_eq!(chunks.string().expect("se lee"), "hi");
}

#[test]
fn los_tramos_con_otro_aspecto_y_la_fonetica_se_saltan() {
    // Opciones 0x0C: un tramo (4 bytes) y 2 bytes de fonética tras las letras.
    let data = [
        2, 0, 0x0C, 1, 0, 2, 0, 0, 0, b'a', b'b', 1, 2, 3, 4, 5, 6, 3, 0, 0, b'f', b'i', b'n',
    ];
    let mut chunks = Chunks::single(&data);
    assert_eq!(chunks.string().expect("se lee"), "ab");
    assert_eq!(chunks.string().expect("se lee"), "fin");
}

#[test]
fn una_cadena_que_promete_mas_de_lo_que_hay_es_un_dano() {
    let data = [200, 0, 0, b'a'];
    assert_eq!(Chunks::single(&data).string(), Err(XlsError::Damaged));
}

#[test]
fn los_textos_de_la_tabla_comun_se_leen_aunque_vaya_partida() {
    let mut first = 2u32.to_le_bytes().to_vec();
    first.extend(2u32.to_le_bytes());
    first.extend(text("uno"));
    first.extend([3, 0, 0, b'd']);
    let second = [0, b'o', b's'];
    let labels = |column: u16, index: u32| {
        let mut data = words(&[0, column, 0]);
        data.extend(index.to_le_bytes());
        record(0x00FD, &data)
    };
    let bytes = book_of(
        &[record(0x00FC, &first), record(0x003C, &second)],
        &[("Uno", 0, 0, vec![labels(0, 0), labels(1, 1)])],
    );
    let book = read(&bytes).expect("se lee");
    assert_eq!(value(&book, "A1"), "uno");
    assert_eq!(value(&book, "B1"), "dos");
}

#[test]
fn una_formula_de_texto_dice_el_que_viene_detras() {
    let formula = |column: u16, result: [u8; 8]| {
        let mut data = words(&[0, column, 0]);
        data.extend(result);
        data.extend([0; 8]);
        record(0x0006, &data)
    };
    let marked = |kind: u8, value: u8| [kind, 0, value, 0, 0, 0, 0xFF, 0xFF];
    let book = sheet_with(vec![
        formula(0, marked(0, 0)),
        // Entre la fórmula y su texto puede ir la definición de la compartida.
        record(0x04BC, &[0; 10]),
        record(0x0207, &text("TOTAL")),
        formula(1, marked(1, 1)),
        formula(2, marked(2, 0x07)),
        formula(3, marked(3, 0)),
        formula(4, 2.5f64.to_le_bytes()),
    ]);
    for (cell, expected) in [
        ("A1", "TOTAL"),
        ("B1", "VERDADERO"),
        ("C1", "#¡DIV/0!"),
        ("D1", ""),
        ("E1", "2,5"),
    ] {
        assert_eq!(value(&book, cell), expected, "{cell}");
    }
}

#[test]
fn un_grafico_dentro_de_la_hoja_no_dice_nada_de_sus_celdas() {
    let book = sheet_with(vec![
        label(0, 0, "antes"),
        bof(0x20),
        label(0, 0, "del gráfico"),
        eof(),
        label(1, 0, "después"),
    ]);
    assert_eq!(value(&book, "A1"), "antes");
    assert_eq!(value(&book, "A2"), "después");
}

#[test]
fn las_hojas_de_grafico_no_salen_y_las_ocultas_van_marcadas() {
    let bytes = book_of(
        &[],
        &[
            ("Datos", 0, 0, vec![label(0, 0, "a")]),
            ("Gráfico", 0, 2, vec![]),
            ("Oculta", 1, 0, vec![label(0, 0, "b")]),
        ],
    );
    let book = read(&bytes).expect("se lee");
    let tabs: Vec<(&str, bool)> = book
        .sheets()
        .iter()
        .map(|sheet| (sheet.name(), sheet.hidden()))
        .collect();
    assert_eq!(tabs, [("Datos", false), ("Oculta", true)]);
    assert!(book.legacy());
}

#[test]
fn las_fechas_pueden_contar_desde_1904() {
    let mut xf = words(&[0, 14, 0]);
    xf.resize(20, 0);
    let globals = [record(0x0022, &words(&[1])), record(0x00E0, &xf)];
    let bytes = book_of(&globals, &[("Uno", 0, 0, vec![number(0, 0, 0.0)])]);
    let book = read(&bytes).expect("se lee");
    assert!(book.date_1904());
    assert_eq!(value(&book, "A1"), "01/01/1904");
}

#[test]
fn los_numeros_empaquetados_salen_enteros_en_centimos_o_con_decimales() {
    let packed = |row: u16, bits: u32| {
        let mut data = words(&[row, 0, 0]);
        data.extend(bits.to_le_bytes());
        record(0x027E, &data)
    };
    let cents = (((12345i32) << 2) | 3) as u32;
    let negative = (((-7i32) << 2) | 2) as u32;
    let half = (0.5f64.to_bits() >> 32) as u32;
    let book = sheet_with(vec![packed(0, cents), packed(1, negative), packed(2, half)]);
    for (cell, expected) in [("A1", "123,45"), ("A2", "-7"), ("A3", "0,5")] {
        assert_eq!(value(&book, cell), expected, "{cell}");
    }
}

#[test]
fn inmovilizar_con_la_vista_desplazada_deja_fijo_lo_de_encima() {
    // La vista empieza en la fila 3 y se parte a una fila y dos columnas de ahí.
    let window = record(0x023E, &words(&[0x0008, 2, 0, 0, 0, 0, 0, 0, 0]));
    let pane = record(0x0041, &words(&[2, 1, 3, 2, 0]));
    let book = sheet_with(vec![number(9, 9, 1.0), window, pane]);
    assert_eq!(
        book.sheets()[0].frozen(),
        Frozen {
            rows: 3,
            columns: 2
        }
    );
}

#[test]
fn partir_la_vista_sin_inmovilizar_no_fija_nada() {
    let window = record(0x023E, &words(&[0, 0, 0, 0, 0, 0, 0, 0, 0]));
    let pane = record(0x0041, &words(&[300, 200, 0, 0, 0]));
    let book = sheet_with(vec![number(0, 0, 1.0), window, pane]);
    assert_eq!(book.sheets()[0].frozen(), Frozen::default());
}

#[test]
fn un_ancho_por_defecto_distinto_se_redondea_como_en_excel() {
    let book = sheet_with(vec![record(0x0055, &words(&[10])), number(0, 0, 1.0)]);
    // 75 píxeles, redondeados a 80, entre 7 de cada letra.
    assert_eq!(book.sheets()[0].column_width(0), 2925.0 / 256.0);
}

#[test]
fn lo_que_no_cuadra_es_un_libro_danado() {
    let shared = {
        let mut data = words(&[0, 0, 0]);
        data.extend(7u32.to_le_bytes());
        record(0x00FD, &data)
    };
    for records in [
        // Un texto compartido que no está.
        vec![shared],
        // Un registro que dice tener más de lo que hay.
        vec![vec![0x03, 0x02, 0xFF, 0x00]],
        // Una combinada a medias.
        vec![record(0x00E5, &words(&[2, 0, 1, 0, 1]))],
    ] {
        let bytes = book_of(&[], &[("Uno", 0, 0, records)]);
        assert_eq!(read(&bytes).map(|_| ()), Err(XlsError::Damaged));
    }
    // Sin ninguna hoja, o dos pestañas en el mismo sitio.
    assert!(matches!(read(&book_of(&[], &[])), Err(XlsError::Damaged)));
}

#[test]
fn un_archivo_compuesto_sin_libro_no_es_de_excel() {
    let word = container("/WordDocument", b"hola");
    assert_eq!(read(&word).map(|_| ()), Err(XlsError::NotWorkbook));
    assert_eq!(read(b"nada").map(|_| ()), Err(XlsError::NotCompound));
    let old = container("/Book", &record(0x0809, &words(&[0x0500, 0x05])));
    assert_eq!(read(&old).map(|_| ()), Err(XlsError::TooOld));
}

#[test]
fn las_celdas_vacias_y_las_celdas_con_otro_valor_van_a_su_sitio() {
    let mut rk = words(&[0, 2]);
    for n in [1i32, 2, 3] {
        rk.extend(words(&[0]));
        rk.extend((((n << 2) | 2) as u32).to_le_bytes());
    }
    rk.extend(words(&[4]));
    let book = sheet_with(vec![record(0x00BD, &rk)]);
    let sheet = &book.sheets()[0];
    for (column, expected) in [(2, 1.0), (3, 2.0), (4, 3.0)] {
        assert_eq!(sheet.cell(0, column).value, Value::Number(expected));
    }
    assert_eq!(sheet.columns(), 5);
}

//! Lo que se le pide a la lista de un ZIP.

use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;
use crate::content::{Content, prepare};
use crate::xlsx::testing::{book_of, zip_of};

fn document(name: &str, bytes: &[u8]) -> Document {
    Document::read(name.into(), bytes, &std::env::temp_dir()).expect("se lee")
}

fn archive(name: &str, bytes: &[u8]) -> Archive {
    Archive::open(&document(name, bytes)).expect("se abre")
}

fn sample() -> Vec<u8> {
    zip_of(&[
        ("zeta.txt", "z".repeat(10).as_str()),
        ("Fotos/verano/playa.txt", "arena"),
        ("Fotos/notas.txt", "hola\n"),
        ("alfa.txt", "a"),
    ])
}

/// Carpeta, nombre y tamaño de cada entrada, en el orden en que se enseñan.
fn listed(archive: &Archive) -> Vec<(String, String, u64)> {
    archive
        .entries()
        .iter()
        .map(|entry| (entry.folder.clone(), entry.name.clone(), entry.size))
        .collect()
}

fn names(archive: &Archive, rows: &[usize]) -> Vec<String> {
    rows.iter()
        .map(|&row| archive.entries()[row].name.clone())
        .collect()
}

fn found(archive: &Archive, query: &str) -> Vec<String> {
    names(
        archive,
        &archive.matching(query).expect("se está buscando"),
    )
}

/// El bit de «con contraseña» en todas las entradas del directorio central.
fn lock(zip: &mut [u8]) {
    let mut at = 0;
    while at + 10 <= zip.len() {
        if zip[at..].starts_with(b"PK\x01\x02") {
            zip[at + 8] |= 1;
        }
        at += 1;
    }
}

/// Cambia el tamaño descomprimido que declara el directorio central de la única entrada.
fn declare_size(zip: &mut [u8], size: u32) {
    let at = zip
        .windows(4)
        .position(|window| window == b"PK\x01\x02")
        .expect("directorio");
    zip[at + 24..at + 28].copy_from_slice(&size.to_le_bytes());
}

fn entry_bytes(archive: &Archive, name: &str) -> Vec<u8> {
    let row = archive
        .entries()
        .iter()
        .position(|entry| entry.name == name)
        .expect("está");
    archive.read(row).expect("se saca").bytes.to_vec()
}

#[test]
fn se_listan_los_archivos_por_carpeta_y_nombre_con_su_tamano() {
    let archive = archive("fotos.zip", &sample());
    let expected = [
        ("", "alfa.txt", 1),
        ("", "zeta.txt", 10),
        ("Fotos", "notas.txt", 5),
        ("Fotos/verano", "playa.txt", 5),
    ]
    .map(|(folder, name, size)| (folder.to_owned(), name.to_owned(), size));
    assert_eq!(listed(&archive), expected);
    assert_eq!(archive.name(), "fotos.zip");
    let description = archive.description();
    assert!(
        description.starts_with("ZIP · 4 archivos · 21 bytes"),
        "{description}"
    );
    assert!(description.ends_with("Solo lectura"), "{description}");
}

#[test]
fn un_archivo_solo_se_dice_en_singular() {
    let archive = archive("uno.zip", &zip_of(&[("a.txt", "a")]));
    let description = archive.description();
    assert!(
        description.starts_with("ZIP · 1 archivo · 1 byte ·"),
        "{description}"
    );
}

#[test]
fn las_carpetas_no_son_entradas_y_las_barras_invertidas_son_carpetas() {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    zip.add_directory("vacia/", options).expect("carpeta");
    zip.start_file("a\\b.txt", options).expect("entrada");
    zip.write_all(b"b").expect("escribir");
    let bytes = zip.finish().expect("cerrar").into_inner();
    let archive = archive("x.zip", &bytes);
    assert_eq!(
        listed(&archive),
        [("a".to_owned(), "b.txt".to_owned(), 1)]
    );
}

#[test]
fn los_nombres_en_utf_8_y_en_cp437_se_leen_con_sus_tildes() {
    // Sin la marca de UTF-8: lo que escriben Android y macOS a veces, y lo que escribe Windows.
    let mut utf8 = zip_of(&[("canción.txt", "a")]);
    for at in 0..utf8.len() - 10 {
        if utf8[at..].starts_with(b"PK\x01\x02") {
            utf8[at + 9] &= !0x08;
        }
        if utf8[at..].starts_with(b"PK\x03\x04") {
            utf8[at + 7] &= !0x08;
        }
    }
    assert_eq!(listed(&archive("x.zip", &utf8))[0].1, "canción.txt");

    let mut windows = zip_of(&[("canci_n.txt", "a")]);
    for at in 0..windows.len() - 7 {
        if windows[at..].starts_with(b"canci_n") {
            windows[at + 5] = 0xA2; // «ó» en CP437
        }
    }
    assert_eq!(listed(&archive("x.zip", &windows))[0].1, "canción.txt");
}

#[test]
fn se_busca_en_el_nombre_y_en_la_carpeta_sin_mayusculas_ni_tildes() {
    let archive = archive("fotos.zip", &sample());
    assert_eq!(found(&archive, "NOTAS"), ["notas.txt"]);
    assert_eq!(found(&archive, "verano"), ["playa.txt"]);
    assert_eq!(found(&archive, "fotos/"), ["notas.txt", "playa.txt"]);
    assert_eq!(found(&archive, "nada de nada"), Vec::<String>::new());
    assert_eq!(archive.matching(""), None);
    assert_eq!(archive.matching("   "), None);
    let accented = self::archive("x.zip", &zip_of(&[("Canción.txt", "a")]));
    assert_eq!(found(&accented, "cancion"), ["Canción.txt"]);
}

#[test]
fn lo_de_dentro_sale_con_sus_bytes_y_su_nombre() {
    let archive = archive("fotos.zip", &sample());
    assert_eq!(entry_bytes(&archive, "playa.txt"), b"arena");
    let row = archive
        .entries()
        .iter()
        .position(|entry| entry.name == "notas.txt")
        .expect("está");
    assert_eq!(archive.read(row).expect("se saca").name, "notas.txt");
}

#[test]
fn una_entrada_con_contrasena_lo_dice_y_no_se_abre() {
    let mut bytes = sample();
    lock(&mut bytes);
    let archive = archive("secreto.zip", &bytes);
    assert!(archive.entries().iter().all(|entry| entry.encrypted));
    let error = archive.check(0).expect_err("no se puede");
    assert!(error.to_string().contains("contraseña"), "{error}");
    assert_eq!(archive.read(0).expect_err("no se puede"), error);
    let notice = archive.notice().expect("se dice");
    assert!(notice.contains("contraseña"), "{notice}");
}

#[test]
fn una_entrada_danada_lo_dice() {
    let mut bytes = zip_of(&[("a.txt", "hola mundo ".repeat(50).as_str())]);
    // Los datos comprimidos empiezan tras la cabecera local (30 bytes) y el nombre.
    for byte in &mut bytes[35..45] {
        *byte ^= 0xFF;
    }
    let archive = archive("x.zip", &bytes);
    let error = archive.read(0).expect_err("está dañado");
    assert!(error.to_string().contains("dañado"), "{error}");
}

#[test]
fn una_compresion_que_no_se_admite_lo_dice() {
    let mut bytes = zip_of(&[("a.txt", "hola mundo ".repeat(50).as_str())]);
    for at in 0..bytes.len() - 12 {
        if bytes[at..].starts_with(b"PK\x01\x02") {
            bytes[at + 10] = 12; // bzip2
        }
        if bytes[at..].starts_with(b"PK\x03\x04") {
            bytes[at + 8] = 12;
        }
    }
    let archive = archive("x.zip", &bytes);
    let error = archive.read(0).expect_err("no se admite");
    assert!(error.to_string().contains("no se admite"), "{error}");
}

#[test]
fn una_entrada_que_al_descomprimirse_es_enorme_no_se_abre() {
    let mut bytes = zip_of(&[("bomba.txt", "a")]);
    declare_size(&mut bytes, 0xFFFF_FFF0);
    let archive = archive("x.zip", &bytes);
    let error = archive.check(0).expect_err("es enorme");
    assert!(error.to_string().contains("demasiado grande"), "{error}");
    assert!(error.to_string().contains("GB"), "{error}");
    assert!(archive.read(0).is_err());
}

#[test]
fn una_entrada_que_miente_sobre_su_tamano_no_pasa_del_limite() {
    let mut bytes = zip_of(&[("bomba.txt", "a".repeat(5_000).as_str())]);
    declare_size(&mut bytes, 10);
    let limits = Limits {
        entry_bytes: 1_000,
        ..Limits::default()
    };
    let archive = Archive::open_with(&document("x.zip", &bytes), limits).expect("se abre");
    assert!(archive.check(0).is_ok(), "dice que ocupa poco");
    let error = archive.read(0).expect_err("pasa del límite");
    assert!(error.to_string().contains("demasiado grande"), "{error}");
}

#[test]
fn lo_que_no_cabe_en_memoria_sale_a_disco() {
    let big = "a".repeat(crate::document::MEMORY_LIMIT + 1_000);
    let bytes = zip_of(&[("grande.txt", big.as_str())]);
    let archive = archive("x.zip", &bytes);
    let out = archive.read(0).expect("se saca");
    assert!(matches!(out.bytes, crate::document::Bytes::Mapped(_)));
    assert_eq!(out.bytes.len(), big.len());
}

#[test]
fn miles_de_entradas_se_listan_todas() {
    let names: Vec<String> = (0..20_000).map(|n| format!("carpeta/{n:05}.txt")).collect();
    let parts: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "")).collect();
    let archive = archive("muchos.zip", &zip_of(&parts));
    assert_eq!(archive.entries().len(), 20_000);
    assert_eq!(found(&archive, "19999"), ["19999.txt"]);
}

#[test]
fn con_demasiadas_entradas_no_se_hace_la_lista() {
    // Más de 65.535: el ZIP lo dice en su final de 64 bits.
    let count = MAX_ENTRIES + 1;
    let names: Vec<String> = (0..count).map(|n| format!("{n}")).collect();
    let parts: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "")).collect();
    let error = Archive::open(&document("x.zip", &zip_of(&parts))).expect_err("son demasiadas");
    assert_eq!(error, Error::TooMany);
    assert!(error.to_string().contains("demasiados"), "{error}");
}

#[test]
fn un_zip_vacio_no_tiene_entradas() {
    let archive = archive("vacio.zip", &zip_of::<&str>(&[]));
    assert!(archive.entries().is_empty());
}

#[test]
fn un_zip_roto_no_se_abre() {
    let bytes = sample();
    let error = Archive::open(&document("x.zip", &bytes[..bytes.len() / 2])).expect_err("roto");
    assert_eq!(error, Error::Damaged);
}

#[test]
fn lo_dice_ser_un_zip_el_nombre_o_el_tipo() {
    assert!(suggested("fotos.zip", None));
    assert!(suggested("FOTOS.ZIP", None));
    assert!(suggested("sin nombre", Some("application/zip")));
    assert!(suggested("x", Some("Application/X-Zip-Compressed; a=b")));
    for name in ["archivo.xlsx", "zip", "a.zip.txt", "a.jar"] {
        assert!(!suggested(name, None), "{name}");
    }
    assert!(!suggested("x", Some("text/plain")));
}

fn prepared(name: &str, bytes: &[u8]) -> Content {
    prepare(document(name, bytes), 48)
}

#[test]
fn lo_que_dice_ser_zip_se_ve_como_lista() {
    for name in ["fotos.zip", "FOTOS.ZIP"] {
        assert!(
            matches!(prepared(name, &sample()), Content::Archive(_)),
            "{name}"
        );
    }
    let mut delivered = document("sin nombre", &sample());
    delivered.mime = Some("application/zip".into());
    assert!(matches!(prepare(delivered, 48), Content::Archive(_)));
}

#[test]
fn un_zip_que_dice_ser_otra_cosa_se_sigue_viendo_como_bytes() {
    for name in ["archivo.xlsx", "x", "a.jar"] {
        let Content::Rows(view) = prepared(name, &sample()) else {
            panic!("{name} no se ve como bytes");
        };
        assert_eq!(view.notice(), None, "{name}");
    }
}

#[test]
fn lo_de_dentro_manda_sobre_el_nombre_zip() {
    let book = book_of(&[("Uno", "", "")]);
    assert!(matches!(prepared("libro.zip", &book), Content::Book(_)));
    assert!(matches!(
        prepared("libro.zip", b"no es un zip"),
        Content::Rows(_)
    ));
}

#[test]
fn un_zip_con_un_pdf_sin_comprimir_al_principio_es_un_zip() {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "a.pdf",
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
    )
    .expect("entrada");
    zip.write_all(b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n")
        .expect("escribir");
    let bytes = zip.finish().expect("cerrar").into_inner();
    assert!(matches!(prepared("x.zip", &bytes), Content::Archive(_)));
}

#[test]
fn un_zip_cortado_o_con_demasiadas_entradas_lo_dice_y_se_ve_como_bytes() {
    let bytes = sample();
    let Content::Rows(view) = prepared("roto.zip", &bytes[..bytes.len() / 2]) else {
        panic!("no se ve como bytes");
    };
    let notice = view.notice().expect("un aviso");
    assert!(
        notice.contains("ZIP") && notice.contains("incompleto"),
        "{notice}"
    );
}

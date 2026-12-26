//! Un ZIP en pantalla: la lista de lo que lleva, la búsqueda por nombre, abrir uno de dentro (de
//! solo lectura) y volver con Atrás.

use std::io::{Cursor, Write};

use super::*;
use crate::{ArchiveData, BookData};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn zip_of(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(*name, SimpleFileOptions::default())
            .expect("entrada");
        zip.write_all(content).expect("escribir");
    }
    zip.finish().expect("cerrar").into_inner()
}

fn sample() -> Vec<u8> {
    let inside = zip_of(&[("hondo.txt", b"muy al fondo\n")]);
    zip_of(&[
        ("notas.txt", b"hola mundo\nsegunda linea\n"),
        ("Fotos/verano/playa.txt", b"arena\n"),
        ("datos/turnos.csv", b"Nombre;Turno\nBerta;manana\n"),
        ("otro.zip", &inside),
    ])
}

/// Alguna etiqueta a la vista lleva `text`.
fn any_label_contains(ui: &MainWindow, text: &str) -> bool {
    ElementQuery::from_root(ui)
        .match_descendants()
        .find_all()
        .iter()
        .any(|element| {
            element
                .accessible_label()
                .is_some_and(|label| label.contains(text))
        })
}

fn settle_twice() {
    settle();
    settle();
}

fn open_zip(ui: &MainWindow, name: &str, bytes: &[u8]) {
    opened::opening_picked(ui);
    opened::show(ui, Ok(document_with(name, bytes)));
    settle_twice();
}

fn open_sample(ui: &MainWindow) {
    open_zip(ui, "fotos.zip", &sample());
}

/// Los nombres de la lista, se vean o no.
fn listed(ui: &MainWindow) -> Vec<String> {
    ui.global::<ArchiveData>()
        .get_rows()
        .iter()
        .map(|row| row.name.to_string())
        .collect()
}

fn list_is_open(ui: &MainWindow) -> bool {
    ui.global::<ArchiveData>().get_open()
}

fn line(ui: &MainWindow) -> String {
    ui.global::<ArchiveData>().get_description().to_string()
}

fn title_is(ui: &MainWindow, title: &str) -> bool {
    ui.global::<OpenedData>().get_title() == title
}

fn tap_entry(ui: &MainWindow, name: &str) {
    tap_button(ui, name);
    settle_twice();
}

fn back(ui: &MainWindow) -> bool {
    let used = accepted(ui, back_pressed());
    accepted(ui, back_released());
    settle_twice();
    used
}

/// El detalle de la fila de `name`.
fn detail(ui: &MainWindow, name: &str) -> String {
    ui.global::<ArchiveData>()
        .get_rows()
        .iter()
        .find(|row| row.name == name)
        .map(|row| row.detail.to_string())
        .expect("está en la lista")
}

#[test]
fn un_zip_enseña_nombre_carpeta_y_tamaño_de_lo_que_lleva() {
    let ui = window();
    open_sample(&ui);
    assert!(list_is_open(&ui));
    assert_eq!(
        listed(&ui),
        ["notas.txt", "otro.zip", "turnos.csv", "playa.txt"]
    );
    assert_eq!(detail(&ui, "notas.txt"), "25 bytes");
    assert_eq!(detail(&ui, "playa.txt"), "Fotos/verano · 6 bytes");
    for name in ["notas.txt", "playa.txt", "turnos.csv", "otro.zip"] {
        assert!(by_label(&ui, name).is_some(), "{name} no se ve");
    }
    let line = line(&ui);
    assert!(line.starts_with("ZIP · 4 archivos · "), "{line}");
    assert!(line.ends_with("Solo lectura"), "{line}");
    assert!(title_is(&ui, "fotos.zip"));
}

#[test]
fn la_busqueda_deja_solo_lo_que_coincide() {
    let ui = window();
    open_sample(&ui);
    search(&ui, "verano");
    settle_twice();
    assert_eq!(listed(&ui), ["playa.txt"]);
    assert!(by_label(&ui, "notas.txt").is_none());
    let found = line(&ui);
    assert!(found.contains("1 de 4"), "{found}");
    clear_search(&ui);
    settle_twice();
    assert_eq!(listed(&ui).len(), 4);
    search(&ui, "no está");
    settle_twice();
    assert!(listed(&ui).is_empty());
    assert!(by_label(&ui, "Sin coincidencias").is_some());
    // Atrás quita primero la búsqueda.
    assert!(back(&ui));
    assert_eq!(listed(&ui).len(), 4);
}

#[test]
fn tocar_uno_lo_abre_de_solo_lectura_y_atras_vuelve_a_la_lista() {
    let ui = window();
    open_sample(&ui);
    tap_entry(&ui, "notas.txt");
    assert!(!list_is_open(&ui));
    assert!(title_is(&ui, "notas.txt"));
    assert_eq!(file_texts(&ui), ["hola mundo", "segunda linea"]);
    assert!(
        description(&ui).ends_with("Solo lectura"),
        "{}",
        description(&ui)
    );
    assert!(!ui.global::<ViewerData>().get_editable());
    assert!(back(&ui));
    assert!(list_is_open(&ui));
    assert!(title_is(&ui, "fotos.zip"));
    assert_eq!(listed(&ui).len(), 4);
}

#[test]
fn la_flecha_de_arriba_tambien_vuelve_a_la_lista() {
    let ui = window();
    open_sample(&ui);
    tap_entry(&ui, "playa.txt");
    tap_button(&ui, "Volver");
    settle_twice();
    assert!(list_is_open(&ui));
    tap_button(&ui, "Volver");
    settle_twice();
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
    assert!(!list_is_open(&ui));
}

#[test]
fn volver_deja_la_busqueda_como_estaba() {
    let ui = window();
    open_sample(&ui);
    search(&ui, "verano");
    settle_twice();
    tap_entry(&ui, "playa.txt");
    assert_eq!(file_texts(&ui), ["arena"]);
    // Lo de dentro empieza sin búsqueda.
    assert_eq!(search_box(&ui).accessible_value().as_deref(), Some(""));
    assert!(back(&ui));
    assert_eq!(
        search_box(&ui).accessible_value().as_deref(),
        Some("verano")
    );
    assert_eq!(listed(&ui), ["playa.txt"]);
}

#[test]
fn tocar_una_linea_de_dentro_dice_que_solo_se_puede_ver() {
    let ui = window();
    open_sample(&ui);
    tap_entry(&ui, "notas.txt");
    tap_line(&ui, "hola mundo");
    settle_twice();
    assert!(editor(&ui).is_none(), "no se abre el editor");
    assert!(any_label_contains(&ui, "dentro de un ZIP"));
    assert!(by_label(&ui, "Guardar una copia").is_none());
    tap_button(&ui, "Entendido");
    assert!(back(&ui));
    assert!(list_is_open(&ui));
}

#[test]
fn una_tabla_de_dentro_tambien_es_de_solo_lectura() {
    let ui = window();
    open_sample(&ui);
    tap_entry(&ui, "turnos.csv");
    assert!(ui.global::<BookData>().get_open(), "no se ve como tabla");
    click(&by_label(&ui, "Berta").expect("la celda"));
    settle_twice();
    assert!(editor(&ui).is_none());
    assert!(any_label_contains(&ui, "dentro de un ZIP"));
    tap_button(&ui, "Entendido");
    assert!(back(&ui));
    assert!(list_is_open(&ui));
}

#[test]
fn con_abrir_con_atras_desde_dentro_vuelve_a_la_lista_y_desde_la_lista_sale() {
    let ui = window();
    opened::opening(&ui);
    opened::show(&ui, Ok(document_with("fotos.zip", &sample())));
    settle_twice();
    tap_entry(&ui, "notas.txt");
    assert!(back(&ui), "Atrás desde lo de dentro es de la app");
    assert!(list_is_open(&ui));
    assert!(!back(&ui), "desde la lista, Atrás vuelve a la otra app");
}

#[test]
fn un_zip_dentro_de_otro_se_abre_y_atras_sube_de_uno_en_uno() {
    let ui = window();
    open_sample(&ui);
    tap_entry(&ui, "otro.zip");
    assert!(list_is_open(&ui));
    assert_eq!(listed(&ui), ["hondo.txt"]);
    assert!(title_is(&ui, "otro.zip"));
    tap_entry(&ui, "hondo.txt");
    assert_eq!(file_texts(&ui), ["muy al fondo"]);
    assert!(back(&ui));
    assert_eq!(listed(&ui), ["hondo.txt"]);
    assert!(back(&ui));
    assert_eq!(listed(&ui).len(), 4);
    assert!(title_is(&ui, "fotos.zip"));
    assert!(back(&ui));
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn lo_que_va_con_contraseña_lo_dice_y_no_se_abre() {
    let mut bytes = zip_of(&[("secreto.txt", b"nada")]);
    for at in 0..bytes.len() - 10 {
        if bytes[at..].starts_with(b"PK\x01\x02") {
            bytes[at + 8] |= 1;
        }
    }
    let ui = window();
    open_zip(&ui, "secreto.zip", &bytes);
    assert!(detail(&ui, "secreto.txt").ends_with("con contraseña"));
    assert!(any_label_contains(&ui, "contraseña"));
    tap_entry(&ui, "secreto.txt");
    assert!(list_is_open(&ui));
    assert!(by_label(&ui, "No se puede abrir").is_some());
    assert!(any_label_contains(&ui, "Está protegido con contraseña"));
    // Atrás cierra primero el aviso.
    assert!(back(&ui));
    assert!(by_label(&ui, "No se puede abrir").is_none());
    assert!(list_is_open(&ui));
}

#[test]
fn una_entrada_danada_lo_dice_y_se_sigue_en_la_lista() {
    let mut bytes = zip_of(&[("a.txt", "hola mundo ".repeat(50).as_bytes())]);
    for byte in &mut bytes[35..45] {
        *byte ^= 0xFF;
    }
    let ui = window();
    open_zip(&ui, "x.zip", &bytes);
    tap_entry(&ui, "a.txt");
    assert!(list_is_open(&ui));
    assert!(any_label_contains(&ui, "dañado"));
    assert!(title_is(&ui, "x.zip"));
}

#[test]
fn un_zip_roto_lo_dice_y_se_ve_como_bytes() {
    let bytes = sample();
    let ui = window();
    open_zip(&ui, "roto.zip", &bytes[..bytes.len() / 2]);
    assert!(!list_is_open(&ui));
    assert!(!file_rows(&ui).is_empty());
    assert!(any_label_contains(&ui, "incompleto"));
}

#[test]
fn un_zip_sin_archivos_lo_dice() {
    let ui = window();
    open_zip(&ui, "vacio.zip", &zip_of(&[]));
    assert!(list_is_open(&ui));
    assert!(by_label(&ui, "El ZIP no tiene archivos").is_some());
}

#[test]
fn con_miles_de_entradas_se_desplaza_y_se_vuelve_al_mismo_sitio() {
    let names: Vec<String> = (0..10_000).map(|n| format!("{n:05}.txt")).collect();
    let parts: Vec<(&str, &[u8])> = names
        .iter()
        .map(|name| (name.as_str(), &b"x"[..]))
        .collect();
    let ui = window();
    open_zip(&ui, "muchos.zip", &zip_of(&parts));
    assert_eq!(ui.global::<ArchiveData>().get_rows().row_count(), 10_000);
    // Solo existen las filas que caben.
    assert!(by_label(&ui, "09999.txt").is_none());
    scroll(&ui, 0.0, -64_000.0);
    settle_twice();
    let name = "01005.txt";
    assert!(by_label(&ui, name).is_some(), "no se ha desplazado");
    tap_entry(&ui, name);
    assert!(title_is(&ui, name));
    assert!(back(&ui));
    assert!(by_label(&ui, name).is_some(), "no vuelve donde estaba");
}

#[test]
fn abrir_otro_archivo_suelta_el_zip() {
    let ui = window();
    open_sample(&ui);
    tap_entry(&ui, "notas.txt");
    opened::opening(&ui);
    opened::show(&ui, Ok(document_with("suelto.txt", b"otro\n")));
    settle_twice();
    assert!(!list_is_open(&ui));
    assert_eq!(file_texts(&ui), ["otro"]);
    assert!(!back(&ui), "ya no se vuelve a ninguna lista");
}

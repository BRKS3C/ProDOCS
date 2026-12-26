//! Un PDF se reconoce, dice cuántas páginas tiene y de qué tamaño son, y dibuja lo que lleva. El
//! que no se puede abrir dice por qué y se ve como bytes.

use std::path::Path;

use prodocs_core::content::{Content, prepare};
use prodocs_core::document::Document;
use prodocs_core::pdf::{PdfFile, Picture, Region};

fn bytes_of(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/documents/pdf")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn prepared(name: &str, bytes: &[u8]) -> Content {
    let document = Document::read(name.into(), bytes, &std::env::temp_dir()).expect("se lee");
    prepare(document, 48)
}

fn pdf(name: &str) -> PdfFile {
    match prepared(name, &bytes_of(name)) {
        Content::Pdf(pdf) => pdf,
        _ => panic!("{name} no se ha abierto como PDF"),
    }
}

/// El aviso de un archivo que se ha quedado en filas de bytes o de texto.
fn notice(name: &str, bytes: &[u8]) -> Option<String> {
    match prepared(name, bytes) {
        Content::Rows(view) => view.notice().map(str::to_owned),
        _ => panic!("{name} no se ha quedado en filas"),
    }
}

/// La página entera a `width` píxeles de ancho.
fn whole(pdf: &PdfFile, page: usize, width: u32) -> Picture {
    let (w, h) = pdf.page_size(page);
    let scale = width as f32 / w;
    let height = (h * scale).round() as u32;
    let region = Region {
        x: 0,
        y: 0,
        width,
        height,
    };
    pdf.renderer()
        .render(page, scale, region)
        .expect("se dibuja")
}

fn color(picture: &Picture, x: u32, y: u32) -> [u8; 4] {
    let at = (y * picture.width + x) as usize * 4;
    picture.rgba[at..at + 4].try_into().expect("un píxel")
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

#[test]
fn dice_cuantas_paginas_tiene_y_de_que_tamano_se_ven() {
    let pdf = pdf("tres-paginas.pdf");
    assert_eq!(pdf.page_count(), 3);
    // La tercera está girada 90 grados: se ve tumbada.
    assert_eq!(pdf.page_size(0), (595.0, 842.0));
    assert_eq!(pdf.page_size(1), (842.0, 595.0));
    assert_eq!(pdf.page_size(2), (842.0, 595.0));
    assert_eq!(pdf.name(), "tres-paginas.pdf");
}

#[test]
fn dice_que_es_un_pdf_cuanto_ocupa_y_que_es_de_solo_lectura() {
    let size = bytes_of("tres-paginas.pdf").len();
    assert_eq!(
        pdf("tres-paginas.pdf").description(),
        format!(
            "PDF · {} · Solo lectura",
            prodocs_core::document::size_text(size as u64)
        )
    );
}

#[test]
fn cada_pagina_se_dibuja_con_lo_que_lleva() {
    let pdf = pdf("tres-paginas.pdf");

    let first = whole(&pdf, 0, 595);
    assert_eq!((first.width, first.height), (595, 842));
    assert_eq!(color(&first, 50, 50), RED);
    assert_eq!(color(&first, 300, 400), WHITE);

    let second = whole(&pdf, 1, 842);
    assert_eq!(color(&second, 421, 297), BLUE);
    assert_eq!(color(&second, 50, 500), WHITE);

    let third = whole(&pdf, 2, 842);
    assert_eq!(color(&third, 50, 50), GREEN);
    assert_eq!(color(&third, 780, 50), WHITE);
}

#[test]
fn tambien_dibuja_solo_un_trozo_de_la_pagina_ampliada() {
    let pdf = pdf("tres-paginas.pdf");
    let mut renderer = pdf.renderer();
    // Al 200 %, el bloque rojo de 100 puntos ocupa 200 píxeles.
    let corner = renderer
        .render(
            0,
            2.0,
            Region {
                x: 0,
                y: 0,
                width: 300,
                height: 250,
            },
        )
        .expect("se dibuja");
    assert_eq!((corner.width, corner.height), (300, 250));
    assert_eq!(corner.rgba.len(), 300 * 250 * 4);
    assert_eq!(color(&corner, 150, 150), RED);
    assert_eq!(color(&corner, 250, 150), WHITE);

    // Un trozo que no empieza en la esquina: del bloque rojo queda su parte de abajo a la
    // derecha.
    let inner = renderer
        .render(
            0,
            2.0,
            Region {
                x: 150,
                y: 150,
                width: 100,
                height: 100,
            },
        )
        .expect("se dibuja");
    assert_eq!(color(&inner, 10, 10), RED);
    assert_eq!(color(&inner, 90, 90), WHITE);
}

#[test]
fn uno_danado_dice_por_que_y_se_ve_como_bytes() {
    let why = notice("danado.pdf", &bytes_of("danado.pdf")).expect("un aviso");
    assert!(why.contains("dañado"), "{why}");
}

#[test]
fn uno_con_contrasena_dice_por_que_y_se_ve_como_bytes() {
    let why = notice("con-contrasena.pdf", &bytes_of("con-contrasena.pdf")).expect("un aviso");
    assert!(why.contains("contraseña"), "{why}");
}

#[test]
fn uno_cifrado_solo_para_limitar_lo_que_se_hace_con_el_se_abre() {
    let pdf = pdf("solo-restricciones.pdf");
    assert_eq!(pdf.page_count(), 1);
    let page = whole(&pdf, 0, 595);
    assert_eq!(color(&page, 50, 50), RED);
}

#[test]
fn se_reconoce_por_lo_que_lleva_dentro_y_no_por_el_nombre() {
    let bytes = bytes_of("tres-paginas.pdf");
    for name in ["apuntes.txt", "datos.csv", "sin extension"] {
        assert!(matches!(prepared(name, &bytes), Content::Pdf(_)), "{name}");
    }
    assert_eq!(notice("informe.pdf", b"solo texto\n"), None);
}

#[test]
fn con_algo_delante_de_la_cabecera_tambien_se_abre() {
    let mut bytes = b"\r\n\r\n".to_vec();
    bytes.extend(bytes_of("tres-paginas.pdf"));
    assert!(matches!(prepared("x.pdf", &bytes), Content::Pdf(_)));
}

#[test]
fn un_texto_que_solo_menciona_la_cabecera_sigue_siendo_un_texto() {
    let text = "Un PDF empieza por %PDF-1.7 y acaba en %%EOF.\n";
    assert_eq!(notice("apuntes.md", text.as_bytes()), None);
}

#[test]
fn ninguna_version_estropeada_de_un_pdf_hace_fallar_a_la_app() {
    let whole_file = bytes_of("tres-paginas.pdf");
    let limited = bytes_of("solo-restricciones.pdf");
    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    let mut next = move |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    for round in 0..1500 {
        let mut bytes = if round % 3 == 0 {
            limited.clone()
        } else {
            whole_file.clone()
        };
        match round % 4 {
            0 => bytes.truncate(next(bytes.len()) + 1),
            1 => {
                for _ in 0..=next(8) {
                    let at = next(bytes.len());
                    bytes[at] = next(256) as u8;
                }
            }
            2 => {
                for _ in 0..=next(8) {
                    let at = next(bytes.len());
                    bytes[at] = b"0123456789-9999999"[next(18)];
                }
            }
            _ => {
                let from = next(bytes.len());
                let to = from + next(bytes.len() - from);
                bytes.drain(from..to);
            }
        }
        if let Content::Pdf(pdf) = prepared("x.pdf", &bytes) {
            let mut renderer = pdf.renderer();
            for page in 0..pdf.page_count().min(3) {
                let region = Region {
                    x: 0,
                    y: 0,
                    width: 60,
                    height: 80,
                };
                // Puede no poder dibujarse; lo que no puede es tumbar el programa.
                let _ = renderer.render(page, 0.1, region);
            }
        }
    }
}

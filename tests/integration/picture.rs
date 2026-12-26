//! Una imagen se reconoce por dentro, se ve derecha y no agota la memoria. La que no se puede ver
//! se queda en sus bytes y dice por qué.

use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use prodocs_core::content::{Content, prepare};
use prodocs_core::document::Document;
use prodocs_core::picture::Picture;
use prodocs_core::view::View;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

fn bytes_of(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/images")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn view(name: &str, bytes: &[u8]) -> View {
    let document = Document::read(name.into(), bytes, &std::env::temp_dir()).expect("se lee");
    match prepare(document, 48) {
        Content::Rows(view) => view,
        _ => panic!("{name} se ha abierto como otra cosa"),
    }
}

fn picture(name: &str, bytes: &[u8]) -> Picture {
    let mut view = view(name, bytes);
    view.take_picture()
        .unwrap_or_else(|| panic!("{name} no se ve como imagen: {:?}", view.notice()))
}

/// El color del punto que cae a esas fracciones de ancho y de alto.
fn color(picture: &Picture, across: f32, down: f32) -> [u8; 3] {
    let x = (across * picture.shown_width as f32) as u32;
    let y = (down * picture.shown_height as f32) as u32;
    let at = (y * picture.shown_width + x) as usize * 4;
    picture.rgba[at..at + 3].try_into().expect("un píxel")
}

/// Un JPEG no guarda los colores exactos.
fn like(found: [u8; 3], wanted: [u8; 3]) -> bool {
    found.iter().zip(wanted).all(|(&a, b)| a.abs_diff(b) <= 30)
}

fn assert_upright(picture: &Picture, what: &str) {
    assert_eq!((picture.width, picture.height), (60, 40), "{what}");
    assert_eq!(
        (picture.shown_width, picture.shown_height),
        (60, 40),
        "{what}"
    );
    assert_eq!(picture.rgba.len(), 60 * 40 * 4, "{what}");
    for (across, down, wanted) in [
        (0.25, 0.25, RED),
        (0.75, 0.25, GREEN),
        (0.25, 0.75, BLUE),
        (0.75, 0.75, WHITE),
    ] {
        let found = color(picture, across, down);
        assert!(
            like(found, wanted),
            "{what}: {found:?} en vez de {wanted:?}"
        );
    }
}

const FORMATS: [(&str, &str); 5] = [
    ("png/colores.png", "PNG"),
    ("jpeg/colores.jpg", "JPEG"),
    ("gif/colores.gif", "GIF"),
    ("webp/colores.webp", "WebP"),
    ("bmp/colores.bmp", "BMP"),
];

#[test]
fn cada_formato_se_reconoce_por_dentro_se_llame_como_se_llame() {
    for (file, format) in FORMATS {
        let bytes = bytes_of(file);
        for name in [
            "foto",
            "informe.pdf",
            "notas.txt",
            "datos.csv",
            "cuadrante.xlsx",
        ] {
            let picture = picture(name, &bytes);
            assert_upright(&picture, &format!("{file} como {name}"));
            assert!(
                picture
                    .description()
                    .starts_with(&format!("{format} · 60 × 40 · ")),
                "{}",
                picture.description()
            );
            assert!(picture.description().ends_with(" · Solo lectura"));
            assert_eq!(picture.note(), "");
            assert!(!picture.transparent);
        }
    }
}

#[test]
fn un_texto_que_empieza_como_una_imagen_es_un_texto() {
    for text in [
        "BM es la marca, no una imagen de mapa de bits\n",
        "GIF89a\n",
        "RIFF es un envoltorio y WEBP un formato\n",
    ] {
        let mut view = view("notas.txt", text.as_bytes());
        assert!(view.take_picture().is_none(), "{text}");
        assert_eq!(view.notice(), None, "{text}");
        assert!(view.description().starts_with("Texto"), "{text}");
    }
}

/// El JPEG diciendo en sus datos (EXIF) que hay que verlo con la orientación `value`.
fn oriented(jpeg: &[u8], value: u16) -> Vec<u8> {
    let mut exif = b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
    exif.extend(value.to_be_bytes());
    exif.extend([0; 6]);
    let length = u16::try_from(exif.len() + 2).expect("cabe");
    let mut out = jpeg[..2].to_vec();
    out.extend([0xFF, 0xE1]);
    out.extend(length.to_be_bytes());
    out.extend(exif);
    out.extend_from_slice(&jpeg[2..]);
    out
}

#[test]
fn una_foto_con_la_orientacion_en_sus_datos_se_ve_derecha() {
    assert_upright(&picture("foto.jpg", &bytes_of("jpeg/girada.jpg")), "girada");

    // Las ocho orientaciones: se guarda cada vez como la escribiría una cámara puesta así.
    let upright = DynamicImage::ImageRgb8(RgbImage::from_fn(60, 40, |x, y| {
        Rgb(match (x < 30, y < 20) {
            (true, true) => RED,
            (false, true) => GREEN,
            (true, false) => BLUE,
            (false, false) => WHITE,
        })
    }));
    for value in 1..=8 {
        let stored = match value {
            1 => upright.clone(),
            2 => upright.fliph(),
            3 => upright.rotate180(),
            4 => upright.flipv(),
            5 => upright.rotate90().fliph(),
            6 => upright.rotate270(),
            7 => upright.rotate270().fliph(),
            _ => upright.rotate90(),
        };
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode_image(&stored.into_rgb8())
            .expect("se codifica");
        let picture = picture("foto.jpg", &oriented(&jpeg, value));
        assert_upright(&picture, &format!("orientación {value}"));
    }
}

/// Una rota se queda en sus bytes, que se pueden recorrer, y dice que no se puede ver.
fn assert_broken(name: &str, bytes: &[u8], what: &str) {
    let mut view = view(name, bytes);
    assert!(view.take_picture().is_none(), "{what}: se ve como imagen");
    let notice = view.notice().expect("un aviso");
    assert!(
        notice.contains("imagen") && notice.contains("dañada"),
        "{what}: {notice}"
    );
    assert!(view.description().starts_with("Binario"), "{what}");
}

#[test]
fn una_rota_se_ve_como_bytes_y_lo_dice() {
    assert_broken("foto.png", &bytes_of("png/rota.png"), "PNG cortado");
    assert_broken("foto.jpg", &bytes_of("jpeg/rota.jpg"), "JPEG cortado");
    // Cortado antes de llegar a los datos.
    let jpeg = bytes_of("jpeg/colores.jpg");
    assert_broken("foto.jpg", &jpeg[..100], "JPEG sin datos");
    for (file, format) in FORMATS {
        let bytes = bytes_of(file);
        let cut = &bytes[..bytes.len() * 3 / 5];
        assert_broken("foto", cut, &format!("{format} cortado"));
    }
}

#[test]
fn lo_que_va_detras_de_un_jpeg_no_lo_estropea() {
    // Las fotos con movimiento llevan un vídeo pegado detrás.
    let mut bytes = bytes_of("jpeg/colores.jpg");
    bytes.extend_from_slice(b"\0\0\0\x18ftypmp42 y lo que sea");
    assert_upright(&picture("foto.jpg", &bytes), "con un vídeo detrás");
}

#[test]
fn una_enorme_no_agota_la_memoria_y_lo_dice() {
    // Ocuparía 1,6 GB: ni se intenta.
    let mut view = view("plano.png", &bytes_of("png/enorme.png"));
    assert!(view.take_picture().is_none());
    let notice = view.notice().expect("un aviso");
    assert!(
        notice.contains("demasiado grande") && notice.contains("40000 × 40000"),
        "{notice}"
    );
}

#[test]
fn una_grande_se_ve_reducida_y_lo_dice() {
    let picture = picture("mapa.png", &bytes_of("png/grande.png"));
    // Se dice lo que mide el archivo, pero a la pantalla va menos.
    assert_eq!((picture.width, picture.height), (4200, 4200));
    let pixels = u64::from(picture.shown_width) * u64::from(picture.shown_height);
    assert!(pixels <= 16_000_000, "{pixels}");
    assert!(pixels > 15_000_000, "reducida de más: {pixels}");
    assert_eq!(picture.shown_width, picture.shown_height);
    assert_eq!(picture.rgba.len() as u64, pixels * 4);
    assert!(like(color(&picture, 0.25, 0.5), [40; 3]));
    assert!(like(color(&picture, 0.75, 0.5), [200; 3]));
    assert!(picture.note().contains("reducida"), "{}", picture.note());
}

#[test]
fn una_muy_alargada_no_pasa_del_lado_que_admite_la_pantalla() {
    let strip = DynamicImage::ImageRgb8(RgbImage::from_pixel(20_000, 100, Rgb(RED)));
    let mut png = Cursor::new(Vec::new());
    strip
        .write_to(&mut png, ImageFormat::Png)
        .expect("se codifica");
    let picture = picture("panorama.png", png.get_ref());
    assert_eq!((picture.width, picture.height), (20_000, 100));
    assert!(picture.shown_width <= 8192, "{}", picture.shown_width);
    assert!(picture.shown_height >= 1);
}

#[test]
fn de_una_animada_se_ve_el_primer_fotograma_y_se_dice() {
    let picture = picture("baile.gif", &bytes_of("gif/animada.gif"));
    assert!(like(color(&picture, 0.5, 0.5), RED));
    assert!(
        picture.note().contains("primer fotograma"),
        "{}",
        picture.note()
    );
}

#[test]
fn la_transparencia_se_conserva() {
    let picture = picture("logo.png", &bytes_of("png/transparente.png"));
    assert!(picture.transparent);
    let alpha = |x: u32| picture.rgba[(10 * 40 + x) as usize * 4 + 3];
    assert_eq!((alpha(10), alpha(30)), (255, 0));
}

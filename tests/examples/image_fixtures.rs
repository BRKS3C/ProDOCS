//! Genera las imágenes sintéticas de `fixtures/images`: dibujos de colores lisos.
//!
//! `cargo run -p prodocs-tests --example image_fixtures`
//!
//! Con `-- foto <archivo> [ancho alto]` no toca los fixtures: escribe ahí una foto JPEG guardada
//! de lado, como la de una cámara (de 4000 × 3000 si no se dice), para probar en Android.
//!
//! Los tests describen lo que hay en estos archivos: si cambia el contenido, cambian los tests.

use std::io::Cursor;
use std::path::Path;

use image::codecs::gif::GifEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, Frame, GrayImage, ImageFormat, Luma, Rgb, RgbImage, Rgba, RgbaImage};

/// Cuatro cuartos: arriba rojo y verde, abajo azul y blanco.
fn quarters(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        Rgb(match (x < width / 2, y < height / 2) {
            (true, true) => [255, 0, 0],
            (false, true) => [0, 255, 0],
            (true, false) => [0, 0, 255],
            (false, false) => [255, 255, 255],
        })
    })
}

fn encoded(image: &DynamicImage, format: ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, format).expect("se codifica");
    out.into_inner()
}

fn jpeg(image: &RgbImage) -> Vec<u8> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(image)
        .expect("se codifica");
    out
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

/// Una foto como la de una cámara tumbada: guardada de lado y con la orientación en sus datos.
fn photo(width: u32, height: u32) -> Vec<u8> {
    let stored = DynamicImage::ImageRgb8(quarters(width, height))
        .rotate270()
        .into_rgb8();
    oriented(&jpeg(&stored), 6)
}

fn animation() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut out);
        for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
            let frame = Frame::new(RgbaImage::from_pixel(32, 24, Rgba(color)));
            encoder.encode_frame(frame).expect("se codifica");
        }
    }
    out
}

fn crc(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

/// Un PNG que dice medir 40000 × 40000: su cabecera y poco más. Descodificado ocuparía 1,6 GB.
fn huge() -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend(u32::try_from(data.len()).expect("cabe").to_be_bytes());
        let mut checked = kind.to_vec();
        checked.extend_from_slice(data);
        let sum = crc(&checked);
        out.extend(checked);
        out.extend(sum.to_be_bytes());
    };
    let mut header = Vec::new();
    header.extend(40_000u32.to_be_bytes());
    header.extend(40_000u32.to_be_bytes());
    // 8 bits, escala de grises.
    header.extend([8, 0, 0, 0, 0]);
    chunk(b"IHDR", &header);
    // Un zlib vacío.
    chunk(b"IDAT", &[0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01]);
    chunk(b"IEND", &[]);
    out
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [mode, file, size @ ..] = arguments.as_slice()
        && mode == "foto"
    {
        let side = |at: usize, or: u32| {
            size.get(at)
                .map_or(or, |side| side.parse().expect("un número"))
        };
        let bytes = photo(side(0, 4000), side(1, 3000));
        std::fs::write(file, &bytes).expect("se escribe");
        println!("{file}: {} bytes", bytes.len());
        return;
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/images");
    let write = |name: &str, bytes: &[u8]| {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().expect("tiene carpeta")).expect("se crea");
        std::fs::write(&path, bytes).expect("se escribe");
        println!("{name}: {} bytes", bytes.len());
    };

    let colors = DynamicImage::ImageRgb8(quarters(60, 40));
    let png = encoded(&colors, ImageFormat::Png);
    write("png/colores.png", &png);
    write("jpeg/colores.jpg", &jpeg(&quarters(60, 40)));
    write("jpeg/girada.jpg", &photo(60, 40));
    write("gif/colores.gif", &encoded(&colors, ImageFormat::Gif));
    write("gif/animada.gif", &animation());
    write("webp/colores.webp", &encoded(&colors, ImageFormat::WebP));
    write("bmp/colores.bmp", &encoded(&colors, ImageFormat::Bmp));

    let clear = RgbaImage::from_fn(40, 20, |x, _| {
        Rgba(if x < 20 { [255, 0, 0, 255] } else { [0; 4] })
    });
    write(
        "png/transparente.png",
        &encoded(&DynamicImage::ImageRgba8(clear), ImageFormat::Png),
    );
    let large = GrayImage::from_fn(4200, 4200, |x, _| Luma([if x < 2100 { 40 } else { 200 }]));
    write(
        "png/grande.png",
        &encoded(&DynamicImage::ImageLuma8(large), ImageFormat::Png),
    );
    write("png/enorme.png", &huge());

    write("png/rota.png", &png[..png.len() / 2]);
    // Cortada en medio de sus datos: la cabecera está entera.
    let varied = RgbImage::from_fn(200, 150, |x, y| {
        Rgb([
            (x * 7 % 256) as u8,
            (y * 11 % 256) as u8,
            (x * y % 256) as u8,
        ])
    });
    let whole = jpeg(&varied);
    write("jpeg/rota.jpg", &whole[..whole.len() * 3 / 5]);
}

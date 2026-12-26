//! Una imagen: se reconoce por lo que lleva dentro, se descodifica en Rust y se prepara para
//! verla, derecha según lo que diga la cámara y sin pasar de un tamaño que la memoria y la
//! pantalla aguanten.

use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};

use image::codecs::gif::GifDecoder;
use image::codecs::png::PngDecoder;
use image::codecs::webp::WebPDecoder;
use image::metadata::Orientation;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader};

use crate::document::size_text;

/// Lo más que puede ocupar una imagen mientras se descodifica: cubre las fotos de 108
/// megapíxeles.
pub const MAX_DECODED_BYTES: u64 = 384 * 1024 * 1024;
/// Las que tienen más puntos se ven reducidas a estos, que ocupan 64 MB.
pub const MAX_SHOWN_PIXELS: u64 = 16_000_000;
/// El lado más largo que se le da a la pantalla.
pub const MAX_SHOWN_SIDE: u32 = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Gif,
    WebP,
    Bmp,
}

impl Format {
    fn name(self) -> &'static str {
        match self {
            Format::Png => "PNG",
            Format::Jpeg => "JPEG",
            Format::Gif => "GIF",
            Format::WebP => "WebP",
            Format::Bmp => "BMP",
        }
    }

    fn codec(self) -> ImageFormat {
        match self {
            Format::Png => ImageFormat::Png,
            Format::Jpeg => ImageFormat::Jpeg,
            Format::Gif => ImageFormat::Gif,
            Format::WebP => ImageFormat::WebP,
            Format::Bmp => ImageFormat::Bmp,
        }
    }
}

/// Qué imagen es, por cómo empieza. Hace falta la cabecera entera: con solo la marca, un texto
/// que empezara por las mismas letras pasaría por una imagen.
pub fn sniff(bytes: &[u8]) -> Option<Format> {
    if bytes.len() >= 33 && bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\x0DIHDR") {
        return Some(Format::Png);
    }
    if bytes.len() >= 20 && bytes.starts_with(&[0xFF, 0xD8, 0xFF]) && bytes[3] >= 0xC0 {
        return Some(Format::Jpeg);
    }
    // Tras la marca van el ancho, el alto y un byte que en un texto rara vez es cero.
    if (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"))
        && bytes.len() >= 13
        && (bytes[7] < 0x20 || bytes[9] < 0x20)
    {
        return Some(Format::Gif);
    }
    if bytes.len() >= 20
        && bytes.starts_with(b"RIFF")
        && matches!(&bytes[8..16], b"WEBPVP8 " | b"WEBPVP8L" | b"WEBPVP8X")
    {
        return Some(Format::WebP);
    }
    if is_bmp(bytes) {
        return Some(Format::Bmp);
    }
    None
}

/// «BM» no basta: hay textos que empiezan así. Se miran además los ceros reservados y el tamaño
/// de la segunda cabecera, que solo puede ser uno de unos pocos.
fn is_bmp(bytes: &[u8]) -> bool {
    bytes.len() >= 26
        && bytes.starts_with(b"BM")
        && bytes[6..10] == [0; 4]
        && matches!(
            u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]),
            12 | 40 | 52 | 56 | 64 | 108 | 124
        )
}

/// Por qué no se puede ver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Cortada o estropeada.
    Damaged,
    TooLarge {
        width: u32,
        height: u32,
    },
}

impl Error {
    pub fn notice(&self) -> String {
        match self {
            Error::Damaged => "La imagen está dañada o incompleta: no se puede ver.".into(),
            Error::TooLarge { width, height } => {
                format!("La imagen es demasiado grande para verla ({width} × {height} puntos).")
            }
        }
    }
}

/// Una imagen lista para enseñar.
pub struct Picture {
    format: Format,
    /// Lo que ocupa el archivo.
    size: u64,
    /// Lo que mide la del archivo, ya derecha.
    pub width: u32,
    pub height: u32,
    /// Lo que mide la que se enseña: menos, si era muy grande.
    pub shown_width: u32,
    pub shown_height: u32,
    /// Los puntos de la que se enseña, fila a fila, con rojo, verde, azul y opacidad.
    pub rgba: Vec<u8>,
    /// Deja ver lo que tiene detrás.
    pub transparent: bool,
    /// Se mueve: solo se enseña su primer fotograma.
    pub animated: bool,
}

impl Picture {
    /// Qué se está viendo.
    pub fn description(&self) -> String {
        format!(
            "{} · {} × {} · {} · Solo lectura",
            self.format.name(),
            self.width,
            self.height,
            size_text(self.size)
        )
    }

    /// Lo que no se está viendo tal como es, si hay algo.
    pub fn note(&self) -> &'static str {
        let points = |width: u32, height: u32| u64::from(width) * u64::from(height);
        let reduced = points(self.shown_width, self.shown_height) < points(self.width, self.height);
        match (self.animated, reduced) {
            (true, true) => "Primer fotograma, reducido",
            (true, false) => "Animada: solo se ve el primer fotograma",
            (false, true) => "Se ve reducida",
            (false, false) => "",
        }
    }
}

/// Descodifica la imagen. Lo que mida se mira antes de reservar memoria para ella.
pub fn read(bytes: &[u8], format: Format) -> Result<Picture, Error> {
    // Un JPEG cortado se descodificaría a medias sin avisar.
    if format == Format::Jpeg && !jpeg_is_whole(bytes) {
        return Err(Error::Damaged);
    }
    // Un archivo estropeado puede hacer fallar al descodificador: se dice en vez de cerrar.
    catch_unwind(AssertUnwindSafe(|| decode(bytes, format))).unwrap_or(Err(Error::Damaged))
}

fn decode(bytes: &[u8], format: Format) -> Result<Picture, Error> {
    let damaged = |_: ImageError| Error::Damaged;
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format.codec())
        .into_decoder()
        .map_err(damaged)?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 {
        return Err(Error::Damaged);
    }
    if decoder.total_bytes() > MAX_DECODED_BYTES {
        return Err(Error::TooLarge { width, height });
    }
    // Una orientación que no se entiende no impide ver la imagen.
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(damaged)?;
    // Primero se reduce y después se gira: así se gira la pequeña.
    if let Some((width, height)) = reduced(width, height) {
        image = image.thumbnail_exact(width, height);
    }
    image.apply_orientation(orientation);
    let sideways = matches!(
        orientation,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    );
    let (width, height) = if sideways {
        (height, width)
    } else {
        (width, height)
    };
    let has_alpha = image.color().has_alpha();
    let image = image.into_rgba8();
    let (shown_width, shown_height) = image.dimensions();
    let rgba = image.into_raw();
    let transparent = has_alpha && rgba.iter().skip(3).step_by(4).any(|&alpha| alpha < 255);
    Ok(Picture {
        format,
        size: bytes.len() as u64,
        width,
        height,
        shown_width,
        shown_height,
        rgba,
        transparent,
        animated: is_animated(bytes, format),
    })
}

/// A qué tamaño hay que dejarla, si el suyo es demasiado.
fn reduced(width: u32, height: u32) -> Option<(u32, u32)> {
    let pixels = u64::from(width) * u64::from(height);
    let by_pixels = (MAX_SHOWN_PIXELS as f64 / pixels as f64).sqrt();
    let by_side = f64::from(MAX_SHOWN_SIDE) / f64::from(width.max(height));
    let factor = by_pixels.min(by_side);
    let scaled = |side: u32| ((f64::from(side) * factor) as u32).max(1);
    (factor < 1.0).then(|| (scaled(width), scaled(height)))
}

fn is_animated(bytes: &[u8], format: Format) -> bool {
    let source = Cursor::new(bytes);
    match format {
        Format::Gif => GifDecoder::new(source)
            .is_ok_and(|decoder| decoder.into_frames().take(2).filter(Result::is_ok).count() > 1),
        Format::Png => PngDecoder::new(source)
            .and_then(|decoder| decoder.is_apng())
            .unwrap_or(false),
        Format::WebP => WebPDecoder::new(source).is_ok_and(|decoder| decoder.has_animation()),
        Format::Jpeg | Format::Bmp => false,
    }
}

/// Si el JPEG llega hasta su final. Lo que venga detrás (el vídeo de una foto con movimiento) da
/// igual.
fn jpeg_is_whole(bytes: &[u8]) -> bool {
    let mut at = 2;
    // Los trozos de la cabecera dicen lo que miden: la miniatura, con su propio final, va dentro
    // de uno de ellos y se salta.
    while let Some(&[0xFF, marker]) = bytes.get(at..at + 2) {
        match marker {
            // Relleno.
            0xFF => at += 1,
            // Empiezan los datos, donde un 0xFF 0xD9 solo puede ser el final.
            0xDA => return bytes[at..].windows(2).any(|pair| pair == [0xFF, 0xD9]),
            0x01 | 0xD0..=0xD8 => at += 2,
            _ => {
                let Some(&[high, low]) = bytes.get(at + 2..at + 4) else {
                    return false;
                };
                at += 2 + usize::from(u16::from_be_bytes([high, low]));
            }
        }
    }
    // Se acaba antes de llegar a los datos. Si no es eso y hay algo raro en la cabecera, que
    // decida el descodificador.
    at + 1 < bytes.len()
}

//! Un PDF: cuántas páginas tiene, de qué tamaño son, cómo se dibujan y qué texto llevan. Lo
//! interpreta y lo dibuja `hayro`, que está escrito entero en Rust.

pub mod layout;
mod letters;
pub mod text;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{InterpreterCache, InterpreterSettings};
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{RenderCache, RenderSettings, render_into};

use self::text::PageText;
use crate::document::{Bytes, size_text};

/// La marca con la que empieza un PDF.
const HEADER: &[u8] = b"%PDF-";
/// Los lectores admiten que delante haya otra cosa, si la marca cae al principio del archivo.
const HEADER_WITHIN: usize = 1024;
/// Lo más ancho o alto que se dibuja de una vez, en píxeles.
const MAX_SIDE: u32 = 8192;
/// Cada cuántos dibujos se sueltan las letras ya dibujadas, para que no se acumulen sin fin.
const CACHE_LIFE: u32 = 200;

/// Lo que parece un archivo mirando cómo empieza.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sniff {
    /// Empieza por la marca: es un PDF, y si no se abre es que está mal.
    Pdf,
    /// La marca viene algo después: es un PDF solo si se abre.
    Maybe,
    Other,
}

pub fn sniff(bytes: &[u8]) -> Sniff {
    if bytes.starts_with(HEADER) {
        return Sniff::Pdf;
    }
    let start = &bytes[..bytes.len().min(HEADER_WITHIN)];
    if start.windows(HEADER.len()).any(|window| window == HEADER) {
        Sniff::Maybe
    } else {
        Sniff::Other
    }
}

/// Por qué no se puede abrir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenError {
    Password,
    Encryption,
    Damaged,
}

impl OpenError {
    /// Lo que se le dice a quien lo abre.
    pub fn notice(self) -> &'static str {
        match self {
            OpenError::Password => "Está protegido con contraseña: todavía no se puede abrir.",
            OpenError::Encryption => "Está cifrado de una forma que todavía no se puede abrir.",
            OpenError::Damaged => "El PDF está dañado: no se puede abrir.",
        }
    }
}

/// Un PDF abierto. Sus páginas se dibujan con un [`Renderer`].
pub struct PdfFile {
    name: String,
    size: u64,
    pdf: Pdf,
    /// Ancho y alto de cada página, en puntos, tal como se ven (ya giradas).
    sizes: Vec<(f32, f32)>,
}

impl PdfFile {
    pub fn open(name: String, bytes: Bytes) -> Result<PdfFile, OpenError> {
        let size = bytes.len() as u64;
        // Los bytes no se copian: se comparten con quien ya los tenga.
        let opened = catch_unwind(AssertUnwindSafe(|| {
            let pdf = Pdf::new(Arc::new(bytes))?;
            let sizes: Vec<(f32, f32)> = pdf
                .pages()
                .iter()
                .map(|page| page.render_dimensions())
                .collect();
            Ok((pdf, sizes))
        }));
        match opened {
            Ok(Ok((pdf, sizes))) if !sizes.is_empty() => Ok(PdfFile {
                name,
                size,
                pdf,
                sizes,
            }),
            Ok(Err(LoadPdfError::Decryption(DecryptionError::PasswordProtected))) => {
                Err(OpenError::Password)
            }
            Ok(Err(LoadPdfError::Decryption(_))) => Err(OpenError::Encryption),
            _ => Err(OpenError::Damaged),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Qué se está viendo.
    pub fn description(&self) -> String {
        format!("PDF · {} · Solo lectura", size_text(self.size))
    }

    pub fn page_count(&self) -> usize {
        self.sizes.len()
    }

    /// Ancho y alto de la página `page`, en puntos.
    pub fn page_size(&self, page: usize) -> (f32, f32) {
        self.sizes[page]
    }

    pub fn page_sizes(&self) -> &[(f32, f32)] {
        &self.sizes
    }

    /// El texto de la página `page`; vacío si no lleva o si no se puede leer.
    pub fn page_text(&self, page: usize) -> PageText {
        self.text_reader().read(page)
    }

    pub fn text_reader(&self) -> TextReader<'_> {
        TextReader {
            file: self,
            cache: InterpreterCache::new(),
            read: 0,
        }
    }

    pub fn renderer(&self) -> Renderer<'_> {
        Renderer {
            file: self,
            cache: RenderCache::new(),
            drawn: 0,
        }
    }
}

/// Un trozo de una página ampliada, en píxeles desde su esquina de arriba a la izquierda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Lo dibujado: cuatro bytes (rojo, verde, azul y opacidad) por píxel, fila a fila. El fondo es
/// blanco, así que todo es opaco.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Dibuja páginas de un PDF, recordando entre una y otra las letras y los colores.
pub struct Renderer<'a> {
    file: &'a PdfFile,
    cache: RenderCache<'a>,
    drawn: u32,
}

impl Renderer<'_> {
    /// Dibuja `region` de la página `page` ampliada a `scale` píxeles por punto. Si no se puede,
    /// `None`.
    pub fn render(&mut self, page: usize, scale: f32, region: Region) -> Option<Picture> {
        let width = u16::try_from(region.width.min(MAX_SIDE)).ok()?;
        let height = u16::try_from(region.height.min(MAX_SIDE)).ok()?;
        if width == 0 || height == 0 || !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        self.drawn += 1;
        if self.drawn.is_multiple_of(CACHE_LIFE) {
            self.cache = RenderCache::new();
        }
        let file = self.file;
        let cache = &self.cache;
        // Un PDF raro puede hacer fallar al que lo dibuja: se pierde la página, no la app.
        let drawn = catch_unwind(AssertUnwindSafe(|| {
            let page = file.pdf.pages().get(page)?;
            let transform = Affine::translate((-f64::from(region.x), -f64::from(region.y)))
                * Affine::scale(f64::from(scale))
                * page.initial_transform(true).to_kurbo();
            let mut context = RenderContext::new(width, height);
            render_into(
                page,
                cache,
                &InterpreterSettings::default(),
                &RenderSettings::default(),
                &mut context,
                transform,
            );
            context.flush();
            let mut pixmap = Pixmap::new(width, height);
            context.render_with(
                &mut pixmap,
                &mut Resources::default(),
                RasterizerSettings {
                    target_init: TargetInit::Clear(WHITE),
                    ..Default::default()
                },
            );
            Some(Picture {
                width: width.into(),
                height: height.into(),
                rgba: pixmap.data_as_u8_slice().to_vec(),
            })
        }));
        match drawn {
            Ok(picture) => picture,
            Err(_) => {
                // Lo recordado puede haber quedado a medias.
                self.cache = RenderCache::new();
                None
            }
        }
    }
}

/// Lee el texto de las páginas de un PDF, recordando entre una y otra las letras que usa.
pub struct TextReader<'a> {
    file: &'a PdfFile,
    cache: InterpreterCache<'a>,
    read: u32,
}

impl TextReader<'_> {
    pub fn read(&mut self, page: usize) -> PageText {
        self.read += 1;
        if self.read.is_multiple_of(CACHE_LIFE) {
            self.cache = InterpreterCache::new();
        }
        let file = self.file;
        let cache = &self.cache;
        // Como al dibujar: una página rara se queda sin texto, no tumba la app.
        let read = catch_unwind(AssertUnwindSafe(|| {
            let page = file.pdf.pages().get(page)?;
            let (_, height) = page.render_dimensions();
            Some(PageText::new(letters::read(page, cache), height))
        }));
        match read {
            Ok(text) => text.unwrap_or_default(),
            Err(_) => {
                self.cache = InterpreterCache::new();
                PageText::default()
            }
        }
    }
}

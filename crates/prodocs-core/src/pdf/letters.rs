//! Las letras de una página con su sitio, sacadas con el intérprete de `hayro` sin dibujarla.

use std::collections::HashSet;

use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, InterpreterSettings, SoftMask, interpret_page,
};
use hayro::hayro_syntax::page::Page;
use hayro::kurbo::{Affine, BezPath, Point, Rect, Vec2};

/// Lo más que se lee de una página, para que un PDF raro no llene la memoria.
const MAX_LETTERS: usize = 300_000;
/// Cuánto sube y baja una letra de su línea base, en milésimas de su tamaño.
const ASCENT: f64 = 800.0;
const DESCENT: f64 = -220.0;

/// Una letra (o varias, como «fi») en la página tal como se ve: en puntos, desde su esquina de
/// arriba a la izquierda.
pub(super) struct Letter {
    pub text: String,
    /// Dónde empieza y dónde acaba sobre la línea base.
    pub start: Point,
    pub end: Point,
    /// Hacia dónde se escribe (de longitud 1).
    pub along: Vec2,
    /// El tamaño de la letra.
    pub size: f64,
    pub bounds: Rect,
}

/// Las letras de `page`, en el orden en que se dibujan.
pub(super) fn read<'a>(page: &'a Page<'a>, cache: &InterpreterCache<'a>) -> Vec<Letter> {
    let (width, height) = page.render_dimensions();
    let bounds = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
    let mut context = Context::new(
        page.initial_transform(true).to_kurbo(),
        bounds,
        cache,
        page.xref(),
        InterpreterSettings::default(),
    );
    let mut collector = Collector {
        letters: Vec::new(),
        seen: HashSet::new(),
        page: bounds,
    };
    interpret_page(page, &mut context, &mut collector);
    collector.letters
}

/// El que recibe lo que se dibujaría y se queda solo con las letras, las pintadas y las ocultas.
struct Collector {
    letters: Vec<Letter>,
    /// Las ya vistas en el mismo sitio: la negrita fingida y el borde de las letras las repiten.
    seen: HashSet<(i64, i64, char)>,
    page: Rect,
}

impl Collector {
    fn add(&mut self, text: String, transform: Affine, advance: f64) {
        let start = transform * Point::ZERO;
        let end = transform * Point::new(advance, 0.0);
        let size = (transform * Point::new(0.0, 1000.0) - start).hypot();
        if !(size.is_finite() && size > 0.0 && start.is_finite() && end.is_finite()) {
            return;
        }
        // Lo que queda fuera del papel no se ve.
        if !self.page.inflate(size, size).contains(start) {
            return;
        }
        let Some(first) = text.chars().next() else {
            return;
        };
        let place = (
            (start.x * 2.0).round() as i64,
            (start.y * 2.0).round() as i64,
            first,
        );
        if !self.seen.insert(place) || self.letters.len() >= MAX_LETTERS {
            return;
        }
        let direction = transform * Point::new(1000.0, 0.0) - start;
        let along = direction / direction.hypot().max(f64::EPSILON);
        let bounds = Rect::from_points(
            transform * Point::new(0.0, DESCENT),
            transform * Point::new(advance, ASCENT),
        )
        .union_pt(transform * Point::new(0.0, ASCENT))
        .union_pt(transform * Point::new(advance, DESCENT));
        self.letters.push(Letter {
            text,
            start,
            end,
            along,
            size,
            bounds,
        });
    }
}

/// El texto que se busca: sin lo que no se ve y con las ligaduras deshechas.
fn readable(text: BfString) -> String {
    let text = match text {
        BfString::Char(letter) => letter.to_string(),
        BfString::String(letters) => letters,
    };
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '\u{fb00}' => out.push_str("ff"),
            '\u{fb01}' => out.push_str("fi"),
            '\u{fb02}' => out.push_str("fl"),
            '\u{fb03}' => out.push_str("ffi"),
            '\u{fb04}' => out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => out.push_str("st"),
            '\u{a0}' | '\t' | '\r' | '\n' => out.push(' '),
            // El guion opcional, los espacios sin anchura y lo que no es ninguna letra.
            '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{feff}' | '\u{fffd}' => {}
            letter if letter.is_control() => {}
            letter => out.push(letter),
        }
    }
    out
}

impl<'a> Device<'a> for Collector {
    fn draw_glyph_run(&mut self, glyph_run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for glyph in glyph_run.glyphs() {
            let Some(text) = glyph.as_unicode().map(readable) else {
                continue;
            };
            let advance = match &**glyph {
                Glyph::Outline(outline) => outline.advance_width(),
                Glyph::Type3(drawn) => drawn.advance_width(),
            };
            self.add(
                text,
                props.transform * glyph.transform(),
                f64::from(advance.unwrap_or(500.0)),
            );
        }
    }

    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

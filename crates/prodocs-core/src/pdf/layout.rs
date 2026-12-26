//! Dónde va cada página en la pantalla, cuáles se ven y qué hay que dibujar de ellas. Las
//! páginas van una debajo de otra, cada una a lo ancho. Al buscar, en vez de las páginas enteras
//! van las franjas que coinciden, también a lo ancho y con el número de su página encima.
//!
//! Las medidas de la disposición son las de la pantalla al 100 %; al ampliar, la vista las
//! multiplica por `zoom`.

use std::ops::Range;

use super::Region;

/// Hueco alrededor de las páginas y entre ellas.
pub const MARGIN: f32 = 8.0;
/// Lo que ocupa el número de página encima de sus franjas, al buscar.
pub const HEADING: f32 = 24.0;
/// Lo más que ocupa el dibujo de una página entera, en píxeles.
const PAGE_PIXELS: f32 = 4_000_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Desde dónde se mira.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Cuánto se ha desplazado, ya ampliado.
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub width: f32,
    pub height: f32,
    pub zoom: f32,
    /// Píxeles de la pantalla por cada unidad de la disposición.
    pub density: f32,
}

/// Una franja de una página, a todo lo ancho: en puntos desde arriba, como se ve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slice {
    pub page: usize,
    pub top: f32,
    pub bottom: f32,
}

/// Un dibujo que pedir: qué trozo de qué página y a cuántos píxeles por punto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    /// Qué pieza de la disposición es: la página o, al buscar, la franja.
    pub piece: usize,
    pub page: usize,
    pub scale: f32,
    pub region: Region,
    /// Es la página entera, no un trozo.
    pub whole: bool,
}

/// Las piezas que van una debajo de otra: las páginas enteras o las franjas que coinciden.
#[derive(Debug, Default)]
pub struct Layout {
    pieces: Vec<Rect>,
    /// De cada pieza, su página y a cuántos puntos de arriba de ella empieza.
    sources: Vec<(usize, f32)>,
    /// Puntos de la página de cada pieza por unidad de la disposición.
    points: Vec<f32>,
    width: f32,
    height: f32,
}

impl Layout {
    /// Las páginas de tamaños `sizes` (en puntos) en una vista de `view_width` de ancho.
    pub fn new(sizes: &[(f32, f32)], view_width: f32) -> Layout {
        let whole = sizes.iter().enumerate().map(|(page, &(_, height))| Slice {
            page,
            top: 0.0,
            bottom: height,
        });
        Layout::stack(sizes, whole, view_width, 0.0)
    }

    /// Solo las franjas `slices`, en orden de página, con sitio encima de la primera de cada
    /// página para decir cuál es.
    pub fn focused(sizes: &[(f32, f32)], slices: &[Slice], view_width: f32) -> Layout {
        Layout::stack(sizes, slices.iter().copied(), view_width, HEADING)
    }

    fn stack(
        sizes: &[(f32, f32)],
        slices: impl Iterator<Item = Slice>,
        view_width: f32,
        heading: f32,
    ) -> Layout {
        let page_width = (view_width - 2.0 * MARGIN).max(1.0);
        let mut layout = Layout {
            width: view_width,
            height: MARGIN,
            ..Layout::default()
        };
        for slice in slices {
            let per_unit = sizes[slice.page].0 / page_width;
            let new_page = layout
                .sources
                .last()
                .is_none_or(|&(page, _)| page != slice.page);
            if new_page {
                layout.height += heading;
            }
            let tall = (slice.bottom - slice.top) / per_unit;
            layout.pieces.push(Rect {
                x: MARGIN,
                y: layout.height,
                width: page_width,
                height: tall,
            });
            layout.sources.push((slice.page, slice.top));
            layout.points.push(per_unit);
            layout.height += tall + MARGIN;
        }
        layout
    }

    pub fn page(&self, piece: usize) -> Rect {
        self.pieces[piece]
    }

    /// La página del archivo a la que pertenece la pieza.
    pub fn page_of(&self, piece: usize) -> usize {
        self.sources[piece].0
    }

    /// Es la primera pieza de su página.
    pub fn starts_page(&self, piece: usize) -> bool {
        piece == 0 || self.page_of(piece - 1) != self.page_of(piece)
    }

    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// Lo que ocupa todo, al 100 %.
    pub fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    /// Las páginas que asoman en la vista.
    pub fn visible(&self, camera: &Camera) -> Range<usize> {
        let top = camera.scroll_y / camera.zoom;
        let bottom = (camera.scroll_y + camera.height) / camera.zoom;
        let first = self
            .pieces
            .partition_point(|piece| piece.y + piece.height <= top);
        let end = self.pieces.partition_point(|piece| piece.y < bottom);
        first..end.max(first)
    }

    /// La página en la que se está: la que más sitio ocupa en la vista, o la última si se ha
    /// llegado al final.
    pub fn current(&self, camera: &Camera) -> usize {
        let top = camera.scroll_y / camera.zoom;
        let bottom = (camera.scroll_y + camera.height) / camera.zoom;
        let visible = self.visible(camera);
        if top > 0.0 && bottom >= self.height - 1.0 {
            return self.len().saturating_sub(1);
        }
        let mut best = (visible.start, 0.0);
        for index in visible {
            let page = self.pieces[index];
            let seen = (page.y + page.height).min(bottom) - page.y.max(top);
            if seen > best.1 + 0.5 {
                best = (index, seen);
            }
        }
        best.0.min(self.len().saturating_sub(1))
    }

    /// La pieza entera a la resolución de la pantalla al 100 %.
    pub fn base(&self, piece: usize, density: f32) -> Shot {
        let rect = self.pieces[piece];
        let (page, top) = self.sources[piece];
        let mut pixels = density;
        let area = rect.width * rect.height * density * density;
        if area > PAGE_PIXELS {
            pixels *= (PAGE_PIXELS / area).sqrt();
        }
        let width = (rect.width * pixels).round().max(1.0);
        let scale = width / (rect.width * self.points[piece]);
        Shot {
            piece,
            page,
            scale,
            region: Region {
                x: 0,
                y: (top * scale).round() as u32,
                width: width as u32,
                height: (rect.height * pixels).round().max(1.0) as u32,
            },
            whole: true,
        }
    }

    /// El trozo de la pieza que se ve, a la resolución que pide la ampliación. `None` si no se
    /// ve o si con la pieza entera basta.
    pub fn detail(&self, piece: usize, camera: &Camera) -> Option<Shot> {
        let rect = self.pieces[piece];
        let (page, start) = self.sources[piece];
        let zoom = camera.zoom;
        let pixels = zoom * camera.density;
        let scale = pixels / self.points[piece];
        if scale <= self.base(piece, camera.density).scale * 1.01 {
            return None;
        }
        // En píxeles, medido desde la esquina de la pieza.
        let left = (camera.scroll_x - rect.x * zoom).max(0.0) * camera.density;
        let top = (camera.scroll_y - rect.y * zoom).max(0.0) * camera.density;
        let right = (camera.scroll_x + camera.width - rect.x * zoom).min(rect.width * zoom)
            * camera.density;
        let bottom = (camera.scroll_y + camera.height - rect.y * zoom).min(rect.height * zoom)
            * camera.density;
        let (left, top) = (left.floor(), top.floor());
        let (width, height) = (right.ceil() - left, bottom.ceil() - top);
        if width < 1.0 || height < 1.0 {
            return None;
        }
        Some(Shot {
            piece,
            page,
            scale,
            region: Region {
                x: left as u32,
                y: (start * scale).round() as u32 + top as u32,
                width: width as u32,
                height: height as u32,
            },
            whole: false,
        })
    }

    /// Dónde cae lo dibujado, en la disposición y medido desde la esquina de su pieza.
    pub fn place(&self, shot: &Shot) -> Rect {
        let per_pixel = 1.0 / (shot.scale * self.points[shot.piece]);
        let above = (self.sources[shot.piece].1 * shot.scale).round();
        Rect {
            x: shot.region.x as f32 * per_pixel,
            y: (shot.region.y as f32 - above) * per_pixel,
            width: shot.region.width as f32 * per_pixel,
            height: shot.region.height as f32 * per_pixel,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UPRIGHT: (f32, f32) = (100.0, 200.0);
    const FLAT: (f32, f32) = (200.0, 100.0);

    fn camera(scroll_y: f32) -> Camera {
        Camera {
            scroll_x: 0.0,
            scroll_y,
            width: 116.0,
            height: 300.0,
            zoom: 1.0,
            density: 3.0,
        }
    }

    /// Páginas de 100 de ancho (la vista mide 116): de pie, 200 de alto; tumbada, 50.
    fn layout() -> Layout {
        Layout::new(&[UPRIGHT, FLAT, UPRIGHT, FLAT], 116.0)
    }

    #[test]
    fn cada_pagina_va_a_lo_ancho_debajo_de_la_anterior() {
        let layout = layout();
        assert_eq!(
            layout.page(0),
            Rect {
                x: 8.0,
                y: 8.0,
                width: 100.0,
                height: 200.0
            }
        );
        assert_eq!(layout.page(1).y, 216.0);
        assert_eq!(layout.page(1).height, 50.0);
        assert_eq!(layout.page(2).y, 274.0);
        assert_eq!(layout.size(), (116.0, 540.0));
    }

    #[test]
    fn se_ven_las_que_asoman() {
        let layout = layout();
        assert_eq!(layout.visible(&camera(0.0)), 0..3);
        assert_eq!(layout.visible(&camera(215.0)), 1..4);
        assert_eq!(layout.visible(&camera(240.0)), 1..4);
        assert_eq!(layout.visible(&camera(266.0)), 2..4);
        let zoomed = Camera {
            zoom: 2.0,
            ..camera(0.0)
        };
        assert_eq!(layout.visible(&zoomed), 0..1);
    }

    #[test]
    fn la_pagina_en_la_que_se_esta_es_la_que_mas_se_ve_y_al_final_la_ultima() {
        let layout = layout();
        assert_eq!(layout.current(&camera(0.0)), 0);
        assert_eq!(layout.current(&camera(190.0)), 2);
        assert_eq!(layout.current(&camera(240.0)), 3);
        // Arriba del todo es la primera aunque quepa todo en la vista.
        let tall = Camera {
            height: 1000.0,
            ..camera(0.0)
        };
        assert_eq!(layout.current(&tall), 0);
    }

    #[test]
    fn la_pagina_entera_se_dibuja_a_los_pixeles_de_la_pantalla() {
        let shot = layout().base(0, 3.0);
        assert_eq!(
            shot.region,
            Region {
                x: 0,
                y: 0,
                width: 300,
                height: 600
            }
        );
        assert_eq!(shot.scale, 3.0);
        // La tumbada tiene el doble de puntos a lo ancho.
        assert_eq!(layout().base(1, 3.0).scale, 1.5);
    }

    #[test]
    fn el_dibujo_de_una_pagina_enorme_tiene_tope() {
        let layout = Layout::new(&[(100.0, 5000.0)], 1016.0);
        let region = layout.base(0, 3.0).region;
        assert!(region.width * region.height <= 4_100_000, "{region:?}");
        assert!(region.width > 100);
    }

    #[test]
    fn sin_ampliar_no_hace_falta_detalle() {
        assert_eq!(layout().detail(0, &camera(0.0)), None);
    }

    #[test]
    fn ampliado_se_pide_solo_el_trozo_que_se_ve() {
        let layout = layout();
        let zoomed = Camera {
            scroll_x: 100.0,
            zoom: 2.0,
            ..camera(116.0)
        };
        // La página 0, al doble, va de (16, 16) a (216, 416); se ve de (100, 116) a (216, 416).
        let shot = layout.detail(0, &zoomed).expect("un detalle");
        assert_eq!(shot.scale, 6.0);
        assert_eq!(
            shot.region,
            Region {
                x: 252,
                y: 300,
                width: 348,
                height: 900
            }
        );
        // Y se coloca donde toca, en medidas al 100 %.
        let place = layout.place(&shot);
        assert_eq!((place.x, place.y), (42.0, 50.0));
        assert_eq!((place.width, place.height), (58.0, 150.0));
        assert_eq!(layout.detail(3, &zoomed), None);
    }

    fn slice(page: usize, top: f32, bottom: f32) -> Slice {
        Slice { page, top, bottom }
    }

    /// Dos franjas de la página de pie (1 punto por unidad) y una de la tumbada (2 puntos).
    fn focused() -> Layout {
        let slices = [
            slice(0, 20.0, 60.0),
            slice(0, 100.0, 150.0),
            slice(1, 0.0, 30.0),
        ];
        Layout::focused(&[UPRIGHT, FLAT], &slices, 116.0)
    }

    #[test]
    fn al_buscar_van_las_franjas_con_sitio_para_el_numero_de_cada_pagina() {
        let layout = focused();
        assert_eq!(layout.len(), 3);
        let at = |piece| (layout.page(piece).y, layout.page(piece).height);
        assert_eq!(at(0), (32.0, 40.0));
        assert_eq!(at(1), (80.0, 50.0));
        assert_eq!(at(2), (162.0, 15.0));
        assert_eq!(layout.size(), (116.0, 185.0));
        assert_eq!(
            (0..3)
                .map(|piece| (layout.page_of(piece), layout.starts_page(piece)))
                .collect::<Vec<_>>(),
            [(0, true), (0, false), (1, true)]
        );
    }

    #[test]
    fn de_una_franja_se_dibuja_solo_su_trozo_de_la_pagina() {
        let layout = focused();
        let shot = layout.base(1, 3.0);
        assert_eq!((shot.page, shot.piece), (0, 1));
        assert_eq!(
            shot.region,
            Region {
                x: 0,
                y: 300,
                width: 300,
                height: 150
            }
        );
        // Ampliado, el detalle también cae dentro de la franja.
        let zoomed = Camera {
            zoom: 2.0,
            ..camera(160.0)
        };
        let detail = layout.detail(1, &zoomed).expect("un detalle");
        assert_eq!((detail.scale, detail.region.y), (6.0, 600));
        let place = layout.place(&detail);
        assert_eq!((place.y, place.height), (0.0, 50.0));
    }

    #[test]
    fn sin_franjas_no_hay_nada_que_ver() {
        let layout = Layout::focused(&[UPRIGHT], &[], 116.0);
        assert!(layout.is_empty());
        assert_eq!(layout.visible(&camera(0.0)), 0..0);
    }
}

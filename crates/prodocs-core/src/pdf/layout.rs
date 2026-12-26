//! Dónde va cada página en la pantalla, cuáles se ven y qué hay que dibujar de ellas. Las
//! páginas van una debajo de otra, cada una a lo ancho.
//!
//! Las medidas de la disposición son las de la pantalla al 100 %; al ampliar, la vista las
//! multiplica por `zoom`.

use std::ops::Range;

use super::Region;

/// Hueco alrededor de las páginas y entre ellas.
pub const MARGIN: f32 = 8.0;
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

/// Un dibujo que pedir: qué trozo de qué página y a cuántos píxeles por punto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub page: usize,
    pub scale: f32,
    pub region: Region,
    /// Es la página entera, no un trozo.
    pub whole: bool,
}

#[derive(Debug, Default)]
pub struct Layout {
    pages: Vec<Rect>,
    /// Puntos de cada página por unidad de la disposición.
    points: Vec<f32>,
    width: f32,
    height: f32,
}

impl Layout {
    /// Las páginas de tamaños `sizes` (en puntos) en una vista de `view_width` de ancho.
    pub fn new(sizes: &[(f32, f32)], view_width: f32) -> Layout {
        let page_width = (view_width - 2.0 * MARGIN).max(1.0);
        let mut pages = Vec::with_capacity(sizes.len());
        let mut points = Vec::with_capacity(sizes.len());
        let mut y = MARGIN;
        for &(width, height) in sizes {
            let tall = page_width * height / width;
            pages.push(Rect {
                x: MARGIN,
                y,
                width: page_width,
                height: tall,
            });
            points.push(width / page_width);
            y += tall + MARGIN;
        }
        Layout {
            pages,
            points,
            width: view_width,
            height: y,
        }
    }

    pub fn page(&self, page: usize) -> Rect {
        self.pages[page]
    }

    pub fn len(&self) -> usize {
        self.pages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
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
            .pages
            .partition_point(|page| page.y + page.height <= top);
        let end = self.pages.partition_point(|page| page.y < bottom);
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
            let page = self.pages[index];
            let seen = (page.y + page.height).min(bottom) - page.y.max(top);
            if seen > best.1 + 0.5 {
                best = (index, seen);
            }
        }
        best.0.min(self.len().saturating_sub(1))
    }

    /// La página entera a la resolución de la pantalla al 100 %.
    pub fn base(&self, page: usize, density: f32) -> Shot {
        let rect = self.pages[page];
        let mut pixels = density;
        let area = rect.width * rect.height * density * density;
        if area > PAGE_PIXELS {
            pixels *= (PAGE_PIXELS / area).sqrt();
        }
        let width = (rect.width * pixels).round().max(1.0);
        let scale = width / (rect.width * self.points[page]);
        Shot {
            page,
            scale,
            region: Region {
                x: 0,
                y: 0,
                width: width as u32,
                height: (rect.height * pixels).round().max(1.0) as u32,
            },
            whole: true,
        }
    }

    /// El trozo de la página que se ve, a la resolución que pide la ampliación. `None` si no se
    /// ve o si con la página entera basta.
    pub fn detail(&self, page: usize, camera: &Camera) -> Option<Shot> {
        let rect = self.pages[page];
        let zoom = camera.zoom;
        let pixels = zoom * camera.density;
        let scale = pixels / self.points[page];
        if scale <= self.base(page, camera.density).scale * 1.01 {
            return None;
        }
        // En píxeles, medido desde la esquina de la página.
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
            page,
            scale,
            region: Region {
                x: left as u32,
                y: top as u32,
                width: width as u32,
                height: height as u32,
            },
            whole: false,
        })
    }

    /// Dónde cae lo dibujado, en la disposición y medido desde la esquina de su página.
    pub fn place(&self, shot: &Shot) -> Rect {
        let per_pixel = 1.0 / (shot.scale * self.points[shot.page]);
        Rect {
            x: shot.region.x as f32 * per_pixel,
            y: shot.region.y as f32 * per_pixel,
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
}

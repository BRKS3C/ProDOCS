//! Une la vista de un PDF con la de `prodocs-core`: qué páginas se ven y sus dibujos, que se hacen
//! de uno en uno en un hilo aparte. Solo se guardan los de las páginas cercanas.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use prodocs_core::pdf::PdfFile;
use prodocs_core::pdf::layout::{Camera, Layout, Shot};
use slint::{
    ComponentHandle, Image, Model, ModelRc, ModelTracker, Rgba8Pixel, SharedPixelBuffer, VecModel,
};

use crate::{MainWindow, PdfData, PdfPage};

/// Interpretar un PDF puede anidar muchas llamadas: el hilo que dibuja lleva más pila.
const STACK: usize = 8 * 1024 * 1024;
/// Cuántas páginas de cada lado de las que se ven se dibujan por adelantado y se conservan.
const AHEAD: usize = 1;

/// Lo que devuelve el hilo que dibuja. Sin imagen, no se ha podido.
struct Drawn {
    shot: Shot,
    pixels: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

/// El PDF abierto: dónde se está y lo dibujado.
struct Session {
    sizes: Vec<(f32, f32)>,
    layout: Layout,
    view: (f32, f32),
    jobs: Sender<Shot>,
    results: Receiver<Drawn>,
    /// Hay un dibujo pedido que aún no ha llegado.
    busy: bool,
    /// La vista está quieta: se puede pedir el detalle.
    quiet: bool,
    /// La página entera de cada una, y el trozo ampliado.
    pages: HashMap<usize, (Shot, Image)>,
    details: HashMap<usize, (Shot, Image)>,
    /// Lo que no se ha podido dibujar, para no pedirlo sin fin: página y si era entera.
    failed: HashSet<(usize, bool)>,
}

/// Las páginas a la vista. Con ellas va lo demás, que se suelta al vaciarlas: al irse quien pide,
/// el hilo que dibuja termina.
struct Pages {
    rows: VecModel<PdfPage>,
    session: RefCell<Session>,
}

impl Model for Pages {
    type Data = PdfPage;

    fn row_count(&self) -> usize {
        self.rows.row_count()
    }

    fn row_data(&self, row: usize) -> Option<PdfPage> {
        self.rows.row_data(row)
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        self.rows.model_tracker()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub fn connect(ui: &MainWindow) {
    let data = ui.global::<PdfData>();

    let weak = ui.as_weak();
    data.on_look(move |width, height| {
        if let Some(ui) = weak.upgrade() {
            look(&ui, (width, height));
        }
    });

    let weak = ui.as_weak();
    data.on_settle(move || {
        if let Some(ui) = weak.upgrade() {
            with(&ui, |pages| pages.session.borrow_mut().quiet = true);
            update(&ui);
        }
    });

    let weak = ui.as_weak();
    data.on_zoomed(move || {
        if let Some(ui) = weak.upgrade() {
            log::info!("PDF al {:.0} %", ui.global::<PdfData>().get_zoom() * 100.0);
        }
    });

    let weak = ui.as_weak();
    data.on_rendered(move || {
        if let Some(ui) = weak.upgrade() {
            with(&ui, |pages| {
                let mut session = pages.session.borrow_mut();
                while let Ok(drawn) = session.results.try_recv() {
                    session.keep(drawn);
                }
            });
            update(&ui);
        }
    });
}

/// Pone el PDF en pantalla, por el principio. Las páginas salen cuando la vista dice lo que mide.
pub fn show(ui: &MainWindow, file: PdfFile) {
    let data = ui.global::<PdfData>();
    data.set_description(file.description().into());
    let sizes = file.page_sizes().to_vec();
    let (jobs, wanted) = channel();
    let (done, results) = channel();
    let weak = ui.as_weak();
    let started = std::thread::Builder::new()
        .name("pdf".into())
        .stack_size(STACK)
        .spawn(move || draw(&file, &wanted, &done, &weak));
    if let Err(error) = started {
        log::error!("no se puede dibujar el PDF: {error}");
    }
    data.set_pages(ModelRc::new(Pages {
        rows: VecModel::default(),
        session: RefCell::new(Session {
            sizes,
            layout: Layout::default(),
            view: (0.0, 0.0),
            jobs,
            results,
            busy: false,
            quiet: true,
            pages: HashMap::new(),
            details: HashMap::new(),
            failed: HashSet::new(),
        }),
    }));
    data.set_open(true);
}

/// El hilo que dibuja: atiende lo que se le pida hasta que se cierra el archivo.
fn draw(
    file: &PdfFile,
    wanted: &Receiver<Shot>,
    done: &Sender<Drawn>,
    ui: &slint::Weak<MainWindow>,
) {
    let mut renderer = file.renderer();
    while let Ok(shot) = wanted.recv() {
        let started = Instant::now();
        let pixels = renderer
            .render(shot.page, shot.scale, shot.region)
            .map(|picture| {
                SharedPixelBuffer::clone_from_slice(&picture.rgba, picture.width, picture.height)
            });
        log::info!(
            "página {} dibujada{}: {} x {} en {} ms{}",
            shot.page + 1,
            if shot.whole { "" } else { " (detalle)" },
            shot.region.width,
            shot.region.height,
            started.elapsed().as_millis(),
            if pixels.is_some() {
                ""
            } else {
                " (no se ha podido)"
            }
        );
        if done.send(Drawn { shot, pixels }).is_err() {
            return;
        }
        // Sin bucle de interfaz (en los tests) se recogen a mano.
        let _ = ui.upgrade_in_event_loop(|ui| ui.global::<PdfData>().invoke_rendered());
    }
}

/// La vista se ha movido, cambiado de tamaño o ampliado.
fn look(ui: &MainWindow, view: (f32, f32)) {
    let data = ui.global::<PdfData>();
    if view.0 < 1.0 || view.1 < 1.0 {
        return;
    }
    let relaid = with(ui, |pages| {
        let mut session = pages.session.borrow_mut();
        session.quiet = false;
        let same_width = (session.view.0 - view.0).abs() < 0.5;
        session.view = view;
        if same_width {
            return None;
        }
        // Otro ancho (al girar el móvil): las páginas se colocan y se dibujan de nuevo, y se
        // sigue por donde se iba.
        let before = session.layout.size().1;
        session.layout = Layout::new(&session.sizes, view.0);
        session.pages.clear();
        session.details.clear();
        session.failed.clear();
        Some((session.layout.size(), before))
    });
    if let Some(Some(((width, height), before))) = relaid {
        data.set_total_width(width);
        data.set_total_height(height);
        if before > 0.0 {
            data.set_offset_y(data.get_offset_y() * height / before);
        }
    }
    update(ui);
}

impl Session {
    fn keep(&mut self, drawn: Drawn) {
        self.busy = false;
        let Some(pixels) = drawn.pixels else {
            self.failed.insert((drawn.shot.page, drawn.shot.whole));
            return;
        };
        let shot = drawn.shot;
        // Lo que se pidió para otro ancho de pantalla ya no vale.
        if shot.page >= self.layout.len() {
            return;
        }
        let image = Image::from_rgba8_premultiplied(pixels);
        if shot.whole {
            self.pages.insert(shot.page, (shot, image));
        } else {
            self.details.insert(shot.page, (shot, image));
        }
    }

    /// Lo que se enseña de la página `page`.
    fn row(&self, page: usize) -> PdfPage {
        let rect = self.layout.page(page);
        let mut row = PdfPage {
            index: int(page),
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            failed: self.failed.contains(&(page, true)),
            ..PdfPage::default()
        };
        if let Some((_, image)) = self.pages.get(&page) {
            row.picture = image.clone();
        }
        if let Some((shot, image)) = self.details.get(&page) {
            let place = self.layout.place(shot);
            row.detail = image.clone();
            row.detail_x = place.x;
            row.detail_y = place.y;
            row.detail_width = place.width;
            row.detail_height = place.height;
        }
        row
    }

    /// Lo siguiente que hay que dibujar: primero las páginas que se ven, después su detalle y por
    /// último las de al lado.
    fn next(&self, camera: &Camera) -> Option<Shot> {
        let visible = self.layout.visible(camera);
        let whole = |page: usize| {
            let shot = self.layout.base(page, camera.density);
            let held = self.pages.get(&page).is_some_and(|(held, _)| *held == shot);
            (!held && !self.failed.contains(&(page, true))).then_some(shot)
        };
        if let Some(shot) = visible.clone().find_map(whole) {
            return Some(shot);
        }
        if self.quiet {
            let detail = visible.clone().find_map(|page| {
                let shot = self.layout.detail(page, camera)?;
                let held = self
                    .details
                    .get(&page)
                    .is_some_and(|(held, _)| covers(held, &shot));
                (!held && !self.failed.contains(&(page, false))).then_some(shot)
            });
            if detail.is_some() {
                return detail;
            }
        }
        let after = visible.end..(visible.end + AHEAD).min(self.layout.len());
        let before = visible.start.saturating_sub(AHEAD)..visible.start;
        after.chain(before).find_map(whole)
    }
}

/// Lo ya dibujado sirve para lo que se pide.
fn covers(held: &Shot, wanted: &Shot) -> bool {
    let (a, b) = (held.region, wanted.region);
    held.scale == wanted.scale
        && a.x <= b.x
        && a.y <= b.y
        && a.x + a.width >= b.x + b.width
        && a.y + a.height >= b.y + b.height
}

/// Pone en pantalla las páginas que se ven y pide lo que falte por dibujar.
fn update(ui: &MainWindow) {
    let data = ui.global::<PdfData>();
    let camera = Camera {
        scroll_x: -data.get_offset_x(),
        scroll_y: -data.get_offset_y(),
        width: 0.0,
        height: 0.0,
        zoom: data.get_zoom(),
        density: ui.window().scale_factor(),
    };
    with(ui, |pages| {
        let (rows, label) = {
            let mut session = pages.session.borrow_mut();
            if session.layout.is_empty() {
                return;
            }
            let camera = Camera {
                width: session.view.0,
                height: session.view.1,
                ..camera
            };
            let visible = session.layout.visible(&camera);
            let near = visible.start.saturating_sub(AHEAD)..visible.end + AHEAD;
            session.pages.retain(|page, _| near.contains(page));
            // El detalle que ya no hace falta (al reducir) o de lo que ya no se ve.
            let Session {
                layout, details, ..
            } = &mut *session;
            details.retain(|&page, _| {
                visible.contains(&page) && layout.detail(page, &camera).is_some()
            });
            if !session.busy
                && let Some(shot) = session.next(&camera)
            {
                session.busy = session.jobs.send(shot).is_ok();
            }
            let rows: Vec<PdfPage> = visible.map(|page| session.row(page)).collect();
            let label = format!(
                "Página {} de {}",
                session.layout.current(&camera) + 1,
                session.layout.len()
            );
            (rows, label)
        };
        // Sin cambiar de páginas, cada una se queda con su sitio en la pantalla.
        let same = rows.len() == pages.rows.row_count()
            && rows
                .iter()
                .zip(pages.rows.iter())
                .all(|(new, old)| new.index == old.index);
        if same {
            for (row, new) in rows.into_iter().enumerate() {
                if pages.rows.row_data(row).as_ref() != Some(&new) {
                    pages.rows.set_row_data(row, new);
                }
            }
        } else {
            pages.rows.set_vec(rows);
        }
        data.set_label(label.into());
    });
}

fn with<T>(ui: &MainWindow, read: impl FnOnce(&Pages) -> T) -> Option<T> {
    let model = ui.global::<PdfData>().get_pages();
    model.as_any().downcast_ref::<Pages>().map(read)
}

fn int(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Espera a que se dibuje todo lo pedido, como haría el bucle de la interfaz.
#[cfg(test)]
pub(crate) fn finish_renders(ui: &MainWindow) {
    loop {
        let drawn = with(ui, |pages| {
            let mut session = pages.session.borrow_mut();
            if !session.busy {
                return false;
            }
            let drawn = session
                .results
                .recv_timeout(std::time::Duration::from_secs(30))
                .expect("el dibujo llega");
            session.keep(drawn);
            true
        });
        if drawn != Some(true) {
            return;
        }
        update(ui);
    }
}

/// Cuántos dibujos se están guardando.
#[cfg(test)]
pub(crate) fn held_pictures(ui: &MainWindow) -> usize {
    with(ui, |pages| {
        let session = pages.session.borrow();
        session.pages.len() + session.details.len()
    })
    .unwrap_or(0)
}

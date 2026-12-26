//! Une la vista de un PDF con la de `prodocs-core`: qué páginas se ven y sus dibujos, que se hacen
//! de uno en uno en un hilo aparte. Solo se guardan los de las páginas cercanas.
//!
//! Al buscar se ven en su lugar las franjas que coinciden. El texto se saca en ese mismo hilo, la
//! primera vez que se busca, página a página y sin dejar de dibujar.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Instant;

use prodocs_core::pdf::layout::{Camera, Layout, Shot, Slice};
use prodocs_core::pdf::text::PageText;
use prodocs_core::pdf::{PdfFile, Renderer, TextReader};
use slint::{
    ComponentHandle, Image, Model, ModelRc, ModelTracker, Rgba8Pixel, SharedPixelBuffer, VecModel,
};

use crate::{MainWindow, PdfData, PdfPage};

/// Interpretar un PDF puede anidar muchas llamadas: el hilo que dibuja lleva más pila.
const STACK: usize = 8 * 1024 * 1024;
/// Cuántas páginas de cada lado de las que se ven se dibujan por adelantado y se conservan.
const AHEAD: usize = 1;

const NO_TEXT: &str = "Este PDF no tiene texto en el que buscar: puede ser un escaneo.";

/// Lo que se le pide al hilo del PDF.
enum Job {
    Draw {
        shot: Shot,
        generation: u32,
    },
    /// El texto de todas las páginas, para buscar en él.
    ReadText,
}

/// Lo que devuelve.
enum Reply {
    Drawn(Drawn),
    /// El de la siguiente página, en orden.
    Text(PageText),
}

/// Un dibujo hecho. Sin imagen, no se ha podido.
struct Drawn {
    shot: Shot,
    /// Para qué disposición se pidió.
    generation: u32,
    pixels: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

/// Lo que se está buscando y lo encontrado.
struct Search {
    query: String,
    slices: Vec<Slice>,
    matched_pages: usize,
    /// La ampliación y el desplazamiento que había antes de buscar.
    before: (f32, f32, f32),
}

impl Search {
    fn add(&mut self, page: usize, text: &PageText) {
        let bands = text.focus(&self.query);
        if bands.is_empty() {
            return;
        }
        self.matched_pages += 1;
        self.slices.extend(bands.into_iter().map(|band| Slice {
            page,
            top: band.top,
            bottom: band.bottom,
        }));
    }
}

/// El PDF abierto: dónde se está y lo dibujado.
struct Session {
    sizes: Vec<(f32, f32)>,
    layout: Layout,
    view: (f32, f32),
    jobs: Sender<Job>,
    results: Receiver<Reply>,
    /// Hay un dibujo pedido que aún no ha llegado.
    busy: bool,
    /// La vista está quieta: se puede pedir el detalle.
    quiet: bool,
    /// La página entera de cada una, y el trozo ampliado.
    pages: HashMap<usize, (Shot, Image)>,
    details: HashMap<usize, (Shot, Image)>,
    /// Lo que no se ha podido dibujar, para no pedirlo sin fin: pieza y si era entera.
    failed: HashSet<(usize, bool)>,
    /// Cambia cuando las piezas pasan a ser otras: lo pedido antes ya no vale.
    generation: u32,
    search: Option<Search>,
    /// El texto de las primeras páginas, según va llegando.
    texts: Vec<PageText>,
    /// Ya se ha pedido el texto.
    reading: bool,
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
                while let Ok(reply) = session.results.try_recv() {
                    session.take(reply);
                }
            });
            update(&ui);
        }
    });

    let weak = ui.as_weak();
    data.on_search(move |query| {
        if let Some(ui) = weak.upgrade() {
            search(&ui, &query);
        }
    });
}

/// Deja a la vista lo que coincide con `query` o, si no hay nada que buscar, vuelve a las páginas
/// donde se estaba.
fn search(ui: &MainWindow, query: &str) {
    let data = ui.global::<PdfData>();
    let here = (data.get_zoom(), data.get_offset_x(), data.get_offset_y());
    let moved = with(ui, |pages| {
        let mut session = pages.session.borrow_mut();
        if query.trim().is_empty() {
            let search = session.search.take()?;
            log::info!("PDF búsqueda: fin");
            session.relayout();
            return Some((search.before, session.layout.size()));
        }
        let mut search = Search {
            query: query.to_owned(),
            slices: Vec::new(),
            matched_pages: 0,
            before: session.search.as_ref().map_or(here, |search| search.before),
        };
        for (page, text) in session.texts.iter().enumerate() {
            search.add(page, text);
        }
        session.search = Some(search);
        if !session.reading {
            session.reading = session.jobs.send(Job::ReadText).is_ok();
        }
        session.relayout();
        session.report();
        // Cada cambio de lo escrito empieza por el primer resultado.
        Some(((1.0, 0.0, 0.0), session.layout.size()))
    });
    if let Some(Some(((zoom, x, y), (width, height)))) = moved {
        // Primero lo que ocupa, y después dónde se está dentro de ello.
        data.set_total_width(width);
        data.set_total_height(height);
        data.set_zoom(zoom);
        data.set_offset_x(x);
        data.set_offset_y(y);
        update(ui);
    }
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
        .spawn(move || work(&file, &wanted, &done, &weak));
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
            generation: 0,
            search: None,
            texts: Vec::new(),
            reading: false,
        }),
    }));
    data.set_open(true);
}

/// El hilo del PDF: atiende lo que se le pida hasta que se cierra el archivo. Mientras lee el
/// texto, mira entre página y página si hay algo que dibujar.
fn work(
    file: &PdfFile,
    wanted: &Receiver<Job>,
    done: &Sender<Reply>,
    ui: &slint::Weak<MainWindow>,
) {
    let mut renderer = file.renderer();
    let mut reader = file.text_reader();
    // La siguiente página de la que leer el texto, y desde cuándo se leen.
    let mut reading: Option<(usize, Instant)> = None;
    loop {
        let job = if reading.is_some() {
            match wanted.try_recv() {
                Ok(job) => Some(job),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        } else {
            let Ok(job) = wanted.recv() else {
                return;
            };
            Some(job)
        };
        let reply = match job {
            Some(Job::Draw { shot, generation }) => {
                Reply::Drawn(draw(&mut renderer, shot, generation))
            }
            Some(Job::ReadText) => {
                reading = Some((0, Instant::now()));
                continue;
            }
            None => {
                let Some(next) = reading.take() else {
                    continue;
                };
                Reply::Text(read(file, &mut reader, next, &mut reading))
            }
        };
        if done.send(reply).is_err() {
            return;
        }
        // Sin bucle de interfaz (en los tests) se recogen a mano.
        let _ = ui.upgrade_in_event_loop(|ui| ui.global::<PdfData>().invoke_rendered());
    }
}

fn draw(renderer: &mut Renderer<'_>, shot: Shot, generation: u32) -> Drawn {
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
    Drawn {
        shot,
        generation,
        pixels,
    }
}

/// El texto de la página que toca; en `reading` queda la siguiente, si la hay.
fn read(
    file: &PdfFile,
    reader: &mut TextReader<'_>,
    (page, since): (usize, Instant),
    reading: &mut Option<(usize, Instant)>,
) -> PageText {
    let text = reader.read(page);
    if page + 1 < file.page_count() {
        *reading = Some((page + 1, since));
    } else {
        log::info!(
            "texto de {} páginas leído en {} ms",
            file.page_count(),
            since.elapsed().as_millis()
        );
    }
    text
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
        session.relayout();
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
    /// Coloca las páginas o, al buscar, las franjas encontradas.
    fn place(&mut self) {
        self.layout = match &self.search {
            _ if self.view.0 < 1.0 => Layout::default(),
            Some(search) => Layout::focused(&self.sizes, &search.slices, self.view.0),
            None => Layout::new(&self.sizes, self.view.0),
        };
    }

    /// Coloca unas piezas que no son las de antes: lo dibujado ya no vale.
    fn relayout(&mut self) {
        self.place();
        self.generation = self.generation.wrapping_add(1);
        self.pages.clear();
        self.details.clear();
        self.failed.clear();
    }

    fn take(&mut self, reply: Reply) {
        match reply {
            Reply::Drawn(drawn) => self.keep(drawn),
            Reply::Text(text) => {
                if let Some(search) = &mut self.search {
                    let before = search.slices.len();
                    search.add(self.texts.len(), &text);
                    // Van detrás: las que ya había siguen en su sitio y con su dibujo.
                    if search.slices.len() > before {
                        self.place();
                    }
                }
                self.texts.push(text);
                self.report();
            }
        }
    }

    fn keep(&mut self, drawn: Drawn) {
        self.busy = false;
        let shot = drawn.shot;
        // Lo que se pidió para otra disposición ya no vale.
        if drawn.generation != self.generation {
            return;
        }
        let Some(pixels) = drawn.pixels else {
            self.failed.insert((shot.piece, shot.whole));
            return;
        };
        let image = Image::from_rgba8_premultiplied(pixels);
        if shot.whole {
            self.pages.insert(shot.piece, (shot, image));
        } else {
            self.details.insert(shot.piece, (shot, image));
        }
    }

    /// Deja en el registro lo encontrado, ya leídas todas las páginas. Sin lo que se busca, que
    /// es cosa de quien lo escribe.
    fn report(&self) {
        let Some(search) = &self.search else {
            return;
        };
        if self.texts.len() == self.sizes.len() {
            log::info!(
                "PDF búsqueda: {} franjas en {} de {} páginas, {} sin texto",
                search.slices.len(),
                search.matched_pages,
                self.sizes.len(),
                self.texts.iter().filter(|text| text.is_empty()).count()
            );
        }
    }

    /// Lo que se dice al buscar: la línea de encima y, si no hay nada que enseñar, el porqué.
    fn status(&self) -> (String, String) {
        let Some(search) = &self.search else {
            return (String::new(), String::new());
        };
        let total = self.sizes.len();
        let pages = if total == 1 { "página" } else { "páginas" };
        let found = !search.slices.is_empty();
        if self.texts.len() < total {
            let summary = format!("Buscando… {} de {total} {pages}", self.texts.len());
            let nothing = if found { "" } else { "Buscando…" };
            return (summary, nothing.to_owned());
        }
        let textless = self.texts.iter().filter(|text| text.is_empty()).count();
        if textless == total {
            return (String::new(), NO_TEXT.to_owned());
        }
        // Lo que no se ha podido mirar se dice.
        let unread = match textless {
            0 => String::new(),
            1 => "1 página sin texto".to_owned(),
            count => format!("{count} páginas sin texto"),
        };
        if !found {
            let nothing = match textless {
                0 => "Sin coincidencias".to_owned(),
                _ => format!("Sin coincidencias ({unread}, donde no se puede buscar)"),
            };
            return (String::new(), nothing);
        }
        let mut summary = format!(
            "Coincidencias en {} de {total} {pages}",
            search.matched_pages
        );
        if textless > 0 {
            summary = format!("{summary} · {unread}");
        }
        (summary, String::new())
    }

    /// Lo que se enseña de la pieza `piece`.
    fn row(&self, piece: usize) -> PdfPage {
        let rect = self.layout.page(piece);
        let page = self.layout.page_of(piece);
        let mut row = PdfPage {
            piece: int(piece),
            index: int(page),
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            failed: self.failed.contains(&(piece, true)),
            ..PdfPage::default()
        };
        if self.search.is_some() && self.layout.starts_page(piece) {
            row.heading = format!("Página {}", page + 1).into();
        }
        if let Some((_, image)) = self.pages.get(&piece) {
            row.picture = image.clone();
        }
        if let Some((shot, image)) = self.details.get(&piece) {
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
        let (rows, label, status, size) = {
            let mut session = pages.session.borrow_mut();
            if session.view.0 < 1.0 {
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
                let generation = session.generation;
                session.busy = session.jobs.send(Job::Draw { shot, generation }).is_ok();
            }
            let rows: Vec<PdfPage> = visible.map(|piece| session.row(piece)).collect();
            // Al buscar, cada página lleva su número encima de sus franjas.
            let label = match session.search {
                Some(_) => String::new(),
                None => format!(
                    "Página {} de {}",
                    session.layout.current(&camera) + 1,
                    session.layout.len()
                ),
            };
            (rows, label, session.status(), session.layout.size())
        };
        data.set_total_width(size.0);
        data.set_total_height(size.1);
        // Sin cambiar de páginas, cada una se queda con su sitio en la pantalla.
        let same = rows.len() == pages.rows.row_count()
            && rows
                .iter()
                .zip(pages.rows.iter())
                .all(|(new, old)| new.piece == old.piece);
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
        data.set_summary(status.0.into());
        data.set_nothing(status.1.into());
    });
}

fn with<T>(ui: &MainWindow, read: impl FnOnce(&Pages) -> T) -> Option<T> {
    let model = ui.global::<PdfData>().get_pages();
    model.as_any().downcast_ref::<Pages>().map(read)
}

fn int(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Espera a que se dibuje y se lea todo lo pedido, como haría el bucle de la interfaz.
#[cfg(test)]
pub(crate) fn finish_renders(ui: &MainWindow) {
    loop {
        let drawn = with(ui, |pages| {
            let mut session = pages.session.borrow_mut();
            if !session.busy && !(session.reading && session.texts.len() < session.sizes.len()) {
                return false;
            }
            let reply = session
                .results
                .recv_timeout(std::time::Duration::from_secs(30))
                .expect("la respuesta llega");
            session.take(reply);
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

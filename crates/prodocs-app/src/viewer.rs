//! Une la vista del archivo abierto con la de `prodocs-core`: las filas, la búsqueda, el ancho
//! y la edición.

use std::any::Any;
use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use std::time::Instant;

use prodocs_core::document::{Bytes, save_failure_text};
use prodocs_core::edit::{EditError, Fragment};
use prodocs_core::save::replace_content;
use prodocs_core::view::{Snapshot, View};
use slint::{ComponentHandle, Model, ModelRc, ModelTracker};

use crate::{ArchiveData, BookData, MainWindow, OpenedData, ViewerData, ViewerRow, book, doc};

/// Menos caracteres de ancho que esto es que la ventana todavía no sabe lo que mide.
const NARROWEST: i32 = 20;
/// El ancho con el que se prepara mientras tanto: el de un móvil de pie.
const USUAL: usize = 48;

/// Las filas del archivo abierto. Solo se escriben las que la interfaz pide.
struct Rows {
    view: Rc<RefCell<View>>,
    /// Las filas que deja la búsqueda; `None` si se ven todas.
    matching: Option<Vec<usize>>,
    query: String,
    /// Dónde estaba la vista completa antes de buscar.
    before: Option<Place>,
}

impl Model for Rows {
    type Data = ViewerRow;

    fn row_count(&self) -> usize {
        self.matching
            .as_ref()
            .map_or_else(|| self.view.borrow().rows(), Vec::len)
    }

    fn row_data(&self, row: usize) -> Option<ViewerRow> {
        if row >= self.row_count() {
            return None;
        }
        let (at, gap) = match &self.matching {
            None => (row, false),
            Some(rows) => (rows[row], row > 0 && rows[row] != rows[row - 1] + 1),
        };
        let line = self.view.borrow().row(at);
        Some(ViewerRow {
            margin: line.label.into(),
            text: line.text.into(),
            gap,
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Un sitio de la vista que sigue valiendo si cambia el ancho: el byte en el que empieza la fila
/// de arriba y cuánto de ella queda por encima.
#[derive(Clone, Copy)]
struct Place {
    byte: usize,
    hidden: f32,
}

/// Los caracteres de ancho con los que preparar un archivo.
pub fn width(ui: &MainWindow) -> usize {
    let width = ui.get_viewer_width();
    if width < NARROWEST {
        USUAL
    } else {
        usize::try_from(width).unwrap_or(USUAL)
    }
}

/// Pone el archivo en pantalla, por el principio.
pub fn show(ui: &MainWindow, mut view: View) {
    // Puede haberse preparado antes de saber el ancho de la pantalla.
    view.set_width(width(ui));
    let data = ui.global::<ViewerData>();
    data.set_margin(int(view.label_width()));
    data.set_description(view.description().into());
    data.set_focused(false);
    data.set_offset_y(0.0);
    data.invoke_close();
    data.set_notice(view.notice().unwrap_or_default().into());
    data.set_editable(view.is_editable());
    data.set_read_only(view.lacks_permission());
    data.set_rows(ModelRc::new(Rows {
        view: Rc::new(RefCell::new(view)),
        matching: None,
        query: String::new(),
        before: None,
    }));
}

/// Suelta el archivo que hubiera.
pub fn release(ui: &MainWindow) {
    ui.global::<ViewerData>().invoke_close();
}

/// Con el archivo que está abierto como texto, si lo hay.
pub fn with_view<R>(ui: &MainWindow, use_it: impl FnOnce(&View) -> R) -> Option<R> {
    let shown = shown(&ui.global::<ViewerData>())?;
    let view = shown.view.borrow();
    Some(use_it(&view))
}

/// Lo que hay que escribir para guardar el archivo abierto. Puede ir a otro hilo.
pub struct SaveJob {
    pub snapshot: Snapshot,
    /// Lo que hay en el archivo, por si hay que dejarlo como estaba.
    old: Bytes,
    request: i32,
}

impl SaveJob {
    /// Escribe con `write`, que sustituye todo el contenido del archivo. Si falla, intenta
    /// dejarlo como estaba.
    pub fn write(&self, write: impl FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
        replace_content(write, &self.snapshot.bytes, &self.old)
    }
}

pub fn save_job(ui: &MainWindow) -> Option<SaveJob> {
    let (snapshot, old) = if ui.global::<BookData>().get_open() {
        book::to_save(ui)?
    } else {
        let shown = shown(&ui.global::<ViewerData>())?;
        let view = shown.view.borrow();
        (view.snapshot(), view.saved_bytes())
    };
    Some(SaveJob {
        snapshot,
        old,
        request: ui.global::<OpenedData>().get_request(),
    })
}

/// Una copia recién escrita: dónde está y cómo se llama.
pub struct Copied {
    pub source: String,
    pub name: String,
}

/// Lo que hay que escribir en una copia: el archivo tal como está en pantalla. Mientras se escribe
/// no se sale de él.
pub fn copy_job(ui: &MainWindow) -> Option<SaveJob> {
    let data = ui.global::<ViewerData>();
    if data.get_saving() {
        return None;
    }
    let snapshot = if ui.global::<BookData>().get_open() {
        book::snapshot(ui)?
    } else {
        shown(&data)?.view.borrow().snapshot()
    };
    data.set_dialog("".into());
    data.set_saving(true);
    Some(SaveJob {
        old: snapshot.bytes.clone(),
        snapshot,
        request: ui.global::<OpenedData>().get_request(),
    })
}

/// Cómo ha ido la copia de `job`. Si se ha escrito, se sigue en ella: el original no se ha tocado.
/// Si ya se ha salido del archivo, no hay nada que decir.
pub fn copied(ui: &MainWindow, job: SaveJob, result: io::Result<Copied>) {
    let opened = ui.global::<OpenedData>();
    if opened.get_request() != job.request {
        return;
    }
    let data = ui.global::<ViewerData>();
    data.set_saving(false);
    let copy = match result {
        Ok(copy) => copy,
        Err(error) => {
            let kept = if data.get_unsaved() {
                " Tus cambios siguen aquí."
            } else {
                ""
            };
            let failure = format!("{}{kept}", save_failure_text(&error));
            data.set_failure(failure.into());
            data.set_dialog("failed".into());
            return;
        }
    };
    opened.set_source(copy.source.into());
    opened.set_title(copy.name.into());
    if ui.global::<BookData>().get_open() {
        book::moved_to_copy(ui, &job.snapshot);
    } else if let Some(shown) = shown(&data) {
        let mut view = shown.view.borrow_mut();
        view.allow_saving();
        view.mark_saved(&job.snapshot);
        data.set_editable(view.is_editable());
        data.set_read_only(view.lacks_permission());
        show_state(&data, &view);
        doc::show_state(ui, &view);
    }
}

/// No se ha podido mostrar el selector para guardar la copia.
pub fn copy_picker_failed(ui: &MainWindow) {
    let data = ui.global::<ViewerData>();
    data.set_failure("No se ha podido abrir el selector para guardar la copia.".into());
    data.set_dialog("failed".into());
}

/// Cómo ha ido la escritura de `job`. Si ya se ha salido de ese archivo, no hay nada que decir.
pub fn saved(ui: &MainWindow, job: SaveJob, result: io::Result<()>) {
    if ui.global::<OpenedData>().get_request() != job.request {
        return;
    }
    let data = ui.global::<ViewerData>();
    data.set_saving(false);
    if let Err(error) = &result {
        let failure = format!("{} Tus cambios siguen aquí.", save_failure_text(error));
        data.set_failure(failure.into());
        data.set_dialog("failed".into());
    }
    let written = result.is_ok().then_some(&job.snapshot);
    if ui.global::<BookData>().get_open() {
        book::saved(ui, written);
    } else if let Some(shown) = shown(&data) {
        if let Some(snapshot) = written {
            shown.view.borrow_mut().mark_saved(snapshot);
        }
        show_state(&data, &shown.view.borrow());
        doc::show_state(ui, &shown.view.borrow());
    }
}

/// Lo que dice la pantalla sobre el archivo.
fn show_state(data: &ViewerData, view: &View) {
    data.set_description(view.description().into());
    data.set_unsaved(view.has_changes());
}

pub fn connect(ui: &MainWindow) {
    connect_editor(ui);
    let data = ui.global::<ViewerData>();
    let weak = ui.as_weak();
    data.on_filter(move |query| {
        if let Some(ui) = weak.upgrade() {
            filter(&ui.global::<ViewerData>(), &query);
        }
    });
    let weak = ui.as_weak();
    data.on_resize(move |width| {
        if let Some(ui) = weak.upgrade()
            && width >= NARROWEST
        {
            resize(
                &ui.global::<ViewerData>(),
                usize::try_from(width).unwrap_or(USUAL),
            );
        }
    });
}

fn connect_editor(ui: &MainWindow) {
    let data = ui.global::<ViewerData>();
    // El trozo que está en el editor.
    let open = Rc::new(RefCell::new(None::<Fragment>));

    let (weak, fragment) = (ui.as_weak(), open.clone());
    data.on_edit(move |index| {
        if let Some(ui) = weak.upgrade() {
            let data = ui.global::<ViewerData>();
            if data.get_read_only() {
                refuse(&ui);
            } else if let Some(found) = fragment_at(&data, usize::try_from(index).unwrap_or(0)) {
                open_editor(&data, &found);
                fragment.replace(Some(found));
            }
        }
    });
    let (weak, fragment) = (ui.as_weak(), open.clone());
    data.on_apply(move || {
        let Some(ui) = weak.upgrade() else { return };
        // El editor es el mismo para una línea de texto y para una celda.
        if ui.global::<BookData>().get_open() {
            book::apply(&ui);
        } else if let Some(fragment) = fragment.borrow().as_ref() {
            let data = ui.global::<ViewerData>();
            let text = data.get_editor_text();
            change(&data, fragment, |view| view.replace(fragment, &text));
        }
    });
    let (weak, fragment) = (ui.as_weak(), open);
    data.on_delete_line(move || {
        if let Some(ui) = weak.upgrade()
            && let Some(fragment) = fragment.borrow().as_ref()
        {
            let data = ui.global::<ViewerData>();
            change(&data, fragment, |view| view.delete_line(fragment));
        }
    });
    let weak = ui.as_weak();
    data.on_save(move || {
        if let Some(ui) = weak.upgrade() {
            let data = ui.global::<ViewerData>();
            if !data.get_saving() {
                data.set_saving(true);
                ui.invoke_save_file();
            }
        }
    });
}

/// Dice por qué no se puede cambiar el archivo y ofrece guardar una copia. Lo que va dentro de
/// un ZIP solo se ve.
pub fn refuse(ui: &MainWindow) {
    let data = ui.global::<ViewerData>();
    log::info!("no se puede cambiar: el archivo es de solo lectura");
    if ui.global::<ArchiveData>().get_inside() {
        data.set_failure("Está dentro de un ZIP: solo se puede ver.".into());
        data.set_dialog("locked".into());
        return;
    }
    let failure = format!(
        "{} Puedes guardar una copia y cambiar esa.",
        prodocs_core::xlsx::EditError::ReadOnly
    );
    data.set_failure(failure.into());
    data.set_dialog("read-only".into());
}

/// Lo que se edita al tocar la fila que hace `index` de las que se ven. Debajo de la última, esa.
fn fragment_at(data: &ViewerData, index: usize) -> Option<Fragment> {
    let shown = shown(data)?;
    let view = shown.view.borrow();
    let row = match &shown.matching {
        None => index.min(view.rows().saturating_sub(1)),
        Some(rows) => *rows.get(index).or_else(|| rows.last())?,
    };
    view.fragment(row)
}

fn open_editor(data: &ViewerData, fragment: &Fragment) {
    let part = if fragment.whole { "" } else { " (un trozo)" };
    data.set_editor_title(format!("Línea {}{part}", fragment.line).into());
    data.set_editor_text(fragment.text.as_str().into());
    data.set_editor_label("Texto de la línea".into());
    data.set_editor_multiline(true);
    data.set_editor_whole(fragment.whole);
    data.set_editor_error("".into());
    data.set_editing(true);
}

/// Hace un cambio y lo enseña; si no se puede, el editor se queda y dice por qué.
fn change(
    data: &ViewerData,
    fragment: &Fragment,
    edit: impl FnOnce(&mut View) -> Result<(), EditError>,
) {
    let Some(old) = shown(data) else { return };
    let started = Instant::now();
    let (before, result) = {
        let mut view = old.view.borrow_mut();
        let size = view.snapshot().bytes.len();
        let result = edit(&mut view);
        // El sitio al que se vuelve al dejar de buscar se mueve con lo que cambia delante.
        let now = view.snapshot().bytes.len();
        let before = old.before.map(|mut place| {
            if place.byte > fragment.start() {
                place.byte = (place.byte + now).saturating_sub(size);
            }
            place
        });
        (before, result)
    };
    if let Err(error) = result {
        // La letra que no cabe en la codificación es contenido del archivo: no va al registro.
        match &error {
            EditError::CannotWrite { encoding, .. } => {
                log::warn!(
                    "no se puede hacer el cambio: falta una letra en {}",
                    encoding.name()
                );
            }
            EditError::Io(cause) => log::warn!("no se puede hacer el cambio: {:?}", cause.kind()),
        }
        data.set_editor_error(error.to_string().into());
        return;
    }
    data.set_editing(false);
    let matching = old
        .matching
        .is_some()
        .then(|| old.view.borrow_mut().matching_rows(&old.query))
        .flatten();
    data.set_margin(int(old.view.borrow().label_width()));
    show_state(data, &old.view.borrow());
    data.set_rows(ModelRc::new(Rows {
        view: old.view,
        matching,
        query: old.query,
        before,
    }));
    log::info!(
        "cambio en el archivo en {:.2} ms",
        started.elapsed().as_secs_f64() * 1_000.0
    );
}

/// Lo que hay ahora en pantalla.
struct Shown {
    view: Rc<RefCell<View>>,
    matching: Option<Vec<usize>>,
    query: String,
    before: Option<Place>,
}

fn shown(data: &ViewerData) -> Option<Shown> {
    let model = data.get_rows();
    let rows = model.as_any().downcast_ref::<Rows>()?;
    Some(Shown {
        view: rows.view.clone(),
        matching: rows.matching.clone(),
        query: rows.query.clone(),
        before: rows.before,
    })
}

fn filter(data: &ViewerData, query: &str) {
    let Some(old) = shown(data) else { return };
    let started = Instant::now();
    let matching = old.view.borrow_mut().matching_rows(query);
    if matching.is_none() && old.matching.is_none() {
        return; // no se buscaba nada y sigue igual
    }
    let before = old.before.or_else(|| Some(top(data, &old)));
    // Cada búsqueda empieza por su primer resultado; al vaciarla se vuelve adonde se estaba.
    let (offset, before) = match &matching {
        Some(_) => (0.0, before),
        None => (
            before.map_or(0.0, |place| offset_of(data, &old.view, None, place)),
            None,
        ),
    };
    data.set_focused(matching.is_some());
    let rows = Rows {
        view: old.view,
        matching,
        query: query.to_owned(),
        before,
    };
    let count = rows.row_count();
    data.set_rows(ModelRc::new(rows));
    data.set_offset_y(offset);
    // Lo buscado no va al registro: puede ser el nombre de una persona.
    log::info!(
        "búsqueda en el archivo: {count} filas en {:.2} ms",
        started.elapsed().as_secs_f64() * 1_000.0
    );
}

/// Vuelve a partir el archivo en filas sin perder el sitio.
fn resize(data: &ViewerData, width: usize) {
    let Some(old) = shown(data) else { return };
    let place = top(data, &old);
    if !old.view.borrow_mut().set_width(width) {
        return;
    }
    let matching = old
        .matching
        .is_some()
        .then(|| old.view.borrow_mut().matching_rows(&old.query))
        .flatten();
    let offset = offset_of(data, &old.view, matching.as_deref(), place);
    data.set_margin(int(old.view.borrow().label_width()));
    data.set_rows(ModelRc::new(Rows {
        view: old.view,
        matching,
        query: old.query,
        before: old.before,
    }));
    data.set_offset_y(offset);
}

/// El sitio que está ahora arriba.
fn top(data: &ViewerData, shown: &Shown) -> Place {
    let height = data.get_row_height();
    let above = (-data.get_offset_y()).max(0.0);
    let index = (above / height).floor();
    let row = match &shown.matching {
        None => index as usize,
        Some(rows) => rows
            .get(index as usize)
            .or_else(|| rows.last())
            .copied()
            .unwrap_or(0),
    };
    let view = shown.view.borrow();
    Place {
        byte: view.row_start(row.min(view.rows().saturating_sub(1))),
        hidden: above - index * height,
    }
}

/// El desplazamiento que deja `place` arriba.
fn offset_of(
    data: &ViewerData,
    view: &RefCell<View>,
    matching: Option<&[usize]>,
    place: Place,
) -> f32 {
    let row = view.borrow().row_at(place.byte);
    let index = matching.map_or(row, |rows| rows.partition_point(|&shown| shown < row));
    -(index as f32 * data.get_row_height() + place.hidden)
}

fn int(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

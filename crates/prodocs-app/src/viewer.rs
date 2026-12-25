//! Une la vista del archivo abierto con la de `prodocs-core`: las filas, la búsqueda y el ancho.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use prodocs_core::view::View;
use slint::{ComponentHandle, Model, ModelRc, ModelTracker};

use crate::{MainWindow, ViewerData, ViewerRow};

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
    data.set_rows(ModelRc::new(Rows {
        view: Rc::new(RefCell::new(view)),
        matching: None,
        query: String::new(),
        before: None,
    }));
}

/// Suelta el archivo que hubiera.
pub fn release(ui: &MainWindow) {
    ui.global::<ViewerData>().set_rows(ModelRc::default());
}

pub fn connect(ui: &MainWindow) {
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

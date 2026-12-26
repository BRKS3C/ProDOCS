//! Une la lista de un ZIP con la de `prodocs-core`: la búsqueda por nombre, abrir uno de dentro y
//! volver.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use prodocs_core::archive::{Archive, EntryError};
use prodocs_core::content::{Content, prepare};
use slint::{ComponentHandle, Model, ModelRc, ModelTracker};

use crate::{ArchiveData, ArchiveRow, MainWindow, OpenedData, ViewerData, opened, viewer};

/// Un ZIP abierto, y cómo se estaba viendo su lista.
struct Level {
    archive: Archive,
    query: String,
    offset: f32,
    /// Dónde estaba la lista completa antes de buscar.
    before: f32,
}

/// Los ZIP abiertos, del de fuera al que se ve.
type Levels = Rc<RefCell<Vec<Level>>>;

/// Las entradas a la vista del último ZIP. Solo se escriben las que la interfaz pide.
struct Rows {
    levels: Levels,
    /// Las que deja la búsqueda; `None` si se ven todas.
    matching: Option<Vec<usize>>,
}

impl Rows {
    /// Qué entrada del ZIP ocupa la fila `row`.
    fn entry(&self, row: usize) -> Option<usize> {
        match &self.matching {
            Some(matching) => matching.get(row).copied(),
            None => {
                let levels = self.levels.borrow();
                (row < levels.last()?.archive.entries().len()).then_some(row)
            }
        }
    }
}

impl Model for Rows {
    type Data = ArchiveRow;

    fn row_count(&self) -> usize {
        self.matching.as_ref().map_or_else(
            || {
                let levels = self.levels.borrow();
                levels
                    .last()
                    .map_or(0, |level| level.archive.entries().len())
            },
            Vec::len,
        )
    }

    fn row_data(&self, row: usize) -> Option<ArchiveRow> {
        let at = self.entry(row)?;
        let levels = self.levels.borrow();
        let entry = levels.last()?.archive.entries().get(at)?;
        Some(ArchiveRow {
            name: entry.name.as_str().into(),
            detail: entry.detail().into(),
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Los ZIP abiertos y lo que deja su búsqueda, si hay alguno.
fn shown(data: &ArchiveData) -> Option<(Levels, Option<Vec<usize>>)> {
    let model = data.get_rows();
    let rows = model.as_any().downcast_ref::<Rows>()?;
    Some((rows.levels.clone(), rows.matching.clone()))
}

/// Pone en pantalla la lista de `archive`, dentro de la que hubiera.
pub fn show(ui: &MainWindow, archive: Archive) {
    let data = ui.global::<ArchiveData>();
    let levels = shown(&data).map(|(levels, _)| levels).unwrap_or_default();
    levels.borrow_mut().push(Level {
        archive,
        query: String::new(),
        offset: 0.0,
        before: 0.0,
    });
    list(ui, levels);
}

/// La lista del último nivel, como se dejó.
fn list(ui: &MainWindow, levels: Levels) {
    let data = ui.global::<ArchiveData>();
    let (matching, description, query, offset, name, notice, deeper) = {
        let all = levels.borrow();
        let Some(level) = all.last() else { return };
        let matching = level.archive.matching(&level.query);
        (
            matching.clone(),
            level.archive.summary(matching.as_ref().map(Vec::len)),
            level.query.clone(),
            level.offset,
            level.archive.name().to_owned(),
            level.archive.notice(),
            all.len() > 1,
        )
    };
    ui.global::<OpenedData>().set_title(name.into());
    ui.global::<ViewerData>()
        .set_notice(notice.unwrap_or_default().into());
    data.set_focused(matching.is_some());
    data.set_description(description.into());
    data.set_rows(ModelRc::new(Rows { levels, matching }));
    data.set_offset_y(offset);
    data.set_open(true);
    data.set_inside(deeper);
    ui.set_viewer_query(query.into());
}

/// Atrás: de lo de dentro a su lista y de la lista de un ZIP de dentro a la del de fuera.
fn back(ui: &MainWindow) {
    let data = ui.global::<ArchiveData>();
    let Some((levels, _)) = shown(&data) else {
        return;
    };
    if data.get_open() {
        if levels.borrow().len() < 2 {
            return;
        }
        levels.borrow_mut().pop();
    } else {
        // Lo que aún se esté sacando ya no se enseña.
        opened::next_request(ui);
    }
    opened::clear(ui);
    ui.global::<OpenedData>().set_viewing(true);
    list(ui, levels);
}

fn search(ui: &MainWindow, query: &str) {
    let data = ui.global::<ArchiveData>();
    let Some((levels, old)) = shown(&data) else {
        return;
    };
    let started = Instant::now();
    let (matching, description, offset) = {
        let mut all = levels.borrow_mut();
        let Some(level) = all.last_mut() else { return };
        if level.query == query {
            return;
        }
        level.query = query.to_owned();
        let matching = level.archive.matching(query);
        if matching.is_none() && old.is_none() {
            return; // no se buscaba nada y sigue igual
        }
        if old.is_none() {
            level.before = data.get_offset_y();
        }
        // Cada búsqueda empieza por arriba; al vaciarla se vuelve adonde se estaba.
        let offset = if matching.is_some() {
            0.0
        } else {
            level.before
        };
        let description = level.archive.summary(matching.as_ref().map(Vec::len));
        (matching, description, offset)
    };
    data.set_focused(matching.is_some());
    data.set_description(description.into());
    let rows = Rows { levels, matching };
    let count = rows.row_count();
    data.set_rows(ModelRc::new(rows));
    data.set_offset_y(offset);
    // Lo buscado no va al registro: puede ser el nombre de una persona.
    log::info!(
        "búsqueda en el ZIP: {count} entradas en {:.2} ms",
        started.elapsed().as_secs_f64() * 1_000.0
    );
}

/// Lo que hay que sacar del ZIP. Puede ir a otro hilo.
pub struct Job {
    archive: Archive,
    entry: usize,
    request: i32,
    width: usize,
}

/// Lo sacado, o por qué no se ha podido.
pub struct Done {
    request: i32,
    content: Result<Content, EntryError>,
}

impl Job {
    pub fn run(self) -> Done {
        let started = Instant::now();
        let content = self.archive.read(self.entry).map(|document| {
            // Ni el nombre ni la carpeta van al registro: pueden ser de una persona.
            log::info!(
                "entrada del ZIP sacada: {} bytes en {} ms",
                document.bytes.len(),
                started.elapsed().as_millis()
            );
            prepare(document, self.width)
        });
        Done {
            request: self.request,
            content,
        }
    }
}

/// Se ha tocado la fila `row`: o dice por qué no se puede abrir o queda la pantalla de espera y
/// se devuelve lo que hay que sacar.
pub fn open_entry(ui: &MainWindow, row: usize) -> Option<Job> {
    let data = ui.global::<ArchiveData>();
    if !data.get_open() {
        return None;
    }
    let (levels, matching) = shown(&data)?;
    let (archive, entry) = {
        let rows = Rows {
            levels: levels.clone(),
            matching,
        };
        let entry = rows.entry(row)?;
        let mut all = levels.borrow_mut();
        let level = all.last_mut()?;
        if let Err(error) = level.archive.check(entry) {
            fail(&data, &error);
            return None;
        }
        level.offset = data.get_offset_y();
        (level.archive.clone(), entry)
    };
    let width = viewer::width(ui);
    let request = opened::opening_inside(ui);
    data.set_open(false);
    data.set_inside(true);
    Some(Job {
        archive,
        entry,
        request,
        width,
    })
}

/// Enseña lo sacado, si todavía se espera.
pub fn entry_ready(ui: &MainWindow, done: Done) {
    if !opened::is_current(ui, done.request) {
        return;
    }
    match done.content {
        Ok(content) => opened::present(ui, content),
        Err(error) => {
            back(ui);
            fail(&ui.global::<ArchiveData>(), &error);
        }
    }
}

fn fail(data: &ArchiveData, error: &EntryError) {
    log::info!("no se puede sacar del ZIP: {error:?}");
    data.set_failure(error.to_string().into());
}

/// Une la lista con la lógica. Lo de dentro se saca en el acto; en Android se cambia para que no
/// pare la interfaz.
pub fn connect(ui: &MainWindow) {
    let data = ui.global::<ArchiveData>();
    let weak = ui.as_weak();
    data.on_search(move |query| {
        if let Some(ui) = weak.upgrade() {
            search(&ui, &query);
        }
    });
    let weak = ui.as_weak();
    data.on_open_entry(move |row| {
        if let Some(ui) = weak.upgrade()
            && let Ok(row) = usize::try_from(row)
            && let Some(job) = open_entry(&ui, row)
        {
            entry_ready(&ui, job.run());
        }
    });
    let weak = ui.as_weak();
    data.on_back(move || {
        if let Some(ui) = weak.upgrade() {
            back(&ui);
        }
    });
}

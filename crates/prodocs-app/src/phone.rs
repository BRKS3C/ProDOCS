//! «Buscar en todo el teléfono»: el permiso, lo que se va encontrando al recorrerlo y lo que
//! coincide con lo escrito. Pedir el permiso y recorrer en otro hilo es cosa de Android: aquí no
//! hay nada suyo.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use prodocs_core::document::size_text;
use prodocs_core::finder::{Found, Index, Query};
use slint::{ComponentHandle, Model, ModelRc, ModelTracker, Timer};

use crate::{MainWindow, PhoneData, PhoneRow};

/// Mientras se recorre el teléfono, lo que llega se mira cada poco y no tanda a tanda.
const REFRESH: Duration = Duration::from_millis(200);

/// Uno de los sitios donde se busca.
pub struct Storage {
    pub path: PathBuf,
    /// Cómo se llama en la lista: «Tarjeta SD». El del propio teléfono no lleva nombre.
    pub name: String,
}

/// Un recorrido en marcha: con `id` se entrega lo que encuentra y `cancel` es cierto cuando ya
/// no hace falta.
pub struct Scan {
    pub id: u64,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    /// Si se puede ver el teléfono; `None` mientras no se sabe.
    allowed: Option<bool>,
    storages: Vec<Storage>,
    /// Lo que se enseña.
    index: Index,
    /// Lo que junta un recorrido nuevo mientras se sigue enseñando el anterior, ya entero.
    next: Option<Index>,
    /// `index` es de un recorrido terminado.
    complete: bool,
    walking: Option<Scan>,
    last_scan: u64,
    query: Option<Query>,
    /// Ya está pedido volver a mirar lo que ha llegado.
    scheduled: bool,
    /// Filas preparadas, para que los tests comprueben que solo se preparan las que se ven.
    built: Cell<usize>,
}

impl State {
    fn stop(&mut self) {
        if let Some(scan) = self.walking.take() {
            scan.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Si llega de este recorrido, es del que se espera.
    fn is_walking(&self, id: u64) -> bool {
        self.walking.as_ref().is_some_and(|scan| scan.id == id)
    }

    fn status(&self, found: usize) -> String {
        let files = match found {
            1 => "1 archivo".to_owned(),
            _ => format!("{found} archivos"),
        };
        match (self.walking.is_some(), found) {
            (true, 0) => "Buscando…".to_owned(),
            (true, _) => format!("Buscando… {files}"),
            (false, 0) => "Sin coincidencias en el teléfono".to_owned(),
            (false, _) => files,
        }
    }

    /// La carpeta de un archivo tal como se cuenta: sin la parte que no dice nada.
    fn place(&self, folder: &Path) -> String {
        for storage in &self.storages {
            let Ok(inside) = folder.strip_prefix(&storage.path) else {
                continue;
            };
            let inside = inside
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            return match (storage.name.is_empty(), inside.is_empty()) {
                (true, true) => "Almacenamiento interno".to_owned(),
                (true, false) => inside,
                (false, true) => storage.name.clone(),
                (false, false) => format!("{}/{inside}", storage.name),
            };
        }
        folder.to_string_lossy().into_owned()
    }
}

/// Los archivos que coinciden. Solo se escriben los que la interfaz pide.
struct Rows {
    state: Rc<RefCell<State>>,
    /// Sus lugares en el índice, en el orden en que se enseñan.
    hits: Vec<usize>,
}

impl Model for Rows {
    type Data = PhoneRow;

    fn row_count(&self) -> usize {
        self.hits.len()
    }

    fn row_data(&self, row: usize) -> Option<PhoneRow> {
        let state = self.state.borrow();
        let found = state.index.files().get(*self.hits.get(row)?)?;
        state.built.set(state.built.get() + 1);
        Some(PhoneRow {
            name: found.name.as_str().into(),
            detail: format!("{} · {}", size_text(found.size), state.place(&found.folder)).into(),
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Prepara la búsqueda en el teléfono. `explanation` dice para qué se pide el permiso, `ask`
/// lleva a concederlo y `open` abre uno de los encontrados.
pub fn connect(
    ui: &MainWindow,
    explanation: &str,
    ask: impl Fn(&MainWindow) + 'static,
    open: impl Fn(&MainWindow, Found) + 'static,
) {
    let state = Rc::new(RefCell::new(State::default()));
    let data = ui.global::<PhoneData>();
    data.set_explanation(explanation.into());
    data.set_rows(ModelRc::new(Rows {
        state: state.clone(),
        hits: Vec::new(),
    }));

    let (shared, weak) = (state.clone(), ui.as_weak());
    data.on_filter(move |text| {
        let Some(ui) = weak.upgrade() else { return };
        shared.borrow_mut().query = Query::new(&text);
        ui.global::<PhoneData>().set_offset(0.0);
        show(&ui, &shared);
    });

    let weak = ui.as_weak();
    data.on_grant(move || {
        if let Some(ui) = weak.upgrade() {
            ask(&ui);
        }
    });

    let weak = ui.as_weak();
    data.on_open(move |row| {
        let Some(ui) = weak.upgrade() else { return };
        let found = with_rows(&ui, |rows| {
            let at = *rows.hits.get(usize::try_from(row).ok()?)?;
            rows.state.borrow().index.files().get(at).cloned()
        });
        if let Some(found) = found.flatten() {
            open(&ui, found);
        }
    });
}

/// Si se puede ver el teléfono. Al dejar de poder, se olvida lo encontrado.
pub fn set_allowed(ui: &MainWindow, allowed: bool) {
    let Some(state) = state(ui) else { return };
    {
        let mut state = state.borrow_mut();
        state.allowed = Some(allowed);
        if !allowed {
            state.stop();
            state.index = Index::default();
            state.next = None;
            state.complete = false;
        }
    }
    show(ui, &state);
}

/// Empieza un recorrido de `storages`, parando el que hubiera. Si ya hay uno entero, se sigue
/// enseñando hasta que acabe este.
pub fn begin(ui: &MainWindow, storages: &[Storage]) -> Scan {
    let cancel = Arc::new(AtomicBool::new(false));
    let Some(state) = state(ui) else {
        return Scan { id: 0, cancel };
    };
    let id = {
        let mut state = state.borrow_mut();
        state.stop();
        state.storages = storages
            .iter()
            .map(|storage| Storage {
                path: storage.path.clone(),
                name: storage.name.clone(),
            })
            .collect();
        if state.complete {
            state.next = Some(Index::default());
        } else {
            state.index = Index::default();
            state.next = None;
        }
        state.last_scan += 1;
        state.walking = Some(Scan {
            id: state.last_scan,
            cancel: cancel.clone(),
        });
        state.last_scan
    };
    show(ui, &state);
    Scan { id, cancel }
}

/// Una tanda del recorrido `id`.
pub fn add(ui: &MainWindow, id: u64, batch: Vec<Found>) {
    let Some(state) = state(ui) else { return };
    {
        let mut state = state.borrow_mut();
        if !state.is_walking(id) {
            return;
        }
        match &mut state.next {
            Some(next) => return next.add(batch),
            None => state.index.add(batch),
        }
        if state.query.is_none() || std::mem::replace(&mut state.scheduled, true) {
            return;
        }
    }
    let weak = ui.as_weak();
    Timer::single_shot(REFRESH, move || {
        if let Some(ui) = weak.upgrade() {
            show(&ui, &state);
        }
    });
}

/// El recorrido `id` ha acabado.
pub fn finished(ui: &MainWindow, id: u64) {
    let Some(state) = state(ui) else { return };
    {
        let mut state = state.borrow_mut();
        if !state.is_walking(id) {
            return;
        }
        state.walking = None;
        if let Some(next) = state.next.take() {
            state.index = next;
        }
        state.complete = true;
    }
    show(ui, &state);
}

#[cfg(test)]
pub fn rows_built(ui: &MainWindow) -> usize {
    state(ui).map_or(0, |state| state.borrow().built.get())
}

/// Vuelve a buscar y lo enseña.
fn show(ui: &MainWindow, state: &Rc<RefCell<State>>) {
    let started = Instant::now();
    // Sin nada prestado al tocar la interfaz, que puede pedir filas.
    let (offer, searching, status, hits) = {
        let mut state = state.borrow_mut();
        state.scheduled = false;
        let allowed = state.allowed == Some(true);
        let query = state.query.as_ref().filter(|_| allowed);
        let hits = query.map_or_else(Vec::new, |query| state.index.search(query));
        if query.is_some() {
            // Cuántos y cuánto: ni lo escrito ni los nombres van al registro.
            log::info!(
                "en el teléfono: {} archivos en {:.1} ms",
                hits.len(),
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
        (
            state.allowed == Some(false),
            query.is_some(),
            state.status(hits.len()),
            hits,
        )
    };
    let data = ui.global::<PhoneData>();
    data.set_offer(offer);
    data.set_searching(searching);
    data.set_status(status.into());
    data.set_rows(ModelRc::new(Rows {
        state: state.clone(),
        hits,
    }));
}

fn with_rows<R>(ui: &MainWindow, use_it: impl FnOnce(&Rows) -> R) -> Option<R> {
    let rows = ui.global::<PhoneData>().get_rows();
    rows.as_any().downcast_ref::<Rows>().map(use_it)
}

/// Lo que se sabe de la búsqueda de `ui`, si está preparada.
fn state(ui: &MainWindow) -> Option<Rc<RefCell<State>>> {
    with_rows(ui, |rows| rows.state.clone())
}

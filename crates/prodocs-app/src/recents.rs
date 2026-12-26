//! La lista de recientes del inicio y lo que se guarda de ella en la carpeta privada de la app.

use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use prodocs_core::document::size_text;
use prodocs_core::recent::{Recent, Recents, Source, copy_name, is_path};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{MainWindow, RecentRow, RecentsData};

/// Dónde está la lista, dentro de la carpeta de la app.
const LIST: &str = "recientes.json";
/// Y las copias de lo que no se puede volver a leer de donde vino.
const COPIES: &str = "recientes";

struct State {
    folder: PathBuf,
    list: Recents,
    query: String,
    /// El lugar en la lista de cada fila a la vista.
    shown: Vec<usize>,
    /// Devuelve a Android el permiso de una dirección que ya no se recuerda.
    release: Box<dyn Fn(&str)>,
}

impl State {
    fn show(&mut self, ui: &MainWindow) {
        self.shown = self.list.matching(&self.query);
        let rows: Vec<RecentRow> = self
            .shown
            .iter()
            .map(|&at| {
                let entry = &self.list.items()[at];
                let copy = match entry.source {
                    Source::Copy(_) => " · copia guardada en la app",
                    Source::Uri(_) | Source::Path(_) => "",
                };
                RecentRow {
                    name: entry.name.as_str().into(),
                    detail: format!("{}{copy}", size_text(entry.size)).into(),
                }
            })
            .collect();
        let data = ui.global::<RecentsData>();
        data.set_rows(ModelRc::new(VecModel::from(rows)));
        data.set_any(!self.list.items().is_empty());
    }

    /// Guarda la lista y la enseña. `dropped` son las que han salido de ella.
    fn changed(&mut self, ui: &MainWindow, dropped: Vec<Recent>) {
        for entry in dropped {
            match &entry.source {
                Source::Uri(uri) => (self.release)(uri),
                // No hay permiso que devolver ni copia que borrar.
                Source::Path(_) => {}
                Source::Copy(copy) => {
                    if let Err(error) = std::fs::remove_file(copy_path(&self.folder, copy)) {
                        log::warn!("no se puede borrar una copia: {:?}", error.kind());
                    }
                }
            }
        }
        if let Err(error) = write(&self.folder.join(LIST), self.list.to_json().as_bytes()) {
            log::warn!("no se pueden guardar los recientes: {:?}", error.kind());
        }
        self.show(ui);
    }
}

/// Enseña lo guardado en `folder` y lo mantiene al día. `open` abre uno de la lista y `release`
/// recibe las direcciones que dejan de recordarse.
pub fn connect(
    ui: &MainWindow,
    folder: PathBuf,
    open: impl Fn(&MainWindow, Recent) + 'static,
    release: impl Fn(&str) + 'static,
) {
    let list = std::fs::read_to_string(folder.join(LIST))
        .map(|text| Recents::from_json(&text))
        .unwrap_or_default();
    delete_orphans(&folder, &list);
    let state = Rc::new(RefCell::new(State {
        folder,
        list,
        query: String::new(),
        shown: Vec::new(),
        release: Box::new(release),
    }));
    state.borrow_mut().show(ui);

    let data = ui.global::<RecentsData>();
    let (shared, weak) = (state.clone(), ui.as_weak());
    data.on_filter(move |query| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = shared.borrow_mut();
        state.query = query.into();
        state.show(&ui);
    });

    let (shared, weak) = (state.clone(), ui.as_weak());
    data.on_open(move |row| {
        let Some(ui) = weak.upgrade() else { return };
        let entry = {
            let state = shared.borrow();
            usize::try_from(row)
                .ok()
                .and_then(|row| state.shown.get(row))
                .map(|&at| state.list.items()[at].clone())
        };
        // Sin nada prestado: abrir puede volver a tocar la lista.
        if let Some(entry) = entry {
            open(&ui, entry);
        }
    });

    let (shared, weak) = (state.clone(), ui.as_weak());
    data.on_remove(move |row| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = shared.borrow_mut();
        let at = usize::try_from(row)
            .ok()
            .and_then(|row| state.shown.get(row).copied());
        if let Some(removed) = at.and_then(|at| state.list.remove(at)) {
            state.changed(&ui, vec![removed]);
        }
    });

    let (shared, weak) = (state.clone(), ui.as_weak());
    data.on_remember(move |source, copy, name, size| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = shared.borrow_mut();
        let dropped = state.list.add(Recent {
            source: source_of(source.into(), copy),
            name: name.into(),
            size: size.parse().unwrap_or(0),
        });
        state.changed(&ui, dropped);
    });

    let (shared, weak) = (state, ui.as_weak());
    data.on_forget(move |source, copy| {
        let Some(ui) = weak.upgrade() else { return };
        let source = source_of(source.into(), copy);
        let mut state = shared.borrow_mut();
        let at = state
            .list
            .items()
            .iter()
            .position(|entry| entry.source == source);
        if let Some(removed) = at.and_then(|at| state.list.remove(at)) {
            state.changed(&ui, vec![removed]);
        }
    });
}

fn source_of(source: String, copy: bool) -> Source {
    if copy {
        Source::Copy(source)
    } else if is_path(&source) {
        Source::Path(source)
    } else {
        Source::Uri(source)
    }
}

fn parts(source: &Source) -> (&str, bool) {
    match source {
        Source::Uri(uri) => (uri, false),
        Source::Copy(copy) => (copy, true),
        Source::Path(path) => (path, false),
    }
}

/// Apunta `entry` como el último abierto.
pub fn remember(ui: &MainWindow, entry: &Recent) {
    let (source, copy) = parts(&entry.source);
    ui.global::<RecentsData>().invoke_remember(
        source.into(),
        copy,
        entry.name.as_str().into(),
        entry.size.to_string().into(),
    );
}

/// Deja de recordar lo que venía de `source`.
pub fn forget(ui: &MainWindow, source: &Source) {
    let (source, copy) = parts(source);
    ui.global::<RecentsData>()
        .invoke_forget(source.into(), copy);
}

/// Dónde está la copia `name`.
pub fn copy_path(folder: &Path, name: &str) -> PathBuf {
    folder.join(COPIES).join(name)
}

/// Guarda una copia de un archivo y devuelve su nombre.
pub fn store_copy(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<String> {
    let copy = copy_name(name, bytes);
    write(&copy_path(folder, &copy), bytes)?;
    Ok(copy)
}

/// Escribe `path` de una vez: si algo falla a medias, se queda lo que había.
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let part = path.with_extension("part");
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, path)
}

/// Borra las copias que ya no son de ninguno de la lista (la app se cerró a medias).
fn delete_orphans(folder: &Path, list: &Recents) {
    let Ok(files) = std::fs::read_dir(folder.join(COPIES)) else {
        return;
    };
    for file in files.flatten() {
        let name = file.file_name();
        let used = list.items().iter().any(|entry| {
            matches!(&entry.source, Source::Copy(copy) if name == std::ffi::OsStr::new(copy))
        });
        if !used && let Err(error) = std::fs::remove_file(file.path()) {
            log::warn!("no se puede borrar una copia: {:?}", error.kind());
        }
    }
}

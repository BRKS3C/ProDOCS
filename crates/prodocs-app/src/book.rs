//! Une la vista de un libro con la de `prodocs-core`: la hoja que se ve, sus celdas, las
//! pestañas, la búsqueda y la edición.

use std::any::Any;
use std::cell::RefCell;
use std::ops::Range;
use std::time::{Duration, Instant};

use prodocs_core::book::{Book, Found, Grid, SheetIndex, Shown, Target};
use prodocs_core::document::Bytes;
use prodocs_core::view::Snapshot;
use prodocs_core::xlsx::{Align, Color, EditError};
use slint::{ComponentHandle, Model, ModelRc, ModelTracker, SharedString, VecModel};

use crate::{
    BookCellData, BookColumn, BookData, BookMerge, FoundSheet, MainWindow, Span, ViewerData,
};

/// El libro abierto y la hoja que se ve.
struct Open {
    book: Book,
    tab: usize,
    grid: Grid,
    /// Dónde se dejó cada hoja con la vista completa.
    places: Vec<(f32, f32)>,
    /// Cada hoja preparada para buscar. Se hace con la primera búsqueda: abrir no lo paga.
    index: Vec<SheetIndex>,
    /// Lo encontrado en cada hoja mientras se busca, y qué se busca.
    found: Option<Vec<Found>>,
    query: String,
    /// La celda que está en el editor.
    target: Option<Target>,
}

/// Las pestañas: los nombres de las hojas. Con ellas va el libro, que se suelta al vaciarlas.
struct Tabs {
    names: Vec<SharedString>,
    open: RefCell<Open>,
}

impl Model for Tabs {
    type Data = SharedString;

    fn row_count(&self) -> usize {
        self.names.len()
    }

    fn row_data(&self, row: usize) -> Option<SharedString> {
        self.names.get(row).cloned()
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub fn connect(ui: &MainWindow) {
    let data = ui.global::<BookData>();

    let weak = ui.as_weak();
    data.on_column_span(move |_, offset, view, first, end| {
        let span = with(&weak, |open| {
            let range = index(first)..index(end);
            open.grid.column_span(offset, view, range)
        });
        span.map_or_else(Span::default, |span| Span {
            first: int(span.first),
            count: int(span.count),
        })
    });

    let weak = ui.as_weak();
    data.on_column(move |_, column| {
        with(&weak, |open| {
            let at = open.grid.column(index(column))?;
            Some(BookColumn {
                x: at.left,
                width: at.width,
                label: open.grid.column_label(index(column)).into(),
            })
        })
        .flatten()
        .unwrap_or_default()
    });

    let weak = ui.as_weak();
    data.on_cell(move |_, row, column| {
        with(&weak, |open| {
            cell(open.book.cell(&open.grid, index(row), index(column)))
        })
        .unwrap_or_default()
    });

    let weak = ui.as_weak();
    data.on_row_label(move |_, row| {
        with(&weak, |open| open.grid.row_number(index(row)))
            .flatten()
            .map_or_else(SharedString::default, |number| number.to_string().into())
    });

    let weak = ui.as_weak();
    data.on_merges(move |_, row, rows, column, columns| {
        let rows = span(row, rows);
        let columns = span(column, columns);
        let merges = with(&weak, |open| {
            open.grid
                .merges_in(rows, columns)
                .map(|merge| {
                    let x = open.grid.width_of(merge.columns.start);
                    BookMerge {
                        row: int(merge.rows.start),
                        rows: int(merge.rows.len()),
                        x,
                        width: open.grid.width_of(merge.columns.end) - x,
                        cell: cell(open.book.merged(&open.grid, merge)),
                    }
                })
                .collect::<Vec<_>>()
        });
        ModelRc::new(VecModel::from(merges.unwrap_or_default()))
    });

    let weak = ui.as_weak();
    data.on_select(move |tab| {
        if let Some(ui) = weak.upgrade() {
            select(&ui, index(tab));
        }
    });

    let weak = ui.as_weak();
    data.on_zoomed(move || {
        if let Some(ui) = weak.upgrade() {
            let zoom = ui.global::<BookData>().get_zoom();
            log::info!("hoja al {:.0} %", zoom * 100.0);
        }
    });

    let weak = ui.as_weak();
    data.on_search(move |query| {
        if let Some(ui) = weak.upgrade() {
            search(&ui, &query);
        }
    });

    let weak = ui.as_weak();
    data.on_edit(move |row, x| {
        if let Some(ui) = weak.upgrade()
            && let Ok(row) = usize::try_from(row)
        {
            edit(&ui, row, x);
        }
    });
}

/// Pone el libro en pantalla, por su primera hoja.
pub fn show(ui: &MainWindow, book: Book) {
    let data = ui.global::<BookData>();
    let names: Vec<SharedString> = book.tabs().map(SharedString::from).collect();
    let open = RefCell::new(Open {
        places: vec![(0.0, 0.0); names.len()],
        grid: grid(&book, 0),
        tab: 0,
        book,
        index: Vec::new(),
        found: None,
        query: String::new(),
        target: None,
    });
    data.set_tabs(ModelRc::new(Tabs { names, open }));
    data.set_zoom(1.0);
    present(ui, None);
    data.set_open(true);
}

/// La rejilla de una pestaña.
fn grid(book: &Book, tab: usize) -> Grid {
    let started = Instant::now();
    let grid = book.grid(tab);
    // Lo que dice la hoja no va al registro: puede ser de una persona.
    log::info!(
        "hoja preparada: {} filas x {} columnas en {} ms",
        grid.rows(),
        grid.columns(),
        started.elapsed().as_millis()
    );
    grid
}

/// La rejilla de la pestaña que se ve: entera o, buscando, lo encontrado.
fn current_grid(open: &Open) -> Grid {
    match open.found.as_ref().and_then(|found| found.get(open.tab)) {
        Some(found) => open.book.focused(open.tab, found),
        None => grid(&open.book, open.tab),
    }
}

/// Dónde está la vista, en medidas al 100 %: así se puede volver con otra ampliación.
fn place(data: &BookData) -> (f32, f32) {
    let zoom = data.get_zoom();
    (data.get_offset_x() / zoom, data.get_offset_y() / zoom)
}

/// Cambia de hoja, dejando cada una donde estaba.
fn select(ui: &MainWindow, tab: usize) {
    let data = ui.global::<BookData>();
    let place = place(&data);
    let changed = shown(&data, |tabs| {
        let mut open = tabs.open.borrow_mut();
        if tab == open.tab || tab >= open.places.len() {
            return false;
        }
        // Buscando, lo desplazado es de los resultados y no de la hoja.
        if open.found.is_none() {
            let left = open.tab;
            open.places[left] = place;
        }
        open.tab = tab;
        open.grid = current_grid(&open);
        true
    });
    if changed == Some(true) {
        present(ui, None);
    }
}

/// Busca en todas las hojas. Cada cambio empieza por el primer resultado y, al vaciar la
/// búsqueda, se vuelve adonde se estaba.
fn search(ui: &MainWindow, query: &str) {
    let data = ui.global::<BookData>();
    let place = place(&data);
    let changed = shown(&data, |tabs| {
        let mut open = tabs.open.borrow_mut();
        // Lo buscado no va al registro: puede ser el nombre de una persona.
        let started = Instant::now();
        open.query = query.to_owned();
        let found = find(&mut open);
        match &found {
            Some(_) => {
                if open.found.is_none() {
                    let tab = open.tab;
                    open.places[tab] = place;
                }
            }
            None if open.found.is_none() => return false,
            None => {}
        }
        open.found = found;
        open.grid = current_grid(&open);
        log::info!(
            "filtro: {} filas en {:.2} ms",
            open.grid.rows(),
            millis(started.elapsed())
        );
        true
    });
    if changed == Some(true) {
        present(ui, None);
    }
}

/// Lo que hay en cada hoja de lo que se busca; `None` si no se busca nada.
fn find(open: &mut Open) -> Option<Vec<Found>> {
    if open.index.is_empty() {
        let started = Instant::now();
        open.index = (0..open.places.len())
            .map(|tab| open.book.index(tab))
            .collect();
        log::info!("índice de búsqueda en {:.2} ms", millis(started.elapsed()));
    }
    open.index
        .iter()
        .map(|index| index.search(&open.query))
        .collect()
}

/// Se ha tocado una celda: se abre su editor o se dice por qué no se puede cambiar.
fn edit(ui: &MainWindow, row: usize, x: f32) {
    let data = ui.global::<BookData>();
    let mut table = false;
    let target = shown(&data, |tabs| {
        let mut open = tabs.open.borrow_mut();
        table = open.book.is_table();
        let column = open.grid.column_at(x)?;
        let target = open.book.target(&open.grid, row, column)?;
        open.target = target.as_ref().ok().cloned();
        Some(target)
    })
    .flatten();
    let viewer = ui.global::<ViewerData>();
    match target {
        None => {}
        Some(Err(EditError::ReadOnly)) => {
            if table {
                log::info!("no se puede cambiar: es una tabla de solo lectura");
            }
            crate::viewer::refuse(&viewer);
        }
        Some(Err(why)) => {
            // Los motivos dicen qué clase de celda es, nunca lo que hay en ella.
            log::info!("no se puede cambiar: {why:?}");
            viewer.set_failure(why.to_string().into());
            viewer.set_dialog("locked".into());
        }
        Some(Ok(target)) => {
            viewer.set_editor_title(format!("Celda {}", target.name).into());
            viewer.set_editor_label("Valor de la celda".into());
            // Intro acepta, salvo que la celda ya tenga varias líneas.
            viewer.set_editor_multiline(target.text.contains('\n'));
            viewer.set_editor_text(target.text.into());
            viewer.set_editor_whole(false);
            viewer.set_editor_error("".into());
            viewer.set_editing(true);
        }
    }
}

/// Pone en la celda lo escrito en el editor; si no se puede, el editor se queda y dice por qué.
pub fn apply(ui: &MainWindow) {
    let viewer = ui.global::<ViewerData>();
    let typed = viewer.get_editor_text();
    let data = ui.global::<BookData>();
    let place = place(&data);
    let started = Instant::now();
    let result = shown(&data, |tabs| {
        let mut open = tabs.open.borrow_mut();
        let Some(target) = open.target.clone() else {
            return Ok(false);
        };
        let changed = open.book.change(&target, &typed)?;
        if changed {
            // Lo buscado se vuelve a buscar en lo que hay ahora.
            open.index = Vec::new();
            if open.found.is_some() {
                open.found = find(&mut open);
            }
            open.grid = current_grid(&open);
        }
        Ok::<bool, EditError>(changed)
    });
    match result {
        Some(Err(error)) => {
            match &error {
                // La letra es contenido del archivo: no va al registro.
                EditError::Letter { encoding, .. } => {
                    log::warn!(
                        "no se puede hacer el cambio: falta una letra en {}",
                        encoding.name()
                    );
                }
                other => log::warn!("no se puede hacer el cambio: {other:?}"),
            }
            viewer.set_editor_error(error.to_string().into());
        }
        Some(Ok(true)) => {
            viewer.set_editing(false);
            // La hoja se queda donde estaba.
            present(ui, Some(place));
            show_state(ui);
            log::info!("cambio en el libro en {:.2} ms", millis(started.elapsed()));
        }
        _ => viewer.set_editing(false),
    }
}

/// Lo que hay que escribir para guardar y lo que hay ahora en el archivo.
pub fn to_save(ui: &MainWindow) -> Option<(Snapshot, Bytes)> {
    shown(&ui.global::<BookData>(), |tabs| {
        let open = tabs.open.borrow();
        let book = &open.book;
        if !book.is_editable() || !book.has_changes() {
            return None;
        }
        Some((book.snapshot()?, book.saved_bytes()?))
    })
    .flatten()
}

/// El libro tal como está ahora, haya o no algo sin guardar.
pub fn snapshot(ui: &MainWindow) -> Option<Snapshot> {
    shown(&ui.global::<BookData>(), |tabs| {
        tabs.open.borrow().book.snapshot()
    })
    .flatten()
}

/// Se ha escrito `snapshot` en una copia y se sigue en ella, que sí se puede cambiar.
pub fn moved_to_copy(ui: &MainWindow, snapshot: &Snapshot) {
    shown(&ui.global::<BookData>(), |tabs| {
        let mut open = tabs.open.borrow_mut();
        open.book.allow_saving();
        open.book.mark_saved(snapshot);
    });
    show_state(ui);
}

/// Ha terminado un guardado: `written` es lo que se ha escrito, si se ha podido.
pub fn saved(ui: &MainWindow, written: Option<&Snapshot>) {
    if let Some(snapshot) = written {
        shown(&ui.global::<BookData>(), |tabs| {
            tabs.open.borrow_mut().book.mark_saved(snapshot);
        });
    }
    show_state(ui);
}

/// Lo que dice la pantalla sobre el archivo: si falta guardar y lo que no está al día.
fn show_state(ui: &MainWindow) {
    let data = ui.global::<BookData>();
    let state = shown(&data, |tabs| {
        let open = tabs.open.borrow();
        (
            describe(&open),
            open.book.has_changes(),
            open.book.warning(),
        )
    });
    if let Some((description, unsaved, warning)) = state {
        data.set_description(description.into());
        let viewer = ui.global::<ViewerData>();
        viewer.set_unsaved(unsaved);
        viewer.set_notice(warning.unwrap_or_default().into());
    }
}

/// Qué se está viendo, en una línea.
fn describe(open: &Open) -> String {
    match &open.found {
        Some(found) => {
            let matches: Vec<usize> = found.iter().map(Found::matches).collect();
            open.book.search_summary(&matches)
        }
        None => open.book.description(),
    }
}

/// Pasa a la interfaz las medidas de la hoja que toca, y dónde se dejó o, si se da, `at`.
fn present(ui: &MainWindow, at: Option<(f32, f32)>) {
    let data = ui.global::<BookData>();
    let measures = shown(&data, |tabs| {
        let open = tabs.open.borrow();
        let grid = &open.grid;
        let digits = grid
            .row_number(grid.rows().saturating_sub(1))
            .map_or(1, |number| number.to_string().len());
        let matches: Vec<usize> = open.found.iter().flatten().map(Found::matches).collect();
        // Desde una hoja sin coincidencias se salta a las que las tienen.
        let elsewhere: Vec<FoundSheet> = tabs
            .names
            .iter()
            .enumerate()
            .filter(|&(tab, _)| grid.rows() == 0 && matches.get(tab).is_some_and(|&n| n > 0))
            .map(|(tab, name)| FoundSheet {
                tab: int(tab),
                name: name.clone(),
            })
            .collect();
        let description = describe(&open);
        let tabbed = !open.book.is_table();
        let place = at.unwrap_or_else(|| match &open.found {
            // Los resultados empiezan arriba.
            Some(_) => (0.0, 0.0),
            None => open.places.get(open.tab).copied().unwrap_or_default(),
        });
        (
            open.tab,
            (grid.rows(), grid.columns()),
            (grid.frozen_rows(), grid.frozen_columns()),
            (
                grid.width_of(grid.columns()),
                grid.width_of(grid.frozen_columns()),
            ),
            (digits * 8 + 12).max(36) as f32,
            (open.found.is_some(), matches, elsewhere),
            (description, tabbed),
            place,
        )
    });
    let Some((tab, size, frozen, widths, numbers, search, described, place)) = measures else {
        return;
    };
    let (focused, matches, elsewhere) = search;
    let (description, tabbed) = described;
    data.set_tabbed(tabbed);
    data.set_description(description.into());
    data.set_tab_matches(ModelRc::new(VecModel::from(
        matches.into_iter().map(int).collect::<Vec<_>>(),
    )));
    data.set_found_sheets(ModelRc::new(VecModel::from(elsewhere)));
    data.set_focused(focused);
    data.set_tab(int(tab));
    data.set_rows(int(size.0));
    data.set_columns(int(size.1));
    data.set_frozen_rows(int(frozen.0));
    data.set_frozen_columns(int(frozen.1));
    data.set_total_width(widths.0);
    data.set_frozen_width(widths.1);
    data.set_number_width(numbers);
    // Con las medidas ya puestas, se vuelve a preguntar todo.
    data.set_revision(data.get_revision().wrapping_add(1));
    let zoom = data.get_zoom();
    data.set_offset_x(place.0 * zoom);
    data.set_offset_y(place.1 * zoom);
}

/// Lee el libro que hay abierto, si hay alguno.
fn shown<T>(data: &BookData, read: impl FnOnce(&Tabs) -> T) -> Option<T> {
    let model = data.get_tabs();
    model.as_any().downcast_ref::<Tabs>().map(read)
}

fn with<T>(ui: &slint::Weak<MainWindow>, read: impl FnOnce(&Open) -> T) -> Option<T> {
    let ui = ui.upgrade()?;
    shown(&ui.global::<BookData>(), |tabs| read(&tabs.open.borrow()))
}

fn cell(shown: Shown) -> BookCellData {
    BookCellData {
        text: shown.text.into(),
        fill: color(shown.look.fill),
        ink: color(shown.look.color),
        bold: shown.look.bold,
        align: match shown.look.align {
            Align::Left => 0,
            Align::Center => 1,
            Align::Right => 2,
        },
    }
}

/// El color del archivo o, si no tiene, uno transparente.
fn color(color: Option<Color>) -> slint::Color {
    color.map_or_else(slint::Color::default, |c| {
        slint::Color::from_rgb_u8(c.red, c.green, c.blue)
    })
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1_000.0
}

fn span(first: i32, count: i32) -> Range<usize> {
    index(first)..index(first) + index(count)
}

fn index(value: i32) -> usize {
    usize::try_from(value).unwrap_or(0)
}

fn int(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

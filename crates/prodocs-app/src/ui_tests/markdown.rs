//! Un Markdown en pantalla: con su formato, con un botón para ver y editar el texto, y la
//! búsqueda que deja solo las secciones que coinciden.

use super::*;
use crate::DocData;
use prodocs_core::content::{Content, prepare};

const NOTES: &[u8] =
    include_bytes!("../../../../tests/fixtures/documents/markdown/notas-sinteticas.md");

const TO_TEXT: &str = "Ver el texto";
const TO_FORMAT: &str = "Ver con formato";

fn settle_twice() {
    settle();
    settle();
}

fn open_md(ui: &MainWindow, name: &str, bytes: &[u8]) {
    opened::opening_picked(ui);
    opened::show(ui, Ok(document_with(name, bytes)));
    settle_twice();
}

/// Un Markdown elegido en el selector en el que se puede escribir.
fn open_writable_md(ui: &MainWindow, bytes: &[u8]) -> Written {
    let written = save_with(ui, || Ok(()));
    let request = opened::opening_picked(ui);
    let content = prepare(document_with("notas.md", bytes), viewer::width(ui));
    let Content::Rows(mut view) = content else {
        panic!("no se abre como texto");
    };
    assert!(view.formatted().is_some(), "no se reconoce como Markdown");
    view.allow_saving();
    opened::show_view_if_current(ui, request, Ok(view));
    settle_twice();
    written
}

/// A qué altura se ve lo que dice `label`, o `None` si no está a la vista.
fn seen(ui: &MainWindow, label: &str) -> Option<f32> {
    ElementHandle::find_by_accessible_label(ui, label)
        .filter(|element| element.size().height > 0.0)
        .map(|element| element.absolute_position().y)
        .find(|&y| (0.0..HEIGHT).contains(&y))
}

fn switch_to(ui: &MainWindow, label: &str) {
    tap_button(ui, label);
    settle_twice();
}

fn back(ui: &MainWindow) {
    ui.window().dispatch_event(back_pressed());
    ui.window().dispatch_event(back_released());
    settle_twice();
}

fn scroll_by(ui: &MainWindow, dy: f32) {
    scroll(ui, 0.0, dy);
    settle_twice();
}

/// Las líneas de la vista de texto.
fn lines(ui: &MainWindow) -> Vec<String> {
    file_texts(ui)
}

#[test]
fn un_markdown_se_ve_con_su_formato() {
    let ui = window();
    open_md(&ui, "notas.md", NOTES);
    let order = [
        "Notas de ejemplo",
        "Turnos",
        "Nombre",
        "Berta Prueba",
        "Tareas",
        "Revisar el almacén",
        "Contar las cajas",
        "Abrir la caja",
        "Contar el cambio",
        "Pedir bombillas",
    ];
    let heights: Vec<f32> = order
        .iter()
        .map(|label| seen(&ui, label).unwrap_or_else(|| panic!("no se ve «{label}»")))
        .collect();
    assert!(
        heights.windows(2).all(|pair| pair[0] < pair[1]),
        "van uno debajo de otro: {heights:?}"
    );
    for marker in ["•", "1.", "2.", "☑", "☐"] {
        assert!(seen(&ui, marker).is_some(), "no se ve «{marker}»");
    }
    // Sin las marcas del texto.
    assert!(seen(&ui, "# Notas de ejemplo").is_none());
    let description = format!(
        "Markdown · {} · Solo lectura",
        prodocs_core::document::size_text(NOTES.len() as u64)
    );
    assert!(
        seen(&ui, &description).is_some(),
        "no se ve «{description}»"
    );
    assert!(by_label(&ui, "Guardar").is_none());
    assert!(by_label(&ui, TO_TEXT).is_some());
    assert!(by_label(&ui, "notas.md").is_some(), "el nombre arriba");
    assert_no_technology_names(&ui);
}

#[test]
fn el_codigo_y_las_citas_se_ven_al_bajar() {
    let ui = window();
    open_md(&ui, "notas.md", NOTES);
    scroll_by(&ui, -2_000.0);
    for label in [
        "Ojo: la llave de la azotea está en recepción.",
        "Anexo",
        "    apagar_luces();",
        "[Imagen: plano del local]",
    ] {
        assert!(seen(&ui, label).is_some(), "no se ve «{label}»");
    }
}

#[test]
fn el_boton_ensena_el_texto_y_atras_vuelve_al_formato() {
    let ui = window();
    open_md(&ui, "notas.md", NOTES);
    switch_to(&ui, TO_TEXT);
    assert!(lines(&ui).iter().any(|line| line == "# Notas de ejemplo"));
    assert!(seen(&ui, "# Notas de ejemplo").is_some());
    assert!(description(&ui).starts_with("Texto · UTF-8"));
    assert!(by_label(&ui, TO_TEXT).is_none());
    switch_to(&ui, TO_FORMAT);
    assert!(seen(&ui, "Notas de ejemplo").is_some());
    assert!(seen(&ui, "# Notas de ejemplo").is_none());
    switch_to(&ui, TO_TEXT);
    back(&ui);
    assert!(
        seen(&ui, "Notas de ejemplo").is_some(),
        "Atrás vuelve al formato"
    );
    assert!(seen(&ui, "# Notas de ejemplo").is_none());
    back(&ui);
    assert!(by_label(&ui, "Ningún archivo abierto").is_some());
}

#[test]
fn lo_editado_en_el_texto_se_ve_con_formato_y_se_guarda() {
    let ui = window();
    let written = open_writable_md(&ui, NOTES);
    assert!(seen(&ui, "Notas de ejemplo").is_some());
    switch_to(&ui, TO_TEXT);
    change_line(&ui, "# Notas de ejemplo", "# Apuntes del lunes");
    switch_to(&ui, TO_FORMAT);
    assert!(seen(&ui, "Apuntes del lunes").is_some());
    assert!(seen(&ui, "Notas de ejemplo").is_none());
    let state = ui.global::<DocData>().get_description().to_string();
    assert!(state.ends_with("Sin guardar"), "{state}");
    assert!(seen(&ui, &state).is_some());
    tap_button(&ui, "Guardar");
    let expected = String::from_utf8(NOTES.to_vec()).unwrap().replacen(
        "# Notas de ejemplo",
        "# Apuntes del lunes",
        1,
    );
    assert_eq!(*written.borrow(), [expected.into_bytes()]);
    let state = ui.global::<DocData>().get_description().to_string();
    assert!(state.ends_with("Guardado"), "{state}");
    assert!(seen(&ui, &state).is_some());
    assert!(by_label(&ui, "Guardar").is_none());
}

#[test]
fn salir_con_cambios_pregunta_tambien_desde_el_formato() {
    let ui = window();
    open_writable_md(&ui, NOTES);
    switch_to(&ui, TO_TEXT);
    change_line(&ui, "# Notas de ejemplo", "# Otra cosa");
    back(&ui);
    back(&ui);
    assert!(
        by_label(&ui, "Seguir editando").is_some(),
        "no se ha preguntado"
    );
}

#[test]
fn en_un_texto_de_solo_lectura_tocar_dice_por_que() {
    let ui = window();
    open_md(&ui, "notas.md", NOTES);
    switch_to(&ui, TO_TEXT);
    tap_line(&ui, "# Notas de ejemplo");
    assert!(by_label(&ui, "No se puede cambiar").is_some());
}

#[test]
fn al_guardar_una_copia_la_vista_con_formato_lo_dice() {
    let ui = window();
    open_md(&ui, "notas.md", NOTES);
    let job = viewer::copy_job(&ui).expect("hay algo que copiar");
    viewer::copied(
        &ui,
        job,
        Ok(viewer::Copied {
            source: "content://copia".into(),
            name: "copia.md".into(),
        }),
    );
    settle_twice();
    let state = ui.global::<DocData>().get_description().to_string();
    assert!(state.ends_with("Editable"), "{state}");
}

#[test]
fn al_buscar_quedan_las_secciones_que_coinciden() {
    let ui = window();
    open_md(&ui, "notas.md", NOTES);
    search(&ui, "berta");
    settle_twice();
    for label in ["Notas de ejemplo", "Turnos", "Nombre", "Berta Prueba"] {
        assert!(seen(&ui, label).is_some(), "no se ve «{label}»");
    }
    for label in ["Ana Ejemplo", "Tareas", "Revisar el almacén"] {
        assert!(seen(&ui, label).is_none(), "se ve «{label}»");
    }
    clear_search(&ui);
    settle_twice();
    assert!(seen(&ui, "Ana Ejemplo").is_some());
    search(&ui, "zzz");
    settle_twice();
    assert!(seen(&ui, "Sin coincidencias").is_some());
}

#[test]
fn la_busqueda_sigue_al_cambiar_de_vista() {
    let ui = window();
    open_md(&ui, "notas.md", NOTES);
    search(&ui, "berta");
    settle_twice();
    switch_to(&ui, TO_TEXT);
    let found = lines(&ui);
    assert!(found.iter().any(|line| line.contains("Berta Prueba")));
    assert!(found.len() < 10, "{found:?}");
    switch_to(&ui, TO_FORMAT);
    assert!(seen(&ui, "Berta Prueba").is_some());
    assert!(seen(&ui, "Ana Ejemplo").is_none());
    switch_to(&ui, TO_TEXT);
    clear_search(&ui);
    settle_twice();
    assert!(lines(&ui).len() > 10);
    switch_to(&ui, TO_FORMAT);
    assert!(
        seen(&ui, "Ana Ejemplo").is_some(),
        "sin búsqueda se ve todo"
    );
}

fn long_notes() -> Vec<u8> {
    (1..=300)
        .map(|n| format!("Párrafo número {n}\n\n"))
        .collect::<String>()
        .into_bytes()
}

#[test]
fn cada_vista_se_queda_donde_estaba() {
    let ui = window();
    open_md(&ui, "largo.md", &long_notes());
    scroll_by(&ui, -1_500.0);
    let formatted: Vec<String> = (1..=300)
        .map(|n| format!("Párrafo número {n}"))
        .filter(|label| seen(&ui, label).is_some())
        .collect();
    assert!(!formatted.is_empty() && formatted[0] != "Párrafo número 1");
    switch_to(&ui, TO_TEXT);
    scroll_by(&ui, -600.0);
    let offset = ui.global::<ViewerData>().get_offset_y();
    assert!(offset < 0.0);
    switch_to(&ui, TO_FORMAT);
    assert!(
        seen(&ui, &formatted[0]).is_some(),
        "no se ve «{}» donde estaba",
        formatted[0]
    );
    switch_to(&ui, TO_TEXT);
    assert_eq!(ui.global::<ViewerData>().get_offset_y(), offset);
}

#[test]
fn un_markdown_vacio_se_abre_como_texto_para_escribir() {
    let ui = window();
    open_writable_md(&ui, b"");
    assert!(seen(&ui, "El archivo está vacío. Toca para escribir.").is_some());
    assert!(by_label(&ui, TO_FORMAT).is_some());
}

#[test]
fn abrir_otro_archivo_olvida_el_markdown() {
    let ui = window();
    open_md(&ui, "notas.md", NOTES);
    switch_to(&ui, TO_TEXT);
    open_md(&ui, "registro.log", b"uno\ndos\n");
    assert!(by_label(&ui, TO_TEXT).is_none());
    assert!(by_label(&ui, TO_FORMAT).is_none());
    assert_eq!(lines(&ui), ["uno", "dos"]);
}

#[test]
fn un_word_no_tiene_boton_de_texto() {
    let ui = window();
    open_md(
        &ui,
        "informe.docx",
        include_bytes!("../../../../tests/fixtures/documents/docx/informe-sintetico.docx"),
    );
    assert!(seen(&ui, "Informe de ejemplo").is_some());
    assert!(by_label(&ui, TO_TEXT).is_none());
    assert!(by_label(&ui, TO_FORMAT).is_none());
}

/// Cuántas filas del documento existen. La consulta da cada una varias veces.
fn created_rows(ui: &MainWindow) -> usize {
    let mut tops: Vec<i64> = of_type(ui, "DocRowView")
        .iter()
        .map(|row| row.absolute_position().y as i64)
        .collect();
    tops.sort_unstable();
    tops.dedup();
    tops.len()
}

#[test]
fn un_markdown_enorme_solo_crea_lo_que_se_ve() {
    let ui = window();
    let text: String = (1..=30_000)
        .map(|n| format!("## Sección {n}\n\nPárrafo {n} con **negrita**.\n\n"))
        .collect();
    open_md(&ui, "enorme.md", text.as_bytes());
    assert!(seen(&ui, "Sección 1").is_some());
    assert!(created_rows(&ui) < 40, "{}", created_rows(&ui));
    scroll_by(&ui, -100_000.0);
    assert!(created_rows(&ui) < 40, "{}", created_rows(&ui));
    search(&ui, "párrafo 29999");
    settle_twice();
    assert!(seen(&ui, "Párrafo 29999 con negrita.").is_some());
}

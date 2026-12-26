//! Un documento de Word en pantalla: sus títulos, párrafos, listas y tablas, de solo lectura, y
//! la búsqueda que deja solo lo que coincide con los títulos de su sección.

use super::*;
use crate::DocData;

const REPORT: &[u8] =
    include_bytes!("../../../../tests/fixtures/documents/docx/informe-sintetico.docx");
const DAMAGED: &[u8] = include_bytes!("../../../../tests/fixtures/documents/docx/danado.docx");

/// El párrafo que une negrita y cursiva.
const MEETING: &str = "La reunión es el martes en la sala azul.";

fn open_docx(ui: &MainWindow, bytes: &[u8]) {
    opened::opening_picked(ui);
    opened::show(ui, Ok(document_with("informe.docx", bytes)));
    settle();
    settle();
}

/// A qué altura se ve lo que dice `label`, o `None` si no está a la vista.
fn seen(ui: &MainWindow, label: &str) -> Option<f32> {
    ElementHandle::find_by_accessible_label(ui, label)
        .filter(|element| element.size().height > 0.0)
        .map(|element| element.absolute_position().y)
        .find(|&y| (0.0..HEIGHT).contains(&y))
}

fn scroll(ui: &MainWindow, dy: f32) {
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(WIDTH / 2.0, HEIGHT / 2.0),
        delta_x: 0.0,
        delta_y: dy,
    });
    mock_elapsed_time(Duration::from_millis(400));
    settle();
}

fn back(ui: &MainWindow) {
    ui.window().dispatch_event(back_pressed());
    ui.window().dispatch_event(back_released());
    settle();
    settle();
}

#[test]
fn un_word_se_abre_con_sus_titulos_parrafos_listas_y_tablas_y_dice_que_es_de_solo_lectura() {
    let ui = window();
    open_docx(&ui, REPORT);
    let order = [
        "Informe de ejemplo",
        "Equipo",
        MEETING,
        "Turnos",
        "Nombre",
        "Ana Ejemplo",
        "Berta Prueba",
        "Carlos Inventado",
        "Tareas",
        "Revisar el almacén",
        "Abrir la caja",
        "Contar el cambio",
        "Anexo",
    ];
    let heights: Vec<f32> = order
        .iter()
        .map(|label| seen(&ui, label).unwrap_or_else(|| panic!("no se ve «{label}»")))
        .collect();
    assert!(
        heights.windows(2).all(|pair| pair[0] < pair[1]),
        "van uno debajo de otro: {heights:?}"
    );
    // Las viñetas y los números de las listas.
    for marker in ["•", "1.", "2."] {
        assert!(seen(&ui, marker).is_some(), "no se ve «{marker}»");
    }
    let description = format!(
        "Word · {} · Solo lectura",
        prodocs_core::document::size_text(REPORT.len() as u64)
    );
    assert!(
        seen(&ui, &description).is_some(),
        "no se ve «{description}»"
    );
    assert!(by_label(&ui, "Guardar").is_none());
    assert!(by_label(&ui, "informe.docx").is_some(), "el nombre arriba");
}

#[test]
fn las_celdas_de_una_fila_van_una_al_lado_de_otra() {
    let ui = window();
    open_docx(&ui, REPORT);
    let x = |label: &str| {
        by_label(&ui, label)
            .unwrap_or_else(|| panic!("no está «{label}»"))
            .absolute_position()
            .x
    };
    assert!(x("Ana Ejemplo") < x("Mañana") && x("Mañana") < x("Roja"));
    assert_eq!(seen(&ui, "Ana Ejemplo"), seen(&ui, "Roja"));
}

#[test]
fn al_buscar_queda_lo_que_coincide_con_los_titulos_de_su_seccion() {
    let ui = window();
    open_docx(&ui, REPORT);
    search(&ui, "berta");
    settle();
    for label in [
        "Informe de ejemplo",
        "Equipo",
        "Turnos",
        "Nombre",
        "Berta Prueba",
        "Azul",
    ] {
        assert!(seen(&ui, label).is_some(), "no se ve «{label}»");
    }
    for label in [
        MEETING,
        "Ana Ejemplo",
        "Tareas",
        "Revisar el almacén",
        "Anexo",
    ] {
        assert!(seen(&ui, label).is_none(), "sobra «{label}»");
    }
}

#[test]
fn lo_que_esta_muy_abajo_se_encuentra_sin_desplazarse() {
    let ui = window();
    open_docx(&ui, REPORT);
    let note = "Nota número 37: texto inventado para llenar la página, con bastantes palabras \
                para que ocupe más de una línea.";
    assert!(seen(&ui, note).is_none(), "no cabe entero en la pantalla");
    search(&ui, "numero 37");
    settle();
    assert!(seen(&ui, note).is_some());
    assert!(seen(&ui, "Anexo").is_some());
    assert!(seen(&ui, "Equipo").is_none());
}

#[test]
fn al_salir_de_la_busqueda_se_vuelve_a_todo_donde_se_estaba() {
    let ui = window();
    open_docx(&ui, REPORT);
    for _ in 0..2 {
        scroll(&ui, -500.0);
    }
    let note = "Nota número 12: texto inventado para llenar la página, con bastantes palabras \
                para que ocupe más de una línea.";
    let before = seen(&ui, note).expect("se ha desplazado hasta las notas");
    assert!(seen(&ui, "Informe de ejemplo").is_none());

    search(&ui, "berta");
    settle();
    assert!(seen(&ui, "Berta Prueba").is_some());
    back(&ui);
    assert!(seen(&ui, "Berta Prueba").is_none(), "no se ha vuelto");
    let after = seen(&ui, note).expect("sigue a la vista");
    assert!((after - before).abs() < 1.0, "{before} → {after}");

    // Con el botón de borrar, lo mismo.
    search(&ui, "berta");
    settle();
    clear_search(&ui);
    settle();
    let after = seen(&ui, note).expect("sigue a la vista");
    assert!((after - before).abs() < 1.0, "{before} → {after}");
}

#[test]
fn cada_busqueda_empieza_por_su_primer_resultado() {
    let ui = window();
    open_docx(&ui, REPORT);
    search(&ui, "nota");
    settle();
    for _ in 0..3 {
        scroll(&ui, -500.0);
    }
    assert!(seen(&ui, "Anexo").is_none(), "se ha desplazado");
    type_text(&ui, " n");
    settle();
    settle();
    assert!(seen(&ui, "Anexo").is_some(), "no ha vuelto arriba");
}

#[test]
fn si_no_hay_coincidencias_lo_dice() {
    let ui = window();
    open_docx(&ui, REPORT);
    search(&ui, "zzz");
    settle();
    assert!(seen(&ui, "Sin coincidencias").is_some());
    assert!(seen(&ui, "Informe de ejemplo").is_none());
    clear_search(&ui);
    settle();
    assert!(seen(&ui, "Informe de ejemplo").is_some());
    assert!(by_label(&ui, "Sin coincidencias").is_none());
}

#[test]
fn un_word_danado_se_ve_como_lo_que_es_y_dice_por_que() {
    let ui = window();
    open_docx(&ui, DAMAGED);
    let notice = ui.global::<ViewerData>().get_notice();
    assert!(notice.contains("dañado"), "{notice}");
    assert!(ui.global::<ViewerData>().get_rows().row_count() > 0);
}

#[test]
fn tras_un_word_se_abre_otro_archivo_como_siempre() {
    let ui = window();
    open_docx(&ui, REPORT);
    search(&ui, "berta");
    settle();
    open_file(&ui, b"una linea\n");
    assert!(by_label(&ui, "una linea").is_some());
    assert!(seen(&ui, "Informe de ejemplo").is_none());
    assert_eq!(
        search_box(&ui).accessible_value().as_deref(),
        Some(""),
        "la búsqueda empieza vacía"
    );
}

// En el emulador, la raya de «aquí falta algo» partía la tabla en dos.
#[test]
fn regresion_al_buscar_una_tabla_no_se_parte_con_una_raya() {
    let ui = window();
    open_docx(&ui, REPORT);
    search(&ui, "carlos");
    settle();
    let table: Vec<_> = ui
        .global::<DocData>()
        .get_found()
        .iter()
        .filter(|row| row.table)
        .collect();
    assert_eq!(table.len(), 2, "la cabecera y la fila");
    assert!(!table[1].gap, "una raya entre la cabecera y la fila");
}

// En el emulador salían las barras del estilo, una de ellas para desplazar de lado.
#[test]
fn regresion_un_documento_no_saca_barras_de_desplazamiento() {
    let ui = window();
    open_docx(&ui, REPORT);
    let bars = || {
        ElementQuery::from_root(&ui)
            .match_descendants()
            .match_type_name("ScrollBar")
            .find_all()
            .len()
    };
    assert_eq!(bars(), 0);
    search(&ui, "nota");
    settle();
    assert_eq!(bars(), 0, "al buscar");
}

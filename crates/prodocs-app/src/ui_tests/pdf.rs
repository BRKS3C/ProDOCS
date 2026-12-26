//! Un PDF en pantalla: sus páginas una debajo de otra, dibujadas solo las que se ven, con el
//! número de página, «Solo lectura» y el pellizco para ampliar. Buscar en él aún no se puede.

use i_slint_core::input::{TouchHistory, TouchPhase};
use i_slint_core::lengths::LogicalPoint;
use i_slint_core::platform::InternalEvent;
use prodocs_core::content::prepare;

use super::*;
use crate::{PdfData, PdfPage, pdf};

const THREE_PAGES: &[u8] =
    include_bytes!("../../../../tests/fixtures/documents/pdf/tres-paginas.pdf");

/// Un PDF de `count` páginas A4 en blanco.
fn blank_pages(count: usize) -> Vec<u8> {
    let kids: Vec<String> = (0..count).map(|i| format!("{} 0 R", 3 + i)).collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Count {count} /Kids [{}] >>",
            kids.join(" ")
        ),
    ];
    objects.extend(
        (0..count).map(|_| "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>".to_owned()),
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out += &format!("{} 0 obj\n{object}\nendobj\n", i + 1);
    }
    let xref = out.len();
    out += &format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in offsets {
        out += &format!("{offset:010} 00000 n \n");
    }
    out += &format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    );
    out.into_bytes()
}

/// Abre el PDF como si se eligiera en el selector, y espera a que se dibuje lo que se ve.
fn open_pdf(ui: &MainWindow, bytes: &[u8]) {
    let request = opened::opening_picked(ui);
    let content = prepare(document_with("informe.pdf", bytes), viewer::width(ui));
    opened::show_view_if_current(ui, request, Ok(content));
    draw(ui);
}

/// Deja que la interfaz se coloque y que se dibuje todo lo que pida.
fn draw(ui: &MainWindow) {
    // Un momento quieto, para que también se pida el detalle de lo ampliado.
    for _ in 0..3 {
        settle();
        pdf::finish_renders(ui);
        mock_elapsed_time(Duration::from_millis(400));
        pdf::finish_renders(ui);
    }
    settle();
}

fn shown(ui: &MainWindow) -> Vec<PdfPage> {
    ui.global::<PdfData>().get_pages().iter().collect()
}

fn label(ui: &MainWindow) -> String {
    ui.global::<PdfData>().get_label().to_string()
}

fn scroll(ui: &MainWindow, dy: f32) {
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(WIDTH / 2.0, HEIGHT / 2.0),
        delta_x: 0.0,
        delta_y: dy,
    });
    mock_elapsed_time(Duration::from_millis(400));
    draw(ui);
}

fn touch(ui: &MainWindow, finger: i32, x: f32, y: f32, phase: TouchPhase) {
    ui.window()
        .dispatch_event(WindowEvent::internal(InternalEvent::Touch {
            id: finger,
            position: LogicalPoint::new(x, y),
            phase,
            event_time: None,
            history: TouchHistory::default(),
        }));
    mock_elapsed_time(Duration::from_millis(8));
}

/// Dos dedos que pasan de estar a `from` del centro a estar a `to`.
fn pinch(ui: &MainWindow, from: f32, to: f32) {
    let (x, y) = (WIDTH / 2.0, HEIGHT / 2.0);
    touch(ui, 0, x - from, y, TouchPhase::Started);
    touch(ui, 1, x + from, y, TouchPhase::Started);
    for step in 1..=10_u8 {
        let apart = from + (to - from) * f32::from(step) / 10.0;
        touch(ui, 0, x - apart, y, TouchPhase::Moved);
        touch(ui, 1, x + apart, y, TouchPhase::Moved);
    }
    touch(ui, 0, x - to, y, TouchPhase::Ended);
    touch(ui, 1, x + to, y, TouchPhase::Ended);
    mock_elapsed_time(Duration::from_secs(1));
    draw(ui);
}

#[test]
fn un_pdf_se_abre_con_su_numero_de_pagina_y_dice_que_es_de_solo_lectura() {
    let ui = window();
    open_pdf(&ui, THREE_PAGES);
    assert!(by_label(&ui, "Página 1 de 3").is_some());
    assert!(
        by_label(&ui, "PDF · 1,3 kB · Solo lectura").is_some(),
        "{}",
        ui.global::<PdfData>().get_description()
    );
    assert!(by_label(&ui, "Guardar").is_none());
    // Buscar en un PDF llegará después: mientras, no hay caja que no haga nada.
    let boxes = ElementQuery::from_root(&ui)
        .match_descendants()
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all();
    assert!(boxes.is_empty(), "hay una caja de búsqueda");
}

#[test]
fn las_paginas_van_una_debajo_de_otra_y_se_dibujan_a_lo_ancho() {
    let ui = window();
    open_pdf(&ui, THREE_PAGES);
    let pages = shown(&ui);
    assert!(pages.len() >= 2, "se ven dos páginas: {}", pages.len());
    let (first, second) = (&pages[0], &pages[1]);
    assert_eq!((first.index, second.index), (0, 1));
    assert!(second.y >= first.y + first.height);
    // La primera es A4 de pie y la segunda tumbada: mismo ancho, distinto alto.
    assert_eq!(first.width, second.width);
    assert!(first.width > WIDTH - 40.0 && first.width <= WIDTH);
    assert!((first.height / first.width - 842.0 / 595.0).abs() < 0.01);
    assert!((second.height / second.width - 595.0 / 842.0).abs() < 0.01);
    for page in [first, second] {
        let picture = page.picture.size();
        assert_eq!(picture.width, page.width.round() as u32, "a su ancho");
        assert!(picture.height > 0);
    }
}

#[test]
fn al_desplazarse_cambia_el_numero_de_pagina() {
    let ui = window();
    open_pdf(&ui, THREE_PAGES);
    scroll(&ui, -5000.0);
    assert_eq!(label(&ui), "Página 3 de 3");
    assert!(by_label(&ui, "Página 3 de 3").is_some());
    scroll(&ui, 5000.0);
    assert_eq!(label(&ui), "Página 1 de 3");
}

#[test]
fn de_un_pdf_largo_solo_se_dibujan_y_guardan_las_paginas_a_la_vista() {
    let ui = window();
    open_pdf(&ui, &blank_pages(300));
    assert!(shown(&ui).len() <= 4, "{}", shown(&ui).len());
    for _ in 0..8 {
        scroll(&ui, -3000.0);
    }
    let pages = shown(&ui);
    assert!(pages.len() <= 4);
    assert!(pages[0].index > 20, "{}", pages[0].index);
    for page in &pages {
        assert!(
            page.picture.size().width > 0,
            "la {} sin dibujar",
            page.index
        );
    }
    assert!(pdf::held_pictures(&ui) <= 6, "{}", pdf::held_pictures(&ui));
}

#[test]
fn al_separar_dos_dedos_se_amplia_y_lo_que_se_ve_se_dibuja_con_detalle() {
    let ui = window();
    open_pdf(&ui, THREE_PAGES);
    pinch(&ui, 40.0, 80.0);
    let zoom = ui.global::<PdfData>().get_zoom();
    assert!((1.5..=2.5).contains(&zoom), "{zoom}");
    let pages = shown(&ui);
    let first = &pages[0];
    // El detalle es el trozo que se ve, a la resolución de la pantalla y no estirado.
    let detail = first.detail.size();
    assert!(detail.width > 0 && first.detail_width > 0.0);
    let per_dp = detail.width as f32 / first.detail_width;
    assert!((per_dp - zoom).abs() < 0.05, "{per_dp} frente a {zoom}");
    // Y no mucho más de lo que cabe en la pantalla.
    assert!(detail.width <= WIDTH as u32 + 4 && detail.height <= HEIGHT as u32 + 4);
}

#[test]
fn juntar_los_dedos_no_reduce_por_debajo_del_ancho_y_ampliar_tiene_tope() {
    let ui = window();
    open_pdf(&ui, THREE_PAGES);
    pinch(&ui, 100.0, 20.0);
    assert_eq!(ui.global::<PdfData>().get_zoom(), 1.0);
    for _ in 0..4 {
        pinch(&ui, 20.0, 180.0);
    }
    assert_eq!(ui.global::<PdfData>().get_zoom(), 5.0);
}

#[test]
fn atras_cierra_el_pdf_y_suelta_sus_paginas() {
    let ui = window();
    open_pdf(&ui, THREE_PAGES);
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    settle();
    assert!(!ui.global::<OpenedData>().get_open());
    assert!(!ui.global::<PdfData>().get_open());
    assert!(shown(&ui).is_empty());
    assert_eq!(pdf::held_pictures(&ui), 0);
}

#[test]
fn abrir_otro_archivo_quita_el_pdf() {
    let ui = window();
    open_pdf(&ui, THREE_PAGES);
    open_file(&ui, b"texto\n");
    assert!(!ui.global::<PdfData>().get_open());
    assert_eq!(pdf::held_pictures(&ui), 0);
    assert!(by_label(&ui, "Página 1 de 3").is_none());
}

const SEARCHABLE: &[u8] = include_bytes!("../../../../tests/fixtures/documents/pdf/busqueda.pdf");
const TEXTLESS: &[u8] = include_bytes!("../../../../tests/fixtures/documents/pdf/sin-texto.pdf");
const NO_TEXT: &str = "Este PDF no tiene texto en el que buscar: puede ser un escaneo.";

/// Un PDF de `count` páginas A4, cada una con una línea de texto.
fn text_pages(count: usize) -> Vec<u8> {
    let kids: Vec<String> = (0..count).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Count {count} /Kids [{}] >>",
            kids.join(" ")
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    for page in 0..count {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] \
             /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            5 + 2 * page
        ));
        let content = format!("BT /F1 12 Tf 60 700 Td (fila {page} de ejemplo) Tj ET");
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out += &format!("{} 0 obj\n{object}\nendobj\n", i + 1);
    }
    let xref = out.len();
    out += &format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in offsets {
        out += &format!("{offset:010} 00000 n \n");
    }
    out += &format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    );
    out.into_bytes()
}

/// Abre la caja con la lupa, si no está ya, y pone `query` en ella.
fn look_for(ui: &MainWindow, query: &str) {
    if let Some(button) = by_label(ui, "Buscar en el PDF") {
        click(&button);
        draw(ui);
    }
    search_box(ui).set_accessible_value(query);
    draw(ui);
}

fn has_boxes(ui: &MainWindow) -> bool {
    ElementQuery::from_root(ui)
        .match_descendants()
        .match_accessible_role(AccessibleRole::TextInput)
        .find_first()
        .is_some()
}

/// Tiene algo más oscuro que el papel.
fn has_ink(page: &PdfPage) -> bool {
    let pixels = page.picture.to_rgba8().expect("un dibujo");
    pixels.as_slice().iter().any(|pixel| pixel.r < 200)
}

fn offset(ui: &MainWindow) -> f32 {
    ui.global::<PdfData>().get_offset_y()
}

#[test]
fn con_la_lupa_sale_la_caja_y_solo_se_ve_lo_que_coincide() {
    let ui = window();
    open_pdf(&ui, SEARCHABLE);
    assert!(!has_boxes(&ui));
    click(&by_label(&ui, "Buscar en el PDF").expect("la lupa"));
    draw(&ui);
    search(&ui, "estefania");
    draw(&ui);
    assert!(by_label(&ui, "Coincidencias en 2 de 4 páginas").is_some());
    let pieces = shown(&ui);
    assert_eq!(
        pieces.iter().map(|piece| piece.index).collect::<Vec<_>>(),
        [0, 1]
    );
    assert_eq!(pieces[0].heading, "Página 1");
    assert_eq!(pieces[1].heading, "Página 2");
    for piece in &pieces {
        // Un trozo, no la página entera, y con lo que dice dibujado.
        assert!(piece.height < piece.width / 2.0, "{}", piece.height);
        assert!(has_ink(piece), "la página {} en blanco", piece.index + 1);
    }
    assert_eq!(label(&ui), "");
}

#[test]
fn borrar_vuelve_a_la_vista_completa_donde_estaba() {
    let ui = window();
    open_pdf(&ui, SEARCHABLE);
    scroll(&ui, -900.0);
    let before = offset(&ui);
    assert!(before < -500.0, "{before}");
    look_for(&ui, "once");
    assert_eq!(offset(&ui), 0.0);
    clear_search(&ui);
    draw(&ui);
    assert_eq!(offset(&ui), before);
    let pages = shown(&ui);
    assert!(pages[0].height > pages[0].width, "una página entera");
    assert!(pages.iter().all(|page| page.heading.is_empty()));
    assert!(by_label(&ui, "Coincidencias en 1 de 4 páginas").is_none());
}

#[test]
fn cambiar_lo_escrito_empieza_por_el_primer_resultado() {
    let ui = window();
    open_pdf(&ui, &text_pages(40));
    look_for(&ui, "ejemplo");
    scroll(&ui, -2000.0);
    assert!(offset(&ui) < -500.0);
    look_for(&ui, "de ejemplo");
    assert_eq!(offset(&ui), 0.0);
}

#[test]
fn atras_sale_de_la_busqueda_y_despues_del_pdf() {
    let ui = window();
    open_pdf(&ui, SEARCHABLE);
    look_for(&ui, "cocina");
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    draw(&ui);
    assert!(ui.global::<PdfData>().get_open());
    assert!(!has_boxes(&ui));
    assert!(by_label(&ui, "Buscar en el PDF").is_some());
    let pages = shown(&ui);
    assert!(pages[0].height > pages[0].width, "la página entera");
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    settle();
    assert!(!ui.global::<PdfData>().get_open());
}

#[test]
fn si_no_esta_dice_sin_coincidencias() {
    let ui = window();
    open_pdf(&ui, SEARCHABLE);
    look_for(&ui, "zzz");
    assert!(by_label(&ui, "Sin coincidencias").is_some());
    assert!(shown(&ui).is_empty());
    assert!(by_label(&ui, NO_TEXT).is_none());
}

#[test]
fn un_pdf_sin_texto_dice_que_no_se_puede_buscar() {
    let ui = window();
    open_pdf(&ui, TEXTLESS);
    look_for(&ui, "a");
    assert!(by_label(&ui, NO_TEXT).is_some());
    assert!(by_label(&ui, "Sin coincidencias").is_none());
    assert!(shown(&ui).is_empty());
}

#[test]
fn de_un_pdf_largo_se_busca_en_todo_y_solo_se_dibuja_lo_que_se_ve() {
    let ui = window();
    open_pdf(&ui, &text_pages(300));
    look_for(&ui, "ejemplo");
    assert!(by_label(&ui, "Coincidencias en 300 de 300 páginas").is_some());
    for _ in 0..5 {
        scroll(&ui, -3000.0);
    }
    let pieces = shown(&ui);
    assert!(pieces[0].index > 20, "{}", pieces[0].index);
    assert!(pieces.len() < 20, "{}", pieces.len());
    assert!(pieces.iter().all(has_ink));
    assert!(pdf::held_pictures(&ui) < 30, "{}", pdf::held_pictures(&ui));
}

#[test]
fn lo_encontrado_tambien_se_amplia_con_dos_dedos() {
    let ui = window();
    open_pdf(&ui, SEARCHABLE);
    look_for(&ui, "estefania");
    pinch(&ui, 40.0, 80.0);
    assert!(ui.global::<PdfData>().get_zoom() > 1.5);
    let pieces = shown(&ui);
    assert!(pieces[0].detail.size().width > 0);
    // Al salir, la página completa vuelve sin ampliar, como estaba.
    clear_search(&ui);
    draw(&ui);
    assert_eq!(ui.global::<PdfData>().get_zoom(), 1.0);
}

#[test]
fn abrir_otro_archivo_quita_tambien_la_busqueda() {
    let ui = window();
    open_pdf(&ui, SEARCHABLE);
    look_for(&ui, "estefania");
    open_pdf(&ui, THREE_PAGES);
    assert!(!has_boxes(&ui));
    assert_eq!(shown(&ui)[0].heading, "");
    assert!(by_label(&ui, "Página 1 de 3").is_some());
}

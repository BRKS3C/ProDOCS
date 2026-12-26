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

//! Una imagen en pantalla: entera al abrirla, se amplía con dos dedos y se desplaza sin salirse.
//! Es de solo lectura, y la que no se puede ver se queda en sus bytes.

use i_slint_core::input::{TouchHistory, TouchPhase};
use i_slint_core::lengths::LogicalPoint;
use i_slint_core::platform::InternalEvent;
use prodocs_core::content::prepare;

use super::*;
use crate::PictureData;

/// 60 × 40.
const COLORS: &[u8] = include_bytes!("../../../../tests/fixtures/images/png/colores.png");
/// 4200 × 4200.
const LARGE: &[u8] = include_bytes!("../../../../tests/fixtures/images/png/grande.png");
const ANIMATED: &[u8] = include_bytes!("../../../../tests/fixtures/images/gif/animada.gif");
const BROKEN: &[u8] = include_bytes!("../../../../tests/fixtures/images/png/rota.png");

/// Abre la imagen como si se eligiera en el selector.
fn open_picture(ui: &MainWindow, name: &str, bytes: &[u8]) {
    let request = opened::opening_picked(ui);
    let content = prepare(document_with(name, bytes), viewer::width(ui));
    opened::show_view_if_current(ui, request, Ok(content));
    wait();
}

/// Deja que la interfaz se coloque.
fn wait() {
    for _ in 0..3 {
        settle();
        mock_elapsed_time(Duration::from_millis(400));
    }
}

/// Dónde está la imagen y lo que mide: x, y, ancho y alto.
fn place(ui: &MainWindow) -> (f32, f32, f32, f32) {
    let image = by_label(ui, "Imagen").expect("la imagen a la vista");
    let (position, size) = (image.absolute_position(), image.size());
    (position.x, position.y, size.width, size.height)
}

fn zoom(ui: &MainWindow) -> f32 {
    ui.global::<PictureData>().get_zoom()
}

fn close_to(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0
}

fn scroll(ui: &MainWindow, dx: f32, dy: f32) {
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(WIDTH / 2.0, HEIGHT / 2.0),
        delta_x: dx,
        delta_y: dy,
    });
    wait();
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
    wait();
}

#[test]
fn una_imagen_se_abre_entera_y_dice_que_es_de_solo_lectura() {
    let ui = window();
    open_picture(&ui, "foto.png", COLORS);
    assert!(by_label(&ui, "foto.png").is_some(), "el nombre del archivo");
    assert!(
        by_label(&ui, "PNG · 60 × 40 · 294 bytes · Solo lectura").is_some(),
        "{}",
        ui.global::<PictureData>().get_description()
    );
    // Entera: a lo ancho de la pantalla, sin deformarse y en medio.
    let (x, y, width, height) = place(&ui);
    assert!(close_to(x, 0.0) && close_to(width, WIDTH), "{x} {width}");
    assert!(close_to(height, WIDTH * 2.0 / 3.0), "{height}");
    assert!(y > 150.0 && y + height < HEIGHT - 150.0, "{y}");
    // Solo se ve: ni bytes, ni guardar, ni una caja de búsqueda que no haría nada.
    assert!(of_type(&ui, "ViewerLine").is_empty());
    assert!(by_label(&ui, "Guardar").is_none());
    let boxes = ElementQuery::from_root(&ui)
        .match_descendants()
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all();
    assert!(boxes.is_empty(), "hay una caja de búsqueda");
}

#[test]
fn al_separar_dos_dedos_se_amplia_y_se_desplaza_sin_salirse() {
    let ui = window();
    open_picture(&ui, "foto.png", COLORS);
    pinch(&ui, 40.0, 100.0);
    let zoomed = zoom(&ui);
    assert!((1.8..=3.2).contains(&zoomed), "{zoomed}");
    let (x, _, width, _) = place(&ui);
    assert!(close_to(width, WIDTH * zoomed), "{width}");
    // Lo que estaba entre los dedos sigue entre ellos.
    assert!(close_to(x + width / 2.0, WIDTH / 2.0), "{x} {width}");

    scroll(&ui, -100.0, 0.0);
    assert!(place(&ui).0 < x - 50.0, "no se ha desplazado");
    scroll(&ui, -5000.0, 0.0);
    let (x, _, width, _) = place(&ui);
    assert!(close_to(x + width, WIDTH), "se ve más allá del borde: {x}");
    scroll(&ui, 5000.0, 0.0);
    assert!(close_to(place(&ui).0, 0.0));
}

#[test]
fn juntar_los_dedos_no_la_deja_mas_pequena_que_la_pantalla_y_ampliar_tiene_tope() {
    let ui = window();
    open_picture(&ui, "foto.png", COLORS);
    pinch(&ui, 100.0, 20.0);
    assert_eq!(zoom(&ui), 1.0);
    assert!(close_to(place(&ui).2, WIDTH));
    for _ in 0..4 {
        pinch(&ui, 20.0, 180.0);
    }
    assert_eq!(zoom(&ui), 5.0);
}

#[test]
fn una_grande_se_puede_ampliar_hasta_ver_sus_puntos() {
    let ui = window();
    open_picture(&ui, "mapa.png", LARGE);
    assert!(by_label(&ui, "Se ve reducida").is_some());
    for _ in 0..4 {
        pinch(&ui, 20.0, 180.0);
    }
    // Cada punto de la imagen, al menos en un punto de la pantalla.
    assert!(place(&ui).2 >= 4000.0, "{}", place(&ui).2);
}

#[test]
fn al_girar_el_movil_se_sigue_viendo_entera() {
    let ui = window();
    open_picture(&ui, "foto.png", COLORS);
    ui.window().set_size(LogicalSize::new(HEIGHT, WIDTH));
    wait();
    let (x, y, width, height) = place(&ui);
    assert!(close_to(width / height, 1.5), "{width} {height}");
    assert!(height < WIDTH && y + height <= WIDTH + 1.0, "{y} {height}");
    assert!(close_to(x + width / 2.0, HEIGHT / 2.0), "en medio: {x}");
}

#[test]
fn atras_cierra_la_imagen() {
    let ui = window();
    open_picture(&ui, "foto.png", COLORS);
    assert!(accepted(&ui, back_pressed()));
    assert!(accepted(&ui, back_released()));
    settle();
    assert!(!ui.global::<OpenedData>().get_open());
    assert!(!ui.global::<PictureData>().get_open());
    assert_eq!(ui.global::<PictureData>().get_picture().size().width, 0);
}

#[test]
fn abrir_otro_archivo_quita_la_imagen_y_su_ampliacion() {
    let ui = window();
    open_picture(&ui, "foto.png", COLORS);
    pinch(&ui, 20.0, 180.0);
    open_file(&ui, b"texto\n");
    assert!(!ui.global::<PictureData>().get_open());
    assert!(by_label(&ui, "Imagen").is_none());
    open_picture(&ui, "foto.png", COLORS);
    assert_eq!(zoom(&ui), 1.0);
    assert!(close_to(place(&ui).0, 0.0));
}

#[test]
fn de_una_animada_se_dice_que_solo_se_ve_el_primer_fotograma() {
    let ui = window();
    open_picture(&ui, "baile.gif", ANIMATED);
    assert!(by_label(&ui, "Animada: solo se ve el primer fotograma").is_some());
}

#[test]
fn una_rota_se_ve_como_bytes_y_lo_dice() {
    let ui = window();
    open_picture(&ui, "foto.png", BROKEN);
    assert!(by_label(&ui, "La imagen está dañada o incompleta: no se puede ver.").is_some());
    assert!(!ui.global::<PictureData>().get_open());
    assert!(by_label(&ui, "Imagen").is_none());
    assert!(!of_type(&ui, "ViewerLine").is_empty(), "sin sus bytes");
}

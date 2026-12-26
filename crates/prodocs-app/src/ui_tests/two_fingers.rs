//! Apoyar dos dedos no es tocar. Los toques entran dedo a dedo, como los manda Android: al
//! apoyar el segundo, la interfaz finge que se ha soltado el primero, y al levantar uno finge que
//! el que queda se apoya.

use i_slint_core::input::{TouchHistory, TouchPhase};
use i_slint_core::lengths::LogicalPoint;
use i_slint_core::platform::InternalEvent;

use super::*;

const ROSTER: &[u8] =
    include_bytes!("../../../../tests/fixtures/data/xlsx/cuadrante-sintetico.xlsx");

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

/// Cómo se ponen y se quitan los dos dedos.
struct Gesture {
    /// Cuánto tarda el segundo en apoyarse.
    second_after: u64,
    /// Cuánto se separa cada uno; 0, se quedan quietos.
    spread: f32,
    /// En qué orden se levantan.
    order: [i32; 2],
    /// Cuánto pasa entre uno y otro.
    between: u64,
}

impl Gesture {
    fn every() -> impl Iterator<Item = Gesture> {
        let mut all = Vec::new();
        for second_after in [0, 150] {
            for spread in [0.0, 25.0] {
                for order in [[0, 1], [1, 0]] {
                    for between in [0, 600] {
                        all.push(Gesture {
                            second_after,
                            spread,
                            order,
                            between,
                        });
                    }
                }
            }
        }
        all.into_iter()
    }

    fn play(&self, ui: &MainWindow, x: f32, y: f32) {
        let mut at = [x - 30.0, x + 30.0];
        touch(ui, 0, at[0], y, TouchPhase::Started);
        mock_elapsed_time(Duration::from_millis(self.second_after));
        touch(ui, 1, at[1], y, TouchPhase::Started);
        if self.spread > 0.0 {
            for step in [0.2, 0.4, 0.6, 0.8, 1.0] {
                at = [x - 30.0 - self.spread * step, x + 30.0 + self.spread * step];
                touch(ui, 0, at[0], y, TouchPhase::Moved);
                touch(ui, 1, at[1], y, TouchPhase::Moved);
            }
        }
        mock_elapsed_time(Duration::from_millis(200));
        for finger in self.order {
            touch(ui, finger, at[finger as usize], y, TouchPhase::Ended);
            mock_elapsed_time(Duration::from_millis(self.between));
        }
        mock_elapsed_time(Duration::from_secs(1));
    }

    fn name(&self) -> String {
        format!(
            "segundo a los {} ms, separados {}, orden {:?}, {} ms entre uno y otro",
            self.second_after, self.spread, self.order, self.between
        )
    }
}

fn tap_with_one_finger(ui: &MainWindow, x: f32, y: f32) {
    touch(ui, 0, x, y, TouchPhase::Started);
    mock_elapsed_time(Duration::from_millis(150));
    touch(ui, 0, x, y, TouchPhase::Ended);
    mock_elapsed_time(Duration::from_secs(1));
}

/// El centro de la línea que dice `text`.
fn line_at(ui: &MainWindow, text: &str) -> (f32, f32) {
    let row = file_rows(ui)
        .into_iter()
        .find(|row| row.text == text)
        .unwrap_or_else(|| panic!("no se ve «{text}»"));
    (200.0, row.y + row.height / 2.0)
}

fn nothing_opened(ui: &MainWindow) -> bool {
    !ui.global::<ViewerData>().get_editing() && ui.global::<ViewerData>().get_dialog() == ""
}

#[test]
fn two_fingers_on_a_text_open_no_line() {
    let ui = window();
    let text = numbered(100);
    for writable in [true, false] {
        for gesture in Gesture::every() {
            if writable {
                open_writable(&ui, &text);
            } else {
                open_file(&ui, &text);
                ui.global::<ViewerData>().set_read_only(true);
                settle();
            }
            let (x, y) = line_at(&ui, "línea 5");
            gesture.play(&ui, x, y);
            assert!(nothing_opened(&ui), "{writable}: {}", gesture.name());
        }
    }
}

#[test]
fn after_two_fingers_one_finger_still_opens_the_line() {
    let ui = window();
    for gesture in Gesture::every() {
        open_writable(&ui, &numbered(100));
        let (x, y) = line_at(&ui, "línea 5");
        gesture.play(&ui, x, y);
        let (x, y) = line_at(&ui, "línea 5");
        tap_with_one_finger(&ui, x, y);
        assert!(
            ui.global::<ViewerData>().get_editing(),
            "{}",
            gesture.name()
        );
        assert_eq!(editor_text(&ui), "línea 5", "{}", gesture.name());
    }
}

#[test]
fn two_fingers_on_a_sheet_open_no_cell() {
    let ui = window();
    for gesture in Gesture::every() {
        open_book(&ui, "cuadrante.xlsx", ROSTER);
        gesture.play(&ui, 250.0, 400.0);
        assert!(nothing_opened(&ui), "{}", gesture.name());
    }
}

fn open_book(ui: &MainWindow, name: &str, bytes: &[u8]) {
    opened::opening_picked(ui);
    opened::show(ui, Ok(document_with(name, bytes)));
    settle();
}

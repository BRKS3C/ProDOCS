//! Un archivo de texto que llega de solo lectura dice por qué no se edita y deja seguir en una
//! copia. Se escribieron antes que el arreglo.

use super::*;

const COPY: &str = "Guardar una copia";

#[test]
fn a_line_of_a_read_only_text_says_why_and_the_copy_can_be_edited() {
    let ui = window();
    let copies = Written::default();
    let (weak, log) = (ui.as_weak(), copies.clone());
    ui.on_save_copy(move || {
        let ui = weak.upgrade().expect("la ventana sigue");
        let job = viewer::copy_job(&ui).expect("hay un archivo que copiar");
        log.borrow_mut().push(job.snapshot.bytes.to_vec());
        let copied = viewer::Copied {
            source: "content://copias/1".to_owned(),
            name: "copia.log".to_owned(),
        };
        viewer::copied(&ui, job, Ok(copied));
    });
    let text = b"uno\r\ndos\r\n";
    open_file(&ui, text);

    tap_line(&ui, "uno");
    assert!(editor(&ui).is_none());
    assert!(by_label(&ui, "No se puede cambiar").is_some());
    let why = "Este archivo no se puede cambiar: quien lo entrega no deja escribir en él. Puedes \
               guardar una copia y cambiar esa.";
    assert!(by_label(&ui, why).is_some());
    assert_touch_targets(&ui);
    tap_button(&ui, COPY);

    assert_eq!(*copies.borrow(), [text]);
    assert!(by_label(&ui, "copia.log").is_some());
    assert!(
        description(&ui).ends_with("Editable"),
        "{}",
        description(&ui)
    );
    tap_line(&ui, "dos");
    assert_eq!(editor_text(&ui), "dos");
}

#[test]
fn a_binary_file_has_nothing_to_edit_and_says_nothing_when_touched() {
    let ui = window();
    open_file(&ui, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x10");
    let line = of_type(&ui, "ViewerLine").remove(0);
    click(&line);
    settle();
    assert!(by_label(&ui, "No se puede cambiar").is_none());
}

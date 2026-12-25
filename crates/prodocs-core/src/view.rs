//! Un documento abierto, listo para verse fila a fila: como texto o en hexadecimal.

use crate::detect::{Encoding, Kind, detect};
use crate::document::{Document, size_text};
use crate::hex;
use crate::text::TextLayout;

/// Una fila de la vista: lo que va al margen (número de línea o posición) y su contenido.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    pub text: String,
}

pub struct View {
    document: Document,
    kind: Kind,
    /// Caracteres que caben a lo ancho de la pantalla.
    width: usize,
    layout: Layout,
}

enum Layout {
    Text {
        layout: TextLayout,
        /// Caracteres reservados para el número de línea.
        margin: usize,
        columns: usize,
    },
    Hex {
        per_row: usize,
    },
}

impl View {
    /// Mira qué es el documento y lo prepara para una pantalla de `width` caracteres de ancho.
    pub fn new(document: Document, width: usize) -> Self {
        let kind = detect(&document.bytes);
        let layout = match kind {
            Kind::Binary => Layout::Hex {
                per_row: hex::bytes_per_row(width),
            },
            Kind::Text { encoding, .. } => {
                let margin = margin_for(&document.bytes);
                let columns = columns_for(width, margin);
                let layout = TextLayout::new(&document.bytes, encoding, kind.bom_length(), columns);
                Layout::Text {
                    layout,
                    margin,
                    columns,
                }
            }
        };
        View {
            document,
            kind,
            width,
            layout,
        }
    }

    pub fn name(&self) -> &str {
        &self.document.name
    }

    /// Qué se está viendo, en una línea: tipo, codificación, tamaño y que no se puede editar.
    pub fn description(&self) -> String {
        let kind = match self.kind {
            Kind::Binary => "Binario en hexadecimal".to_owned(),
            Kind::Text { encoding, bom } => {
                let encoding = match encoding {
                    Encoding::Utf8 if bom => "UTF-8 con BOM",
                    Encoding::Utf8 => "UTF-8",
                    Encoding::Utf16Le => "UTF-16",
                    Encoding::Utf16Be => "UTF-16 (big-endian)",
                    Encoding::Windows1252 => "Windows-1252",
                };
                format!("Texto · {encoding}")
            }
        };
        let size = size_text(self.document.bytes.len() as u64);
        format!("{kind} · {size} · Solo lectura")
    }

    /// Cuántos caracteres necesita el margen.
    pub fn label_width(&self) -> usize {
        match &self.layout {
            Layout::Text { margin, .. } => *margin,
            Layout::Hex { per_row } => {
                let last = self.rows().saturating_sub(1);
                hex::position(last, *per_row).len()
            }
        }
    }

    /// Vuelve a preparar las filas para otro ancho. Dice si han cambiado.
    pub fn set_width(&mut self, width: usize) -> bool {
        self.width = width;
        match &mut self.layout {
            Layout::Text {
                layout,
                margin,
                columns,
            } => {
                let new = columns_for(width, *margin);
                if new == *columns {
                    return false;
                }
                *columns = new;
                layout.rewrap(&self.document.bytes, new);
            }
            Layout::Hex { per_row } => {
                let new = hex::bytes_per_row(width);
                if new == *per_row {
                    return false;
                }
                *per_row = new;
            }
        }
        true
    }

    pub fn rows(&self) -> usize {
        match &self.layout {
            Layout::Text { layout, .. } => layout.rows(),
            Layout::Hex { per_row } => hex::rows(self.document.bytes.len(), *per_row),
        }
    }

    pub fn row(&self, row: usize) -> Row {
        if row >= self.rows() {
            return Row::default();
        }
        let bytes = &self.document.bytes;
        match &self.layout {
            Layout::Text { layout, .. } => Row {
                label: layout
                    .line_number(row)
                    .map_or_else(String::new, |number| number.to_string()),
                text: layout.text(bytes, row),
            },
            Layout::Hex { per_row } => Row {
                label: hex::position(row, *per_row),
                text: hex::text(bytes, row, *per_row),
            },
        }
    }

    /// El byte del archivo en el que empieza una fila, para no perder el sitio al cambiar el
    /// ancho.
    pub fn row_start(&self, row: usize) -> usize {
        match &self.layout {
            Layout::Text { layout, .. } => layout.row_start(row),
            Layout::Hex { per_row } => row.saturating_mul(*per_row),
        }
    }

    pub fn row_at(&self, offset: usize) -> usize {
        match &self.layout {
            Layout::Text { layout, .. } => layout.row_at(offset),
            Layout::Hex { per_row } => offset / per_row,
        }
    }

    /// Las filas que deja a la vista la búsqueda. `None` si no se busca nada.
    pub fn matching_rows(&mut self, query: &str) -> Option<Vec<usize>> {
        let bytes = &self.document.bytes;
        match &mut self.layout {
            Layout::Text { layout, .. } => layout.matching_rows(bytes, query),
            Layout::Hex { per_row } => hex::matching_rows(bytes, query, *per_row),
        }
    }
}

/// Cifras para el número de línea más alto, contando por lo alto: hay como mucho una línea por
/// cada byte de fin de línea, y una más.
fn margin_for(bytes: &[u8]) -> usize {
    let lines = bytes
        .iter()
        .filter(|&&byte| byte == b'\n' || byte == b'\r')
        .count()
        + 1;
    lines.to_string().len().max(2)
}

/// Lo que queda para el texto tras el margen y su separación.
fn columns_for(width: usize, margin: usize) -> usize {
    width.saturating_sub(margin + 1).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(name: &str, bytes: &[u8], width: usize) -> View {
        let document = Document::read(name.into(), bytes, &std::env::temp_dir()).unwrap();
        View::new(document, width)
    }

    fn row(label: &str, text: &str) -> Row {
        Row {
            label: label.into(),
            text: text.into(),
        }
    }

    #[test]
    fn a_text_document_shows_its_content_its_size_and_that_it_is_read_only() {
        let view = view("notas.txt", "Año\nseñal\n".as_bytes(), 49);
        assert_eq!(view.name(), "notas.txt");
        assert_eq!(
            view.description(),
            "Texto · UTF-8 · 12 bytes · Solo lectura"
        );
        assert_eq!(view.rows(), 2);
        assert_eq!(view.row(0), row("1", "Año"));
        assert_eq!(view.row(1), row("2", "señal"));
        assert!(view.label_width() >= 1);
    }

    #[test]
    fn the_description_names_the_encoding() {
        for (bytes, expected) in [
            (&b"\xEF\xBB\xBFhola"[..], "Texto · UTF-8 con BOM · 7 bytes"),
            (b"\xFF\xFEa\0b\0", "Texto · UTF-16 · 6 bytes"),
            (b"\xFE\xFF\0a\0b", "Texto · UTF-16 (big-endian) · 6 bytes"),
            (b"caf\xE9", "Texto · Windows-1252 · 4 bytes"),
            (b"\0\x01", "Binario en hexadecimal · 2 bytes"),
        ] {
            let view = view("x", bytes, 49);
            assert_eq!(view.description(), format!("{expected} · Solo lectura"));
        }
    }

    // El nombre no decide: una imagen llamada `.txt` es binaria y un texto llamado `.bin`, texto.
    #[test]
    fn the_content_decides_and_not_the_name() {
        let image = view("foto.txt", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR", 49);
        assert!(image.description().starts_with("Binario"));
        assert_eq!(image.row(0).label, "00000000");
        assert!(image.row(0).text.starts_with("89 50 4E 47"));
        let notes = view("datos.bin", b"solo texto", 49);
        assert!(notes.description().starts_with("Texto"));
    }

    #[test]
    fn an_empty_file_has_no_rows() {
        let empty = view("vacío", b"", 49);
        assert_eq!(empty.rows(), 0);
        assert!(empty.description().contains("0 bytes"));
    }

    #[test]
    fn the_width_leaves_room_for_the_margin() {
        let text = "palabra ".repeat(100);
        let long = view("x", text.as_bytes(), 40);
        let margin = long.label_width();
        for number in 0..long.rows() {
            let line = long.row(number);
            assert!(
                line.text.trim_end().chars().count() + margin < 40,
                "{line:?}"
            );
        }
    }

    #[test]
    fn changing_the_width_rewraps_the_text_and_keeps_the_place() {
        let text = "palabra ".repeat(100);
        let mut view = view("x", text.as_bytes(), 40);
        let before = view.rows();
        let place = view.row_start(5);
        assert!(!view.set_width(40), "el mismo ancho no cambia nada");
        assert!(view.set_width(100));
        assert!(view.rows() < before);
        let row = view.row_at(place);
        assert!(view.row_start(row) <= place && view.row_start(row + 1) > place);
    }

    #[test]
    fn changing_the_width_of_a_binary_changes_the_bytes_per_row() {
        let mut view = view("x", &[0; 64], 49);
        assert_eq!(view.rows(), 8);
        assert_eq!(view.row(1).label, "00000008");
        assert!(view.set_width(110));
        assert_eq!(view.rows(), 4);
        assert_eq!(view.row_at(view.row_start(2)), 2);
    }

    #[test]
    fn both_kinds_can_be_searched() {
        let mut text = view("x", b"uno\ndos\ntres\ncuatro\ncinco\nseis\n", 49);
        assert_eq!(text.matching_rows("seis"), Some(vec![3, 4, 5]));
        assert_eq!(text.matching_rows(""), None);
        let mut bytes = vec![0; 64];
        bytes[20..23].copy_from_slice(b"abc");
        let mut binary = view("x", &bytes, 49);
        assert_eq!(binary.matching_rows("ABC"), Some(vec![2]));
    }
}

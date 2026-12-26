//! Un documento abierto, listo para verse fila a fila (como texto o en hexadecimal) y, si es
//! texto y se puede guardar, para editarse.

use std::ops::Range;

use crate::detect::{Encoding, Kind, detect};
use crate::document::{Bytes, Document, size_text};
use crate::edit::{EditError, Fragment, encode_change};
use crate::hex;
use crate::picture::Picture;
use crate::rich::RichDoc;
use crate::text::{Place, TextLayout, decode};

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
    can_save: bool,
    /// Cuántos cambios lleva y con cuántos se guardó la última vez.
    changes: u64,
    saved: u64,
    /// Lo que hay en el archivo.
    on_disk: Bytes,
    /// Por qué no se enseña de otra manera.
    notice: Option<String>,
    /// El mismo texto con formato, si lo tiene: un Markdown.
    formatted: Option<RichDoc>,
    /// La imagen que es, si se puede ver: se enseña en lugar de sus bytes.
    picture: Option<Picture>,
}

/// El contenido en un momento dado, para guardarlo mientras se sigue usando.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub bytes: Bytes,
    pub(crate) changes: u64,
}

enum Layout {
    Text {
        layout: TextLayout,
        /// Caracteres reservados para el número de línea.
        margin: usize,
        columns: usize,
        /// Bytes de fin de línea que hay, para no contarlos todos en cada cambio.
        breaks: usize,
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
                let breaks = breaks_in(&document.bytes);
                let margin = margin_for(breaks);
                let columns = columns_for(width, margin);
                let layout = TextLayout::new(&document.bytes, encoding, kind.bom_length(), columns);
                Layout::Text {
                    layout,
                    margin,
                    columns,
                    breaks,
                }
            }
        };
        let on_disk = document.bytes.clone();
        View {
            document,
            kind,
            width,
            layout,
            can_save: false,
            changes: 0,
            saved: 0,
            on_disk,
            notice: None,
            formatted: None,
            picture: None,
        }
    }

    /// Este texto se ve además así, con formato.
    pub fn set_formatted(&mut self, doc: RichDoc) {
        self.formatted = Some(doc);
    }

    pub fn formatted(&self) -> Option<&RichDoc> {
        self.formatted.as_ref()
    }

    /// Entrega la vista con formato: desde ahora la tiene quien la enseña.
    pub fn take_formatted(&mut self) -> Option<RichDoc> {
        self.formatted.take()
    }

    /// Este archivo es una imagen y así se ve.
    pub fn set_picture(&mut self, picture: Picture) {
        self.picture = Some(picture);
    }

    /// Entrega la imagen: desde ahora la tiene quien la enseña.
    pub fn take_picture(&mut self) -> Option<Picture> {
        self.picture.take()
    }

    pub fn picture(&self) -> Option<&Picture> {
        self.picture.as_ref()
    }

    /// Se puede escribir en el archivo: si es texto, se puede editar.
    pub fn allow_saving(&mut self) {
        self.can_save = true;
    }

    /// Lo que se avisa sobre el archivo, encima de su contenido.
    pub fn set_notice(&mut self, notice: String) {
        self.notice = Some(notice);
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn is_editable(&self) -> bool {
        self.can_save && matches!(self.layout, Layout::Text { .. })
    }

    /// Es texto y solo le falta permiso para escribir en él: se puede editar en una copia.
    pub fn lacks_permission(&self) -> bool {
        !self.can_save && matches!(self.layout, Layout::Text { .. })
    }

    pub fn has_changes(&self) -> bool {
        self.changes != self.saved
    }

    /// Lo que hay que escribir para guardar.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            bytes: self.document.bytes.clone(),
            changes: self.changes,
        }
    }

    /// Lo que hay ahora mismo en el archivo.
    pub fn saved_bytes(&self) -> Bytes {
        self.on_disk.clone()
    }

    /// Se ha escrito `snapshot` en el archivo.
    pub fn mark_saved(&mut self, snapshot: &Snapshot) {
        self.saved = snapshot.changes;
        self.on_disk = snapshot.bytes.clone();
    }

    /// Lo que se edita al tocar la fila `row`.
    pub fn fragment(&self, row: usize) -> Option<Fragment> {
        self.place(row).map(|place| place.fragment)
    }

    fn place(&self, row: usize) -> Option<Place> {
        match &self.layout {
            Layout::Text { layout, .. } if self.can_save => layout.place(&self.document.bytes, row),
            _ => None,
        }
    }

    /// Dónde sigue estando un trozo que se sacó de este archivo.
    fn place_of(&self, fragment: &Fragment) -> Option<Place> {
        let row = self.row_at(fragment.range.start);
        self.place(row)
    }

    /// Cambia un trozo para que diga `text`.
    pub fn replace(&mut self, fragment: &Fragment, text: &str) -> Result<(), EditError> {
        let Kind::Text { encoding, .. } = self.kind else {
            return Ok(()); // de un binario no sale ningún trozo
        };
        let Some(place) = self.place_of(fragment) else {
            return Ok(());
        };
        let old = &self.document.bytes[fragment.range.clone()];
        let new = encode_change(old, text, encoding, place.line_end)?;
        if new == old {
            return Ok(());
        }
        self.splice(fragment.range.clone(), &new)
    }

    /// Quita la línea de un trozo, con su fin.
    pub fn delete_line(&mut self, fragment: &Fragment) -> Result<(), EditError> {
        match self.place_of(fragment) {
            Some(place) if !place.full_line.is_empty() => self.splice(place.full_line, &[]),
            _ => Ok(()),
        }
    }

    fn splice(&mut self, range: Range<usize>, with: &[u8]) -> Result<(), EditError> {
        let gone = breaks_in(&self.document.bytes[range.clone()]);
        self.document.replace(range.clone(), with)?;
        self.changes += 1;
        let bytes = &self.document.bytes;
        if let Layout::Text {
            layout,
            margin,
            columns,
            breaks,
        } = &mut self.layout
        {
            *breaks = *breaks - gone + breaks_in(with);
            *margin = margin_for(*breaks);
            let new = columns_for(self.width, *margin);
            if new == *columns {
                layout.splice(bytes, range, with.len(), new);
            } else {
                // Cambian las cifras del número de línea: se parte todo otra vez.
                *columns = new;
                *layout = TextLayout::new(bytes, layout.encoding(), self.kind.bom_length(), new);
            }
        }
        Ok(())
    }

    pub fn name(&self) -> &str {
        &self.document.name
    }

    /// Qué se está viendo, en una línea: tipo, codificación, tamaño y si se puede editar o falta
    /// guardar.
    pub fn description(&self) -> String {
        let kind = match self.kind {
            Kind::Binary => "Binario en hexadecimal".to_owned(),
            Kind::Text { encoding, bom } => {
                let mark = if bom && encoding == Encoding::Utf8 {
                    " con BOM"
                } else {
                    ""
                };
                format!("Texto · {}{mark}", encoding.name())
            }
        };
        self.summary(&kind)
    }

    /// Lo mismo para quien lo enseña de otra manera y lo llama `kind`: «Markdown».
    pub fn summary(&self, kind: &str) -> String {
        let size = size_text(self.document.bytes.len() as u64);
        let state = if !self.is_editable() {
            "Solo lectura"
        } else if self.has_changes() {
            "Sin guardar"
        } else if self.saved > 0 {
            "Guardado"
        } else {
            "Editable"
        };
        format!("{kind} · {size} · {state}")
    }

    pub fn is_text(&self) -> bool {
        matches!(self.kind, Kind::Text { .. })
    }

    /// Todo el texto, sin la marca de orden. `None` si es un binario.
    pub fn text(&self) -> Option<String> {
        let Kind::Text { encoding, .. } = self.kind else {
            return None;
        };
        let bytes = &self.document.bytes[self.kind.bom_length()..];
        if encoding == Encoding::Utf8 {
            return Some(String::from_utf8_lossy(bytes).into_owned());
        }
        let mut text = String::with_capacity(bytes.len());
        let mut at = 0;
        while at < bytes.len() {
            let (letter, length) = decode(bytes, at, encoding);
            text.push(letter);
            at += length;
        }
        Some(text)
    }

    /// Cuántos cambios lleva: cambia con cada uno.
    pub fn changes(&self) -> u64 {
        self.changes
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
                ..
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

fn breaks_in(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .filter(|&&byte| byte == b'\n' || byte == b'\r')
        .count()
}

/// Cifras para el número de línea más alto, contando por lo alto: hay como mucho una línea por
/// cada byte de fin de línea, y una más.
fn margin_for(breaks: usize) -> usize {
    (breaks + 1).to_string().len().max(2)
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
    fn an_editable_document_says_whether_it_is_saved() {
        let mut view = view("x", b"uno\n", 49);
        view.allow_saving();
        let state = |view: &View| view.description();
        assert_eq!(state(&view), "Texto · UTF-8 · 4 bytes · Editable");
        let line = view.fragment(0).unwrap();
        view.replace(&line, "dos y tres").unwrap();
        assert_eq!(state(&view), "Texto · UTF-8 · 11 bytes · Sin guardar");
        let snapshot = view.snapshot();
        view.mark_saved(&snapshot);
        assert_eq!(state(&view), "Texto · UTF-8 · 11 bytes · Guardado");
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

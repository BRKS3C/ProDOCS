//! Une la vista de un documento con formato con lo que de él lee `prodocs-core`: sus párrafos y
//! filas, y la búsqueda.

use std::any::Any;
use std::rc::Rc;
use std::time::Instant;

use prodocs_core::rich::{Align, Block, Paragraph, RichFile, Role, Table};
use slint::{ComponentHandle, Model, ModelRc, ModelTracker, StyledText, VecModel};

use crate::{DocCell, DocData, DocRow, DocText, MainWindow};

/// Los párrafos y filas que se ven. Solo se preparan los que la interfaz pide.
struct Rows {
    file: Rc<RichFile>,
    /// Las piezas que deja la búsqueda; `None` si se ven todas.
    shown: Option<Vec<usize>>,
}

impl Model for Rows {
    type Data = DocRow;

    fn row_count(&self) -> usize {
        self.shown
            .as_ref()
            .map_or_else(|| self.file.doc().len(), Vec::len)
    }

    fn row_data(&self, row: usize) -> Option<DocRow> {
        if row >= self.row_count() {
            return None;
        }
        let piece = |row: usize| self.shown.as_ref().map_or(row, |shown| shown[row]);
        let at = piece(row);
        let before = row.checked_sub(1).map(piece);
        // Las filas de una tabla se ven juntas, aunque la búsqueda haya quitado las de en medio.
        let block = |at: usize| self.file.doc().unit(at).block;
        let joined = before.is_some_and(|before| block(before) == block(at))
            && matches!(self.file.doc().blocks()[block(at)], Block::Table(_));
        let gap = !joined && before.is_some_and(|before| at != before + 1);
        Some(entry(&self.file, at, gap, joined))
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn entry(file: &RichFile, at: usize, gap: bool, joined: bool) -> DocRow {
    let unit = file.doc().unit(at);
    match &file.doc().blocks()[unit.block] {
        Block::Paragraph(paragraph) => DocRow {
            text: text(paragraph, false),
            gap,
            ..DocRow::default()
        },
        Block::Table(table) => DocRow {
            cells: cells(table, unit.row),
            table: true,
            header: table.rows[unit.row].header,
            gap,
            joined,
            ..DocRow::default()
        },
    }
}

/// Las celdas de una fila, con la parte del ancho de cada una.
fn cells(table: &Table, row: usize) -> ModelRc<DocCell> {
    let width = |from: usize, to: usize| -> f32 {
        let columns = &table.columns;
        columns[from.min(columns.len())..to.min(columns.len())]
            .iter()
            .sum()
    };
    let mut cells = Vec::new();
    let mut next = 0;
    for cell in &table.rows[row].cells {
        // Las columnas que la fila se salta quedan en blanco.
        if cell.column > next {
            cells.push(DocCell {
                width: width(next, cell.column),
                blank: true,
                ..DocCell::default()
            });
        }
        next = cell.column + cell.span;
        let texts: Vec<DocText> = cell
            .paragraphs
            .iter()
            .map(|paragraph| text(paragraph, true))
            .collect();
        cells.push(DocCell {
            width: width(cell.column, next),
            blank: false,
            texts: ModelRc::new(VecModel::from(texts)),
        });
    }
    // Las que se deja al final, también.
    if next < table.columns.len() {
        cells.push(DocCell {
            width: width(next, table.columns.len()),
            blank: true,
            ..DocCell::default()
        });
    }
    ModelRc::new(VecModel::from(cells))
}

/// Un párrafo tal como se ve, dentro o fuera de una tabla.
fn text(paragraph: &Paragraph, in_table: bool) -> DocText {
    let (mut size, mut space) = match paragraph.role {
        Role::Title => (26.0, 8.0),
        Role::Heading(1) => (22.0, 16.0),
        Role::Heading(2) => (19.0, 12.0),
        Role::Heading(3) => (17.0, 10.0),
        Role::Heading(_) => (16.0, 8.0),
        Role::Body if paragraph.indent > 0 => (16.0, 2.0),
        Role::Body => (16.0, 6.0),
    };
    if in_table {
        (size, space) = (14.0, 0.0);
    }
    let heading = paragraph.role != Role::Body;
    let mut runs: Vec<(String, bool, bool)> = paragraph
        .runs
        .iter()
        .map(|run| (run.text.clone(), run.bold || heading, run.italic))
        .collect();
    // Las imágenes no se enseñan, pero se dice dónde hay una.
    for _ in 0..paragraph.images {
        let gap = if runs.is_empty() { "" } else { " " };
        runs.push((format!("{gap}[Imagen]"), false, true));
    }
    let plain: String = runs.iter().map(|(text, ..)| text.as_str()).collect();
    // Un párrafo vacío solo separa: ocupa menos que una línea de texto.
    if plain.is_empty() && paragraph.marker.is_empty() && !in_table {
        (size, space) = (8.0, 0.0);
    }
    let content = StyledText::from_markdown(&markdown(&runs))
        .unwrap_or_else(|_| StyledText::from_plain_text(&plain));
    DocText {
        content,
        plain: plain.into(),
        marker: paragraph.marker.as_str().into(),
        indent: paragraph.indent.into(),
        size,
        space,
        align: match paragraph.align {
            Align::Left => 0,
            Align::Center => 1,
            Align::Right => 2,
        },
    }
}

/// Entre las marcas de la negrita y la cursiva y un signo: no se ve, y hace que las marcas se
/// entiendan como tales.
const JOINER: char = '\u{34f}';

/// Los trozos de un párrafo (texto, negrita y cursiva) escritos como los entiende `StyledText`,
/// que solo admite el aspecto como marcas dentro del texto: todo lo demás va escapado para que
/// se vea tal cual.
fn markdown(runs: &[(String, bool, bool)]) -> String {
    let mut lines: Vec<Vec<(String, bool, bool)>> = vec![Vec::new()];
    for (text, bold, italic) in runs {
        for (number, piece) in text.split('\n').enumerate() {
            if number > 0 {
                lines.push(Vec::new());
            }
            if let Some(line) = lines.last_mut() {
                // El carácter privado es el que usa el lector de marcas para sus huecos.
                let piece: String = piece
                    .chars()
                    .filter(|&c| c == '\t' || !c.is_control())
                    .map(|c| if c == '\u{e541}' { '\u{fffd}' } else { c })
                    .collect();
                match line.last_mut() {
                    Some((last, b, i)) if (*b, *i) == (*bold, *italic) => last.push_str(&piece),
                    _ if piece.is_empty() => {}
                    _ => line.push((piece, *bold, *italic)),
                }
            }
        }
    }
    let mut lines: Vec<String> = lines.iter().map(|line| markdown_line(line)).collect();
    // Tras la última barra tiene que haber algo, aunque no se vea, para que la línea exista: un
    // subrayado de nada.
    if let Some(last) = lines.last_mut()
        && last.is_empty()
    {
        last.push_str("<u></u>");
    }
    // Una barra al final de la línea la parte.
    lines.join("\\\n")
}

fn markdown_line(runs: &[(String, bool, bool)]) -> String {
    let mut out = String::new();
    for (text, bold, italic) in runs {
        // Los espacios se quedan fuera de las marcas, que si no, no se entienden.
        let start = text.len() - text.trim_start().len();
        let core = text.trim();
        let mark = match (bold, italic) {
            (true, true) => "***",
            (true, false) => "**",
            (false, true) => "*",
            (false, false) => "",
        };
        out.push_str(&text[..start]);
        if !core.is_empty() && !mark.is_empty() {
            if out.ends_with('*') {
                out.push(JOINER);
            }
            out.push_str(mark);
            if !core.starts_with(char::is_alphanumeric) {
                out.push(JOINER);
            }
            escape(core, &mut out);
            if !core.ends_with(char::is_alphanumeric) {
                out.push(JOINER);
            }
            out.push_str(mark);
        } else {
            escape(core, &mut out);
        }
        out.push_str(&text[start + core.len()..]);
    }
    // Los espacios de los extremos de una línea se perderían (y cuatro delante la harían
    // código): van como espacios que no se parten.
    let inside = out.trim_matches([' ', '\t']);
    let before = out.len() - out.trim_start_matches([' ', '\t']).len();
    let after = out.len() - before - inside.len();
    format!(
        "{}{inside}{}",
        "\u{a0}".repeat(before),
        "\u{a0}".repeat(after)
    )
}

fn escape(text: &str, out: &mut String) {
    for character in text.chars() {
        if character.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(character);
    }
}

/// Pone el documento en pantalla, por el principio.
pub fn show(ui: &MainWindow, file: RichFile) {
    let data = ui.global::<DocData>();
    data.set_description(file.description().into());
    data.set_focused(false);
    data.set_found(ModelRc::default());
    data.set_rows(ModelRc::new(Rows {
        file: Rc::new(file),
        shown: None,
    }));
    data.set_open(true);
}

pub fn connect(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.global::<DocData>().on_search(move |query| {
        if let Some(ui) = weak.upgrade() {
            search(&ui.global::<DocData>(), &query);
        }
    });
}

fn search(data: &DocData, query: &str) {
    let rows = data.get_rows();
    let Some(rows) = rows.as_any().downcast_ref::<Rows>() else {
        return;
    };
    let file = rows.file.clone();
    let started = Instant::now();
    let Some(shown) = file.doc().matching(query) else {
        if data.get_focused() {
            log::info!("búsqueda en el documento: todo");
        }
        data.set_focused(false);
        data.set_found(ModelRc::default());
        return;
    };
    // Lo buscado no va al registro: puede ser el nombre de una persona.
    log::info!(
        "búsqueda en el documento: {} filas en {:.2} ms",
        shown.len(),
        started.elapsed().as_secs_f64() * 1_000.0
    );
    data.set_found(ModelRc::new(Rows {
        file,
        shown: Some(shown),
    }));
    data.set_searches(data.get_searches().wrapping_add(1));
    data.set_focused(true);
}

#[cfg(test)]
mod tests {
    use i_slint_core::styled_text::get_raw_text;

    use super::*;

    fn runs(runs: &[(&str, bool, bool)]) -> Vec<(String, bool, bool)> {
        runs.iter()
            .map(|&(text, bold, italic)| (text.to_owned(), bold, italic))
            .collect()
    }

    /// Lo que se lee tras pasar por `StyledText`, con los espacios normales y sin lo que no se
    /// ve.
    fn read(runs_of: &[(&str, bool, bool)]) -> String {
        let markdown = markdown(&runs(runs_of));
        let styled = StyledText::from_markdown(&markdown)
            .unwrap_or_else(|error| panic!("{markdown:?}: {error}"));
        get_raw_text(&styled)
            .replace(JOINER, "")
            .replace('\u{a0}', " ")
    }

    #[test]
    fn el_texto_se_ve_tal_cual_aunque_lleve_signos_de_las_marcas() {
        for text in [
            "Precio: 3*4 = 12 (aprox.) [ver] <b> & &amp; `x` ~~no~~ a_b_c",
            "# no es un título",
            "1. no es una lista",
            "- tampoco",
            "+ ni esto",
            "> ni una cita",
            "===",
            "---",
            "***",
            "    cuatro espacios delante",
            "acaba en barra \\",
            "acaba en espacios   ",
            "Año, señalado: ¿sí? ¡No! €…",
            "| a | b |",
        ] {
            assert_eq!(read(&[(text, false, false)]), text, "{text:?}");
        }
    }

    #[test]
    fn los_saltos_de_linea_se_conservan() {
        for text in [
            "uno\ndos",
            "uno\n\ndos",
            "\ntras un salto",
            "antes de uno\n",
        ] {
            assert_eq!(read(&[(text, false, false)]), text, "{text:?}");
        }
        assert_eq!(read(&[("uno\ndos", true, true)]), "uno\ndos");
    }

    #[test]
    fn la_negrita_y_la_cursiva_se_entienden_junto_a_letras_signos_y_espacios() {
        let styled = |markdown: &str| StyledText::from_markdown(markdown).expect("se entiende");
        let written = |runs_of: &[(&str, bool, bool)]| styled(&markdown(&runs(runs_of)));
        assert_eq!(
            written(&[("el ", false, false), ("martes", true, false)]),
            styled("el **martes**")
        );
        assert_eq!(
            written(&[("la ", false, false), ("sala azul ", false, true)]),
            styled("la *sala azul*\u{a0}")
        );
        assert_eq!(written(&[("ojo", true, true)]), styled("***ojo***"));
        // Las marcas no se ven en ningún caso, y el texto es el mismo.
        for runs_of in [
            &[
                ("a", false, false),
                ("(b)", true, false),
                ("c", false, false),
            ][..],
            &[("uno", true, false), ("dos", false, true)],
            &[
                ("uno", true, false),
                ("dos", true, true),
                ("tres", true, false),
            ],
            &[
                ("x", false, false),
                (".y.", false, true),
                ("z", false, false),
            ],
            &[("  dentro  ", true, false)],
            &[("*", true, false), ("_", false, true)],
        ] {
            let expected: String = runs_of.iter().map(|(text, ..)| *text).collect();
            assert_eq!(read(runs_of), expected, "{runs_of:?}");
        }
    }
}

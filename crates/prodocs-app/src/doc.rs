//! Une la vista de un documento con formato con lo que de él lee `prodocs-core`: sus párrafos y
//! filas, la búsqueda y, en un Markdown, el paso al texto y vuelta.

use std::any::Any;
use std::rc::Rc;
use std::time::Instant;

use prodocs_core::markdown::read;
use prodocs_core::rich::{Align, Block, Paragraph, RichDoc, RichFile, Role, Run, Table};
use prodocs_core::view::View;
use slint::{ComponentHandle, Model, ModelRc, ModelTracker, StyledText, VecModel};

use crate::{DocCell, DocData, DocRow, DocText, MainWindow, viewer};

/// Los párrafos y filas que se ven. Solo se preparan los que la interfaz pide.
struct Rows {
    doc: Rc<RichDoc>,
    /// Las piezas que deja la búsqueda; `None` si se ven todas.
    shown: Option<Vec<usize>>,
    /// Con cuántos cambios del texto se leyó el documento.
    version: u64,
}

impl Model for Rows {
    type Data = DocRow;

    fn row_count(&self) -> usize {
        self.shown.as_ref().map_or_else(|| self.doc.len(), Vec::len)
    }

    fn row_data(&self, row: usize) -> Option<DocRow> {
        let count = self.row_count();
        if row >= count {
            return None;
        }
        let piece = |row: usize| self.shown.as_ref().map_or(row, |shown| shown[row]);
        let at = piece(row);
        let before = row.checked_sub(1).map(piece);
        let after = Some(row + 1).filter(|&row| row < count).map(piece);
        let joined = before.is_some_and(|before| follows(&self.doc, before, at));
        let gap = !joined && before.is_some_and(|before| at != before + 1);
        let last = !after.is_some_and(|after| follows(&self.doc, at, after));
        Some(entry(&self.doc, at, gap, joined, last))
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// La pieza `at` se ve pegada a la pieza `before`, que es la de encima: otra fila de su tabla
/// (aunque la búsqueda haya quitado las de en medio) o la continuación de la misma.
fn follows(doc: &RichDoc, before: usize, at: usize) -> bool {
    let block = doc.unit(at).block;
    match &doc.blocks()[block] {
        Block::Table(_) => doc.unit(before).block == block,
        Block::Paragraph(paragraph) => paragraph.continues && at == before + 1,
    }
}

fn entry(doc: &RichDoc, at: usize, gap: bool, joined: bool, last: bool) -> DocRow {
    let unit = doc.unit(at);
    match &doc.blocks()[unit.block] {
        Block::Paragraph(paragraph) => DocRow {
            text: text(paragraph, false),
            gap,
            joined,
            code: paragraph.role == Role::Code,
            last,
            rule: paragraph.role == Role::Rule,
            quote: paragraph.quote.into(),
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
    // El código se ve tal cual, con su letra: no lleva marcas.
    if paragraph.role == Role::Code {
        return DocText {
            plain: paragraph.text().into(),
            indent: paragraph.indent.into(),
            ..DocText::default()
        };
    }
    let (mut size, mut space) = match paragraph.role {
        Role::Title => (26.0, 8.0),
        Role::Heading(1) => (22.0, 16.0),
        Role::Heading(2) => (19.0, 12.0),
        Role::Heading(3) => (17.0, 10.0),
        Role::Heading(_) => (16.0, 8.0),
        Role::Body if paragraph.indent > 0 => (16.0, 2.0),
        Role::Body | Role::Code | Role::Rule => (16.0, 6.0),
    };
    if in_table {
        (size, space) = (14.0, 0.0);
    }
    if paragraph.continues {
        space = 0.0;
    }
    let heading = matches!(paragraph.role, Role::Title | Role::Heading(_));
    let mut runs: Vec<Run> = paragraph
        .runs
        .iter()
        .map(|run| Run {
            bold: run.bold || heading,
            ..run.clone()
        })
        .collect();
    // Las imágenes no se enseñan, pero se dice dónde hay una.
    for _ in 0..paragraph.images {
        let gap = if runs.is_empty() { "" } else { " " };
        runs.push(Run {
            text: format!("{gap}[Imagen]"),
            italic: true,
            ..Run::default()
        });
    }
    let plain: String = runs.iter().map(|run| run.text.as_str()).collect();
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

/// Entre las marcas del aspecto y un signo: no se ve, y hace que las marcas se entiendan como
/// tales.
const JOINER: char = '\u{34f}';

/// El aspecto de un trozo de texto.
#[derive(Clone, Copy, Default, PartialEq)]
struct Look {
    bold: bool,
    italic: bool,
    code: bool,
    strike: bool,
    link: bool,
}

/// Un trozo de texto y su aspecto.
trait Styled {
    fn text(&self) -> &str;
    fn look(&self) -> Look;
}

impl Styled for Run {
    fn text(&self) -> &str {
        &self.text
    }

    fn look(&self) -> Look {
        Look {
            bold: self.bold,
            italic: self.italic,
            code: self.code,
            strike: self.strike,
            link: self.link,
        }
    }
}

/// En las pruebas, un trozo se escribe como texto, negrita y cursiva.
#[cfg(test)]
impl Styled for (String, bool, bool) {
    fn text(&self) -> &str {
        &self.0
    }

    fn look(&self) -> Look {
        Look {
            bold: self.1,
            italic: self.2,
            ..Look::default()
        }
    }
}

/// Los trozos de un párrafo escritos como los entiende `StyledText`, que solo admite el aspecto
/// como marcas dentro del texto: todo lo demás va escapado para que se vea tal cual.
fn markdown(runs: &[impl Styled]) -> String {
    let mut lines: Vec<Vec<(String, Look)>> = vec![Vec::new()];
    for run in runs {
        let look = run.look();
        for (number, piece) in run.text().split('\n').enumerate() {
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
                    Some((last, same)) if *same == look => last.push_str(&piece),
                    _ if piece.is_empty() => {}
                    _ => line.push((piece, look)),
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

fn markdown_line(runs: &[(String, Look)]) -> String {
    let mut out = String::new();
    for (text, look) in runs {
        // Los espacios se quedan fuera de las marcas, que si no, no se entienden.
        let start = text.len() - text.trim_start().len();
        let core = text.trim();
        out.push_str(&text[..start]);
        if core.is_empty() {
            out.push_str(&text[start..]);
            continue;
        }
        styled(core, *look, &mut out);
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

/// `core`, sin espacios a los lados, con las marcas de su aspecto.
fn styled(core: &str, look: Look, out: &mut String) {
    // De fuera adentro: tachado y negrita con cursiva.
    let mut marks: Vec<&str> = Vec::new();
    if look.strike {
        marks.push("~~");
    }
    match (look.bold, look.italic) {
        (true, true) => marks.push("***"),
        (true, false) => marks.push("**"),
        (false, true) => marks.push("*"),
        (false, false) => {}
    }
    if look.link {
        // Adónde lleva da igual: el enlace no se abre.
        out.push('[');
    } else if !marks.is_empty() && out.ends_with(['*', '~']) {
        out.push(JOINER);
    }
    let joiner = JOINER.to_string();
    let opening = marks.join(&joiner);
    out.push_str(&opening);
    let inner = if look.code {
        code_span(core)
    } else {
        let mut escaped = String::new();
        escape(core, &mut escaped);
        escaped
    };
    if !marks.is_empty() && (look.code || !core.starts_with(char::is_alphanumeric)) {
        out.push(JOINER);
    }
    out.push_str(&inner);
    if !marks.is_empty() && (look.code || !core.ends_with(char::is_alphanumeric)) {
        out.push(JOINER);
    }
    marks.reverse();
    out.push_str(&marks.join(&joiner));
    if look.link {
        out.push_str("](#)");
    }
}

/// Un trozo de código: va entre tantas comillas invertidas como haga falta, y sin escapar.
fn code_span(code: &str) -> String {
    let longest = code
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest + 1);
    let pad = if code.starts_with('`') || code.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{code}{pad}{fence}")
}

fn escape(text: &str, out: &mut String) {
    for character in text.chars() {
        if character.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(character);
    }
}

/// Deja `doc` como el documento de la pantalla, sin búsqueda.
fn put(data: &DocData, doc: RichDoc, version: u64) {
    data.set_focused(false);
    data.set_found(ModelRc::default());
    data.set_rows(ModelRc::new(Rows {
        doc: Rc::new(doc),
        shown: None,
        version,
    }));
}

/// Pone el documento en pantalla, por el principio.
pub fn show(ui: &MainWindow, file: RichFile) {
    let data = ui.global::<DocData>();
    data.set_description(file.description().into());
    put(&data, file.into_doc(), 0);
    data.set_open(true);
}

/// Pone un Markdown en pantalla: con su formato, y con su texto preparado detrás. Uno que no dice
/// nada se abre como texto, que es donde se puede escribir.
pub fn show_markdown(ui: &MainWindow, view: View, doc: RichDoc) {
    let description = view.summary("Markdown");
    let version = view.changes();
    let empty = doc.is_empty();
    viewer::show(ui, view);
    let data = ui.global::<DocData>();
    data.set_markdown(true);
    data.set_description(description.into());
    put(&data, doc, version);
    data.set_open(!empty);
}

/// El archivo se ha guardado: si es un Markdown, la vista con formato también lo dice.
pub fn show_state(ui: &MainWindow, view: &View) {
    let data = ui.global::<DocData>();
    if data.get_markdown() {
        data.set_description(view.summary("Markdown").into());
    }
}

/// Pasa del formato al texto, o del texto al formato, que se vuelve a leer si ha cambiado.
fn switch_view(ui: &MainWindow) {
    let data = ui.global::<DocData>();
    if !data.get_markdown() {
        return;
    }
    if data.get_open() {
        log::info!("Markdown: se ve el texto");
        data.set_open(false);
        data.set_as_text(true);
        return;
    }
    log::info!("Markdown: se ve con formato");
    let rows = data.get_rows();
    let version = rows
        .as_any()
        .downcast_ref::<Rows>()
        .map(|rows| rows.version);
    viewer::with_view(ui, |view| {
        show_state(ui, view);
        if version != Some(view.changes()) {
            let started = Instant::now();
            let doc = read(&view.text().unwrap_or_default());
            log::info!(
                "Markdown leído otra vez: {} piezas en {} ms",
                doc.len(),
                started.elapsed().as_millis()
            );
            put(&data, doc, view.changes());
        }
    });
    data.set_open(true);
    data.set_as_text(false);
}

pub fn connect(ui: &MainWindow) {
    let data = ui.global::<DocData>();
    let weak = ui.as_weak();
    data.on_search(move |query| {
        if let Some(ui) = weak.upgrade() {
            search(&ui.global::<DocData>(), &query);
        }
    });
    let weak = ui.as_weak();
    data.on_switch_view(move || {
        if let Some(ui) = weak.upgrade() {
            switch_view(&ui);
        }
    });
}

fn search(data: &DocData, query: &str) {
    let rows = data.get_rows();
    let Some(rows) = rows.as_any().downcast_ref::<Rows>() else {
        return;
    };
    let (doc, version) = (rows.doc.clone(), rows.version);
    let started = Instant::now();
    let Some(shown) = doc.matching(query) else {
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
        doc,
        shown: Some(shown),
        version,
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

    /// El trozo `text` con el aspecto número `look`: un bit por cada uno.
    fn piece(text: &str, look: u8) -> Run {
        Run {
            text: text.to_owned(),
            bold: look & 1 != 0,
            italic: look & 2 != 0,
            code: look & 4 != 0,
            strike: look & 8 != 0,
            link: look & 16 != 0,
        }
    }

    // Si una mezcla no se entendiera, el párrafo saldría sin ningún aspecto y sin decirlo.
    #[test]
    fn cualquier_mezcla_de_aspectos_se_entiende_y_no_cambia_el_texto() {
        const TEXTS: [&str; 9] = [
            "a", "(b)", "`c`", "d``e", "f g", "x*y~z", "!", "[h](i)", " j ",
        ];
        let check = |runs: &[Run]| {
            let markdown = markdown(runs);
            let styled = StyledText::from_markdown(&markdown)
                .unwrap_or_else(|error| panic!("{runs:?} -> {markdown:?}: {error}"));
            let expected: String = runs.iter().map(|run| run.text.as_str()).collect();
            let read = get_raw_text(&styled)
                .replace(JOINER, "")
                .replace('\u{a0}', " ");
            assert_eq!(read, expected, "{runs:?} -> {markdown:?}");
        };
        for text in TEXTS {
            for first in 0..32 {
                check(&[piece(text, first)]);
                // Pegado a otro trozo, con letras, signos o espacios entre medias.
                for second in 0..32 {
                    check(&[piece("uno", first), piece(text, second), piece("dos", 0)]);
                    check(&[piece(text, first), piece(text, second)]);
                }
            }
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

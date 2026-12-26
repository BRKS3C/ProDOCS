//! Un documento con formato: títulos, párrafos, listas, tablas y código, y qué queda de él al
//! buscar. Lo llenan los lectores (el de Word y el de Markdown) y lo enseña la app. No se edita
//! desde aquí.

use crate::document::size_text;
use crate::search::SearchIndex;

/// Un trozo de texto con un mismo aspecto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    /// Letra de ancho fijo: código.
    pub code: bool,
    pub strike: bool,
    /// Es un enlace: se ve como tal y no se abre.
    pub link: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Qué papel hace un párrafo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Body,
    /// El título del documento: encabeza todas las secciones.
    Title,
    /// Un título de sección, de 1 a 9.
    Heading(u8),
    /// Una línea de un bloque de código, tal cual.
    Code,
    /// Una raya que separa.
    Rule,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Paragraph {
    pub role: Role,
    pub align: Align,
    /// La viñeta o el número de un elemento de lista o de un título numerado.
    pub marker: String,
    /// El nivel de sangría de una lista, desde 1; 0 si no es de una lista.
    pub indent: u8,
    pub runs: Vec<Run>,
    /// Imágenes que lleva y no se enseñan.
    pub images: usize,
    /// Cuántas citas lo rodean.
    pub quote: u8,
    /// Sigue a la pieza de arriba: otra línea de su bloque de código, o el resto de un párrafo
    /// demasiado largo para una sola.
    pub continues: bool,
}

impl Paragraph {
    /// El texto sin su aspecto.
    pub fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cell {
    /// La columna de la rejilla en la que empieza, desde 0.
    pub column: usize,
    /// Cuántas columnas ocupa.
    pub span: usize,
    /// Sigue a la celda de arriba, combinada con ella en vertical.
    pub continues: bool,
    pub paragraphs: Vec<Paragraph>,
}

impl Cell {
    /// Lo que se lee en ella, un párrafo por línea.
    pub fn text(&self) -> String {
        let lines: Vec<String> = self.paragraphs.iter().map(Paragraph::text).collect();
        lines.join("\n")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableRow {
    /// El documento la marca como cabecera de la tabla.
    pub header: bool,
    pub cells: Vec<Cell>,
}

impl TableRow {
    /// Su primera celda sigue a la de la fila de arriba: las dos son del mismo bloque.
    fn continues_block(&self) -> bool {
        self.cells
            .first()
            .is_some_and(|cell| cell.column == 0 && cell.continues)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Table {
    /// La parte del ancho de cada columna de la rejilla; suman 1.
    pub columns: Vec<f32>,
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Paragraph(Paragraph),
    Table(Table),
}

/// Una pieza de lo que se ve: un párrafo o una fila de una tabla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unit {
    pub block: usize,
    /// La fila de la tabla; 0 en un párrafo.
    pub row: usize,
}

/// Las líneas que se ven antes y después de una de código que coincide, como en un texto.
const CONTEXT: usize = 2;

/// El contenido de un documento, pieza a pieza.
pub struct RichDoc {
    blocks: Vec<Block>,
    units: Vec<Unit>,
    /// Por cada pieza, el título que la encabeza.
    parents: Vec<Option<usize>>,
    index: SearchIndex,
}

impl RichDoc {
    pub fn new(blocks: Vec<Block>) -> RichDoc {
        let mut units = Vec::new();
        let mut parents = Vec::new();
        let mut index = SearchIndex::empty(blocks.len());
        // Los títulos que encabezan lo que viene, del más general al más concreto.
        let mut headings: Vec<(u8, usize)> = Vec::new();
        for (block, content) in blocks.iter().enumerate() {
            match content {
                Block::Paragraph(paragraph) => {
                    let level = match paragraph.role {
                        Role::Title => Some(0),
                        Role::Heading(level) => Some(level),
                        Role::Body | Role::Code | Role::Rule => None,
                    };
                    if let Some(level) = level {
                        while headings.last().is_some_and(|&(above, _)| above >= level) {
                            headings.pop();
                        }
                    }
                    parents.push(headings.last().map(|&(_, at)| at));
                    if let Some(level) = level {
                        headings.push((level, units.len()));
                    }
                    units.push(Unit { block, row: 0 });
                    index.push([paragraph.text().as_str()]);
                }
                Block::Table(table) => {
                    for (row, cells) in table.rows.iter().enumerate() {
                        parents.push(headings.last().map(|&(_, at)| at));
                        units.push(Unit { block, row });
                        let texts: Vec<String> = cells.cells.iter().map(Cell::text).collect();
                        index.push(texts.iter().map(String::as_str));
                    }
                }
            }
        }
        RichDoc {
            blocks,
            units,
            parents,
            index,
        }
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Cuántas piezas tiene.
    pub fn len(&self) -> usize {
        self.units.len()
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    pub fn unit(&self, index: usize) -> Unit {
        self.units[index]
    }

    /// Las piezas (en orden) que quedan al buscar `query`: las que lo contienen, con los
    /// títulos de su sección y, en una tabla, la cabecera y su bloque de celdas combinadas.
    /// `None` si no se busca nada: se ve todo.
    pub fn matching(&self, query: &str) -> Option<Vec<usize>> {
        let matched = self.index.matching_rows(query)?;
        let mut shown = vec![false; self.units.len()];
        for at in matched {
            self.keep(at, &mut shown);
        }
        Some((0..shown.len()).filter(|&at| shown[at]).collect())
    }

    /// Deja a la vista la pieza `at` con lo que hace falta para entenderla.
    fn keep(&self, at: usize, shown: &mut [bool]) {
        let mut heading = self.parents[at];
        // Lo que ya está a la vista tiene a la vista también sus títulos.
        while let Some(above) = heading.filter(|&above| !shown[above]) {
            shown[above] = true;
            heading = self.parents[above];
        }
        shown[at] = true;
        let unit = self.units[at];
        let table = match &self.blocks[unit.block] {
            Block::Table(table) => table,
            Block::Paragraph(paragraph) => {
                if paragraph.role == Role::Code {
                    self.keep_around(at, shown);
                }
                return;
            }
        };
        // Las filas de una tabla van seguidas.
        let first = at - unit.row;
        let marked = table.rows.iter().any(|row| row.header);
        for (row, cells) in table.rows.iter().enumerate() {
            if cells.header || (!marked && row == 0) {
                shown[first + row] = true;
            }
        }
        let mut start = unit.row;
        while start > 0 && table.rows[start].continues_block() {
            start -= 1;
        }
        let mut end = unit.row;
        while table
            .rows
            .get(end + 1)
            .is_some_and(TableRow::continues_block)
        {
            end += 1;
        }
        shown[first + start..=first + end].fill(true);
    }

    /// Las líneas de alrededor de una de código, sin salir de su bloque.
    fn keep_around(&self, at: usize, shown: &mut [bool]) {
        let continues = |at: usize| {
            self.units.get(at).is_some_and(|unit| {
                matches!(&self.blocks[unit.block], Block::Paragraph(p)
                    if p.role == Role::Code && p.continues)
            })
        };
        let mut start = at;
        while start > 0 && at - start < CONTEXT && continues(start) {
            start -= 1;
        }
        let mut end = at;
        while end - at < CONTEXT && continues(end + 1) {
            end += 1;
        }
        shown[start..=end].fill(true);
    }
}

/// Un documento con formato abierto.
pub struct RichFile {
    name: String,
    size: u64,
    /// Cómo se llama su formato: «Word».
    kind: &'static str,
    doc: RichDoc,
}

impl RichFile {
    pub fn new(name: String, size: u64, kind: &'static str, doc: RichDoc) -> RichFile {
        RichFile {
            name,
            size,
            kind,
            doc,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Qué se está viendo.
    pub fn description(&self) -> String {
        format!("{} · {} · Solo lectura", self.kind, size_text(self.size))
    }

    pub fn doc(&self) -> &RichDoc {
        &self.doc
    }

    pub fn into_doc(self) -> RichDoc {
        self.doc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraph(role: Role, text: &str) -> Paragraph {
        Paragraph {
            role,
            runs: vec![Run {
                text: text.into(),
                ..Run::default()
            }],
            ..Paragraph::default()
        }
    }

    fn body(text: &str) -> Block {
        Block::Paragraph(paragraph(Role::Body, text))
    }

    fn title(text: &str) -> Block {
        Block::Paragraph(paragraph(Role::Title, text))
    }

    fn heading(level: u8, text: &str) -> Block {
        Block::Paragraph(paragraph(Role::Heading(level), text))
    }

    /// Una fila; «^» es una celda que sigue a la de arriba.
    fn row(header: bool, cells: &[&str]) -> TableRow {
        TableRow {
            header,
            cells: cells
                .iter()
                .enumerate()
                .map(|(column, &text)| Cell {
                    column,
                    span: 1,
                    continues: text == "^",
                    paragraphs: match text {
                        "^" => Vec::new(),
                        text => vec![paragraph(Role::Body, text)],
                    },
                })
                .collect(),
        }
    }

    fn table(rows: Vec<TableRow>) -> Block {
        Block::Table(Table {
            columns: vec![0.5, 0.5],
            rows,
        })
    }

    /// Lo que se ve al buscar: el texto de cada pieza, con «|» entre celdas.
    fn found(doc: &RichDoc, query: &str) -> Option<Vec<String>> {
        let shown = doc.matching(query)?;
        Some(
            shown
                .into_iter()
                .map(|index| {
                    let unit = doc.unit(index);
                    match &doc.blocks()[unit.block] {
                        Block::Paragraph(paragraph) => paragraph.text(),
                        Block::Table(table) => {
                            let cells: Vec<String> =
                                table.rows[unit.row].cells.iter().map(Cell::text).collect();
                            cells.join("|")
                        }
                    }
                })
                .collect(),
        )
    }

    fn report() -> RichDoc {
        RichDoc::new(vec![
            title("Informe"),
            heading(1, "Equipo"),
            body("Reunión el martes"),
            heading(2, "Turnos"),
            body("Turno de noche"),
            heading(2, "Salas"),
            body("Sala azul"),
            heading(1, "Tareas"),
            body("Revisar el almacén"),
        ])
    }

    #[test]
    fn al_buscar_se_ven_los_parrafos_que_coinciden_con_los_titulos_de_su_seccion() {
        let doc = report();
        assert_eq!(
            found(&doc, "azul").unwrap(),
            ["Informe", "Equipo", "Salas", "Sala azul"]
        );
        assert_eq!(
            found(&doc, "almacen").unwrap(),
            ["Informe", "Tareas", "Revisar el almacén"]
        );
        assert_eq!(
            found(&doc, "turno").unwrap(),
            ["Informe", "Equipo", "Turnos", "Turno de noche"]
        );
        // Dos coincidencias en secciones distintas: cada una con sus títulos, sin repetirlos.
        assert_eq!(
            found(&doc, "al").unwrap(),
            [
                "Informe",
                "Equipo",
                "Salas",
                "Sala azul",
                "Tareas",
                "Revisar el almacén"
            ]
        );
    }

    #[test]
    fn un_titulo_que_coincide_se_ve_con_los_que_tiene_por_encima() {
        let doc = report();
        assert_eq!(
            found(&doc, "salas").unwrap(),
            ["Informe", "Equipo", "Salas"]
        );
        assert_eq!(found(&doc, "informe").unwrap(), ["Informe"]);
    }

    #[test]
    fn sin_titulos_por_encima_se_ve_solo_el_parrafo() {
        let doc = RichDoc::new(vec![body("Ana"), body("Berta"), body("Carlos")]);
        assert_eq!(found(&doc, "berta").unwrap(), ["Berta"]);
    }

    #[test]
    fn un_titulo_de_un_nivel_mayor_no_encabeza_lo_que_viene_tras_uno_menor() {
        let doc = RichDoc::new(vec![
            heading(2, "Antes"),
            body("uno"),
            heading(1, "Después"),
            body("dos"),
        ]);
        assert_eq!(found(&doc, "dos").unwrap(), ["Después", "dos"]);
    }

    fn staff() -> RichDoc {
        RichDoc::new(vec![
            heading(1, "Personal"),
            table(vec![
                row(true, &["Nombre", "Turno"]),
                row(false, &["Ana", "Mañana"]),
                row(false, &["Berta", "Tarde"]),
                row(false, &["Carlos", "Noche"]),
            ]),
            body("Fin"),
        ])
    }

    #[test]
    fn en_una_tabla_se_ven_la_fila_y_la_cabecera() {
        assert_eq!(
            found(&staff(), "berta").unwrap(),
            ["Personal", "Nombre|Turno", "Berta|Tarde"]
        );
        // Solo en la cabecera: la cabecera.
        assert_eq!(
            found(&staff(), "nombre").unwrap(),
            ["Personal", "Nombre|Turno"]
        );
    }

    #[test]
    fn sin_cabecera_marcada_la_cabecera_es_la_primera_fila() {
        let doc = RichDoc::new(vec![table(vec![
            row(false, &["Nombre", "Turno"]),
            row(false, &["Ana", "Mañana"]),
            row(false, &["Berta", "Tarde"]),
        ])]);
        assert_eq!(
            found(&doc, "tarde").unwrap(),
            ["Nombre|Turno", "Berta|Tarde"]
        );
    }

    #[test]
    fn con_celdas_combinadas_en_la_primera_columna_se_ve_el_bloque_entero() {
        let doc = RichDoc::new(vec![table(vec![
            row(true, &["Nombre", "Hora"]),
            row(false, &["Ana", "Entrada"]),
            row(false, &["^", "Salida"]),
            row(false, &["Berta", "Entrada"]),
            row(false, &["^", "Salida"]),
        ])]);
        assert_eq!(
            found(&doc, "ana").unwrap(),
            ["Nombre|Hora", "Ana|Entrada", "|Salida"]
        );
        assert_eq!(
            found(&doc, "salida").unwrap(),
            [
                "Nombre|Hora",
                "Ana|Entrada",
                "|Salida",
                "Berta|Entrada",
                "|Salida"
            ]
        );
    }

    #[test]
    fn se_busca_sin_mayusculas_ni_acentos_y_sin_cruzar_celdas() {
        let doc = staff();
        assert_eq!(
            found(&doc, "MANANA").unwrap(),
            ["Personal", "Nombre|Turno", "Ana|Mañana"]
        );
        assert_eq!(found(&doc, "anaMañana").unwrap(), Vec::<String>::new());
        assert_eq!(found(&doc, "zzz").unwrap(), Vec::<String>::new());
        assert_eq!(found(&doc, "  "), None);
    }

    /// Las líneas de un bloque de código.
    fn code(lines: &[&str]) -> Vec<Block> {
        lines
            .iter()
            .enumerate()
            .map(|(number, &line)| {
                let mut piece = paragraph(Role::Code, line);
                piece.continues = number > 0;
                Block::Paragraph(piece)
            })
            .collect()
    }

    #[test]
    fn en_un_bloque_de_codigo_se_ven_dos_lineas_antes_y_despues() {
        let mut blocks = vec![heading(1, "Guion")];
        blocks.extend(code(&["a", "b", "c", "clave", "d", "e", "f"]));
        blocks.push(body("fin"));
        blocks.extend(code(&["clave", "g"]));
        let doc = RichDoc::new(blocks);
        assert_eq!(
            found(&doc, "clave").unwrap(),
            ["Guion", "b", "c", "clave", "d", "e", "clave", "g"]
        );
    }

    #[test]
    fn el_contexto_del_codigo_no_pasa_de_un_bloque_a_otro() {
        let mut blocks = code(&["uno", "dos"]);
        blocks.extend(code(&["tres", "cuatro"]));
        let doc = RichDoc::new(blocks);
        assert_eq!(found(&doc, "tres").unwrap(), ["tres", "cuatro"]);
    }

    #[test]
    fn la_vineta_no_se_busca() {
        let mut item = paragraph(Role::Body, "Pedir material");
        item.marker = "1.".into();
        item.indent = 1;
        let doc = RichDoc::new(vec![Block::Paragraph(item)]);
        assert_eq!(found(&doc, "1.").unwrap(), Vec::<String>::new());
    }

    #[test]
    fn la_descripcion_dice_que_es_un_word_de_solo_lectura() {
        let file = RichFile::new("informe.docx".into(), 2_100, "Word", report());
        assert_eq!(file.name(), "informe.docx");
        assert_eq!(file.description(), "Word · 2,1 kB · Solo lectura");
    }
}

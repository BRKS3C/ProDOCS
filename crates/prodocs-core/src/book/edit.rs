//! Cambiar las celdas de un libro abierto: lo que queda por guardar y lo que no se ha podido
//! dejar al día.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::{Book, Grid, Sheets};
use crate::document::{Bytes, Document};
use crate::view::Snapshot;
use crate::xlsx::{self, CellRef, EditError};

/// Cuántas celdas se nombran en un aviso: las demás se cuentan.
const NAMED: usize = 3;

/// La celda que se va a cambiar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// El número de su hoja en el libro.
    sheet: usize,
    at: CellRef,
    /// Su nombre, como en Excel: «B3». En un bloque combinado, el de su primera celda.
    pub name: String,
    /// Lo que se ofrece para cambiarla: lo que hay en ella, no como se ve.
    pub text: String,
}

/// Lo que hace falta para cambiar el archivo.
pub(super) struct Source {
    document: Document,
    can_save: bool,
    /// Cuántos cambios lleva y con cuántos se guardó la última vez.
    changes: u64,
    saved: u64,
    /// Lo que hay en el archivo.
    on_disk: Bytes,
    /// Las fórmulas que no se han sabido recalcular en ningún cambio desde que se abrió.
    stale: BTreeSet<(usize, CellRef)>,
    /// Las celdas con una hora guardada como texto dentro de una suma.
    uncounted: BTreeSet<(usize, CellRef)>,
}

impl Book {
    /// El libro con los bytes de los que ha salido: sin ellos solo se puede ver.
    pub fn with_document(mut self, document: Document) -> Book {
        self.source = Some(Source {
            on_disk: document.bytes.clone(),
            document,
            can_save: false,
            changes: 0,
            saved: 0,
            stale: BTreeSet::new(),
            uncounted: BTreeSet::new(),
        });
        self
    }

    /// Se puede escribir en el archivo: las celdas se pueden cambiar.
    pub fn allow_saving(&mut self) {
        if let Some(source) = &mut self.source {
            source.can_save = true;
        }
    }

    pub fn is_editable(&self) -> bool {
        self.source.as_ref().is_some_and(|source| source.can_save)
    }

    pub fn has_changes(&self) -> bool {
        self.source
            .as_ref()
            .is_some_and(|source| source.changes != source.saved)
    }

    /// Lo que hay que escribir para guardar.
    pub fn snapshot(&self) -> Option<Snapshot> {
        self.source.as_ref().map(|source| Snapshot {
            bytes: source.document.bytes.clone(),
            changes: source.changes,
        })
    }

    /// Lo que hay ahora mismo en el archivo.
    pub fn saved_bytes(&self) -> Option<Bytes> {
        self.source.as_ref().map(|source| source.on_disk.clone())
    }

    /// Se ha escrito `snapshot` en el archivo.
    pub fn mark_saved(&mut self, snapshot: &Snapshot) {
        if let Some(source) = &mut self.source {
            source.saved = snapshot.changes;
            source.on_disk = snapshot.bytes.clone();
        }
    }

    /// Qué se puede hacer con el archivo, o qué le falta.
    pub(super) fn state(&self) -> &'static str {
        match &self.source {
            Some(source) if source.can_save => {
                if source.changes != source.saved {
                    "Sin guardar"
                } else if source.saved > 0 {
                    "Guardado"
                } else {
                    "Editable"
                }
            }
            _ => "Solo lectura",
        }
    }

    /// Lo que ocupa el archivo, con los cambios.
    pub(super) fn current_size(&self) -> u64 {
        self.source
            .as_ref()
            .map_or(self.size, |source| source.document.bytes.len() as u64)
    }

    /// La celda de una fila y una columna a la vista, para cambiarla, o por qué no se puede.
    /// `None` si ahí no hay celda.
    pub fn target(
        &self,
        grid: &Grid,
        row: usize,
        column: usize,
    ) -> Option<Result<Target, EditError>> {
        let row = *grid.rows.get(row)? as usize;
        let column = grid.columns.get(column)?.index;
        if self.is_legacy() {
            return Some(Err(EditError::OldFormat));
        }
        if !self.is_editable() {
            return Some(Err(EditError::ReadOnly));
        }
        let cell = CellRef { row, column };
        let (sheet, at, text) = match &self.sheets {
            Sheets::Excel { workbook, .. } => {
                let sheet = &workbook.sheets()[grid.sheet];
                let at = sheet.anchor(cell);
                if let Some(why) = sheet.locked(at.row, at.column) {
                    return Some(Err(why));
                }
                (grid.sheet, at, sheet.input(at.row, at.column))
            }
            Sheets::Table(table) => match table.input(row, column) {
                Ok(text) => (0, cell, text),
                Err(why) => return Some(Err(why)),
            },
        };
        Some(Ok(Target {
            sheet,
            at,
            name: at.to_string(),
            text,
        }))
    }

    /// Escribe `typed` en la celda. Dice si ha cambiado algo; si no se puede, todo sigue como
    /// estaba.
    pub fn change(&mut self, target: &Target, typed: &str) -> Result<bool, EditError> {
        let Some(source) = self.source.as_mut().filter(|source| source.can_save) else {
            return Err(EditError::ReadOnly);
        };
        match &mut self.sheets {
            Sheets::Excel { workbook, .. } => {
                let bytes = &source.document.bytes;
                let Some(change) = workbook.change(bytes, target.sheet, target.at, typed)? else {
                    return Ok(false);
                };
                // Se lee lo que se va a guardar: así se ve lo que habrá en el archivo.
                *workbook = xlsx::read(&change.bytes)?;
                source.document.bytes = Bytes::InMemory(Arc::new(change.bytes));
                source.stale.extend(change.stale);
                if change.uncounted {
                    source.uncounted.insert((target.sheet, target.at));
                } else {
                    source.uncounted.remove(&(target.sheet, target.at));
                }
            }
            Sheets::Table(table) => {
                let Some(patch) = table.patch(target.at.row, target.at.column, typed)? else {
                    return Ok(false);
                };
                source
                    .document
                    .replace(patch.range.clone(), &patch.bytes)
                    .map_err(|error| EditError::Io(error.kind()))?;
                table.patched(source.document.bytes.clone(), &patch);
            }
        }
        source.changes += 1;
        Ok(true)
    }

    /// Lo que no está al día desde que se abrió el archivo, para avisar.
    pub fn warning(&self) -> Option<String> {
        let source = self.source.as_ref()?;
        let mut lines = Vec::new();
        match source.uncounted.len() {
            0 => {}
            1 => lines.push(format!(
                "La suma no cuenta la hora de {}: se ha guardado como texto.",
                self.names(&source.uncounted)
            )),
            _ => lines.push(format!(
                "Las sumas no cuentan las horas de {}: se han guardado como texto.",
                self.names(&source.uncounted)
            )),
        }
        match source.stale.len() {
            0 => {}
            1 => lines.push(format!(
                "No se ha podido recalcular {}: puede estar atrasado.",
                self.names(&source.stale)
            )),
            several => lines.push(format!(
                "No se han podido recalcular {several} fórmulas ({}): pueden estar atrasadas.",
                self.names(&source.stale)
            )),
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// Las primeras celdas por su nombre, con el de su hoja si hay varias, y cuántas más hay.
    fn names(&self, cells: &BTreeSet<(usize, CellRef)>) -> String {
        let Sheets::Excel { workbook, .. } = &self.sheets else {
            return String::new(); // en una tabla no hay fórmulas
        };
        let sheets = workbook.sheets();
        let mut names: Vec<String> = cells
            .iter()
            .take(NAMED)
            .map(|&(sheet, at)| match sheets.len() {
                1 => at.to_string(),
                _ => format!("{}!{at}", sheets[sheet].name()),
            })
            .collect();
        match cells.len() - names.len() {
            0 => {}
            rest => names.push(format!("{rest} más")),
        }
        match names.pop() {
            Some(last) if !names.is_empty() => format!("{} y {last}", names.join(", ")),
            last => last.unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xlsx::testing::book_of;

    /// Un libro abierto con esas hojas, en el que se puede escribir.
    fn writable(sheets: &[(&str, &str, &str)]) -> (Book, Vec<u8>) {
        let bytes = book_of(sheets);
        let mut book = opened(&bytes);
        book.allow_saving();
        (book, bytes)
    }

    fn opened(bytes: &[u8]) -> Book {
        let document =
            Document::read("libro.xlsx".into(), bytes, &std::env::temp_dir()).expect("se lee");
        let workbook = xlsx::read(bytes).expect("es un libro");
        Book::new("libro.xlsx".into(), bytes.len() as u64, workbook).with_document(document)
    }

    fn row(cells: &str) -> String {
        format!("<sheetData><row r=\"1\">{cells}</row></sheetData>")
    }

    fn target(book: &Book, row: usize, column: usize) -> Target {
        book.target(&book.grid(0), row, column)
            .expect("hay celda")
            .expect("se puede cambiar")
    }

    #[test]
    fn sin_permiso_no_se_cambia_nada() {
        let bytes = book_of(&[("Uno", "", &row(r#"<c r="A1"><v>1</v></c>"#))]);
        let mut book = opened(&bytes);
        assert!(!book.is_editable());
        assert!(book.description().ends_with("Solo lectura"));
        let grid = book.grid(0);
        assert_eq!(book.target(&grid, 0, 0), Some(Err(EditError::ReadOnly)));
        assert_eq!(book.target(&grid, 5, 0), None);
        assert!(book.snapshot().is_some_and(|s| *s.bytes == bytes[..]));
        assert!(!book.has_changes());
        book.allow_saving();
        assert!(book.description().ends_with("Editable"));
    }

    #[test]
    fn un_cambio_deja_por_guardar_lo_que_da_la_logica() {
        let (mut book, bytes) = writable(&[("Uno", "", &row(r#"<c r="A1"><v>1</v></c>"#))]);
        let at = target(&book, 0, 0);
        assert_eq!((at.name.as_str(), at.text.as_str()), ("A1", "1"));
        assert_eq!(book.change(&at, "1"), Ok(false));
        assert!(!book.has_changes());

        assert_eq!(book.change(&at, "2"), Ok(true));
        assert!(book.has_changes() && book.description().ends_with("Sin guardar"));
        assert_eq!(book.cell(&book.grid(0), 0, 0).text, "2");
        let wanted = xlsx::read(&bytes)
            .expect("se lee")
            .edit(&bytes, 0, CellRef { row: 0, column: 0 }, "2")
            .expect("se puede")
            .expect("cambia");
        let snapshot = book.snapshot().expect("se puede guardar");
        assert_eq!(*snapshot.bytes, wanted[..]);
        assert_eq!(*book.saved_bytes().expect("lo del archivo"), bytes[..]);

        book.mark_saved(&snapshot);
        assert!(!book.has_changes() && book.description().ends_with("Guardado"));
        assert_eq!(*book.saved_bytes().expect("lo del archivo"), wanted[..]);
    }

    #[test]
    fn un_bloque_combinado_se_cambia_por_su_primera_celda() {
        let body = concat!(
            r#"<sheetData><row r="2"><c r="B2" t="str"><v>nombre</v></c></row></sheetData>"#,
            r#"<mergeCells><mergeCell ref="B2:C4"/></mergeCells>"#,
        );
        let (book, _) = writable(&[("Uno", "", body)]);
        let inside = target(&book, 3, 2);
        assert_eq!(
            (inside.name.as_str(), inside.text.as_str()),
            ("B2", "nombre")
        );
    }

    #[test]
    fn una_formula_dice_por_que_no_se_cambia() {
        let (book, _) = writable(&[("Uno", "", &row(r#"<c r="A1"><f>1+1</f><v>2</v></c>"#))]);
        assert_eq!(
            book.target(&book.grid(0), 0, 0),
            Some(Err(EditError::Formula))
        );
    }

    #[test]
    fn las_formulas_sin_recalcular_se_acumulan_hasta_volver_a_abrir() {
        let cells = concat!(
            r#"<c r="A1"><v>2</v></c><c r="B1"><f>A1^2</f><v>4</v></c>"#,
            r#"<c r="C1"><v>3</v></c><c r="D1"><f>C1^2</f><v>9</v></c>"#,
        );
        let (mut book, bytes) = writable(&[("Uno", "", &row(cells))]);
        assert_eq!(book.warning(), None);
        let a1 = target(&book, 0, 0);
        book.change(&a1, "5").expect("se puede");
        assert_eq!(
            book.warning().as_deref(),
            Some("No se ha podido recalcular B1: puede estar atrasado.")
        );
        let c1 = target(&book, 0, 2);
        book.change(&c1, "7").expect("se puede");
        assert_eq!(
            book.warning().as_deref(),
            Some("No se han podido recalcular 2 fórmulas (B1 y D1): pueden estar atrasadas.")
        );
        // Al volver a abrirlo no queda nada.
        assert_eq!(opened(&bytes).warning(), None);
    }

    #[test]
    fn los_avisos_nombran_la_hoja_si_hay_varias_y_cuentan_las_que_no_caben() {
        let cells = concat!(
            r#"<c r="A1"><v>2</v></c><c r="B1"><f>A1^2</f><v>4</v></c>"#,
            r#"<c r="C1"><f>A1^3</f><v>8</v></c><c r="D1"><f>A1^4</f><v>16</v></c>"#,
            r#"<c r="E1"><f>A1^5</f><v>32</v></c>"#,
        );
        let (mut book, _) = writable(&[("Uno", "", &row(cells)), ("Dos", "", "")]);
        let a1 = target(&book, 0, 0);
        book.change(&a1, "3").expect("se puede");
        assert_eq!(
            book.warning().as_deref(),
            Some(
                "No se han podido recalcular 4 fórmulas (Uno!B1, Uno!C1, Uno!D1 y 1 más): \
                 pueden estar atrasadas."
            )
        );
    }

    #[test]
    fn una_hora_como_texto_dentro_de_una_suma_se_avisa_hasta_arreglarla() {
        let cells = r#"<c r="A1"><v>1</v></c><c r="B1"><f>SUM(A1)</f><v>1</v></c>"#;
        let (mut book, _) = writable(&[("Uno", "", &row(cells))]);
        let a1 = target(&book, 0, 0);
        book.change(&a1, "8:00").expect("se puede");
        assert_eq!(
            book.warning().as_deref(),
            Some("La suma no cuenta la hora de A1: se ha guardado como texto.")
        );
        let a1 = target(&book, 0, 0);
        book.change(&a1, "4").expect("se puede");
        assert_eq!(book.warning(), None);
    }

    #[test]
    fn la_columna_de_un_punto_de_la_rejilla() {
        let body = concat!(
            r#"<cols><col min="2" max="2" width="36"/></cols>"#,
            r#"<sheetData><row r="1"><c r="C1"><v>1</v></c></row></sheetData>"#,
        );
        let (book, _) = writable(&[("Uno", "", body)]);
        let grid = book.grid(0);
        for (x, column) in [
            (0.0, Some(0)),
            (63.9, Some(0)),
            (64.0, Some(1)),
            (315.0, Some(1)),
        ] {
            assert_eq!(grid.column_at(x), column, "{x}");
        }
        assert_eq!(grid.column_at(316.0), Some(2));
        assert_eq!(grid.column_at(380.0), None);
        assert_eq!(grid.column_at(-1.0), None);
    }
}

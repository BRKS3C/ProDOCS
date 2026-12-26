//! Cambiar una celda de un libro: se obtienen los bytes del archivo nuevo, en el que solo cambia
//! lo imprescindible (`CLAUDE.md`, «Fidelidad al guardar»).

use std::collections::HashMap;
use std::fmt;
use std::io;

use super::input::{self, NewValue};
use super::read::Package;
use super::{CellRef, Error, Sheet, Value, Workbook, calc, write};
use crate::detect::Encoding;

/// Lo más que cabe en una celda de Excel, contado como lo cuenta él (en UTF-16).
const MAX_CELL_TEXT: usize = 32_767;

/// Por qué no se puede cambiar una celda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    Formula,
    /// Parte del resultado de una fórmula de matriz o de una tabla de datos.
    ArrayFormula,
    /// El encabezado o los totales de una tabla de Excel.
    Table,
    TooLong,
    /// Quien ha entregado el archivo no deja escribir en él.
    ReadOnly,
    /// Es un `.xls`: no se sabe escribir.
    OldFormat,
    /// El libro no se puede reescribir.
    Book(Error),
    /// La codificación de un CSV no tiene esa letra.
    Letter {
        letter: char,
        encoding: Encoding,
    },
    /// Una celda de un CSV que no cabe en el editor.
    LongCell,
    /// El archivo acaba a media letra en la fila de la celda.
    CutShort,
    /// No se ha podido preparar el archivo cambiado.
    Io(io::ErrorKind),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::Formula => f.write_str(
                "La celda tiene una fórmula: lo que se ve es su resultado y no se puede cambiar.",
            ),
            EditError::ArrayFormula => f.write_str(
                "La celda es parte del resultado de una fórmula que ocupa varias: no se puede \
                 cambiar.",
            ),
            EditError::Table => f.write_str(
                "Es un encabezado o un total de una tabla de Excel: cambiarlo dañaría el libro.",
            ),
            EditError::TooLong => {
                f.write_str("En una celda de Excel caben 32.767 caracteres como mucho.")
            }
            EditError::ReadOnly => f.write_str(
                "Este archivo no se puede cambiar: quien lo entrega no deja escribir en él.",
            ),
            EditError::OldFormat => f.write_str("Es un Excel antiguo (.xls): solo se puede ver."),
            EditError::Book(error) => error.fmt(f),
            &EditError::Letter { letter, encoding } => {
                crate::edit::EditError::CannotWrite { letter, encoding }.fmt(f)
            }
            EditError::LongCell => {
                f.write_str("Una celda de más de 32.767 caracteres no se puede cambiar aquí.")
            }
            EditError::CutShort => f.write_str(
                "El archivo está cortado a media letra en esa fila: no se puede cambiar.",
            ),
            &EditError::Io(kind) => crate::edit::EditError::Io(kind.into()).fmt(f),
        }
    }
}

impl std::error::Error for EditError {}

impl From<Error> for EditError {
    fn from(error: Error) -> EditError {
        EditError::Book(error)
    }
}

/// El resultado de cambiar una celda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// El archivo nuevo.
    pub bytes: Vec<u8>,
    /// Las fórmulas que pueden depender de la celda y no se han sabido recalcular: conservan el
    /// resultado que tenían guardado, que puede estar atrasado. Cada una con el número de su hoja
    /// en [`Workbook::sheets`], en orden.
    pub stale: Vec<(usize, CellRef)>,
    /// Lo escrito es una hora que se ha guardado como texto y entra en una suma, que no la
    /// cuenta.
    pub uncounted: bool,
}

/// Si escribir `new` donde hay `old` no cambiaría nada.
fn same(old: Value<'_>, new: NewValue<'_>) -> bool {
    match (old, new) {
        (Value::Empty, NewValue::Empty) => true,
        // La misma hora escrita con más o menos cifras.
        (Value::Number(old), NewValue::Number(new)) => (old - new).abs() <= old.abs() * 1e-12,
        (Value::Text(old), NewValue::Text(new)) => old == new,
        (Value::Bool(old), NewValue::Bool(new)) => old == new,
        _ => false,
    }
}

impl Workbook {
    /// El archivo con lo tecleado en la celda `at` de la hoja `sheet` (su número en
    /// [`Workbook::sheets`]), o `None` si no cambia nada. `original` son los bytes de los que
    /// salió este libro. En un bloque combinado se escribe en su primera celda.
    ///
    /// Lo tecleado se entiende según el formato de la celda; ver `PLANS.md`, «Editar celdas de
    /// Excel». Las fórmulas que dependen de la celda quedan con su resultado al día si se saben
    /// calcular (ver [`Workbook::change`]) y, además, Excel lo recalcula todo al abrir.
    pub fn edit(
        &self,
        original: &[u8],
        sheet: usize,
        at: CellRef,
        typed: &str,
    ) -> Result<Option<Vec<u8>>, EditError> {
        let change = self.change(original, sheet, at, typed)?;
        Ok(change.map(|change| change.bytes))
    }

    /// Como [`Workbook::edit`], y además dice qué no se ha podido dejar al día.
    pub fn change(
        &self,
        original: &[u8],
        sheet: usize,
        at: CellRef,
        typed: &str,
    ) -> Result<Option<Change>, EditError> {
        let number = sheet;
        let sheet = &self.sheets[number];
        let at = sheet.anchor(at);
        if let Some(why) = sheet.locked(at.row, at.column) {
            return Err(why);
        }
        if typed == sheet.input(at.row, at.column) {
            return Ok(None);
        }
        let cell = sheet.cell(at.row, at.column);
        let style = sheet.style_at(at.row, at.column);
        let value = input::understand(
            typed,
            &input::Target {
                entry: sheet.styles.get(style).format.entry(),
                current: cell.value,
                times_as_text: sheet.keeps_times_as_text(),
                date_1904: self.date_1904,
            },
        );
        if same(cell.value, value) {
            return Ok(None);
        }
        if let NewValue::Text(text) = value
            && text.encode_utf16().count() > MAX_CELL_TEXT
        {
            return Err(EditError::TooLong);
        }

        let recalculation = calc::recalculate(self, number, at, value);
        let mut package = Package::open(original)?;
        let mut changes = Vec::new();
        for (other, part) in self.sheets.iter().map(Sheet::part).enumerate() {
            let results: HashMap<CellRef, &calc::Outcome> = recalculation
                .values
                .iter()
                .filter(|&&(of, ..)| of == other)
                .map(|(_, cell, result)| (*cell, result))
                .collect();
            if other != number && results.is_empty() {
                continue;
            }
            let (index, encoding, mut xml) = package.text(part)?;
            if other == number {
                xml = write::sheet_with(&xml, part, at, style, value)?;
            }
            if !results.is_empty() {
                xml = write::results(&xml, part, &results)?;
            }
            changes.push((index, encoding.encode(&xml)));
        }
        // Si hay fórmulas, en cualquier hoja, pueden depender de la celda.
        if self.sheets.iter().any(Sheet::has_formulas) {
            let (index, encoding, xml) = package.text(&self.part)?;
            if let Some(xml) = write::recalculated(&xml, &self.part)? {
                changes.push((index, encoding.encode(&xml)));
            }
        }
        Ok(Some(Change {
            bytes: write::package(original, &changes)?,
            stale: recalculation.stale,
            uncounted: recalculation.uncounted,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xlsx::testing::{book_of, zip_of};
    use crate::xlsx::{self, Formula};

    fn at(name: &str) -> CellRef {
        CellRef::parse(name).expect("una referencia")
    }

    fn edit(bytes: &[u8], cell: &str, typed: &str) -> Result<Option<Vec<u8>>, EditError> {
        xlsx::read(bytes)
            .expect("se lee")
            .edit(bytes, 0, at(cell), typed)
    }

    #[track_caller]
    fn edited(bytes: &[u8], cell: &str, typed: &str) -> Vec<u8> {
        edit(bytes, cell, typed).expect("se puede").expect("cambia")
    }

    fn part(bytes: &[u8], name: &str) -> Vec<u8> {
        let mut package = Package::open(bytes).expect("un ZIP");
        package.bytes(name).expect("se lee").expect("está").1
    }

    fn part_text(bytes: &[u8], name: &str) -> String {
        String::from_utf8(part(bytes, name)).expect("UTF-8")
    }

    /// Un libro de una hoja con `body` dentro de `<worksheet>`.
    fn book(body: &str) -> Vec<u8> {
        book_of(&[("Uno", "", body)])
    }

    /// El XML de la hoja tras escribir en una celda.
    #[track_caller]
    fn sheet_after(body: &str, cell: &str, typed: &str) -> String {
        let bytes = edited(&book(body), cell, typed);
        let xml = part_text(&bytes, "xl/hoja0.xml");
        xml.strip_prefix("<worksheet>")
            .and_then(|xml| xml.strip_suffix("</worksheet>"))
            .expect("la hoja")
            .to_owned()
    }

    #[test]
    fn la_celda_conserva_sus_atributos_y_sus_extensiones() {
        let body = concat!(
            r#"<sheetData><row r="1">"#,
            r#"<c r="A1" s="3" t="s" vm="1" ph='"' ><v>0</v><extLst><ext uri="u"/></extLst></c>"#,
            "</row></sheetData>",
        );
        let parts = [
            (
                "xl/workbook.xml",
                r#"<workbook xmlns:r="r"><sheets><sheet name="Uno" r:id="a"/></sheets></workbook>"#
                    .to_owned(),
            ),
            (
                "xl/_rels/workbook.xml.rels",
                concat!(
                    r#"<Relationships><Relationship Id="a" Type="x/worksheet" Target="h.xml"/>"#,
                    r#"<Relationship Id="b" Type="x/sharedStrings" Target="s.xml"/>"#,
                    "</Relationships>",
                )
                .to_owned(),
            ),
            ("xl/h.xml", format!("<worksheet>{body}</worksheet>")),
            ("xl/s.xml", "<sst><si><t>antes</t></si></sst>".to_owned()),
        ];
        let bytes = edited(&zip_of(&parts), "A1", "5");
        assert_eq!(
            part_text(&bytes, "xl/h.xml"),
            concat!(
                r#"<worksheet><sheetData><row r="1">"#,
                r#"<c r="A1" s="3" ph="&quot;"><v>5</v><extLst><ext uri="u"/></extLst></c>"#,
                "</row></sheetData></worksheet>",
            )
        );
    }

    #[test]
    fn celdas_filas_y_hojas_que_no_estaban() {
        for (body, cell, expected) in [
            (
                "<sheetData/>",
                "B2",
                r#"<sheetData><row r="2"><c r="B2"><v>1</v></c></row></sheetData>"#,
            ),
            (
                r#"<sheetData><row r="2"/></sheetData>"#,
                "B2",
                r#"<sheetData><row r="2"><c r="B2"><v>1</v></c></row></sheetData>"#,
            ),
            (
                concat!(
                    r#"<dimension ref="B1:B3"/><sheetData><row r="1" spans="2:2">"#,
                    r#"<c r="B1"/></row><row r="3"><c r="B3"/></row></sheetData>"#,
                ),
                "A1",
                concat!(
                    r#"<dimension ref="A1:B3"/><sheetData><row r="1" spans="1:2">"#,
                    r#"<c r="A1"><v>1</v></c><c r="B1"/></row><row r="3"><c r="B3"/></row>"#,
                    "</sheetData>",
                ),
            ),
            (
                r#"<sheetData><row r="1"/><row r="3"/></sheetData>"#,
                "C2",
                r#"<sheetData><row r="1"/><row r="2"><c r="C2"><v>1</v></c></row><row r="3"/></sheetData>"#,
            ),
            // Celdas y filas sin `r`: cada una sigue a la anterior.
            (
                "<sheetData><row><c/><c><v>2</v></c></row></sheetData>",
                "B1",
                "<sheetData><row><c/><c><v>1</v></c></row></sheetData>",
            ),
            (
                "<sheetData><row><c/></row></sheetData>",
                "C1",
                r#"<sheetData><row><c/><c r="C1"><v>1</v></c></row></sheetData>"#,
            ),
        ] {
            assert_eq!(sheet_after(body, cell, "1"), expected, "{body}");
        }
    }

    #[test]
    fn con_prefijos_de_espacio_de_nombres() {
        let bytes = zip_of(&[
            (
                "xl/workbook.xml",
                r#"<x:workbook xmlns:x="m" xmlns:r="r"><x:sheets><x:sheet name="U" r:id="a"/></x:sheets></x:workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="a" Type="x/worksheet" Target="h.xml"/></Relationships>"#,
            ),
            (
                "xl/h.xml",
                r#"<x:worksheet xmlns:x="m"><x:sheetData><x:row r="1"><x:c r="A1"><x:v>1</x:v></x:c><x:c r="B1"><x:f>A1</x:f><x:v>1</x:v></x:c></x:row></x:sheetData></x:worksheet>"#,
            ),
        ]);
        let changed = edited(&edited(&bytes, "A1", "hola"), "A2", "2");
        assert_eq!(
            part_text(&changed, "xl/h.xml"),
            concat!(
                r#"<x:worksheet xmlns:x="m"><x:sheetData><x:row r="1">"#,
                r#"<x:c r="A1" t="inlineStr"><x:is><x:t xml:space="preserve">hola</x:t></x:is></x:c>"#,
                r#"<x:c r="B1"><x:f>A1</x:f><x:v>1</x:v></x:c></x:row>"#,
                r#"<x:row r="2"><x:c r="A2"><x:v>2</x:v></x:c></x:row></x:sheetData></x:worksheet>"#,
            )
        );
        assert!(
            part_text(&changed, "xl/workbook.xml")
                .ends_with(r#"</x:sheets><x:calcPr fullCalcOnLoad="1"/></x:workbook>"#)
        );
        let read = xlsx::read(&changed).expect("se lee");
        assert_eq!(read.sheets()[0].cell(0, 0).value, Value::Text("hola"));
        assert_eq!(
            read.sheets()[0].cell(0, 1).formula,
            Some(Formula::Own("A1"))
        );
    }

    #[test]
    fn el_calcpr_que_ya_habia_conserva_lo_demas() {
        for (before, after) in [
            (
                r#"<sheets/><calcPr calcId="191029"/><extLst/>"#,
                r#"<sheets/><calcPr calcId="191029" fullCalcOnLoad="1"/><extLst/>"#,
            ),
            (
                r#"<calcPr fullCalcOnLoad="0" calcId="1"></calcPr>"#,
                r#"<calcPr fullCalcOnLoad="1" calcId="1"></calcPr>"#,
            ),
            (
                "<sheets/><definedNames/><oleSize/>",
                r#"<sheets/><definedNames/><calcPr fullCalcOnLoad="1"/><oleSize/>"#,
            ),
        ] {
            let xml = format!("<workbook>{before}</workbook>");
            assert_eq!(
                write::recalculated(&xml, "libro").expect("se entiende"),
                Some(format!("<workbook>{after}</workbook>"))
            );
        }
        let done = r#"<workbook><calcPr fullCalcOnLoad="true"/></workbook>"#;
        assert_eq!(write::recalculated(done, "libro"), Ok(None));
    }

    #[test]
    fn cualquier_texto_se_vuelve_a_leer_igual() {
        for text in [
            "  con espacios  ",
            "dos\nlíneas\tcon tabulador",
            "de Windows\r\nasí",
            "<a href=\"x\">&amp;</a> ]]>",
            "_x000D_ y _x000D_x000A_ y _x005F_",
            "control \u{1}\u{1F} y \u{FFFF}",
            "🎵 日本",
        ] {
            let bytes = edited(&book("<sheetData/>"), "A1", text);
            let read = xlsx::read(&bytes).expect("se lee");
            assert_eq!(
                read.sheets()[0].cell(0, 0).value,
                Value::Text(text),
                "{text:?}"
            );
        }
    }

    #[test]
    fn no_cabe_mas_texto_que_en_excel() {
        let empty = book("<sheetData/>");
        assert!(edit(&empty, "A1", &"a".repeat(MAX_CELL_TEXT)).is_ok());
        for text in ["a".repeat(MAX_CELL_TEXT + 1), "🎵".repeat(16_384)] {
            assert_eq!(edit(&empty, "A1", &text), Err(EditError::TooLong));
        }
    }

    #[test]
    fn lo_que_ocupa_una_formula_de_matriz_no_se_cambia() {
        let body = concat!(
            r#"<sheetData><row r="1"><c r="A1"><f t="array" ref="A1:A2">B1:B2</f><v>1</v></c></row>"#,
            r#"<row r="2"><c r="A2"><v>2</v></c></row>"#,
            r#"<row r="3"><c r="A3"><f t="dataTable" ref="A3:B3" r1="C1"/><v>3</v></c>"#,
            r#"<c r="B3"><v>3</v></c></row></sheetData>"#,
        );
        let bytes = book(body);
        assert_eq!(edit(&bytes, "A1", "5"), Err(EditError::Formula));
        assert_eq!(edit(&bytes, "A2", "5"), Err(EditError::ArrayFormula));
        assert_eq!(edit(&bytes, "B3", "5"), Err(EditError::ArrayFormula));
        assert_eq!(edit(&bytes, "A3", "5"), Err(EditError::ArrayFormula));
        assert!(edit(&bytes, "B2", "5").is_ok());
    }

    #[test]
    fn los_encabezados_y_totales_de_una_tabla_no_se_cambian() {
        let table = r#"<table ref="A1:B4" totalsRowCount="1"/>"#;
        let links = concat!(
            r#"<Relationships><Relationship Id="t" "#,
            r#"Type="x/table" Target="tables/table1.xml"/></Relationships>"#,
        );
        let mut parts = vec![
            (
                "xl/workbook.xml",
                r#"<workbook xmlns:r="r"><sheets><sheet name="U" r:id="a"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="a" Type="x/worksheet" Target="h.xml"/></Relationships>"#,
            ),
            ("xl/h.xml", "<worksheet><sheetData/></worksheet>"),
            ("xl/_rels/h.xml.rels", links),
            ("xl/tables/table1.xml", table),
        ];
        let bytes = zip_of(&parts);
        for cell in ["A1", "B1", "A4", "B4"] {
            assert_eq!(edit(&bytes, cell, "x"), Err(EditError::Table), "{cell}");
        }
        for cell in ["A2", "B3", "C1", "A5"] {
            assert!(edit(&bytes, cell, "x").is_ok(), "{cell}");
        }
        // Una tabla sin encabezado ni totales no cierra nada.
        parts[4] = (
            "xl/tables/table1.xml",
            r#"<table ref="A1:B4" headerRowCount="0"/>"#,
        );
        assert!(edit(&zip_of(&parts), "A1", "x").is_ok());
    }

    #[test]
    fn una_hoja_en_utf16_o_con_marca_se_guarda_igual() {
        let sheet = r#"<worksheet><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData></worksheet>"#;
        let changed = sheet.replace("<v>1</v>", "<v>2</v>");
        let utf16 = |text: &str, order: fn(u16) -> [u8; 2]| {
            std::iter::once(0xFEFF)
                .chain(text.encode_utf16())
                .flat_map(order)
                .collect::<Vec<u8>>()
        };
        let marked = |text: &str| [b"\xEF\xBB\xBF", text.as_bytes()].concat();
        for (before, after) in [
            (
                utf16(sheet, u16::to_le_bytes),
                utf16(&changed, u16::to_le_bytes),
            ),
            (
                utf16(sheet, u16::to_be_bytes),
                utf16(&changed, u16::to_be_bytes),
            ),
            (marked(sheet), marked(&changed)),
        ] {
            let parts = [
                (
                    "xl/workbook.xml",
                    br#"<workbook xmlns:r="r"><sheets><sheet name="U" r:id="a"/></sheets></workbook>"#.to_vec(),
                ),
                (
                    "xl/_rels/workbook.xml.rels",
                    br#"<Relationships><Relationship Id="a" Type="x/worksheet" Target="h.xml"/></Relationships>"#.to_vec(),
                ),
                ("xl/h.xml", before),
            ];
            let bytes = edited(&zip_of(&parts), "A1", "2");
            assert_eq!(part(&bytes, "xl/h.xml"), after);
        }
    }

    #[test]
    fn en_la_cuenta_de_1904_la_fecha_se_guarda_con_su_numero() {
        let bytes = zip_of(&[
            (
                "xl/workbook.xml",
                r#"<workbook xmlns:r="r"><workbookPr date1904="1"/><sheets><sheet name="U" r:id="a"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                concat!(
                    r#"<Relationships><Relationship Id="a" Type="x/worksheet" Target="h.xml"/>"#,
                    r#"<Relationship Id="s" Type="x/styles" Target="st.xml"/></Relationships>"#,
                ),
            ),
            ("xl/h.xml", "<worksheet><sheetData/></worksheet>"),
            (
                "xl/st.xml",
                r#"<styleSheet><cellXfs><xf numFmtId="14"/></cellXfs></styleSheet>"#,
            ),
        ]);
        let bytes = edited(&bytes, "A1", "2/1/1904");
        let read = xlsx::read(&bytes).expect("se lee");
        assert_eq!(read.sheets()[0].cell(0, 0).value, Value::Number(1.0));
        assert_eq!(read.sheets()[0].text(0, 0), "02/01/1904");
    }
}

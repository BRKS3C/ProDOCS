//! Documentos de Word (DOCX): sus títulos, párrafos, listas y tablas, tal como se leen.
//!
//! Es solo de lectura: no se conserva de dónde sale cada cosa ni se escribe nada. No se leen
//! las imágenes (se dice dónde hay una), los encabezados y pies de página, las notas ni el
//! diseño de la página.

mod numbering;
mod reader;
mod styles;

use std::fmt;

use crate::rich::RichDoc;
use crate::xlsx;
use crate::xlsx::read::{Package, relations, relations_part};

/// Por qué no se puede leer un documento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No es un ZIP, o está cortado.
    NotZip,
    /// Un ZIP sin un documento de Word dentro.
    NotDocument,
    /// Una parte del documento falta o no se entiende.
    Damaged(String),
    /// Una parte descomprimida no cabe.
    TooLarge,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotZip => f.write_str("El documento está incompleto: no se puede abrir."),
            Error::NotDocument => f.write_str("No lleva dentro un documento de Word."),
            Error::Damaged(part) => {
                write!(f, "El documento está dañado: no se puede leer «{part}».")
            }
            Error::TooLarge => f.write_str("El documento es demasiado grande para abrirlo."),
        }
    }
}

/// El paquete de un documento es como el de un libro, y falla por lo mismo.
impl From<xlsx::Error> for Error {
    fn from(error: xlsx::Error) -> Error {
        match error {
            xlsx::Error::NotZip => Error::NotZip,
            xlsx::Error::Damaged(part) => Error::Damaged(part),
            xlsx::Error::TooLarge => Error::TooLarge,
            xlsx::Error::OldOrProtected | xlsx::Error::NotWorkbook | xlsx::Error::Binary => {
                Error::NotDocument
            }
        }
    }
}

/// Lee un documento. `bytes` no se modifica.
pub fn read(bytes: &[u8]) -> Result<RichDoc, Error> {
    let mut package = Package::open(bytes)?;
    // El paquete dice dónde está el documento; casi siempre, en `word/document.xml`.
    let main = match package.part("_rels/.rels")? {
        Some(xml) => relations(&xml, "_rels/.rels", "")?
            .into_iter()
            .find(|relation| relation.kind.ends_with("/officeDocument"))
            .map(|relation| relation.target),
        None => None,
    };
    let main = main.unwrap_or_else(|| "word/document.xml".to_owned());
    // Un libro binario no es un documento dañado.
    if !main.ends_with(".xml") {
        return Err(Error::NotDocument);
    }
    let Some(text) = package.part(&main)? else {
        return Err(Error::NotDocument);
    };

    // Sin los estilos o la numeración, o con ellos dañados, se lee igual, sin lo que ponen.
    let links_part = relations_part(&main);
    let links = package
        .part(&links_part)
        .ok()
        .flatten()
        .and_then(|xml| relations(&xml, &links_part, &main).ok())
        .unwrap_or_default();
    let styles = package
        .optional(&links, "/styles", styles::read)
        .unwrap_or_default();
    let numbering = package
        .optional(&links, "/numbering", numbering::read)
        .unwrap_or_default();

    let blocks = reader::read(&text, &main, &styles, &numbering)?;
    Ok(RichDoc::new(blocks))
}

#[cfg(test)]
pub(crate) mod testing {
    use crate::xlsx::testing::zip_of;

    const RELATIONSHIPS: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

    pub(crate) fn document(body: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n\
             <w:document xmlns:w=\"w\" xmlns:r=\"r\" xmlns:mc=\"mc\" xmlns:m=\"m\" xmlns:v=\"v\" \
             xmlns:a=\"a\" xmlns:wp=\"wp\" xmlns:wps=\"wps\" xmlns:pic=\"pic\"><w:body>{body}\
             <w:sectPr/></w:body></w:document>"
        )
    }

    /// Un documento con ese cuerpo, esos estilos y esa numeración.
    pub(crate) fn docx_with(body: &str, styles: &str, numbering: &str) -> Vec<u8> {
        let root = format!(
            "<Relationships><Relationship Id=\"r1\" Type=\"{RELATIONSHIPS}/officeDocument\" \
             Target=\"word/document.xml\"/></Relationships>"
        );
        let links = format!(
            "<Relationships>\
             <Relationship Id=\"r1\" Type=\"{RELATIONSHIPS}/styles\" Target=\"styles.xml\"/>\
             <Relationship Id=\"r2\" Type=\"{RELATIONSHIPS}/numbering\" Target=\"numbering.xml\"/>\
             </Relationships>"
        );
        zip_of(&[
            ("_rels/.rels", root),
            ("word/_rels/document.xml.rels", links),
            ("word/document.xml", document(body)),
            (
                "word/styles.xml",
                format!("<w:styles xmlns:w=\"w\">{styles}</w:styles>"),
            ),
            (
                "word/numbering.xml",
                format!("<w:numbering xmlns:w=\"w\">{numbering}</w:numbering>"),
            ),
        ])
    }

    pub(crate) fn docx(body: &str) -> Vec<u8> {
        docx_with(body, "", "")
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{docx, docx_with};
    use super::*;
    use crate::rich::{Align, Block, Paragraph, Role, Table};
    use crate::xlsx::testing::{book_of, zip_of};

    /// Un párrafo con esas propiedades y esos trozos.
    fn p(properties: &str, runs: &str) -> String {
        format!("<w:p><w:pPr>{properties}</w:pPr>{runs}</w:p>")
    }

    fn r(properties: &str, text: &str) -> String {
        format!("<w:r><w:rPr>{properties}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
    }

    fn style(kind: &str, id: &str, name: &str, inside: &str) -> String {
        format!(
            "<w:style w:type=\"{kind}\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>{inside}\
             </w:style>"
        )
    }

    fn paragraphs_of(bytes: &[u8]) -> Vec<Paragraph> {
        read(bytes)
            .expect("se lee")
            .blocks()
            .iter()
            .filter_map(|block| match block {
                Block::Paragraph(paragraph) => Some(paragraph.clone()),
                Block::Table(_) => None,
            })
            .collect()
    }

    fn texts(bytes: &[u8]) -> Vec<String> {
        paragraphs_of(bytes).iter().map(Paragraph::text).collect()
    }

    /// Los trozos de un párrafo: texto, negrita y cursiva.
    fn runs(paragraph: &Paragraph) -> Vec<(&str, bool, bool)> {
        paragraph
            .runs
            .iter()
            .map(|run| (run.text.as_str(), run.bold, run.italic))
            .collect()
    }

    fn table_of(bytes: &[u8]) -> Table {
        read(bytes)
            .expect("se lee")
            .blocks()
            .iter()
            .find_map(|block| match block {
                Block::Table(table) => Some(table.clone()),
                Block::Paragraph(_) => None,
            })
            .expect("una tabla")
    }

    fn cells(table: &Table) -> Vec<Vec<String>> {
        table
            .rows
            .iter()
            .map(|row| row.cells.iter().map(|cell| cell.text()).collect())
            .collect()
    }

    #[test]
    fn los_parrafos_se_leen_con_su_texto_tal_cual() {
        let body = [
            p(
                "",
                &(r("", "Año ") + &r("", "  señalado &amp; &#8364; &lt;ya&gt; ")),
            ),
            p(
                "",
                "<w:r><w:t>a</w:t><w:tab/><w:t>b</w:t><w:br/><w:t>c</w:t>\
                 <w:noBreakHyphen/><w:t>d</w:t><w:br w:type=\"page\"/></w:r>",
            ),
            "<w:p/>".to_owned(),
        ]
        .concat();
        assert_eq!(
            texts(&docx(&body)),
            ["Año   señalado & € <ya> ", "a    b\nc\u{2011}d", ""]
        );
    }

    #[test]
    fn la_negrita_y_la_cursiva_vienen_del_trozo_o_de_su_estilo() {
        let styles = [
            "<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults>".to_owned(),
            style("paragraph", "Fuerte", "Fuerte", "<w:rPr><w:b/></w:rPr>"),
            style(
                "paragraph",
                "Hijo",
                "Hijo",
                "<w:basedOn w:val=\"Fuerte\"/><w:rPr><w:i/></w:rPr>",
            ),
            style("character", "Enfasis", "Emphasis", "<w:rPr><w:i/></w:rPr>"),
        ]
        .concat();
        let body = [
            p(
                "",
                &(r("", "normal ")
                    + &r("<w:b/>", "negrita ")
                    + &r("<w:i w:val=\"true\"/>", "cursiva")),
            ),
            p(
                "<w:pStyle w:val=\"Hijo\"/>",
                &(r("", "las dos ") + &r("<w:b w:val=\"0\"/>", "solo cursiva")),
            ),
            p(
                "",
                &(r("<w:rStyle w:val=\"Enfasis\"/>", "énfasis")
                    + &r("<w:rStyle w:val=\"Enfasis\"/><w:i w:val=\"false\"/>", " no")),
            ),
        ]
        .concat();
        let found = paragraphs_of(&docx_with(&body, &styles, ""));
        assert_eq!(
            runs(&found[0]),
            [
                ("normal ", false, false),
                ("negrita ", true, false),
                ("cursiva", false, true)
            ]
        );
        assert_eq!(
            runs(&found[1]),
            [("las dos ", true, true), ("solo cursiva", false, true)]
        );
        assert_eq!(
            runs(&found[2]),
            [("énfasis", false, true), (" no", false, false)]
        );
    }

    #[test]
    fn los_titulos_se_reconocen_por_el_nombre_del_estilo_o_por_su_nivel() {
        // En un Word en español el identificador cambia; el nombre del estilo, no.
        let styles = [
            style("paragraph", "Ttulo", "Title", ""),
            style("paragraph", "Ttulo1", "heading 1", ""),
            style("paragraph", "Ttulo2", "Heading 2", ""),
            style(
                "paragraph",
                "Capitulo",
                "Capítulo",
                "<w:basedOn w:val=\"Ttulo2\"/>",
            ),
            style(
                "paragraph",
                "Nivel",
                "Con nivel",
                "<w:pPr><w:outlineLvl w:val=\"2\"/></w:pPr>",
            ),
        ]
        .concat();
        let body = [
            p("<w:pStyle w:val=\"Ttulo\"/>", &r("", "a")),
            p("<w:pStyle w:val=\"Ttulo1\"/>", &r("", "b")),
            p("<w:pStyle w:val=\"Ttulo2\"/>", &r("", "c")),
            p("<w:pStyle w:val=\"Capitulo\"/>", &r("", "d")),
            p("<w:pStyle w:val=\"Nivel\"/>", &r("", "e")),
            p("<w:outlineLvl w:val=\"3\"/>", &r("", "f")),
            p(
                "<w:pStyle w:val=\"Ttulo1\"/><w:outlineLvl w:val=\"9\"/>",
                &r("", "g"),
            ),
            p("<w:jc w:val=\"center\"/>", &r("", "h")),
            p("<w:jc w:val=\"end\"/>", &r("", "i")),
        ]
        .concat();
        let found = paragraphs_of(&docx_with(&body, &styles, ""));
        let roles: Vec<Role> = found.iter().map(|paragraph| paragraph.role).collect();
        assert_eq!(
            roles,
            [
                Role::Title,
                Role::Heading(1),
                Role::Heading(2),
                Role::Heading(2),
                Role::Heading(3),
                Role::Heading(4),
                Role::Body,
                Role::Body,
                Role::Body
            ]
        );
        assert_eq!(found[7].align, Align::Center);
        assert_eq!(found[8].align, Align::Right);
    }

    fn level(number: u8, format: &str, text: &str, start: u32) -> String {
        format!(
            "<w:lvl w:ilvl=\"{number}\"><w:start w:val=\"{start}\"/><w:numFmt w:val=\"{format}\"/>\
             <w:lvlText w:val=\"{text}\"/></w:lvl>"
        )
    }

    fn item(list: u32, level: u8, text: &str) -> String {
        p(
            &format!("<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{list}\"/></w:numPr>"),
            &r("", text),
        )
    }

    fn markers(bytes: &[u8]) -> Vec<(String, u8)> {
        paragraphs_of(bytes)
            .into_iter()
            .map(|paragraph| (paragraph.marker, paragraph.indent))
            .collect()
    }

    fn marks(expected: &[(&str, u8)]) -> Vec<(String, u8)> {
        expected
            .iter()
            .map(|&(marker, indent)| (marker.to_owned(), indent))
            .collect()
    }

    #[test]
    fn las_listas_llevan_su_vineta_o_su_numero() {
        let numbering = [
            format!(
                "<w:abstractNum w:abstractNumId=\"0\">{}{}</w:abstractNum>",
                level(0, "bullet", "\u{F0B7}", 1),
                level(1, "bullet", "o", 1)
            ),
            format!(
                "<w:abstractNum w:abstractNumId=\"1\">{}{}{}</w:abstractNum>",
                level(0, "decimal", "%1.", 1),
                level(1, "lowerLetter", "%2)", 1),
                level(2, "lowerRoman", "%1.%2.%3", 1)
            ),
            format!(
                "<w:abstractNum w:abstractNumId=\"2\">{}</w:abstractNum>",
                level(0, "upperRoman", "%1 -", 4)
            ),
            "<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>".to_owned(),
            "<w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/></w:num>".to_owned(),
            "<w:num w:numId=\"3\"><w:abstractNumId w:val=\"2\"/></w:num>".to_owned(),
            // La misma lista, pero empezando otra vez por el 1.
            "<w:num w:numId=\"4\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"0\">\
             <w:startOverride w:val=\"1\"/></w:lvlOverride></w:num>"
                .to_owned(),
        ]
        .concat();
        let body = [
            item(1, 0, "punto"),
            item(1, 1, "subpunto"),
            item(2, 0, "uno"),
            item(2, 1, "a"),
            item(2, 1, "b"),
            item(2, 2, "romano"),
            item(2, 0, "dos"),
            item(2, 1, "vuelve a empezar"),
            item(3, 0, "cuarto"),
            item(3, 0, "quinto"),
            item(2, 0, "tres"),
            item(4, 0, "uno otra vez"),
            item(4, 0, "dos otra vez"),
            item(0, 0, "sin lista"),
        ]
        .concat();
        assert_eq!(
            markers(&docx_with(&body, "", &numbering)),
            marks(&[
                ("•", 1),
                ("◦", 2),
                ("1.", 1),
                ("a)", 2),
                ("b)", 2),
                ("1.b.i", 3),
                ("2.", 1),
                ("a)", 2),
                ("IV -", 1),
                ("V -", 1),
                ("3.", 1),
                ("1.", 1),
                ("2.", 1),
                ("", 0),
            ])
        );
    }

    #[test]
    fn la_lista_puede_venir_del_estilo_del_parrafo() {
        let styles = [
            style(
                "paragraph",
                "Lista",
                "List Number",
                "<w:pPr><w:numPr><w:numId w:val=\"1\"/></w:numPr></w:pPr>",
            ),
            style(
                "numbering",
                "Esquema",
                "Esquema",
                "<w:pPr><w:numPr><w:numId w:val=\"2\"/></w:numPr></w:pPr>",
            ),
        ]
        .concat();
        let numbering = [
            // La lista 1 toma sus niveles de un estilo de numeración, que es la lista 2.
            "<w:abstractNum w:abstractNumId=\"0\"><w:numStyleLink w:val=\"Esquema\"/>\
             </w:abstractNum>"
                .to_owned(),
            format!(
                "<w:abstractNum w:abstractNumId=\"1\"><w:styleLink w:val=\"Esquema\"/>{}\
                 </w:abstractNum>",
                level(0, "upperLetter", "%1.", 1)
            ),
            "<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>".to_owned(),
            "<w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/></w:num>".to_owned(),
        ]
        .concat();
        let body = p("<w:pStyle w:val=\"Lista\"/>", &r("", "uno"))
            + &p("<w:pStyle w:val=\"Lista\"/>", &r("", "dos"));
        assert_eq!(
            markers(&docx_with(&body, &styles, &numbering)),
            marks(&[("A.", 1), ("B.", 1)])
        );
    }

    fn tc(properties: &str, inside: &str) -> String {
        format!("<w:tc><w:tcPr>{properties}</w:tcPr>{inside}</w:tc>")
    }

    fn text_cell(text: &str) -> String {
        tc("", &p("", &r("", text)))
    }

    #[test]
    fn las_tablas_conservan_filas_celdas_anchos_cabecera_y_combinadas() {
        let body = format!(
            "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"3000\"/><w:gridCol w:w=\"1000\"/>\
             </w:tblGrid>\
             <w:tr><w:trPr><w:tblHeader/></w:trPr>{}{}</w:tr>\
             <w:tr>{}{}</w:tr>\
             <w:tr>{}{}</w:tr>\
             <w:tr>{}</w:tr></w:tbl>",
            text_cell("Nombre"),
            text_cell("Hora"),
            tc("<w:vMerge w:val=\"restart\"/>", &p("", &r("<w:b/>", "Ana"))),
            text_cell("Entrada"),
            tc("<w:vMerge/>", "<w:p/>"),
            tc("", &(p("", &r("", "Salida")) + &p("", &r("", "tarde")))),
            tc("<w:gridSpan w:val=\"2\"/>", &p("", &r("", "Total"))),
        );
        let table = table_of(&docx(&body));
        assert_eq!(table.columns, [0.75, 0.25]);
        assert_eq!(
            cells(&table),
            [
                vec!["Nombre", "Hora"],
                vec!["Ana", "Entrada"],
                vec!["", "Salida\ntarde"],
                vec!["Total"]
            ]
        );
        let headers: Vec<bool> = table.rows.iter().map(|row| row.header).collect();
        assert_eq!(headers, [true, false, false, false]);
        assert!(!table.rows[1].cells[0].continues);
        assert!(table.rows[2].cells[0].continues);
        assert_eq!(table.rows[3].cells[0].span, 2);
        assert_eq!(table.rows[0].cells[1].column, 1);
    }

    #[test]
    fn una_tabla_sin_anchos_reparte_las_columnas_por_igual_y_una_dentro_de_otra_se_lee() {
        let inner = format!(
            "<w:tbl><w:tr>{}{}</w:tr></w:tbl>",
            text_cell("dentro"),
            text_cell("también")
        );
        let body = format!(
            "<w:tbl><w:tr>{}{}</w:tr></w:tbl>",
            tc("", &(inner + "<w:p/>")),
            text_cell("fuera")
        );
        let table = table_of(&docx(&body));
        assert_eq!(table.columns, [0.5, 0.5]);
        let first = table.rows[0].cells[0].text();
        assert!(
            first.contains("dentro") && first.contains("también"),
            "{first}"
        );
    }

    #[test]
    fn lo_que_envuelve_al_texto_no_lo_esconde() {
        let body = [
            p(
                "",
                &format!(
                    "{}<w:hyperlink r:id=\"r9\">{}</w:hyperlink><w:ins>{}</w:ins>\
                     <w:sdt><w:sdtPr/><w:sdtContent>{}</w:sdtContent></w:sdt>\
                     <w:fldSimple w:instr=\"PAGE\">{}</w:fldSimple><w:bookmarkStart/>",
                    r("", "a "),
                    r("", "enlace "),
                    r("", "nuevo "),
                    r("", "control "),
                    r("", "campo"),
                ),
            ),
            format!(
                "<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>",
                p("", &r("", "en un índice"))
            ),
        ]
        .concat();
        assert_eq!(
            texts(&docx(&body)),
            ["a enlace nuevo control campo", "en un índice"]
        );
    }

    #[test]
    fn lo_borrado_lo_oculto_y_las_instrucciones_no_se_ven() {
        let body = [
            p(
                "",
                &format!(
                    "{}<w:del><w:r><w:delText>borrado</w:delText></w:r></w:del>\
                     <w:moveFrom>{}</w:moveFrom>{}",
                    r("", "a"),
                    r("", "movido"),
                    r("<w:vanish/>", "oculto"),
                ),
            ),
            p(
                "",
                "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
                 <w:r><w:instrText> HYPERLINK \"x\" </w:instrText></w:r>\
                 <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>\
                 <w:r><w:t>lo que se ve</w:t></w:r>\
                 <w:r><w:fldChar w:fldCharType=\"end\"/></w:r>",
            ),
        ]
        .concat();
        assert_eq!(texts(&docx(&body)), ["a", "lo que se ve"]);
    }

    #[test]
    fn las_formas_se_leen_una_vez_y_las_imagenes_se_cuentan() {
        let textbox = |text: &str| {
            format!(
                "<w:drawing><wp:anchor><a:graphic><wps:wsp><wps:txbx><w:txbxContent>{}\
                 </w:txbxContent></wps:txbx></wps:wsp></a:graphic></wp:anchor></w:drawing>",
                p("", &r("", text))
            )
        };
        let body = p(
            "",
            &format!(
                "{}<w:r><mc:AlternateContent><mc:Choice Requires=\"wps\">{}</mc:Choice>\
                 <mc:Fallback><w:pict><v:textbox><w:txbxContent>{}</w:txbxContent></v:textbox>\
                 </w:pict></mc:Fallback></mc:AlternateContent></w:r>\
                 <w:r><w:drawing><wp:inline><a:graphic><pic:pic><a:blip/></pic:pic></a:graphic>\
                 </wp:inline></w:drawing></w:r>",
                r("", "antes"),
                textbox("en el cuadro"),
                p("", &r("", "en el cuadro")),
            ),
        );
        let found = paragraphs_of(&docx(&body));
        let texts: Vec<String> = found.iter().map(Paragraph::text).collect();
        assert_eq!(texts, ["antes", "en el cuadro"]);
        assert_eq!(found[0].images, 1);
    }

    #[test]
    fn un_archivo_que_no_se_puede_leer_dice_por_que() {
        let whole = docx(&p("", &r("", "hola")));
        assert_eq!(read(&whole[..whole.len() - 30]).err(), Some(Error::NotZip));
        assert_eq!(read(b"texto").err(), Some(Error::NotZip));
        assert_eq!(
            read(&book_of(&[("Uno", "", "")])).err(),
            Some(Error::NotDocument)
        );
        assert_eq!(
            read(&zip_of(&[("notas.txt", "hola")])).err(),
            Some(Error::NotDocument)
        );
        assert_eq!(
            read(&zip_of(&[("word/document.xml", "<w:document/>")])).err(),
            Some(Error::NotDocument),
            "sin cuerpo"
        );
        let broken = zip_of(&[("word/document.xml", "<w:document><w:body><w:p>")]);
        assert_eq!(
            read(&broken).err(),
            Some(Error::Damaged("word/document.xml".into()))
        );
    }

    #[test]
    fn sin_estilos_ni_numeracion_o_con_ellos_danados_se_abre_igual() {
        let body = item(1, 0, "uno");
        let bytes = zip_of(&[("word/document.xml", testing::document(&body))]);
        assert_eq!(texts(&bytes), ["uno"]);
        assert_eq!(texts(&docx_with(&body, "<w:style>", "<w:num>")), ["uno"]);
    }
}

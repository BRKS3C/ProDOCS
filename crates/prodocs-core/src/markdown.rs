#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich::{Align, Block, Paragraph, RichDoc, Role, Run};

    fn paragraphs(doc: &RichDoc) -> Vec<&Paragraph> {
        doc.blocks()
            .iter()
            .filter_map(|block| match block {
                Block::Paragraph(paragraph) => Some(paragraph),
                Block::Table(_) => None,
            })
            .collect()
    }

    fn texts(text: &str) -> Vec<String> {
        paragraphs(&read(text))
            .iter()
            .map(|paragraph| paragraph.text())
            .collect()
    }

    fn roles(text: &str) -> Vec<Role> {
        paragraphs(&read(text))
            .iter()
            .map(|paragraph| paragraph.role)
            .collect()
    }

    /// (viñeta, nivel, texto) de cada párrafo.
    fn listed(text: &str) -> Vec<(String, u8, String)> {
        paragraphs(&read(text))
            .iter()
            .map(|p| (p.marker.clone(), p.indent, p.text()))
            .collect()
    }

    fn entry(marker: &str, indent: u8, text: &str) -> (String, u8, String) {
        (marker.to_owned(), indent, text.to_owned())
    }

    /// El trozo que dice `text`.
    fn run_of(doc: &RichDoc, text: &str) -> Run {
        paragraphs(doc)
            .iter()
            .flat_map(|paragraph| &paragraph.runs)
            .find(|run| run.text == text)
            .unwrap_or_else(|| panic!("no hay trozo «{text}»"))
            .clone()
    }

    #[test]
    fn los_titulos_llevan_su_nivel_sin_almohadillas() {
        let text = "# Uno\n\n## Dos\n\nTexto\n\nSubrayado\n---\n\n###### Seis\n";
        assert_eq!(
            texts(text),
            ["Uno", "Dos", "Texto", "Subrayado", "Seis"]
        );
        assert_eq!(
            roles(text),
            [
                Role::Heading(1),
                Role::Heading(2),
                Role::Body,
                Role::Heading(2),
                Role::Heading(6)
            ]
        );
    }

    #[test]
    fn negrita_cursiva_tachado_codigo_y_enlaces_se_ven_sin_sus_marcas() {
        let doc = read("Un **a** *b* ~~c~~ `d*e` y [un enlace](https://ejemplo.invalid/x).");
        assert_eq!(
            paragraphs(&doc)[0].text(),
            "Un a b c d*e y un enlace."
        );
        assert!(run_of(&doc, "a").bold && !run_of(&doc, "a").italic);
        assert!(run_of(&doc, "b").italic && !run_of(&doc, "b").bold);
        assert!(run_of(&doc, "c").strike);
        assert!(run_of(&doc, "d*e").code);
        assert!(run_of(&doc, "un enlace").link);
    }

    #[test]
    fn un_enlace_suelto_se_ve_con_su_direccion() {
        let doc = read("<https://ejemplo.invalid/a>");
        assert!(run_of(&doc, "https://ejemplo.invalid/a").link);
    }

    #[test]
    fn los_saltos_de_linea_de_un_parrafo_son_espacios_salvo_los_forzados() {
        assert_eq!(texts("uno\ndos\n\ntres  \ncuatro"), ["uno dos", "tres\ncuatro"]);
    }

    #[test]
    fn las_listas_llevan_vinetas_numeros_y_niveles() {
        assert_eq!(
            listed("- uno\n  - dentro\n    - más\n- dos\n\nfin\n\n3. tres\n4. cuatro\n"),
            [
                entry("•", 1, "uno"),
                entry("◦", 2, "dentro"),
                entry("▪", 3, "más"),
                entry("•", 1, "dos"),
                entry("", 0, "fin"),
                entry("3.", 1, "tres"),
                entry("4.", 1, "cuatro"),
            ]
        );
    }

    #[test]
    fn las_tareas_dicen_si_estan_hechas() {
        assert_eq!(
            listed("- [x] hecho\n- [ ] pendiente\n"),
            [entry("☑", 1, "hecho"), entry("☐", 1, "pendiente")]
        );
    }

    #[test]
    fn un_elemento_con_varios_parrafos_solo_lleva_la_vineta_en_el_primero() {
        assert_eq!(
            listed("- uno\n\n  más\n- dos\n"),
            [
                entry("•", 1, "uno"),
                entry("\u{a0}", 1, "más"),
                entry("•", 1, "dos"),
            ]
        );
    }

    #[test]
    fn las_citas_dicen_lo_hondo_que_estan() {
        let doc = read("> a\n>\n> > b\n\nc");
        let quotes: Vec<(String, u8)> = paragraphs(&doc)
            .iter()
            .map(|p| (p.text(), p.quote))
            .collect();
        assert_eq!(
            quotes,
            [("a".into(), 1), ("b".into(), 2), ("c".into(), 0)]
        );
    }

    #[test]
    fn el_codigo_va_linea_a_linea_tal_cual() {
        let text = "```rust\nfn x() {\n    **no**\n\n\tfin\n}\n```\n";
        assert_eq!(
            texts(text),
            ["fn x() {", "    **no**", "", "    fin", "}"]
        );
        assert_eq!(roles(text), [Role::Code; 5]);
        let doc = read(text);
        let continues: Vec<bool> = paragraphs(&doc).iter().map(|p| p.continues).collect();
        assert_eq!(continues, [false, true, true, true, true]);
        assert!(paragraphs(&doc)[1].runs.iter().all(|run| run.code));
        // El sangrado también, el otro tipo de bloque.
        assert_eq!(texts("    a\n      b\n"), ["a", "  b"]);
        // Dos bloques seguidos no se juntan.
        let two = read("```\na\n```\n\n```\nb\n```\n");
        let continues: Vec<bool> = paragraphs(&two).iter().map(|p| p.continues).collect();
        assert_eq!(continues, [false, false]);
    }

    #[test]
    fn una_linea_horizontal_es_una_raya() {
        assert_eq!(
            roles("a\n\n---\n\nb"),
            [Role::Body, Role::Rule, Role::Body]
        );
    }

    #[test]
    fn las_imagenes_dicen_donde_estan() {
        assert_eq!(
            texts("Antes ![un gato](gato.png) después\n\n![](x.png)"),
            ["Antes [Imagen: un gato] después", "[Imagen]"]
        );
    }

    #[test]
    fn las_tablas_tienen_cabecera_columnas_y_alineacion() {
        let doc = read("| Nombre | Turno |\n|:--|--:|\n| Ana **Gil** | Noche |\n");
        let Block::Table(table) = &doc.blocks()[0] else {
            panic!("no es una tabla");
        };
        let total: f32 = table.columns.iter().sum();
        assert_eq!(table.columns.len(), 2);
        assert!((total - 1.0).abs() < 0.001, "{total}");
        assert!(table.rows[0].header && !table.rows[1].header);
        assert_eq!(table.rows[1].cells[0].text(), "Ana Gil");
        assert_eq!(table.rows[1].cells[0].column, 0);
        assert_eq!(table.rows[1].cells[1].column, 1);
        assert_eq!(table.rows[1].cells[1].paragraphs[0].align, Align::Right);
        assert!(table.rows[1].cells[0].paragraphs[0].runs[1].bold);
        // La columna con más texto, más ancha.
        assert!(table.columns[0] > table.columns[1]);
    }

    #[test]
    fn una_tabla_demasiado_ancha_se_ve_linea_a_linea() {
        let header = "|".to_owned() + &"a|".repeat(40);
        let rule = "|".to_owned() + &"-|".repeat(40);
        let row = "|".to_owned() + &"b|".repeat(40);
        let doc = read(&format!("{header}\n{rule}\n{row}\n"));
        assert!(doc.blocks().iter().all(|b| matches!(b, Block::Paragraph(_))));
        assert_eq!(doc.len(), 2);
        assert!(paragraphs(&doc)[1].text().contains("b | b"));
    }

    #[test]
    fn el_html_no_se_ve_como_codigo_y_los_comentarios_no_se_ven() {
        let text = "<!-- secreto -->\n\n<p align=\"center\">\n  Hola <b>mundo</b><br>adiós &amp; fin\n</p>\n\nusa <nombre> aquí <!-- otro --> ya";
        assert_eq!(
            texts(text),
            ["Hola mundo\nadiós & fin", "usa <nombre> aquí  ya"]
        );
        let doc = read(text);
        assert!(run_of(&doc, "mundo").bold);
    }

    #[test]
    fn las_imagenes_en_html_tambien_dicen_donde_estan() {
        assert_eq!(
            texts("<img src=\"a.png\" alt=\"logo\" width=\"10\">"),
            ["[Imagen: logo]"]
        );
    }

    #[test]
    fn la_cabecera_de_metadatos_se_ve_como_codigo() {
        let text = "---\ntitulo: Acta\n---\n\ntexto";
        assert_eq!(texts(text), ["titulo: Acta", "texto"]);
        assert_eq!(roles(text), [Role::Code, Role::Body]);
    }

    #[test]
    fn las_notas_al_pie_se_ven() {
        let text = "Texto[^1].\n\n[^1]: La nota.\n";
        assert_eq!(
            listed(text),
            [entry("", 0, "Texto[1]."), entry("[1]", 0, "La nota.")]
        );
    }

    #[test]
    fn lo_que_no_dice_nada_no_tiene_piezas() {
        for text in ["", "\n\n  \n", "<!-- solo un comentario -->\n"] {
            assert!(read(text).is_empty(), "{text:?}");
        }
    }

    #[test]
    fn los_finales_de_linea_de_windows_y_de_mac_no_se_ven() {
        for text in ["# A\r\n\r\nb\r\nc\r\n", "# A\r\rb\rc\r"] {
            assert_eq!(texts(text), ["A", "b c"], "{text:?}");
        }
    }

    #[test]
    fn un_parrafo_enorme_se_parte_entre_palabras() {
        let text = "palabra ".repeat(5_000);
        let doc = read(&text);
        let pieces = paragraphs(&doc);
        assert!(pieces.len() > 1);
        assert!(pieces.iter().all(|p| p.text().chars().count() <= PIECE));
        assert!(pieces.iter().skip(1).all(|p| p.continues));
        let joined: Vec<String> = pieces.iter().map(|p| p.text().trim().to_owned()).collect();
        assert_eq!(joined.join(" "), text.trim());
        // Sin espacios, se parte igual.
        let long = read(&"a".repeat(10_000));
        assert!(paragraphs(&long).len() >= 3);
        // Una línea de código enorme, lo mismo.
        let code = read(&format!("```\n{}\n```", "x".repeat(10_000)));
        assert!(paragraphs(&code).iter().all(|p| p.text().len() <= PIECE));
    }

    #[test]
    fn lo_muy_anidado_o_raro_no_rompe_nada() {
        for text in [
            ">".repeat(100_000) + " x",
            "- ".repeat(10_000) + "x",
            "[".repeat(100_000),
            "*a ".repeat(50_000),
            "<".repeat(100_000),
            "<a ".repeat(50_000),
        ] {
            read(&text);
        }
    }
}

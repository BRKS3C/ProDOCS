//! Búsqueda con enfoque: qué filas de una tabla se dejan a la vista.

use unicode_normalization::UnicodeNormalization;

use crate::table::Table;

/// Cierra cada celda en el índice. No puede estar en lo que se busca, así que una coincidencia
/// nunca pasa de una celda a otra.
const SEPARATOR: char = '\0';

/// El texto de una tabla preparado para buscar en él mientras se escribe: todas las celdas
/// seguidas, ya sin mayúsculas ni acentos, para recorrerlo de una vez en cada letra.
#[derive(Debug)]
pub struct SearchIndex {
    text: String,
    /// Dónde acaba cada fila dentro de `text`.
    row_ends: Vec<usize>,
}

impl SearchIndex {
    pub fn new(table: &Table) -> Self {
        let mut index = Self::empty(table.rows());
        for row in 0..table.rows() {
            index.push((0..table.columns()).map(|column| table.cell(row, column)));
        }
        index
    }

    /// Un índice de líneas sueltas: cada una es una fila de una sola celda.
    pub fn from_lines<S: AsRef<str>>(lines: impl Iterator<Item = S>) -> Self {
        let mut index = Self::empty(lines.size_hint().0);
        for line in lines {
            index.push([line.as_ref()]);
        }
        index
    }

    /// Sin filas todavía, con sitio para `rows`.
    pub(crate) fn empty(rows: usize) -> Self {
        SearchIndex {
            text: String::new(),
            row_ends: Vec::with_capacity(rows),
        }
    }

    /// Añade una fila con esas celdas.
    pub(crate) fn push<'a>(&mut self, cells: impl IntoIterator<Item = &'a str>) {
        for cell in cells {
            fold_into(cell, &mut self.text);
            self.text.push(SEPARATOR);
        }
        self.row_ends.push(self.text.len());
    }

    /// Las filas (desde 0 y en orden) con alguna celda que contiene `query`, sin distinguir
    /// mayúsculas ni acentos. `None` si no se busca nada: se ve todo.
    pub fn matching_rows(&self, query: &str) -> Option<Vec<usize>> {
        let needle = needle(query)?;
        let mut rows = Vec::new();
        let (mut row, mut next_row_start) = (0, 0);
        for (at, _) in self.text.match_indices(&needle) {
            if at < next_row_start {
                continue; // la fila ya está
            }
            row += self.row_ends[row..].partition_point(|&end| end <= at);
            rows.push(row);
            next_row_start = self.row_ends[row];
        }
        Some(rows)
    }
}

/// `text` contiene `query`, sin distinguir mayúsculas ni acentos.
pub(crate) fn contains(text: &str, query: &str) -> bool {
    let Some(needle) = needle(query) else {
        return true;
    };
    let mut folded = String::new();
    fold_into(text, &mut folded);
    folded.contains(&needle)
}

/// Lo que se compara al buscar `query`. `None` si no hay nada que buscar.
pub(crate) fn needle(query: &str) -> Option<String> {
    let mut needle = String::new();
    fold_into(query.trim(), &mut needle);
    needle.retain(|c| c != SEPARATOR);
    (!needle.is_empty()).then_some(needle)
}

/// Añade `text` a `out` tal como se compara: en minúsculas y sin acentos, diéresis ni la
/// virgulilla de la ñ. Solo se quitan las marcas de las letras latinas, griegas y cirílicas
/// (U+0300 a U+036F): las de otras escrituras cambian la letra.
pub(crate) fn fold_into(text: &str, out: &mut String) {
    let mut rest = text;
    while !rest.is_empty() {
        // Lo ASCII, que es casi todo, no hay que descomponerlo: cortar antes de una letra ASCII no
        // cambia el resultado, y en un archivo grande ahorra casi todo el trabajo.
        let plain = rest
            .bytes()
            .position(|b| !b.is_ascii())
            .unwrap_or(rest.len());
        let start = out.len();
        out.push_str(&rest[..plain]);
        out[start..].make_ascii_lowercase();
        rest = &rest[plain..];

        let other = rest
            .bytes()
            .position(|b| b.is_ascii())
            .unwrap_or(rest.len());
        let letters = rest[..other]
            .nfd()
            .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
            .flat_map(char::to_lowercase);
        // La sigma del final de palabra es la misma letra.
        out.extend(letters.map(|c| if c == 'ς' { 'σ' } else { c }));
        rest = &rest[other..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    fn table(rows: &[[&str; 2]]) -> Table {
        let mut table = Table::new(["Nombre", "Puesto"]);
        for row in rows {
            table.push_row(row);
        }
        table
    }

    fn search(table: &Table, query: &str) -> Option<Vec<usize>> {
        SearchIndex::new(table).matching_rows(query)
    }

    #[test]
    fn upper_and_lower_case_are_the_same() {
        let table = table(&[
            ["Ana", "Caja"],
            ["ESTEFANÍA", "Sala"],
            ["estefanía", "Sala"],
        ]);
        for query in ["ESTEFANÍA", "estefanía", "Estefanía", "eStEfAnÍa"] {
            assert_eq!(search(&table, query), Some(vec![1, 2]), "{query}");
        }
    }

    #[test]
    fn accents_do_not_matter_in_the_text_or_in_the_query() {
        let table = table(&[["ESTEFANÍA", "Recepcion"], ["Estefania", "Recepción"]]);
        assert_eq!(search(&table, "estefania"), Some(vec![0, 1]));
        assert_eq!(search(&table, "Estefanía"), Some(vec![0, 1]));
        assert_eq!(search(&table, "recepción"), Some(vec![0, 1]));
        assert_eq!(search(&table, "recepcion"), Some(vec![0, 1]));
        assert_eq!(search(&table, "RECEPCIÓN"), Some(vec![0, 1]));
    }

    #[test]
    fn enie_and_umlaut_are_found_with_or_without_their_mark() {
        let table = table(&[["Muñoz", "Güemes"], ["MUNOZ", "Guemes"], ["Mora", "Gil"]]);
        for query in ["muñoz", "MUÑOZ", "munoz", "güemes", "guemes"] {
            assert_eq!(search(&table, query), Some(vec![0, 1]), "{query}");
        }
    }

    // Hay archivos (por ejemplo, los de macOS) que guardan «á» como «a» más la tilde suelta.
    #[test]
    fn a_letter_and_its_separate_accent_are_the_same_as_the_accented_letter() {
        let table = table(&[["Luci\u{301}a Pen\u{303}a", ""], ["Lucía Peña", ""]]);
        assert_eq!(search(&table, "lucía peña"), Some(vec![0, 1]));
        assert_eq!(search(&table, "luci\u{301}a"), Some(vec![0, 1]));
    }

    #[test]
    fn part_of_a_word_is_enough_in_any_column() {
        let table = table(&[
            ["Ana Gil", "Cocina"],
            ["Berta", "Almacén"],
            ["Carlos", "Limpieza"],
        ]);
        assert_eq!(search(&table, "na g"), Some(vec![0]));
        assert_eq!(search(&table, "mace"), Some(vec![1]));
        assert_eq!(
            search(&table, "a"),
            Some(vec![0, 1, 2]),
            "cada fila, una vez"
        );
    }

    #[test]
    fn an_empty_query_means_no_focus() {
        let table = table(&[["Ana", "Caja"]]);
        for query in ["", " ", "  \t "] {
            assert_eq!(search(&table, query), None, "«{query}»");
        }
    }

    #[test]
    fn spaces_around_the_query_do_not_count() {
        let table = table(&[["Ana", "Caja"], ["Berta", "Sala"]]);
        assert_eq!(search(&table, "  ana "), Some(vec![0]));
    }

    #[test]
    fn without_results_nothing_is_left() {
        let table = table(&[["Ana", "Caja"]]);
        assert_eq!(search(&table, "zzz"), Some(vec![]));
    }

    #[test]
    fn a_match_cannot_start_in_one_cell_and_end_in_another() {
        let table = table(&[["ab", "cd"], ["ef", "gh"]]);
        for query in ["bc", "de", "abcd", "b c", "fg"] {
            assert_eq!(search(&table, query), Some(vec![]), "{query}");
        }
    }

    // Las cabeceras son contexto, no resultados.
    #[test]
    fn headers_are_not_searched() {
        let table = table(&[["Ana", "Caja"]]);
        assert_eq!(search(&table, "Puesto"), Some(vec![]));
    }

    #[test]
    fn an_empty_table_has_no_results() {
        assert_eq!(search(&table(&[]), "a"), Some(vec![]));
    }

    #[test]
    fn the_index_can_be_searched_again_and_again() {
        let table = table(&[["Ana", "Caja"], ["Berta", "Sala"]]);
        let index = SearchIndex::new(&table);
        assert_eq!(index.matching_rows("ana"), Some(vec![0]));
        assert_eq!(index.matching_rows("sala"), Some(vec![1]));
        assert_eq!(index.matching_rows(""), None);
        assert_eq!(index.matching_rows("a"), Some(vec![0, 1]));
    }

    #[test]
    fn the_big_sheet_gives_the_rows_with_that_name_and_only_those() {
        let table = sample::schedule(sample::ROWS, sample::SEED);
        let expected: Vec<usize> = (0..table.rows())
            .filter(|&row| table.cell(row, 0) == "Lucía Peña")
            .collect();
        assert!(!expected.is_empty() && expected.len() < 200);
        let index = SearchIndex::new(&table);
        for query in ["Lucía Peña", "lucia pena", "LUCÍA PEÑA"] {
            assert_eq!(
                index.matching_rows(query),
                Some(expected.clone()),
                "{query}"
            );
        }
    }
}

//! Buscar archivos en todo el teléfono por su nombre: qué se entiende de lo escrito, en qué orden
//! sale lo encontrado y qué trozos del nombre se resaltan. El recorrido de las carpetas está en
//! [`walk`].

mod walk;

use std::cmp::Reverse;
use std::ffi::{OsStr, OsString};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use crate::search::fold_into;

pub use walk::{BATCH, walk};

/// Un archivo encontrado al recorrer las carpetas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// El nombre, como se enseña y se busca.
    pub name: String,
    /// La carpeta donde está. Los archivos de una carpeta la comparten.
    pub folder: Arc<Path>,
    pub size: u64,
    /// Cuándo se modificó por última vez.
    pub modified: SystemTime,
    /// El nombre tal como está en el disco, solo si no es texto válido.
    raw: Option<Box<OsStr>>,
}

impl Found {
    pub fn new(folder: Arc<Path>, name: OsString, size: u64, modified: SystemTime) -> Found {
        let (name, raw) = match name.into_string() {
            Ok(name) => (name, None),
            Err(raw) => (
                raw.to_string_lossy().into_owned(),
                Some(raw.into_boxed_os_str()),
            ),
        };
        Found {
            name,
            folder,
            size,
            modified,
            raw,
        }
    }

    /// Dónde está el archivo, para abrirlo.
    pub fn path(&self) -> PathBuf {
        match &self.raw {
            Some(raw) => self.folder.join(&**raw),
            None => self.folder.join(&self.name),
        }
    }
}

/// Lo que se busca: palabras, que tienen que estar todas en el nombre, y extensiones, de las que
/// vale cualquiera. Sin distinguir mayúsculas ni tildes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    words: Vec<String>,
    /// Sin el punto de delante.
    extensions: Vec<String>,
}

impl Query {
    /// Lo que empieza por punto es una extensión, aunque esté a medio escribir. `None` si no hay
    /// nada que buscar.
    pub fn new(text: &str) -> Option<Query> {
        let mut query = Query {
            words: Vec::new(),
            extensions: Vec::new(),
        };
        for typed in text.split_whitespace() {
            let mut folded = String::new();
            fold_into(typed, &mut folded);
            if folded.starts_with('.') {
                let extension = folded.trim_start_matches('.');
                if !extension.is_empty() {
                    query.extensions.push(extension.to_owned());
                }
            } else if !folded.is_empty() {
                query.words.push(folded);
            }
        }
        (!query.words.is_empty() || !query.extensions.is_empty()).then_some(query)
    }

    /// Los trozos de `name` que coinciden, en posiciones (en bytes) del nombre tal cual es, en
    /// orden y sin solaparse.
    pub fn highlights(&self, name: &str) -> Vec<Range<usize>> {
        let folded = Folded::new(name);
        let words = self.words.iter().filter_map(|word| {
            let (_, at) = occurrence(&folded.text, word)?;
            Some(at..at + word.len())
        });
        // La extensión, con su punto, hasta donde se ha escrito.
        let extensions = self.extensions.iter().filter_map(|extension| {
            let dot = extension_at(&folded.text, extension)?;
            Some(dot..dot + 1 + extension.len())
        });
        let mut pieces: Vec<Range<usize>> = words
            .chain(extensions)
            .map(|piece| folded.original(piece))
            .collect();

        pieces.sort_by_key(|piece| piece.start);
        // Se unen los que se solapan y las palabras seguidas; la extensión se ve aparte.
        pieces.dedup_by(|next, piece| {
            let joins = next.start < piece.end
                || (next.start == piece.end && !name[next.start..].starts_with('.'));
            if joins {
                piece.end = piece.end.max(next.end);
            }
            joins
        });
        pieces
    }

    /// Cómo de bien coincide un nombre ya preparado, para ordenar: 0 si cada palabra escrita
    /// empieza una del nombre y alguna lo empieza; 1 si cada una empieza una; 2 si alguna solo está
    /// por dentro. `None` si no coincide.
    fn rank(&self, name: &str) -> Option<u8> {
        if !self.extensions.is_empty()
            && !self
                .extensions
                .iter()
                .any(|extension| extension_at(name, extension).is_some())
        {
            return None;
        }
        let mut first = false;
        let mut inside = false;
        for word in &self.words {
            let (place, _) = occurrence(name, word)?;
            first |= place == Place::Start;
            inside |= place == Place::Inside;
        }
        Some(match (inside, first) {
            (false, true) => 0,
            (false, false) => 1,
            (true, _) => 2,
        })
    }
}

/// Dónde está una palabra dentro del nombre, de mejor a peor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Al empezar el nombre.
    Start,
    /// Al empezar una palabra: detrás de un espacio o de un signo.
    Word,
    Inside,
}

/// La mejor aparición de `word` en `name`: el sitio que es y dónde está.
fn occurrence(name: &str, word: &str) -> Option<(Place, usize)> {
    let mut inside = None;
    let mut from = 0;
    while let Some(found) = name[from..].find(word) {
        let at = from + found;
        match name[..at].chars().next_back() {
            None => return Some((Place::Start, at)),
            Some(before) if !before.is_alphanumeric() => return Some((Place::Word, at)),
            Some(_) => inside = inside.or(Some((Place::Inside, at))),
        }
        from = at + name[at..].chars().next().map_or(1, char::len_utf8);
    }
    inside
}

/// Dónde está el punto de la extensión de `name`, si empieza por `extension`. Una extensión con
/// puntos (`tar.gz`) se compara con otros tantos del final del nombre.
fn extension_at(name: &str, extension: &str) -> Option<usize> {
    let dots = extension.matches('.').count();
    let (at, _) = name.rmatch_indices('.').nth(dots)?;
    (at > 0 && name[at + 1..].starts_with(extension)).then_some(at)
}

/// Un nombre tal como se compara, recordando de dónde sale cada trozo.
struct Folded {
    text: String,
    /// Por cada letra del nombre: dónde acaba en `text` y qué ocupa en el original.
    letters: Vec<(usize, Range<usize>)>,
}

impl Folded {
    fn new(name: &str) -> Folded {
        let mut text = String::new();
        let mut letters: Vec<(usize, Range<usize>)> = Vec::new();
        for (at, c) in name.char_indices() {
            let original = at..at + c.len_utf8();
            let before = text.len();
            fold_into(&name[original.clone()], &mut text);
            if text.len() > before {
                letters.push((text.len(), original));
            } else if let Some((_, letter)) = letters.last_mut() {
                // Una tilde suelta: va con la letra de antes.
                letter.end = original.end;
            }
        }
        Folded { text, letters }
    }

    /// Lo que ocupa en el nombre original un trozo no vacío de `text`.
    fn original(&self, piece: Range<usize>) -> Range<usize> {
        let first = self.letters.partition_point(|&(end, _)| end <= piece.start);
        let last = self.letters.partition_point(|&(end, _)| end < piece.end);
        self.letters[first].1.start..self.letters[last].1.end
    }
}

/// Los archivos encontrados, preparados para buscar en ellos con cada letra.
#[derive(Debug, Default)]
pub struct Index {
    files: Vec<Found>,
    /// Los nombres seguidos, ya sin mayúsculas ni tildes.
    names: String,
    /// Dónde acaba cada uno dentro de `names`.
    name_ends: Vec<usize>,
}

impl Index {
    /// Añade una tanda del recorrido.
    pub fn add(&mut self, batch: Vec<Found>) {
        for found in batch {
            fold_into(&found.name, &mut self.names);
            self.name_ends.push(self.names.len());
            self.files.push(found);
        }
    }

    pub fn files(&self) -> &[Found] {
        &self.files
    }

    /// Los lugares en [`Index::files`] de los que coinciden: primero el nombre que empieza por lo
    /// escrito, después la palabra que empieza así y al final lo que solo lo contiene; a
    /// igualdad, lo más reciente.
    pub fn search(&self, query: &Query) -> Vec<usize> {
        let mut start = 0;
        let mut hits = Vec::new();
        for (at, &end) in self.name_ends.iter().enumerate() {
            if let Some(rank) = query.rank(&self.names[start..end]) {
                hits.push((rank, Reverse(self.files[at].modified), at));
            }
            start = end;
        }
        hits.sort_unstable();
        hits.into_iter().map(|(_, _, at)| at).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

    /// Un índice con esos nombres; cada uno, un día más reciente que el anterior.
    fn index(names: &[&str]) -> Index {
        let folder: Arc<Path> = Path::new("/inventada").into();
        let mut index = Index::default();
        index.add(
            names
                .iter()
                .zip(0..)
                .map(|(name, day)| {
                    let modified = UNIX_EPOCH + Duration::from_secs(day * 86_400);
                    Found::new(folder.clone(), name.into(), 1, modified)
                })
                .collect(),
        );
        index
    }

    /// Los nombres encontrados, en el orden en que salen.
    fn search<'a>(index: &'a Index, text: &str) -> Vec<&'a str> {
        let query = Query::new(text).expect("hay algo que buscar");
        index
            .search(&query)
            .into_iter()
            .map(|at| index.files()[at].name.as_str())
            .collect()
    }

    /// Como `search`, sin mirar el orden.
    fn matches<'a>(names: &'a Index, text: &str) -> Vec<&'a str> {
        let mut found = search(names, text);
        found.sort_unstable();
        found
    }

    fn highlighted<'a>(name: &'a str, text: &str) -> Vec<&'a str> {
        let query = Query::new(text).expect("hay algo que buscar");
        query
            .highlights(name)
            .into_iter()
            .map(|range| &name[range])
            .collect()
    }

    #[test]
    fn several_words_in_any_order_and_all_of_them_in_the_name() {
        let index = index(&[
            "Informe de mayo.pdf",
            "Mayo - informe final.docx",
            "informe abril.pdf",
            "mayo.txt",
        ]);
        let both = vec!["Informe de mayo.pdf", "Mayo - informe final.docx"];
        assert_eq!(matches(&index, "informe mayo"), both);
        assert_eq!(matches(&index, "  mayo \t informe "), both);
        assert!(matches(&index, "informe junio").is_empty());
    }

    #[test]
    fn upper_case_and_accents_do_not_matter() {
        let index = index(&["NÓMINA Peña.pdf", "nomina pena.pdf", "otra.pdf"]);
        let both = vec!["NÓMINA Peña.pdf", "nomina pena.pdf"];
        for text in ["nómina peña", "NOMINA PENA", "Nómina pena", ".PDF pena"] {
            assert_eq!(matches(&index, text), both, "{text}");
        }
    }

    #[test]
    fn what_starts_with_a_dot_is_the_extension() {
        let index = index(&[
            "notas.xlsx",
            "b.XLSX",
            "xlsx.txt",
            "xlsx sin punto",
            "a.xlsx.bak",
        ]);
        assert_eq!(matches(&index, ".xlsx"), vec!["b.XLSX", "notas.xlsx"]);
        assert_eq!(
            matches(&index, "xlsx"),
            vec![
                "a.xlsx.bak",
                "b.XLSX",
                "notas.xlsx",
                "xlsx sin punto",
                "xlsx.txt"
            ],
            "sin punto es parte del nombre"
        );
    }

    #[test]
    fn a_half_typed_extension_counts() {
        let index = index(&["a.xlsx", "b.xls", "c.xlsm", "xl.txt", "d.docx"]);
        assert_eq!(matches(&index, ".xl"), vec!["a.xlsx", "b.xls", "c.xlsm"]);
        assert_eq!(matches(&index, ".x"), vec!["a.xlsx", "b.xls", "c.xlsm"]);
    }

    #[test]
    fn words_and_extension_go_together() {
        let index = index(&[
            "informe.pdf",
            "informe.docx",
            "foto.pdf",
            "pdf del informe.txt",
        ]);
        assert_eq!(matches(&index, "informe .pdf"), vec!["informe.pdf"]);
        assert_eq!(matches(&index, ".pdf informe"), vec!["informe.pdf"]);
    }

    #[test]
    fn with_several_extensions_any_of_them_is_enough() {
        let index = index(&["a.jpg", "b.png", "c.pdf"]);
        assert_eq!(matches(&index, ".jpg .png"), vec!["a.jpg", "b.png"]);
    }

    #[test]
    fn the_extension_is_what_comes_after_the_last_dot() {
        let index = index(&["copia.tar.gz", "v.2 final.pdf", "sin extension"]);
        assert_eq!(matches(&index, ".gz"), vec!["copia.tar.gz"]);
        assert_eq!(matches(&index, ".tar.gz"), vec!["copia.tar.gz"]);
        assert_eq!(matches(&index, ".tar.g"), vec!["copia.tar.gz"]);
        assert!(matches(&index, ".tar").is_empty());
        assert!(matches(&index, ".2").is_empty());
    }

    #[test]
    fn without_anything_written_there_is_nothing_to_search() {
        for text in ["", "   ", " \t ", ".", " . .. "] {
            assert_eq!(Query::new(text), None, "«{text}»");
        }
        assert_eq!(Query::new("informe ."), Query::new("informe"));
    }

    #[test]
    fn the_name_that_starts_so_goes_first_then_a_word_and_then_the_rest() {
        // Las fechas van al revés que el orden esperado.
        let index = index(&["Informe.pdf", "nuevo informe.pdf", "preinforme.pdf"]);
        assert_eq!(
            search(&index, "informe"),
            vec!["Informe.pdf", "nuevo informe.pdf", "preinforme.pdf"]
        );
    }

    #[test]
    fn with_a_tie_the_most_recent_goes_first() {
        let index = index(&["informe 1.pdf", "informe 2.pdf", "informe 3.pdf"]);
        let newest_first = vec!["informe 3.pdf", "informe 2.pdf", "informe 1.pdf"];
        assert_eq!(search(&index, "informe"), newest_first);
        assert_eq!(search(&index, ".pdf"), newest_first);
    }

    #[test]
    fn signs_as_well_as_spaces_separate_words() {
        let index = index(&["IMG_foto.jpg", "mi-foto.jpg", "(foto).jpg", "xfoto.jpg"]);
        assert_eq!(
            search(&index, "foto"),
            vec!["(foto).jpg", "mi-foto.jpg", "IMG_foto.jpg", "xfoto.jpg"]
        );
    }

    #[test]
    fn a_later_word_counts_even_if_an_earlier_one_is_inside_a_word() {
        let index = index(&["xinforme informe.pdf", "xinforme.pdf"]);
        assert_eq!(
            search(&index, "informe"),
            vec!["xinforme informe.pdf", "xinforme.pdf"]
        );
    }

    #[test]
    fn with_several_words_the_order_looks_at_all_of_them() {
        // Las fechas van al revés que el orden esperado.
        let index = index(&[
            "Mayo informe.pdf",
            "nuevo informe de mayo.pdf",
            "preinforme mayo.pdf",
        ]);
        assert_eq!(
            search(&index, "informe mayo"),
            vec![
                "Mayo informe.pdf",
                "nuevo informe de mayo.pdf",
                "preinforme mayo.pdf",
            ]
        );
    }

    #[test]
    fn what_is_added_later_is_found_too() {
        let mut both = index(&["a informe.pdf"]);
        let later = index(&["b.txt", "informe nuevo.pdf"]);
        both.add(later.files().to_vec());
        assert_eq!(both.files().len(), 3);
        assert_eq!(
            search(&both, "informe"),
            vec!["informe nuevo.pdf", "a informe.pdf"]
        );
    }

    #[test]
    fn the_matching_pieces_are_given_in_the_name_as_it_is() {
        assert_eq!(
            highlighted("Nómina de Peña.PDF", "pena nomina .pdf"),
            vec!["Nómina", "Peña", ".PDF"]
        );
        assert_eq!(highlighted("Canción.mp3", "cion .m"), vec!["ción", ".m"]);
    }

    // Hay archivos (por ejemplo, los de macOS) que guardan «ñ» como «n» más la virgulilla suelta.
    #[test]
    fn a_separate_accent_is_highlighted_with_its_letter() {
        assert_eq!(highlighted("Pen\u{303}a.txt", "pen"), vec!["Pen\u{303}"]);
        assert_eq!(highlighted("a Pen\u{303}a", "pena"), vec!["Pen\u{303}a"]);
    }

    #[test]
    fn pieces_that_touch_are_joined() {
        assert_eq!(highlighted("banana.txt", "ban ana"), vec!["bana"]);
        assert_eq!(highlighted("informe.pdf", "forme in"), vec!["informe"]);
    }

    #[test]
    fn the_highlighted_piece_is_the_one_that_decides_the_order() {
        let name = "xinforme informe.pdf";
        let query = Query::new("informe").expect("hay algo que buscar");
        assert_eq!(query.highlights(name), vec![9..16]);
    }

    #[test]
    fn nothing_is_highlighted_without_a_match() {
        assert!(highlighted("foto.jpg", "informe .pdf").is_empty());
    }

    #[test]
    fn the_path_is_the_folder_and_the_name() {
        let folder: Arc<Path> = Path::new("/inventada").into();
        let found = Found::new(folder.clone(), "a.txt".into(), 3, UNIX_EPOCH);
        assert_eq!(found.name, "a.txt");
        assert_eq!(found.path(), folder.join("a.txt"));
    }
}

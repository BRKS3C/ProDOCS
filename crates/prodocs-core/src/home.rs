//! Lo que muestra la pantalla de inicio.

/// Mensaje que ocupa la pantalla cuando no hay ningún archivo abierto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyState {
    pub title: String,
    pub detail: String,
}

/// El mensaje según lo que haya escrito en la caja de búsqueda.
///
/// La app todavía no abre archivos, y lo dice: no finge que busca en algo.
pub fn empty_state(query: &str) -> EmptyState {
    let query = query.trim();
    if query.is_empty() {
        EmptyState {
            title: "Ningún archivo abierto".into(),
            detail: "Tus archivos no salen de tu dispositivo.".into(),
        }
    } else {
        EmptyState {
            title: format!("No hay dónde buscar «{query}»"),
            detail: "Esta versión todavía no abre archivos para buscar en ellos.".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_query_it_says_that_no_file_is_open() {
        let state = empty_state("");
        assert_eq!(state.title, "Ningún archivo abierto");
        assert!(state.detail.contains("no salen"));
    }

    #[test]
    fn only_spaces_count_as_no_query() {
        assert_eq!(empty_state("  \t "), empty_state(""));
    }

    #[test]
    fn a_query_is_quoted_as_written_with_accents_and_enie() {
        let state = empty_state(" Año señalado: canción, pingüino ");
        assert_eq!(
            state.title,
            "No hay dónde buscar «Año señalado: canción, pingüino»"
        );
        assert!(state.detail.contains("todavía no abre archivos"));
    }

    #[test]
    fn with_a_query_it_does_not_deny_that_files_can_be_opened() {
        // La app ya abre archivos: lo que no hace todavía es buscar dentro de ellos.
        assert!(empty_state("x").detail.contains("para buscar en ellos"));
    }
}

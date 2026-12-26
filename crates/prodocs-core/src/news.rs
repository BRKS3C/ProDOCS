//! Las novedades de cada versión: van dentro de la app y son también las notas publicadas.

use crate::update::Version;

/// La última versión que no apuntaba qué novedades se habían visto.
const LAST_WITHOUT_RECORD: Version = Version::new(0, 9, 0);

/// El apartado de una versión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub version: Version,
    pub items: Vec<String>,
}

/// Los apartados `## X.Y.Z` de `notes`, con sus puntos (`- …`). Un punto puede seguir en las
/// líneas de abajo, si van sangradas.
fn sections(notes: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut inside = false;
    for line in notes.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            let version = Version::parse(title.trim());
            inside = version.is_some();
            sections.extend(version.map(|version| Section {
                version,
                items: Vec::new(),
            }));
        } else if inside && let Some(section) = sections.last_mut() {
            if let Some(item) = line.strip_prefix("- ") {
                section.items.push(item.trim().to_owned());
            } else if line.starts_with(' ')
                && !line.trim().is_empty()
                && let Some(item) = section.items.last_mut()
            {
                item.push(' ');
                item.push_str(line.trim());
            }
        }
    }
    sections
}

/// Lo que hay que contar al abrir la versión `current`, de la más nueva a la más antigua: lo de
/// las versiones posteriores a `seen`, la última cuyas novedades se vieron. Sin nada apuntado,
/// `updated` distingue una instalación nueva de la que llega de una versión que no apuntaba.
pub fn unseen(notes: &str, seen: Option<Version>, current: Version, updated: bool) -> Vec<Section> {
    let Some(since) = seen.or_else(|| updated.then_some(LAST_WITHOUT_RECORD)) else {
        return Vec::new();
    };
    let mut news: Vec<Section> = sections(notes)
        .into_iter()
        .filter(|section| section.version > since && section.version <= current)
        .filter(|section| !section.items.is_empty())
        .collect();
    news.sort_by_key(|section| std::cmp::Reverse(section.version));
    news
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    const NOTES: &str = "# Novedades

Un apartado por versión; lo de fuera de los apartados no se enseña.
- ni siquiera esto

## 0.12.0

- Doce.

## 0.11.0
- Once, primera.
- Once, segunda, que sigue
  en la línea de abajo.

## 0.10.0
- Diez.

## 0.9.0
- Nueve.
";

    fn told(seen: Option<&str>, current: &str, updated: bool) -> Vec<String> {
        unseen(NOTES, seen.map(v), v(current), updated)
            .into_iter()
            .map(|section| section.version.to_string())
            .collect()
    }

    #[test]
    fn a_new_install_is_told_nothing() {
        assert!(told(None, "0.11.0", false).is_empty());
    }

    #[test]
    fn after_updating_it_is_told_what_is_new() {
        assert_eq!(told(Some("0.10.0"), "0.11.0", true), ["0.11.0"]);
    }

    #[test]
    fn if_versions_were_skipped_all_the_missing_ones_are_told_newest_first() {
        assert_eq!(
            told(Some("0.9.0"), "0.12.0", true),
            ["0.12.0", "0.11.0", "0.10.0"]
        );
    }

    // Las notas pueden llevar ya apartados de versiones que aún no son la instalada.
    #[test]
    fn nothing_later_than_the_installed_version_is_told() {
        assert_eq!(told(Some("0.9.0"), "0.10.0", true), ["0.10.0"]);
    }

    #[test]
    fn what_has_been_seen_is_not_told_again() {
        for seen in ["0.11.0", "0.12.0"] {
            assert!(told(Some(seen), "0.11.0", true).is_empty(), "{seen}");
        }
    }

    // Hasta la 0.9.0 no se apuntaba qué se había visto: quien llega de ella no tiene nada
    // apuntado, pero Android sí sabe que la app se ha instalado encima de otra.
    #[test]
    fn coming_from_a_version_that_kept_no_record_still_tells() {
        assert_eq!(told(None, "0.10.0", true), ["0.10.0"]);
        assert_eq!(told(None, "0.11.0", true), ["0.11.0", "0.10.0"]);
    }

    #[test]
    fn each_section_has_its_items() {
        let sections = unseen(NOTES, Some(v("0.10.0")), v("0.11.0"), true);
        assert_eq!(
            sections[0].items,
            [
                "Once, primera.",
                "Once, segunda, que sigue en la línea de abajo."
            ]
        );
    }

    #[test]
    fn what_is_not_a_version_section_is_ignored() {
        let notes = "## Próximamente\n- No.\n## 0.11.0\r\n- Sí.\r\n## \n- No.";
        let sections = unseen(notes, Some(v("0.10.0")), v("0.11.0"), true);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].items, ["Sí."]);
    }
}

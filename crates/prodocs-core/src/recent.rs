//! Los archivos abiertos hace poco: el inicio los enseña para volver a ellos sin elegirlos otra
//! vez.

use serde_json::{Value, json};

use crate::search::contains;

/// Cuántos se recuerdan. Android, además, limita los permisos que se pueden conservar.
pub const MAX: usize = 10;

/// De dónde se vuelve a leer un archivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// La dirección con la que lo entregó Android, cuyo permiso se conserva.
    Uri(String),
    /// Quien lo entregó no deja volver a leerlo: hay una copia en la carpeta propia, con este
    /// nombre.
    Copy(String),
    /// Se encontró al buscar en el teléfono: se vuelve a leer por su ruta.
    Path(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recent {
    pub source: Source,
    pub name: String,
    pub size: u64,
}

/// La lista, del último abierto al más antiguo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recents {
    items: Vec<Recent>,
}

impl Recents {
    pub fn items(&self) -> &[Recent] {
        &self.items
    }

    /// Pone `entry` arriba, quitando la que ya hubiera del mismo origen. Devuelve las que dejan de
    /// recordarse, para soltar su permiso o borrar su copia.
    pub fn add(&mut self, entry: Recent) -> Vec<Recent> {
        self.items.retain(|item| item.source != entry.source);
        self.items.insert(0, entry);
        self.items.split_off(self.items.len().min(MAX))
    }

    /// Quita la que ocupa el lugar `index` y la devuelve.
    pub fn remove(&mut self, index: usize) -> Option<Recent> {
        (index < self.items.len()).then(|| self.items.remove(index))
    }

    /// Los lugares de las que tienen `query` en el nombre, sin distinguir mayúsculas ni tildes.
    /// Sin nada que buscar, todas.
    pub fn matching(&self, query: &str) -> Vec<usize> {
        let query = query.trim();
        (0..self.items.len())
            .filter(|&at| query.is_empty() || contains(&self.items[at].name, query))
            .collect()
    }

    pub fn to_json(&self) -> String {
        let items: Vec<Value> = self
            .items
            .iter()
            .map(|item| {
                let (kind, source) = match &item.source {
                    Source::Uri(uri) => ("uri", uri),
                    Source::Copy(copy) => ("copy", copy),
                    Source::Path(path) => ("path", path),
                };
                json!({ kind: source, "name": item.name, "size": item.size })
            })
            .collect();
        Value::from(items).to_string()
    }

    /// Lo que no se entienda se descarta: un archivo estropeado no puede impedir abrir la app.
    pub fn from_json(text: &str) -> Recents {
        let Ok(Value::Array(items)) = serde_json::from_str(text) else {
            return Recents::default();
        };
        let mut items: Vec<Recent> = items.iter().filter_map(read).collect();
        items.truncate(MAX);
        Recents { items }
    }
}

fn read(item: &Value) -> Option<Recent> {
    let text = |key| item.get(key).and_then(Value::as_str);
    let source = match (text("uri"), text("copy"), text("path")) {
        (Some(uri), None, None) => Source::Uri(uri.to_owned()),
        // Solo un nombre suelto: nada que salga de su carpeta.
        (None, Some(copy), None) if is_copy_name(copy) => Source::Copy(copy.to_owned()),
        (None, None, Some(path)) if is_path(path) => Source::Path(path.to_owned()),
        _ => return None,
    };
    Some(Recent {
        source,
        name: text("name")?.to_owned(),
        size: item.get("size")?.as_u64()?,
    })
}

/// Si `source` es la ruta de un archivo y no una dirección de Android, que nunca empieza por
/// barra.
pub fn is_path(source: &str) -> bool {
    source.starts_with('/')
}

fn is_copy_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// El nombre de la copia de un archivo: igual si el nombre y el contenido son iguales, para no
/// guardar dos veces lo mismo.
pub fn copy_name(name: &str, bytes: &[u8]) -> String {
    // FNV-1a: corta, sin dependencias y la misma en todas las versiones.
    let hash = |bytes: &[u8]| {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    };
    format!(
        "{:016x}-{:016x}-{}",
        hash(name.as_bytes()),
        hash(bytes),
        bytes.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uri(n: usize) -> Recent {
        Recent {
            source: Source::Uri(format!("content://docs/{n}")),
            name: format!("archivo {n}.txt"),
            size: n as u64,
        }
    }

    fn names(list: &Recents) -> Vec<&str> {
        list.items().iter().map(|item| item.name.as_str()).collect()
    }

    #[test]
    fn a_file_of_the_phone_is_remembered_by_its_path() {
        let mut recents = Recents::default();
        recents.add(Recent {
            source: Source::Path("/storage/emulated/0/Download/a.csv".into()),
            name: "a.csv".into(),
            size: 3,
        });
        assert_eq!(Recents::from_json(&recents.to_json()), recents);
    }

    #[test]
    fn a_path_that_is_not_absolute_is_dropped() {
        let text = r#"[{"path":"suelto.txt","name":"suelto.txt","size":1}]"#;
        assert_eq!(Recents::from_json(text), Recents::default());
    }

    #[test]
    fn the_last_one_opened_goes_first() {
        let mut list = Recents::default();
        assert!(list.add(uri(1)).is_empty());
        assert!(list.add(uri(2)).is_empty());
        assert_eq!(names(&list), ["archivo 2.txt", "archivo 1.txt"]);
    }

    #[test]
    fn opening_one_again_moves_it_up_without_repeating_it() {
        let mut list = Recents::default();
        list.add(uri(1));
        list.add(uri(2));
        let renamed = Recent {
            name: "otro nombre.txt".into(),
            size: 99,
            ..uri(1)
        };
        // Es el mismo origen: no se suelta nada, que se sigue usando.
        assert!(list.add(renamed.clone()).is_empty());
        assert_eq!(list.items(), [renamed, uri(2)]);
    }

    #[test]
    fn only_the_last_ones_are_kept_and_the_others_are_handed_back() {
        let mut list = Recents::default();
        for n in 0..MAX {
            assert!(list.add(uri(n)).is_empty());
        }
        assert_eq!(list.add(uri(MAX)), [uri(0)]);
        assert_eq!(list.items().len(), MAX);
        assert_eq!(list.items()[0], uri(MAX));
    }

    #[test]
    fn one_can_be_removed() {
        let mut list = Recents::default();
        list.add(uri(1));
        list.add(uri(2));
        assert_eq!(list.remove(1), Some(uri(1)));
        assert_eq!(list.items(), [uri(2)]);
        assert_eq!(list.remove(5), None);
    }

    #[test]
    fn the_search_looks_at_the_name_ignoring_case_and_accents() {
        let mut list = Recents::default();
        for name in ["Nómina año 2026.pdf", "cuadrante.xlsx", "NOMINA.txt"] {
            list.add(Recent {
                source: Source::Uri(name.into()),
                name: name.into(),
                size: 1,
            });
        }
        // Del último al primero: NOMINA, cuadrante, Nómina.
        assert_eq!(list.matching("nomina"), [0, 2]);
        assert_eq!(list.matching("ANO"), [2]);
        assert_eq!(list.matching("  "), [0, 1, 2]);
        assert_eq!(list.matching("zzz"), Vec::<usize>::new());
    }

    #[test]
    fn the_list_is_saved_and_read_back_as_it_was() {
        let mut list = Recents::default();
        list.add(uri(1));
        list.add(Recent {
            source: Source::Copy("0a1b".into()),
            name: "comillas \" barra \\ salto \n y ñ.csv".into(),
            size: u64::from(u32::MAX) + 7,
        });
        assert_eq!(Recents::from_json(&list.to_json()), list);
        assert_eq!(
            Recents::from_json(&Recents::default().to_json()),
            Recents::default()
        );
    }

    #[test]
    fn a_damaged_list_is_ignored_instead_of_failing() {
        for text in [
            "",
            "no es json",
            "{}",
            "[1,2]",
            r#"[{"name":"sin origen","size":1}]"#,
        ] {
            assert_eq!(Recents::from_json(text), Recents::default(), "{text}");
        }
        // Lo que sí se entiende, se conserva.
        let mixed = r#"[{"uri":"content://a","name":"a","size":1},{"size":2}]"#;
        assert_eq!(Recents::from_json(mixed).items().len(), 1);
    }

    #[test]
    fn a_copy_cannot_point_outside_its_folder() {
        for name in ["../datos", "a/b", "a\\b", "", ".."] {
            let text = format!(
                r#"[{{"copy":{},"name":"x","size":1}}]"#,
                serde_json::Value::from(name)
            );
            assert_eq!(Recents::from_json(&text), Recents::default(), "{name}");
        }
    }

    #[test]
    fn the_same_file_gets_the_same_copy_and_a_different_one_another() {
        let first = copy_name("a.txt", b"hola");
        assert_eq!(first, copy_name("a.txt", b"hola"));
        assert_ne!(first, copy_name("a.txt", b"adios"));
        assert_ne!(first, copy_name("b.txt", b"hola"));
        assert!(first.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    }
}

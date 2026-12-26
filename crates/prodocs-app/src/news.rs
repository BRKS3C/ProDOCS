//! Tras actualizarse, la app cuenta una vez qué ha cambiado. Qué toca contar lo decide
//! `prodocs_core::news`; aquí se enseña y se apunta lo que ya se ha visto.

use std::fs;
use std::path::Path;

use prodocs_core::news::{Section, unseen};
use prodocs_core::update::Version;
use slint::ComponentHandle;

use crate::{MainWindow, NewsData};

/// Las novedades que lleva esta app.
pub const NOTES: &str = include_str!("../novedades.md");
/// La última versión cuyas novedades se han visto, en la carpeta propia.
const SEEN: &str = "novedades-vistas";

/// Pone en `ui` las novedades pendientes, si las hay. Se dan por vistas al cerrarlas. `updated`:
/// la app se ha instalado encima de otra versión.
pub fn show(ui: &MainWindow, folder: &Path, notes: &str, current: Version, updated: bool) {
    let file = folder.join(SEEN);
    let seen = fs::read_to_string(&file)
        .ok()
        .and_then(|text| Version::parse(text.trim()));
    let news = unseen(notes, seen, current, updated);
    if news.is_empty() {
        if seen != Some(current) {
            remember(&file, current);
        }
        return;
    }
    let data = ui.global::<NewsData>();
    data.set_title(title(&news).into());
    data.set_text(text(&news).into());
    data.on_seen(move || remember(&file, current));
}

fn remember(file: &Path, version: Version) {
    if let Err(error) = fs::write(file, version.to_string()) {
        log::warn!("no se puede apuntar lo ya visto: {:?}", error.kind());
    }
}

fn title(news: &[Section]) -> String {
    match news {
        [only] => format!("Novedades de la versión {}", only.version),
        _ => "Novedades".to_owned(),
    }
}

/// Un punto por línea; si son varias versiones, cada una con su número.
fn text(news: &[Section]) -> String {
    let blocks: Vec<String> = news
        .iter()
        .map(|section| {
            let mut lines = Vec::new();
            if news.len() > 1 {
                lines.push(format!("Versión {}", section.version));
            }
            lines.extend(section.items.iter().map(|item| format!("• {item}")));
            lines.join("\n")
        })
        .collect();
    blocks.join("\n\n")
}

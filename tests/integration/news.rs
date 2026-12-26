//! Las novedades se escriben una sola vez, en `crates/prodocs-app/novedades.md`: la app las
//! enseña tras actualizarse y de ahí salen las notas de cada versión publicada.

use std::fs;
use std::path::{Path, PathBuf};

use prodocs_core::news::unseen;
use prodocs_core::update::Version;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn notes() -> String {
    fs::read_to_string(root().join("crates/prodocs-app/novedades.md"))
        .expect("faltan las novedades")
}

/// Los puntos del apartado de la versión actual.
fn of_this_version() -> Vec<String> {
    let current = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    // Como si nunca se hubiera visto ninguna.
    unseen(&notes(), Version::parse("0.0.0"), current, true)
        .into_iter()
        .find(|section| section.version == current)
        .map(|section| section.items)
        .unwrap_or_default()
}

#[test]
fn la_version_actual_tiene_sus_novedades() {
    assert!(
        !of_this_version().is_empty(),
        "falta el apartado «## {}» en novedades.md",
        env!("CARGO_PKG_VERSION")
    );
}

#[test]
fn las_novedades_no_dicen_con_que_esta_hecha_la_app() {
    let notes = notes().to_lowercase();
    for name in ["slint", "rust", "skia"] {
        assert!(!notes.contains(name), "se nombra «{name}»");
    }
}

/// `tools/news.ps1` da a `publish-release.ps1` las notas de la versión.
#[cfg(windows)]
mod script {
    use std::process::Command;

    fn section(version: &str) -> Option<String> {
        let output = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(super::root().join("tools/news.ps1"))
            .args(["-Version", version])
            .output()
            .expect("no se pudo ejecutar PowerShell");
        output
            .status
            .success()
            .then(|| String::from_utf8(output.stdout).expect("sale en UTF-8"))
    }

    #[test]
    fn las_notas_publicadas_son_las_que_ensena_la_app() {
        let text = section(env!("CARGO_PKG_VERSION")).expect("no hay notas de esta versión");
        let published: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix("- "))
            .map(str::trim)
            .collect();
        assert_eq!(published, super::of_this_version());
    }

    #[test]
    fn sin_apartado_no_hay_notas_que_publicar() {
        assert_eq!(section("99.0.0"), None);
    }
}

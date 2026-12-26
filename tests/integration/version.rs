//! La versión de la app se escribe solo en `Cargo.toml`, y de ella salen el nombre y el número de
//! versión de Android. Android solo deja instalar una versión encima de otra si el número es
//! mayor, así que tiene que crecer siempre.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn el_manifiesto_no_repite_la_version() {
    let manifest = fs::read_to_string(root().join("crates/prodocs-app/AndroidManifest.xml"))
        .expect("falta el manifiesto");
    for attribute in ["android:versionCode", "android:versionName"] {
        assert!(
            !manifest.contains(attribute),
            "{attribute} está en el manifiesto: la versión solo se escribe en Cargo.toml"
        );
    }
}

/// `tools/version.ps1` es de PowerShell, como el resto de guiones de empaquetado.
#[cfg(windows)]
mod script {
    use std::process::Command;

    /// Lo que escribe `tools/version.ps1` («0.2.0 200»), o `None` si lo rechaza.
    fn version(arguments: &[&str]) -> Option<String> {
        let output = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(super::root().join("tools/version.ps1"))
            .args(arguments)
            .output()
            .expect("no se pudo ejecutar PowerShell");
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    fn code(name: &str) -> u32 {
        let line = version(&["-Version", name])
            .unwrap_or_else(|| panic!("tools/version.ps1 rechaza {name}"));
        let (printed, code) = line.split_once(' ').expect("se esperaba «nombre número»");
        assert_eq!(printed, name);
        code.parse().expect("el número de versión no es un número")
    }

    #[test]
    fn el_numero_de_version_siempre_crece() {
        // mayor·10000 + menor·100 + parche.
        let versions = [
            ("0.1.0", 100),
            ("0.2.0", 200),
            ("0.2.1", 201),
            ("0.10.0", 1000),
            ("0.99.99", 9999),
            ("1.0.0", 10000),
            ("12.3.4", 120304),
        ];
        for (name, expected) in versions {
            assert_eq!(code(name), expected, "número de {name}");
        }
    }

    #[test]
    fn no_vale_una_version_que_romperia_el_orden() {
        // Con 100 en un tramo, 0.1.100 y 0.2.0 tendrían el mismo número.
        for name in ["0.100.0", "0.1.100", "1.2", "1.2.3-beta", "v1.2.3", "0.0.0"] {
            assert_eq!(version(&["-Version", name]), None, "{name} se ha aceptado");
        }
    }

    #[test]
    fn sin_decirle_ninguna_toma_la_de_cargo_toml() {
        // Este crate tiene la versión del espacio de trabajo, la misma que la app.
        let app = super::root().join("crates/prodocs-app");
        let line = version(&["-CrateDir", app.to_str().unwrap()])
            .expect("tools/version.ps1 no lee la versión de la app");
        let name = env!("CARGO_PKG_VERSION");
        assert_eq!(line, format!("{name} {}", code(name)));
    }
}

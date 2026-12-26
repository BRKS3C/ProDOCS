//! Lo que se publica cumple las licencias de lo que lleva dentro: `THIRD_PARTY_NOTICES.md` nombra
//! todo lo que acaba en el APK y la página de descarga lleva la insignia que pide Slint.
//!
//! Si el primer test falla tras cambiar las dependencias, rehacer los avisos con
//! `tools/third-party-notices.ps1`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

fn read(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    fs::read_to_string(root.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// Las crates (nombre y versión) que acaban en la librería de Android para esa arquitectura.
fn linked_crates(target: &str) -> BTreeSet<String> {
    let output = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["tree", "--locked", "-p", "prodocs-app", "--target", target])
        // Sin las macros: se ejecutan al compilar y no van en el APK.
        .args(["-e", "normal,no-proc-macro", "--prefix", "none"])
        .args(["--format", "{p}"])
        .output()
        .expect("no se pudo ejecutar cargo tree");
    assert!(
        output.status.success(),
        "cargo tree: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (name, version) = (words.next()?, words.next()?.strip_prefix('v')?);
            (!name.starts_with("prodocs")).then(|| format!("{name} {version}"))
        })
        .collect()
}

#[test]
fn cada_crate_del_apk_sale_en_los_avisos_de_terceros() {
    let notices = read("THIRD_PARTY_NOTICES.md");
    let listed: BTreeSet<String> = notices
        .lines()
        .filter_map(|line| {
            let mut words = line.strip_prefix("- ")?.split_whitespace();
            Some(format!("{} {}", words.next()?, words.next()?))
        })
        .collect();

    let mut linked = linked_crates("aarch64-linux-android");
    linked.extend(linked_crates("x86_64-linux-android"));
    assert!(
        linked.iter().any(|name| name.starts_with("slint ")),
        "cargo tree no ha listado las dependencias: {linked:?}"
    );

    let missing: Vec<&String> = linked.difference(&listed).collect();
    assert!(
        missing.is_empty(),
        "faltan en THIRD_PARTY_NOTICES.md (tools/third-party-notices.ps1): {missing:#?}"
    );
}

#[test]
fn los_avisos_llevan_lo_que_va_dentro_sin_ser_una_crate() {
    let notices = read("THIRD_PARTY_NOTICES.md");
    // Skia, las bibliotecas que compila dentro y lo que pone el NDK de Android.
    for heading in [
        "Skia",
        "FreeType",
        "libjpeg-turbo",
        "libpng",
        "zlib",
        "Expat",
        "Wuffs",
        "skcms",
        "Vulkan Memory Allocator",
        "cpu-features",
        "libc++",
        "Biblioteca estándar de Rust",
    ] {
        assert!(
            notices
                .lines()
                .any(|line| line.starts_with("## ") && line.contains(heading)),
            "falta el apartado de {heading}"
        );
    }
    // Las frases que FreeType y libjpeg piden poner en la documentación.
    assert!(notices.contains("The FreeType Project (www.freetype.org)"));
    assert!(notices.contains("based in part on the work of the Independent JPEG Group"));
}

#[test]
fn los_avisos_llevan_las_letras_y_tablas_que_dibujan_los_pdf() {
    let notices = read("THIRD_PARTY_NOTICES.md");
    // Van dentro de las crates de PDF con licencias distintas de la de la crate.
    for text in [
        "## Letras de los PDF",
        "PDFium Authors",
        "## Tablas de caracteres de los PDF",
        "Adobe",
        "## Perfiles de color de los PDF",
        "CC0",
    ] {
        assert!(notices.contains(text), "falta «{text}»");
    }
}

#[test]
fn la_pagina_de_descarga_lleva_la_insignia_de_slint_y_los_avisos() {
    let readme = read("README.md");
    assert!(readme.contains("MadeWithSlint-logo-whitebg.png"));
    assert!(readme.contains("(THIRD_PARTY_NOTICES.md)"));
    assert!(readme.contains("github.com/BRKS3C/ProDOCS/releases"));
}

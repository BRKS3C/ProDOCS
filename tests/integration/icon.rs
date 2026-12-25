//! La app tiene icono propio: el manifiesto lo declara, sus recursos existen y la página de
//! descarga enseña el mismo dibujo.

use std::fs;
use std::path::{Path, PathBuf};

const APP: &str = "crates/prodocs-app";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn read(name: &str) -> String {
    fs::read_to_string(root().join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// Los valores de todos los atributos `name="…"` del texto, en orden.
fn attributes<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    xml.split(&format!(" {name}=\""))
        .skip(1)
        .map(|rest| &rest[..rest.find('"').expect("comillas sin cerrar")])
        .collect()
}

/// El atributo `android:drawable` del elemento `<tag …>`.
fn layer<'a>(icon: &'a str, tag: &str) -> &'a str {
    let start = icon
        .find(&format!("<{tag}"))
        .unwrap_or_else(|| panic!("el icono no tiene <{tag}>"));
    let element = &icon[start..start + icon[start..].find('>').expect("elemento sin cerrar")];
    element
        .split_once("android:drawable=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .unwrap_or_else(|| panic!("<{tag}> sin android:drawable"))
        .0
}

/// El texto del recurso `@drawable/nombre` o `@color/nombre`; falla si no existe.
fn resource(reference: &str) -> String {
    let (kind, name) = reference
        .strip_prefix('@')
        .and_then(|rest| rest.split_once('/'))
        .unwrap_or_else(|| panic!("no es una referencia a un recurso: {reference}"));
    match kind {
        "drawable" => read(&format!("{APP}/res/drawable/{name}.xml")),
        "color" => {
            let declaration = format!("<color name=\"{name}\">");
            fs::read_dir(root().join(APP).join("res/values"))
                .unwrap()
                .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
                .find(|values| values.contains(&declaration))
                .and_then(|values| {
                    let (_, rest) = values.split_once(&declaration)?;
                    Some(rest.split_once('<')?.0.to_owned())
                })
                .unwrap_or_else(|| panic!("falta el color {name}"))
        }
        _ => panic!("tipo de recurso inesperado: {reference}"),
    }
}

/// El XML del icono adaptativo que nombra ese atributo de `<application>`.
fn icon(attribute: &str) -> String {
    let manifest = read(&format!("{APP}/AndroidManifest.xml"));
    let application = &manifest[manifest.find("<application").unwrap()..];
    let application = &application[..application.find('>').unwrap()];
    let values = attributes(&application.replace('\n', " "), attribute)
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let name = values
        .first()
        .unwrap_or_else(|| panic!("<application> no declara {attribute}"))
        .strip_prefix("@mipmap/")
        .unwrap_or_else(|| panic!("{attribute} no es un @mipmap"));
    read(&format!("{APP}/res/mipmap-anydpi-v26/{name}.xml"))
}

#[test]
fn el_manifiesto_declara_un_icono_y_sus_recursos_existen() {
    for attribute in ["android:icon", "android:roundIcon"] {
        let icon = icon(attribute);
        assert!(
            icon.contains("<adaptive-icon"),
            "{attribute} no es adaptativo"
        );
        // Fondo, dibujo y capa de un solo color para los iconos temáticos.
        for tag in ["background", "foreground", "monochrome"] {
            assert!(!resource(layer(&icon, tag)).is_empty(), "{tag} vacío");
        }
    }
}

#[test]
fn la_pagina_de_descarga_ensena_el_logo_de_la_app() {
    let readme = read("README.md");
    let header = readme.split("\n## ").next().unwrap();
    assert!(
        header.contains("src=\"logo.svg\""),
        "el logo no está arriba del README"
    );

    // El mismo dibujo que el icono: el mismo fondo y los mismos trazos.
    let logo = read("logo.svg");
    let icon = icon("android:icon");
    let background = resource(layer(&icon, "background"));
    assert!(logo.contains(&format!("fill=\"{background}\"")));

    let drawing = resource(layer(&icon, "foreground"));
    let paths = attributes(&drawing.replace('\n', " "), "android:pathData")
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert!(!paths.is_empty(), "el dibujo no tiene trazos");
    for path in paths {
        assert!(
            logo.contains(&format!(" d=\"{path}\"")),
            "falta en el logo: {path}"
        );
    }
}

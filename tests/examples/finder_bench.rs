//! Mide el buscador de archivos del teléfono. Sin argumentos, lo que tarda cada letra con 100.000
//! nombres inventados; con una carpeta, lo que tarda en recorrerla (solo imprime recuentos).
//!
//! ```text
//! cargo run --release -p prodocs-tests --example finder_bench
//! cargo run --release -p prodocs-tests --example finder_bench -- <carpeta>
//! ```

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant, UNIX_EPOCH};

use prodocs_core::finder::{BATCH, Found, Index, Query, walk};

const FILES: usize = 100_000;
/// Cuántos resultados se enseñarían de golpe, cada uno con lo que coincide resaltado.
const SHOWN: usize = 50;

const WORDS: [&str; 24] = [
    "informe",
    "Nómina",
    "factura",
    "IMG",
    "Captura",
    "audio",
    "contrato",
    "Peña",
    "mayo",
    "horario",
    "cuadrante",
    "recibo",
    "foto",
    "VID",
    "documento",
    "Señalización",
    "escaneado",
    "copia",
    "final",
    "viaje",
    "receta",
    "presupuesto",
    "acta",
    "Canción",
];
const EXTENSIONS: [&str; 10] = [
    "pdf", "jpg", "xlsx", "docx", "mp4", "png", "txt", "zip", "opus", "xls",
];
const SEPARATORS: [&str; 4] = [" ", "_", "-", " de "];
const QUERIES: [&str; 4] = ["informe mayo .pdf", "nomina pena", ".xlsx", "a"];

/// Los mismos nombres en cada ejecución.
fn files() -> Vec<Found> {
    let mut state = 1_u64;
    let mut below = |limit: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % limit
    };
    let folders: Vec<Arc<Path>> = (0..400)
        .map(|n| Path::new("/storage/emulated/0").join(format!("carpeta {n}")))
        .map(Arc::from)
        .collect();
    (0..FILES)
        .map(|n| {
            let name = format!(
                "{}{}{} {n}.{}",
                WORDS[below(WORDS.len())],
                SEPARATORS[below(SEPARATORS.len())],
                WORDS[below(WORDS.len())],
                EXTENSIONS[below(EXTENSIONS.len())],
            );
            let modified = UNIX_EPOCH + Duration::from_secs(below(100_000_000) as u64);
            let folder = folders[below(folders.len())].clone();
            Found::new(folder, name.into(), n as u64, modified)
        })
        .collect()
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

fn letters() {
    let mut pending = files();
    let start = Instant::now();
    let mut index = Index::default();
    while !pending.is_empty() {
        let rest = pending.split_off(pending.len().min(BATCH));
        index.add(pending);
        pending = rest;
    }
    println!(
        "{FILES} nombres preparados en {:.1} ms",
        milliseconds(start.elapsed())
    );

    let mut worst = Duration::ZERO;
    for text in QUERIES {
        println!("\n«{text}»");
        for (at, c) in text.char_indices() {
            let typed = &text[..at + c.len_utf8()];
            // La mejor de cinco: lo que cuesta, sin lo que meta el resto del PC.
            let (time, found) = (0..5)
                .map(|_| {
                    let start = Instant::now();
                    let mut found = 0;
                    if let Some(query) = Query::new(typed) {
                        let hits = index.search(&query);
                        for &hit in hits.iter().take(SHOWN) {
                            black_box(query.highlights(&index.files()[hit].name));
                        }
                        found = hits.len();
                    }
                    (start.elapsed(), found)
                })
                .min()
                .unwrap();
            worst = worst.max(time);
            println!(
                "  {typed:<18} {found:>6} encontrados en {:>5.1} ms",
                milliseconds(time)
            );
        }
    }
    println!("\nLa letra más lenta: {:.1} ms", milliseconds(worst));
}

fn walking(folder: PathBuf) {
    let start = Instant::now();
    let mut found = 0;
    let mut batches = 0;
    walk(&[folder], &AtomicBool::new(false), |batch| {
        found += batch.len();
        batches += 1;
    });
    println!(
        "{found} archivos en {batches} tandas y {:.0} ms",
        milliseconds(start.elapsed())
    );
}

fn main() {
    match std::env::args_os().nth(1) {
        Some(folder) => walking(folder.into()),
        None => letters(),
    }
}

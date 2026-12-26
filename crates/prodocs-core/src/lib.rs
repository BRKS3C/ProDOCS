//! La lógica de ProDOCS, sin nada de Android: se prueba en el PC con `cargo test`.

pub mod archive;
pub mod book;
pub mod content;
pub mod csv;
pub mod detect;
pub mod document;
pub mod docx;
pub mod edit;
pub mod finder;
pub mod grid;
pub mod hex;
pub mod home;
pub mod local;
pub mod markdown;
pub mod news;
pub mod pdf;
pub mod picture;
pub mod recent;
pub mod rich;
#[cfg(test)]
mod sample;
pub mod save;
pub mod search;
pub mod table;
pub mod text;
pub mod update;
pub mod view;
pub mod xlsx;

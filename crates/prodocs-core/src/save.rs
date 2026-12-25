//! Guardar sobre un archivo que ya existe. Lo de Android (abrirlo y vaciarlo) lo pone la app.

use std::io;

/// Cambia el contenido de un archivo por `new`. `write` lo vacía y escribe lo que se le da. Si no
/// puede con lo nuevo, se intenta dejar `old`, lo que había, para no perder el archivo.
pub fn replace_content(
    mut write: impl FnMut(&[u8]) -> io::Result<()>,
    new: &[u8],
    old: &[u8],
) -> io::Result<()> {
    write(new).inspect_err(|_| {
        // Si tampoco se puede, el error que cuenta sigue siendo el primero.
        let _ = write(old);
    })
}

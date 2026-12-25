//! Guardar sobre un archivo que ya existe. Lo de Android (abrirlo y vaciarlo) lo pone la app.

use std::io;

/// Si se puede escribir en el archivo que entrega otra app. `permission`: ha dado permiso para
/// escribir. `declared`: lo que dice el proveedor del documento, si es un documento y lo dice.
/// `opens`: intenta abrirlo para escribir sin cambiar nada.
///
/// El permiso no basta: el selector de Android lo da aunque el proveedor no deje escribir (Proton
/// Drive solo deja leer). Y lo que declara tampoco: Android 17 deja escribir en sus «Documentos»
/// sin declararlo, así que un «no» se comprueba.
pub fn can_write(permission: bool, declared: Option<bool>, opens: impl FnOnce() -> bool) -> bool {
    permission && (declared != Some(false) || opens())
}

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

#[cfg(test)]
mod tests {
    use super::can_write;

    fn not_tried() -> bool {
        panic!("no hace falta abrirlo para escribir");
    }

    #[test]
    fn sin_permiso_no_se_puede_ni_se_intenta() {
        for declared in [None, Some(true), Some(false)] {
            assert!(!can_write(false, declared, not_tried), "{declared:?}");
        }
    }

    #[test]
    fn con_permiso_se_puede_si_el_proveedor_no_dice_que_no() {
        assert!(can_write(true, None, not_tried));
        assert!(can_write(true, Some(true), not_tried));
    }

    #[test]
    fn si_el_proveedor_dice_que_no_se_comprueba() {
        // Proton Drive: dice que no y no deja abrir para escribir.
        assert!(!can_write(true, Some(false), || false));
        // Los «Documentos» de Android 17: dicen que no, pero dejan.
        assert!(can_write(true, Some(false), || true));
    }
}

//! Pintado sin dependencias de Android, para poder probarlo en el PC con `cargo test`.

use std::mem::MaybeUninit;

/// Rellena con `color` todos los píxeles RGBA (8 bits por canal) de una línea.
pub fn fill_line(line: &mut [MaybeUninit<u8>], color: [u8; 4]) {
    for pixel in line.chunks_exact_mut(color.len()) {
        for (byte, value) in pixel.iter_mut().zip(color) {
            byte.write(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rellena_todos_los_pixeles_de_la_linea_con_el_color() {
        let mut line = [MaybeUninit::new(0u8); 12];

        fill_line(&mut line, [1, 2, 3, 4]);

        // SAFETY: el array se creó inicializado.
        let bytes = line.map(|byte| unsafe { byte.assume_init() });
        assert_eq!(bytes, [1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4]);
    }
}

//! La vista hexadecimal: cada fila, unos cuantos bytes con su posición, en hexadecimal y como
//! letras. No prepara nada: cada fila se escribe al mostrarla.

use std::fmt::Write;

/// Cuántos bytes por fila caben en una pantalla de `width` caracteres, contando la posición.
pub fn bytes_per_row(width: usize) -> usize {
    // Lo que ocupa una fila: la posición, dos huecos y lo que escribe `text`.
    [16, 8]
        .into_iter()
        .find(|&per_row| 4 * per_row + 12 <= width)
        .unwrap_or(4)
}

pub fn rows(length: usize, per_row: usize) -> usize {
    length.div_ceil(per_row)
}

/// La posición del primer byte de la fila, como `0000001F`.
pub fn position(row: usize, per_row: usize) -> String {
    format!("{:08X}", row.saturating_mul(per_row))
}

/// Los bytes de la fila en hexadecimal y, al lado, como letras.
pub fn text(bytes: &[u8], row: usize, per_row: usize) -> String {
    let start = row.saturating_mul(per_row).min(bytes.len());
    let chunk = &bytes[start..bytes.len().min(start + per_row)];
    let mut out = String::with_capacity(per_row * 5);
    for at in 0..per_row {
        if at > 0 {
            out.push(' ');
            // Un hueco en medio ayuda a contar; con cuatro no hace falta.
            if per_row >= 8 && at == per_row / 2 {
                out.push(' ');
            }
        }
        match chunk.get(at) {
            Some(byte) => {
                let _ = write!(out, "{byte:02X}");
            }
            None => out.push_str("  "),
        }
    }
    out.push_str("  ");
    out.extend(chunk.iter().map(|&byte| {
        if byte.is_ascii_graphic() || byte == b' ' {
            char::from(byte)
        } else {
            '·'
        }
    }));
    out
}

/// Las filas (en orden) con algo de lo buscado: el texto, sin distinguir mayúsculas, o los bytes
/// escritos en hexadecimal (`ff d8`). `None` si no se busca nada.
pub fn matching_rows(bytes: &[u8], query: &str, per_row: usize) -> Option<Vec<usize>> {
    let query = query.trim();
    let text = query.as_bytes();
    let first = text.first()?.to_ascii_lowercase();
    let digits = hexadecimal(query);
    let mut found = Vec::new();
    let mut next_row = 0;
    for at in 0..bytes.len() {
        let rest = &bytes[at..];
        let mut length = 0;
        if rest[0].to_ascii_lowercase() == first
            && rest
                .get(..text.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(text))
        {
            length = text.len();
        }
        if let Some(digits) = &digits
            && rest.starts_with(digits)
        {
            length = length.max(digits.len());
        }
        if length > 0 {
            let last = (at + length - 1) / per_row;
            found.extend(next_row.max(at / per_row)..=last);
            next_row = next_row.max(last + 1);
        }
    }
    Some(found)
}

/// Los bytes que escribe `query` en hexadecimal (`FFD8`, `ff d8`), si es eso lo que parece.
fn hexadecimal(query: &str) -> Option<Vec<u8>> {
    let digits: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.is_empty() || !digits.len().is_multiple_of(2) {
        return None;
    }
    digits
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let value = pair[0].to_digit(16)? * 16 + pair[1].to_digit(16)?;
            u8::try_from(value).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_bytes_as_fit_on_the_screen() {
        // Móvil de pie, móvil tumbado y una pantalla muy estrecha.
        assert_eq!(bytes_per_row(49), 8);
        assert_eq!(bytes_per_row(110), 16);
        assert_eq!(bytes_per_row(30), 4);
        assert_eq!(bytes_per_row(0), 4);
        // Lo que se escribe cabe.
        let bytes = [0xAB; 64];
        for width in 27..200 {
            let per_row = bytes_per_row(width);
            let line = position(0, per_row).len() + 2 + text(&bytes, 0, per_row).chars().count();
            assert!(line <= width, "{width}: {line}");
        }
    }

    #[test]
    fn a_row_shows_position_bytes_and_letters() {
        let bytes = b"Hello World!\x00\x01\xFF\x7F~ ";
        assert_eq!(rows(bytes.len(), 8), 3);
        assert_eq!(position(0, 8), "00000000");
        assert_eq!(position(2, 8), "00000010");
        assert_eq!(text(bytes, 0, 8), "48 65 6C 6C  6F 20 57 6F  Hello Wo");
        assert_eq!(text(bytes, 1, 8), "72 6C 64 21  00 01 FF 7F  rld!····");
    }

    #[test]
    fn the_last_row_is_padded_so_the_letters_line_up() {
        let bytes = b"abcdefghij";
        assert_eq!(rows(10, 8), 2);
        assert_eq!(text(bytes, 1, 8), "69 6A                     ij");
        assert_eq!(text(bytes, 1, 8).find("ij"), text(bytes, 0, 8).find("abc"));
        assert_eq!(rows(0, 8), 0);
        assert_eq!(rows(8, 8), 1);
    }

    #[test]
    fn text_is_found_without_minding_case() {
        let mut bytes = vec![0; 100];
        bytes[40..44].copy_from_slice(b"ProD");
        for query in ["prod", "PROD", " ProD "] {
            assert_eq!(matching_rows(&bytes, query, 8), Some(vec![5]), "{query}");
        }
    }

    #[test]
    fn a_match_across_two_rows_shows_both() {
        let mut bytes = vec![0; 100];
        bytes[6..10].copy_from_slice(b"hola");
        assert_eq!(matching_rows(&bytes, "hola", 8), Some(vec![0, 1]));
    }

    #[test]
    fn bytes_can_be_searched_in_hexadecimal() {
        let mut bytes = vec![0; 100];
        bytes[17..20].copy_from_slice(&[0xFF, 0xD8, 0xFF]);
        for query in ["ff d8", "FFD8", "ff d8 ff"] {
            assert_eq!(matching_rows(&bytes, query, 8), Some(vec![2]), "{query}");
        }
    }

    // «cafe» son también dos bytes: se buscan las dos cosas.
    #[test]
    fn what_looks_like_hexadecimal_is_searched_as_text_too() {
        let mut bytes = vec![0; 64];
        bytes[0..4].copy_from_slice(b"cafe");
        bytes[40..42].copy_from_slice(&[0xCA, 0xFE]);
        assert_eq!(matching_rows(&bytes, "cafe", 8), Some(vec![0, 5]));
    }

    #[test]
    fn accented_text_is_found_as_utf8() {
        let mut bytes = vec![0; 32];
        bytes[8..12].copy_from_slice("Año".as_bytes());
        assert_eq!(matching_rows(&bytes, "año", 8), Some(vec![1]));
    }

    #[test]
    fn nothing_found_or_nothing_searched() {
        let bytes = b"abc";
        assert_eq!(matching_rows(bytes, "zzz", 8), Some(vec![]));
        assert_eq!(matching_rows(bytes, "abcd", 8), Some(vec![]));
        assert_eq!(matching_rows(bytes, "", 8), None);
        assert_eq!(matching_rows(bytes, "  ", 8), None);
    }

    #[test]
    fn many_matches_give_each_row_once() {
        let bytes = vec![b'a'; 30];
        assert_eq!(matching_rows(&bytes, "aaa", 8), Some(vec![0, 1, 2, 3]));
    }
}

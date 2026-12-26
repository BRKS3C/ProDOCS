//! Cambiar un trozo de un archivo de texto sin tocar el resto: solo se codifica lo que cambia, y
//! lo demás conserva sus bytes, también los que no forman ninguna letra.

use std::fmt;
use std::io;
use std::ops::Range;

use crate::detect::Encoding;
use crate::text::{decode, encode};

/// Con más letras que estas a cada lado, emparejarlas una a una cuesta demasiada memoria.
const MATCH_LIMIT: usize = 16 * 1024 * 1024;

/// Lo que se edita de una vez: una línea sin su fin o, si es muy larga, un trozo de ella.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    pub text: String,
    /// El número de su línea, desde 1.
    pub line: usize,
    /// Es la línea entera.
    pub whole: bool,
    /// Sus bytes en el archivo.
    pub(crate) range: Range<usize>,
}

impl Fragment {
    /// El byte del archivo en el que empieza.
    pub fn start(&self) -> usize {
        self.range.start
    }
}

/// Por qué no se ha hecho un cambio.
#[derive(Debug)]
pub enum EditError {
    /// La codificación del archivo no tiene esa letra.
    CannotWrite {
        letter: char,
        encoding: Encoding,
    },
    Io(io::Error),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            EditError::CannotWrite { letter, encoding } => write!(
                f,
                "Este archivo está en {}, que no tiene la letra «{letter}».",
                encoding.name()
            ),
            EditError::Io(error) if error.kind() == io::ErrorKind::StorageFull => {
                f.write_str("No queda espacio en el móvil para el cambio.")
            }
            EditError::Io(_) => f.write_str("No se ha podido hacer el cambio."),
        }
    }
}

impl std::error::Error for EditError {}

impl From<io::Error> for EditError {
    fn from(error: io::Error) -> Self {
        EditError::Io(error)
    }
}

/// Una letra del archivo y los bytes con los que está escrita. Un fin de línea, sea como sea,
/// es una sola letra `\n`.
type Letter<'a> = (char, &'a [u8]);

fn letters(bytes: &[u8], encoding: Encoding) -> Vec<Letter<'_>> {
    let mut letters = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let (mut letter, length) = decode(bytes, at, encoding);
        let mut end = at + length;
        if letter == '\r' {
            letter = '\n';
            if end < bytes.len()
                && let ('\n', length) = decode(bytes, end, encoding)
            {
                end += length;
            }
        }
        letters.push((letter, &bytes[at..end]));
        at = end;
    }
    letters
}

/// Los bytes que sustituyen a `old` para que diga `text`. Los saltos de `text` se escriben como
/// `line_end`.
pub(crate) fn encode_change(
    old: &[u8],
    text: &str,
    encoding: Encoding,
    line_end: &str,
) -> Result<Vec<u8>, EditError> {
    let old = letters(old, encoding);
    let new: Vec<char> = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .collect();

    let start = old
        .iter()
        .zip(&new)
        .take_while(|((old, _), new)| old == *new)
        .count();
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|((old, _), new)| old == *new)
        .count();
    let (old_middle, new_middle) = (&old[start..old.len() - end], &new[start..new.len() - end]);

    let mut out = Vec::new();
    for (_, bytes) in &old[..start] {
        out.extend_from_slice(bytes);
    }
    let kept = originals(old_middle, new_middle, encoding);
    for (&letter, original) in new_middle.iter().zip(kept) {
        match original {
            Some(bytes) => out.extend_from_slice(bytes),
            None if letter == '\n' => {
                for letter in line_end.chars() {
                    encode(letter, encoding, &mut out);
                }
            }
            None => {
                if !encode(letter, encoding, &mut out) {
                    return Err(EditError::CannotWrite { letter, encoding });
                }
            }
        }
    }
    for (_, bytes) in &old[old.len() - end..] {
        out.extend_from_slice(bytes);
    }
    Ok(out)
}

/// Para cada letra de `new`, los bytes que ya tenía en `old`, si hacen falta: cuando hay bytes que
/// no se pueden volver a escribir desde la letra que se ve («�») o finales de línea, que pueden no
/// ser todos iguales.
fn originals<'a>(old: &[Letter<'a>], new: &[char], encoding: Encoding) -> Vec<Option<&'a [u8]>> {
    let mut kept = vec![None; new.len()];
    let mut written = Vec::new();
    let odd = old.iter().any(|&(letter, bytes)| {
        written.clear();
        letter == '\n' || !encode(letter, encoding, &mut written) || written != bytes
    });
    if !odd {
        return kept; // escribir las letras de nuevo da los mismos bytes
    }
    if old.len().saturating_mul(new.len()) > MATCH_LIMIT {
        // Se emparejan por orden los signos que no se entienden y los finales de línea.
        for wanted in ['\u{FFFD}', '\n'] {
            let mut same = old.iter().filter(|(letter, _)| *letter == wanted);
            for (kept, &letter) in kept.iter_mut().zip(new) {
                if letter == wanted {
                    *kept = same.next().map(|&(_, bytes)| bytes);
                }
            }
        }
        return kept;
    }
    // La mayor serie de letras comunes, en orden. `common[i][j]`: la de `old[i..]` y `new[j..]`.
    let width = new.len() + 1;
    let mut common = vec![0_u32; (old.len() + 1) * width];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            common[i * width + j] = if old[i].0 == new[j] {
                common[(i + 1) * width + j + 1] + 1
            } else {
                common[(i + 1) * width + j].max(common[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if old[i].0 == new[j] {
            kept[j] = Some(old[i].1);
            (i, j) = (i + 1, j + 1);
        } else if common[(i + 1) * width + j] >= common[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(old: &[u8], text: &str, encoding: Encoding) -> Vec<u8> {
        encode_change(old, text, encoding, "\r\n").expect("se puede escribir")
    }

    #[test]
    fn only_what_changes_is_written_again() {
        let utf8 = Encoding::Utf8;
        assert_eq!(changed(b"a\xFFb", "a\u{FFFD}b", utf8), b"a\xFFb");
        assert_eq!(changed(b"a\xFFb", "A\u{FFFD}B", utf8), b"A\xFFB");
        assert_eq!(changed(b"a\xFFb", "ab", utf8), b"ab");
        assert_eq!(changed(b"", "uno\ndos", utf8), b"uno\r\ndos");
        assert_eq!(changed(b"uno", "", utf8), b"");
        // Un «�» que de verdad está en el archivo y otro que no.
        let real = [b"\xEF\xBF\xBD \xE9".as_slice()].concat();
        assert_eq!(
            changed(&real, "\u{FFFD} y \u{FFFD}", utf8),
            b"\xEF\xBF\xBD y \xE9"
        );
    }

    #[test]
    fn a_repeated_letter_does_not_confuse_the_ends() {
        let utf8 = Encoding::Utf8;
        for (old, new) in [("aaa", "aaaa"), ("aaaa", "aa"), ("abab", "ab"), ("", "")] {
            assert_eq!(changed(old.as_bytes(), new, utf8), new.as_bytes());
        }
    }

    #[test]
    fn what_the_encoding_does_not_have_is_said() {
        let error = encode_change(b"a", "a€日", Encoding::Windows1252, "\n").unwrap_err();
        assert_eq!(
            error.to_string(),
            "Este archivo está en Windows-1252, que no tiene la letra «日»."
        );
    }
}

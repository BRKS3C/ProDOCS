//! Qué es un archivo, mirando lo que lleva dentro y no su nombre: texto, y en qué codificación, o
//! binario.

/// Cómo están escritas las letras de un archivo de texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

impl Encoding {
    /// Cómo se le llama en pantalla.
    pub fn name(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf16Le => "UTF-16",
            Encoding::Utf16Be => "UTF-16 (big-endian)",
            Encoding::Windows1252 => "Windows-1252",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `bom` dice si empieza por la marca de orden de bytes: al guardar habrá que conservarla.
    Text {
        encoding: Encoding,
        bom: bool,
    },
    Binary,
}

impl Kind {
    /// Cuántos bytes del principio no son texto sino la marca de orden.
    pub fn bom_length(self) -> usize {
        match self {
            Kind::Text { bom: false, .. } | Kind::Binary => 0,
            Kind::Text {
                encoding: Encoding::Utf8,
                ..
            } => UTF8_BOM.len(),
            Kind::Text { .. } => 2,
        }
    }
}

const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";
/// Cuánto del principio se mira para sospechar un UTF-16 sin marca.
const SAMPLE: usize = 64 * 1024;

/// Qué es el archivo con estos bytes. Uno vacío es texto.
pub fn detect(bytes: &[u8]) -> Kind {
    let text = |encoding, bom| Kind::Text { encoding, bom };
    if let Some(rest) = bytes.strip_prefix(UTF8_BOM) {
        return if is_binary(rest) {
            Kind::Binary
        } else {
            text(Encoding::Utf8, true)
        };
    }
    for (mark, encoding) in [
        (b"\xFF\xFE", Encoding::Utf16Le),
        (b"\xFE\xFF", Encoding::Utf16Be),
    ] {
        if let Some(rest) = bytes.strip_prefix(mark) {
            return if is_utf16_text(rest, encoding) {
                text(encoding, true)
            } else {
                Kind::Binary
            };
        }
    }
    if !is_binary(bytes) {
        return text(guess_one_byte(bytes), false);
    }
    match utf16_without_mark(bytes) {
        Some(encoding) => text(encoding, false),
        None => Kind::Binary,
    }
}

/// Los caracteres de control que aparecen en un texto normal: del pitido al retorno de carro, y
/// el escape de los colores de una consola.
fn is_text_control(code: u32) -> bool {
    matches!(code, 0x07..=0x0D | 0x1B)
}

/// Un cero, o más de uno de cada cien bytes que un texto no lleva.
fn is_binary(bytes: &[u8]) -> bool {
    let mut strange = 0_usize;
    for &byte in bytes {
        if byte == 0 {
            return true;
        }
        strange += usize::from((byte < 0x20 && !is_text_control(byte.into())) || byte == 0x7F);
    }
    strange > bytes.len() / 100
}

/// UTF-8, salvo que lo que no lo es abunde más que las letras acentuadas que sí.
fn guess_one_byte(bytes: &[u8]) -> Encoding {
    let (mut accented, mut broken) = (0_usize, 0_usize);
    for chunk in bytes.utf8_chunks() {
        accented += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        broken += usize::from(!chunk.invalid().is_empty());
    }
    if broken == 0 || accented >= broken * 2 {
        Encoding::Utf8
    } else {
        Encoding::Windows1252
    }
}

fn utf16_units(bytes: &[u8], encoding: Encoding) -> impl Iterator<Item = u16> {
    let big_endian = encoding == Encoding::Utf16Be;
    bytes.as_chunks::<2>().0.iter().map(move |&pair| {
        if big_endian {
            u16::from_be_bytes(pair)
        } else {
            u16::from_le_bytes(pair)
        }
    })
}

/// Sin ceros ni más controles de la cuenta, leído de dos en dos bytes.
fn is_utf16_text(bytes: &[u8], encoding: Encoding) -> bool {
    let mut strange = 0_usize;
    for unit in utf16_units(bytes, encoding) {
        if unit == 0 {
            return false;
        }
        strange += usize::from(unit < 0x20 && !is_text_control(unit.into()));
    }
    strange <= bytes.len() / 200
}

/// Un texto en letras latinas guardado en UTF-16 tiene un cero en uno de cada dos bytes, siempre
/// en el mismo lado.
fn utf16_without_mark(bytes: &[u8]) -> Option<Encoding> {
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let sample = &bytes[..bytes.len().min(SAMPLE)];
    let (mut even, mut odd) = (0_usize, 0_usize);
    for pair in sample.as_chunks::<2>().0 {
        even += usize::from(pair[0] == 0);
        odd += usize::from(pair[1] == 0);
    }
    let pairs = sample.len() / 2;
    let encoding = if odd >= pairs / 5 && odd > even * 4 {
        Encoding::Utf16Le
    } else if even >= pairs / 5 && even > odd * 4 {
        Encoding::Utf16Be
    } else {
        return None;
    };
    is_utf16_text(bytes, encoding).then_some(encoding)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UTF8: Kind = Kind::Text {
        encoding: Encoding::Utf8,
        bom: false,
    };
    const WINDOWS: Kind = Kind::Text {
        encoding: Encoding::Windows1252,
        bom: false,
    };

    fn utf16(text: &str, big_endian: bool, bom: bool) -> Vec<u8> {
        let mark = bom.then_some(0xFEFF_u16);
        mark.into_iter()
            .chain(text.encode_utf16())
            .flat_map(|unit| {
                if big_endian {
                    unit.to_be_bytes()
                } else {
                    unit.to_le_bytes()
                }
            })
            .collect()
    }

    /// Bytes sin ningún orden, siempre los mismos.
    fn noise(length: usize, seed: u64) -> Vec<u8> {
        let mut state = seed;
        (0..length)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                (state >> 56) as u8
            })
            .collect()
    }

    #[test]
    fn plain_text_and_accented_utf8_are_utf8_text() {
        for text in [
            "",
            "a",
            "hola\n",
            "uno\r\ndos\r\n",
            "Año señalado: canción, pingüino — «€» 🎵\n",
            "con\ttabuladores\x0Cy salto de página\n",
            "\x1b[31mrojo\x1b[0m de un registro de consola\n",
        ] {
            assert_eq!(detect(text.as_bytes()), UTF8, "{text:?}");
        }
    }

    #[test]
    fn utf8_with_its_mark_is_recognised_and_remembers_it() {
        let kind = detect("\u{FEFF}Año\n".as_bytes());
        assert_eq!(
            kind,
            Kind::Text {
                encoding: Encoding::Utf8,
                bom: true
            }
        );
        assert_eq!(kind.bom_length(), 3);
        assert_eq!(UTF8.bom_length(), 0);
    }

    #[test]
    fn utf16_is_recognised_with_and_without_its_mark() {
        let text = "Nombre;Año\r\nIñaki Peña;2026\r\nZoë 🎵;1999\r\n";
        for big_endian in [false, true] {
            let encoding = if big_endian {
                Encoding::Utf16Be
            } else {
                Encoding::Utf16Le
            };
            for bom in [true, false] {
                let kind = detect(&utf16(text, big_endian, bom));
                assert_eq!(kind, Kind::Text { encoding, bom }, "{big_endian} {bom}");
                assert_eq!(kind.bom_length(), if bom { 2 } else { 0 });
            }
        }
    }

    #[test]
    fn what_is_not_utf8_but_is_text_is_windows_1252() {
        // «Año señalado – “comillas” 5 €», como lo guarda un programa antiguo de Windows.
        let bytes = b"A\xF1o se\xF1alado \x96 \x93comillas\x94 5 \x80\r\n";
        assert_eq!(detect(bytes), WINDOWS);
        assert_eq!(detect(b"caf\xE9"), WINDOWS);
    }

    #[test]
    fn utf8_with_a_broken_byte_is_still_utf8() {
        let mut bytes = "Año señalado: canción y pingüino\n".repeat(3).into_bytes();
        bytes.push(0xE9); // una letra suelta de otra codificación
        assert_eq!(detect(&bytes), UTF8);
    }

    #[test]
    fn files_of_other_kinds_are_binary() {
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x10";
        let zip = b"PK\x03\x04\x14\0\0\0\x08\0contenido";
        let every_byte: Vec<u8> = (0..=255).collect();
        let small = [1_u8, 2, 3, 4];
        for bytes in [&png[..], zip, &every_byte, &small, b"\0", b"abc\0def"] {
            assert_eq!(detect(bytes), Kind::Binary, "{bytes:?}");
        }
        for seed in 1..20 {
            assert_eq!(detect(&noise(4_096, seed)), Kind::Binary, "{seed}");
        }
    }

    #[test]
    fn noise_without_a_single_zero_is_binary_too() {
        let mut bytes = noise(4_096, 7);
        bytes.retain(|&byte| byte != 0);
        assert_eq!(detect(&bytes), Kind::Binary);
    }

    #[test]
    fn utf16_marks_followed_by_binary_data_do_not_make_it_text() {
        // UTF-32 y datos con ceros tras una marca: no se sabe leer como texto.
        for bytes in [&b"\xFF\xFE\0\0a\0\0\0"[..], b"\xFE\xFF\0\0\0\0\0\x01"] {
            assert_eq!(detect(bytes), Kind::Binary, "{bytes:?}");
        }
    }

    // Una tabla de números de 16 bits tiene la mitad de ceros, como el UTF-16, pero no es texto.
    #[test]
    fn small_numbers_of_16_bits_are_not_utf16_text() {
        let bytes: Vec<u8> = (0..2_000_u16)
            .flat_map(|n| (n % 30).to_le_bytes())
            .collect();
        assert_eq!(detect(&bytes), Kind::Binary);
    }

    // La marca de «binario» puede estar al final de un archivo grande.
    #[test]
    fn the_whole_file_is_looked_at() {
        let mut bytes = b"texto normal\n".repeat(20_000);
        assert_eq!(detect(&bytes), UTF8);
        bytes.push(0);
        assert_eq!(detect(&bytes), Kind::Binary);
    }
}

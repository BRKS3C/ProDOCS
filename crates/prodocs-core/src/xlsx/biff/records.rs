//! Los registros de un libro BIFF8 y sus cadenas: cada uno es su tipo, su largo y sus datos, y
//! los que no caben siguen en registros `CONTINUE`.

use super::XlsError;

pub(super) const CONTINUE: u16 = 0x003C;

/// Un registro, con sus datos tal como están en el flujo.
#[derive(Debug, Clone, Copy)]
pub(super) struct Record<'a> {
    pub kind: u16,
    pub data: &'a [u8],
}

/// Los registros del flujo, uno detrás de otro.
pub(super) struct Records<'a> {
    stream: &'a [u8],
    at: usize,
}

impl<'a> Records<'a> {
    pub fn new(stream: &'a [u8], at: usize) -> Records<'a> {
        Records { stream, at }
    }

    /// El siguiente, que tiene que estar entero; `None` al acabar el flujo.
    pub fn next_record(&mut self) -> Result<Option<Record<'a>>, XlsError> {
        if self.at >= self.stream.len() {
            return Ok(None);
        }
        let head = self
            .stream
            .get(self.at..self.at + 4)
            .ok_or(XlsError::Damaged)?;
        let kind = u16::from_le_bytes([head[0], head[1]]);
        let length = usize::from(u16::from_le_bytes([head[2], head[3]]));
        let start = self.at + 4;
        let data = self
            .stream
            .get(start..start + length)
            .ok_or(XlsError::Damaged)?;
        self.at = start + length;
        Ok(Some(Record { kind, data }))
    }

    /// Los datos de `first` y de los `CONTINUE` que le siguen, cada uno por separado.
    pub fn with_continuations(&mut self, first: Record<'a>) -> Result<Chunks<'a>, XlsError> {
        let mut parts = vec![first.data];
        loop {
            let mut ahead = Records::new(self.stream, self.at);
            match ahead.next_record()? {
                Some(record) if record.kind == CONTINUE => {
                    parts.push(record.data);
                    self.at = ahead.at;
                }
                _ => return Ok(Chunks::new(parts)),
            }
        }
    }
}

/// Lectura seguida de los datos de un registro y de sus `CONTINUE`.
pub(super) struct Chunks<'a> {
    parts: Vec<&'a [u8]>,
    part: usize,
    at: usize,
}

impl<'a> Chunks<'a> {
    pub fn new(parts: Vec<&'a [u8]>) -> Chunks<'a> {
        Chunks {
            parts,
            part: 0,
            at: 0,
        }
    }

    pub fn single(data: &'a [u8]) -> Chunks<'a> {
        Chunks::new(vec![data])
    }

    /// Cuántos bytes quedan en el trozo en curso.
    fn left(&self) -> usize {
        self.parts
            .get(self.part)
            .map_or(0, |part| part.len() - self.at)
    }

    /// Si el trozo en curso se ha acabado, pasa al siguiente.
    fn advance(&mut self) -> bool {
        while self.left() == 0 {
            if self.part + 1 >= self.parts.len() {
                return false;
            }
            self.part += 1;
            self.at = 0;
        }
        true
    }

    pub fn u8(&mut self) -> Result<u8, XlsError> {
        if !self.advance() {
            return Err(XlsError::Damaged);
        }
        let byte = self.parts[self.part][self.at];
        self.at += 1;
        Ok(byte)
    }

    pub fn u16(&mut self) -> Result<u16, XlsError> {
        Ok(u16::from_le_bytes([self.u8()?, self.u8()?]))
    }

    pub fn u32(&mut self) -> Result<u32, XlsError> {
        Ok(u32::from(self.u16()?) | (u32::from(self.u16()?) << 16))
    }

    pub fn f64(&mut self) -> Result<f64, XlsError> {
        let low = u64::from(self.u32()?);
        let high = u64::from(self.u32()?);
        Ok(f64::from_bits(low | (high << 32)))
    }

    pub fn skip(&mut self, mut count: usize) -> Result<(), XlsError> {
        while count > 0 {
            if !self.advance() {
                return Err(XlsError::Damaged);
            }
            let now = count.min(self.left());
            self.at += now;
            count -= now;
        }
        Ok(())
    }

    /// `count` unidades de UTF-16, de uno o de dos bytes. Si siguen en otro registro, este
    /// empieza diciendo de cuántos son a partir de ahí.
    fn units(&mut self, count: usize, mut wide: bool) -> Result<String, XlsError> {
        let mut units = Vec::new();
        while units.len() < count {
            if self.left() == 0 {
                if !self.advance() {
                    return Err(XlsError::Damaged);
                }
                wide = self.u8()? & 1 != 0;
                continue;
            }
            units.push(if wide {
                self.u16()?
            } else {
                u16::from(self.u8()?)
            });
        }
        Ok(char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect())
    }

    /// Los caracteres de una cadena de `count`, precedidos de sus opciones; con ellas vienen los
    /// tramos con otro aspecto y los datos fonéticos, que se saltan.
    fn flagged(&mut self, count: usize) -> Result<String, XlsError> {
        let flags = self.u8()?;
        let runs = if flags & 0x08 != 0 { self.u16()? } else { 0 };
        let extra = if flags & 0x04 != 0 { self.u32()? } else { 0 };
        let text = self.units(count, flags & 1 != 0)?;
        self.skip(4 * usize::from(runs) + extra as usize)?;
        Ok(text)
    }

    /// Una cadena con el largo en dos bytes (`XLUnicodeRichExtendedString`).
    pub fn string(&mut self) -> Result<String, XlsError> {
        let count = self.u16()?;
        self.flagged(usize::from(count))
    }

    /// Una cadena con el largo en un byte (`ShortXLUnicodeString`).
    pub fn short_string(&mut self) -> Result<String, XlsError> {
        let count = self.u8()?;
        self.flagged(usize::from(count))
    }
}

//! Cambiar una celda: se calcula qué bytes hay que sustituir para que diga otra cosa, sin tocar
//! los demás. Las comillas que había se quedan y solo se ponen otras si sin ellas el archivo se
//! leería de otra forma.

use std::ops::Range;

use super::{
    CARRIAGE_RETURN, CsvTable, LINE_FEED, QUOTE, SEPARATOR_SAMPLE, Units, guess_separator,
    is_markup, value,
};
use crate::document::Bytes;
use crate::edit::encode_change;
use crate::text::encode;
use crate::xlsx::EditError;

/// Lo más que puede decir una celda para cambiarla: lo mismo que en Excel.
const MAX_EDITABLE: usize = 32_767;

/// Los bytes que hay que sustituir para cambiar una celda.
pub(crate) struct Patch {
    row: usize,
    /// Lo que se va.
    pub(crate) range: Range<usize>,
    /// Lo que entra en su lugar.
    pub(crate) bytes: Vec<u8>,
}

/// Con todos los finales de línea como `\n`.
fn with_line_feeds(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

impl CsvTable {
    /// Lo que hay en una celda, entero y con sus saltos como `\n`, para cambiarlo.
    pub(crate) fn input(&self, row: usize, column: usize) -> Result<String, EditError> {
        let Some(&start) = self.rows.get(row) else {
            return Ok(String::new());
        };
        // En UTF-16, un byte suelto al final descuadraría lo que se escribiera detrás.
        if self.units().width() == 2
            && row + 1 == self.rows.len()
            && !(self.bytes.len() - self.start()).is_multiple_of(2)
        {
            return Err(EditError::CutShort);
        }
        let text = self
            .fields(start)
            .get(column)
            .map_or_else(String::new, |raw| {
                // Un fin de línea son como mucho dos letras.
                value(self.units(), raw.clone(), 2 * MAX_EDITABLE + 1)
            });
        let text = with_line_feeds(&text);
        if text.chars().count() > MAX_EDITABLE {
            return Err(EditError::LongCell);
        }
        Ok(text)
    }

    /// El cambio que deja `text` en una celda, o `None` si ya lo dice. La celda puede estar más
    /// allá del final de su fila: entonces se añaden los separadores justos.
    pub(crate) fn patch(
        &self,
        row: usize,
        column: usize,
        text: &str,
    ) -> Result<Option<Patch>, EditError> {
        let old = self.input(row, column)?;
        let text = with_line_feeds(text);
        let Some(&start) = self.rows.get(row) else {
            return Ok(None);
        };
        if text == old {
            return Ok(None);
        }
        if text.chars().count() > MAX_EDITABLE {
            return Err(EditError::LongCell);
        }
        let fields = self.fields(start);
        let (range, missing) = match fields.get(column) {
            Some(raw) => (raw.clone(), 0),
            None => {
                let end = fields.last().map_or(start, |raw| raw.end);
                (end..end, column + 1 - fields.len())
            }
        };

        let line_end = self
            .line_end_from(range.start)
            .or_else(|| self.line_end_from(self.start()))
            .unwrap_or("\n");
        let written = |quote: bool| {
            let mut bytes = Vec::new();
            for _ in 0..missing {
                // El separador es ASCII: todas las codificaciones lo tienen.
                encode(self.separator(), self.encoding, &mut bytes);
            }
            let raw = if quote {
                format!("\"{}\"", text.replace('"', "\"\""))
            } else {
                text.clone()
            };
            let old = &self.bytes[range.clone()];
            match encode_change(old, &raw, self.encoding, line_end) {
                Ok(new) => {
                    bytes.extend(new);
                    Ok(bytes)
                }
                Err(crate::edit::EditError::CannotWrite { letter, encoding }) => {
                    Err(EditError::Letter { letter, encoding })
                }
                Err(crate::edit::EditError::Io(error)) => Err(EditError::Io(error.kind())),
            }
        };

        let had_quotes = !range.is_empty() && self.units().get(range.start) == Some(QUOTE);
        let needs_quotes = text.contains(self.separator())
            || text.contains('\n')
            || text.starts_with('"')
            || (text.is_empty() && fields.len() == 1 && self.row_would_vanish(&range));
        let mut bytes = written(had_quotes || needs_quotes)?;
        if !had_quotes && !needs_quotes && self.reads_differently(&range, &bytes) {
            let quoted = written(true)?;
            if !self.reads_differently(&range, &quoted) {
                bytes = quoted;
            }
        }
        Ok(Some(Patch { row, range, bytes }))
    }

    /// Ya se ha sustituido en el archivo lo que dice `patch`: `bytes` es como ha quedado.
    pub(crate) fn patched(&mut self, bytes: Bytes, patch: &Patch) {
        for start in self.rows.iter_mut().skip(patch.row + 1) {
            *start = *start - patch.range.len() + patch.bytes.len();
        }
        self.bytes = bytes;
        self.remembered.borrow_mut().clear();
        self.widths = self.measure();
    }

    /// Dónde empieza el texto, tras la marca de orden.
    fn start(&self) -> usize {
        self.rows.first().copied().unwrap_or(0)
    }

    /// El primer fin de línea que hay desde `at`.
    fn line_end_from(&self, mut at: usize) -> Option<&'static str> {
        let units = self.units();
        while let Some(unit) = units.get(at) {
            match unit {
                LINE_FEED => return Some("\n"),
                CARRIAGE_RETURN if units.get(at + units.width()) == Some(LINE_FEED) => {
                    return Some("\r\n");
                }
                CARRIAGE_RETURN => return Some("\r"),
                _ => at += units.width(),
            }
        }
        None
    }

    /// Si la única celda de una fila, que ocupa `range`, se quedara sin nada, la fila
    /// desaparecería: porque no tiene fin de línea, o porque el retorno de antes y el salto de
    /// después se juntarían en uno.
    fn row_would_vanish(&self, range: &Range<usize>) -> bool {
        let units = self.units();
        let before = range.start.checked_sub(units.width());
        range.end == self.bytes.len()
            || (before.and_then(|at| units.get(at)) == Some(CARRIAGE_RETURN)
                && units.get(range.end) == Some(LINE_FEED))
    }

    /// Con `with` en el lugar de `range`, al volver a abrirlo se leería de otra manera: con otro
    /// separador o como una página web. Solo lo deciden las filas del principio.
    fn reads_differently(&self, range: &Range<usize>, with: &[u8]) -> bool {
        let end = self
            .rows
            .get(2 * SEPARATOR_SAMPLE)
            .copied()
            .unwrap_or(self.bytes.len());
        if range.start >= end {
            return false;
        }
        let head = [
            &self.bytes[..range.start],
            with,
            &self.bytes[range.end..end.max(range.end)],
        ]
        .concat();
        let units = Units {
            bytes: &head,
            encoding: self.encoding,
        };
        (self.guessed && guess_separator(units, self.start()) != self.separator)
            || is_markup(&head, self.encoding, self.start())
    }
}

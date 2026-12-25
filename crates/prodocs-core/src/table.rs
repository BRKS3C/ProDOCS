//! Una tabla de celdas de texto en memoria.

/// Las celdas van compactas: todo el texto seguido en un solo `String` y, por celda, dónde
/// acaba. Así 300.000 celdas no son 300.000 reservas de memoria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    headers: Vec<String>,
    text: String,
    ends: Vec<u32>,
}

impl Table {
    /// Una tabla sin filas, con una columna por cabecera.
    pub fn new<I>(headers: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        Table {
            headers: headers.into_iter().map(Into::into).collect(),
            text: String::new(),
            ends: Vec::new(),
        }
    }

    /// Añade una fila. Las celdas que falten quedan vacías y las que sobren se descartan.
    ///
    /// Entra en pánico si el texto de toda la tabla pasa de 4 GB.
    pub fn push_row<I>(&mut self, cells: I)
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        let mut cells = cells.into_iter();
        for _ in 0..self.columns() {
            if let Some(cell) = cells.next() {
                self.text.push_str(cell.as_ref());
            }
            let end = u32::try_from(self.text.len()).expect("la tabla pasa de 4 GB de texto");
            self.ends.push(end);
        }
    }

    pub fn rows(&self) -> usize {
        self.ends.len().checked_div(self.columns()).unwrap_or(0)
    }

    pub fn columns(&self) -> usize {
        self.headers.len()
    }

    /// La cabecera de una columna; vacía si la columna no existe.
    pub fn header(&self, column: usize) -> &str {
        self.headers.get(column).map_or("", String::as_str)
    }

    /// El texto de una celda; vacío si la celda no existe.
    pub fn cell(&self, row: usize, column: usize) -> &str {
        if row >= self.rows() || column >= self.columns() {
            return "";
        }
        let index = row * self.columns() + column;
        let start = index.checked_sub(1).map_or(0, |i| self.ends[i]);
        &self.text[start as usize..self.ends[index] as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_each_cell_as_written() {
        let mut table = Table::new(["Nombre", "Año"]);
        table.push_row(["Iñaki Peña", "06:00"]);
        table.push_row(["", "canción 🎵"]);
        assert_eq!((table.rows(), table.columns()), (2, 2));
        assert_eq!(table.header(1), "Año");
        assert_eq!(table.cell(0, 0), "Iñaki Peña");
        assert_eq!(table.cell(0, 1), "06:00");
        assert_eq!(table.cell(1, 0), "");
        assert_eq!(table.cell(1, 1), "canción 🎵");
    }

    #[test]
    fn short_rows_are_completed_and_long_ones_cut() {
        let mut table = Table::new(["a", "b"]);
        table.push_row(["1"]);
        table.push_row(["2", "3", "4"]);
        table.push_row(["5", "6"]);
        assert_eq!(table.rows(), 3);
        assert_eq!(table.cell(0, 1), "");
        assert_eq!(table.cell(1, 1), "3");
        assert_eq!(table.cell(2, 0), "5");
    }

    #[test]
    fn outside_the_table_there_is_nothing() {
        let mut table = Table::new(["a"]);
        table.push_row(["1"]);
        assert_eq!(table.cell(1, 0), "");
        assert_eq!(table.cell(0, 1), "");
        assert_eq!(table.header(1), "");
    }
}

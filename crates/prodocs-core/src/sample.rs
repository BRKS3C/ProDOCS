//! Datos inventados para probar la rejilla: un cuadrante de trabajo grande. Con la misma
//! semilla sale siempre lo mismo.

use crate::table::Table;

pub const ROWS: usize = 10_000;
/// Nombre, puesto y catorce días con su hora de entrada y de salida.
pub const COLUMNS: usize = 30;
/// Lo que pone en las dos celdas de un día sin turno.
pub const FREE: &str = "Libre";
/// La semilla de la hoja de ejemplo de la app.
pub const SEED: u64 = 1;

const DAYS: usize = (COLUMNS - 2) / 2;

const NAMES: [&str; 16] = [
    "Álvaro", "Begoña", "Carmen", "Darío", "Elena", "Fermín", "Gloria", "Héctor", "Iñaki", "Julia",
    "Lucía", "Martín", "Nuria", "Óscar", "Raúl", "Sofía",
];
const SURNAMES: [&str; 16] = [
    "Acuña",
    "Benítez",
    "Cañas",
    "Durán",
    "Estévez",
    "Fariñas",
    "Gálvez",
    "Ibáñez",
    "Lozano",
    "Muñoz",
    "Ordóñez",
    "Peña",
    "Quiroga",
    "Román",
    "Sáez",
    "Villar",
];
const ROLES: [&str; 6] = [
    "Recepción",
    "Almacén",
    "Cocina",
    "Limpieza",
    "Señalización",
    "Atención",
];

/// Generador SplitMix64: pequeño y con la misma salida en cualquier sistema.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % limit as u64) as usize
    }

    fn pick(&mut self, from: &[&'static str]) -> &'static str {
        from[self.below(from.len())]
    }
}

/// Un cuadrante de `rows` personas inventadas.
pub fn schedule(rows: usize, seed: u64) -> Table {
    let mut headers = vec!["Nombre".to_string(), "Puesto".to_string()];
    for day in 1..=DAYS {
        headers.push(format!("Entra día {day}"));
        headers.push(format!("Sale día {day}"));
    }
    let mut table = Table::new(headers);
    let mut random = Random(seed);
    let mut row = Vec::with_capacity(COLUMNS);
    for _ in 0..rows {
        row.clear();
        row.push(format!(
            "{} {}",
            random.pick(&NAMES),
            random.pick(&SURNAMES)
        ));
        row.push(random.pick(&ROLES).to_string());
        for _ in 0..DAYS {
            // Libra uno de cada cuatro días; los turnos son de ocho horas y empiezan a
            // cualquier cuarto de hora.
            if random.below(4) == 0 {
                row.push(FREE.to_string());
                row.push(FREE.to_string());
            } else {
                let start = random.below(24 * 4) * 15;
                let end = (start + 8 * 60) % (24 * 60);
                row.push(format!("{:02}:{:02}", start / 60, start % 60));
                row.push(format!("{:02}:{:02}", end / 60, end % 60));
            }
        }
        table.push_row(&row);
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_time(text: &str) -> bool {
        let digits = |part: &str| part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit());
        text.split_once(':').is_some_and(|(hours, minutes)| {
            digits(hours) && digits(minutes) && hours < "24" && minutes < "60"
        })
    }

    #[test]
    fn has_ten_thousand_rows_and_thirty_columns() {
        let table = schedule(ROWS, 1);
        assert_eq!((table.rows(), table.columns()), (10_000, 30));
        for column in 0..COLUMNS {
            assert!(!table.header(column).is_empty(), "columna {column}");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_data() {
        assert_eq!(schedule(500, 7), schedule(500, 7));
        assert_ne!(schedule(500, 7), schedule(500, 8));
    }

    #[test]
    fn every_day_has_two_times_or_is_free() {
        let table = schedule(ROWS, 1);
        let (mut shifts, mut free_days) = (0, 0);
        for row in 0..table.rows() {
            assert!(!table.cell(row, 0).is_empty());
            assert!(!table.cell(row, 1).is_empty());
            for column in (2..COLUMNS).step_by(2) {
                let (start, end) = (table.cell(row, column), table.cell(row, column + 1));
                if start == FREE {
                    assert_eq!(end, FREE, "fila {row}, columna {column}");
                    free_days += 1;
                } else {
                    assert!(
                        is_time(start) && is_time(end),
                        "fila {row}: «{start}» «{end}»"
                    );
                    assert_ne!(start, end);
                    shifts += 1;
                }
            }
        }
        assert!(shifts > 0 && free_days > 0);
    }

    // Sirven para probar la búsqueda sin distinguir acentos.
    #[test]
    fn the_texts_have_accents_and_enie() {
        let table = schedule(ROWS, 1);
        let names: String = (0..table.rows()).map(|row| table.cell(row, 0)).collect();
        assert!(names.contains('ñ'));
        assert!(names.contains(['á', 'é', 'í', 'ó', 'ú']));
    }
}

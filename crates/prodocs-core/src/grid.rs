//! Qué filas o columnas de una rejilla hay que dibujar.

/// Un tramo seguido de filas (o de columnas): la primera y cuántas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub first: usize,
    pub count: usize,
}

/// El tramo que cubre una ventana de tamaño `view` desplazada `offset` sobre `total` celdas de
/// tamaño `cell`. `count` no cambia al desplazarse, para reutilizar lo ya creado; con el rebote,
/// `offset` puede salirse por los dos extremos.
pub fn visible_span(offset: f32, view: f32, cell: f32, total: usize) -> Span {
    if total == 0 || view <= 0.0 || cell <= 0.0 {
        return Span { first: 0, count: 0 };
    }
    // Las que caben, más la que asoma por el otro borde.
    let count = ((view / cell).ceil() as usize + 1).min(total);
    let first = ((offset.max(0.0) / cell).floor() as usize).min(total - count);
    Span { first, count }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: f32 = 40.0;
    const VIEW: f32 = 730.0;

    /// Todas las celdas que asoman en la ventana están en el tramo.
    fn assert_covers(offset: f32, view: f32, total: usize) {
        let span = visible_span(offset, view, CELL, total);
        assert!(span.first + span.count <= total, "{offset}: {span:?}");
        for index in 0..total {
            let start = index as f32 * CELL;
            let shows = start < offset + view && start + CELL > offset;
            if shows {
                assert!(
                    (span.first..span.first + span.count).contains(&index),
                    "{offset}: falta {index} en {span:?}"
                );
            }
        }
    }

    #[test]
    fn covers_every_visible_cell_at_any_position() {
        let end = 200.0 * CELL - VIEW;
        let mut offset = -100.0;
        while offset < end + 100.0 {
            assert_covers(offset, VIEW, 200);
            offset += 7.3;
        }
        assert_covers(end, VIEW, 200);
    }

    #[test]
    fn draws_little_more_than_what_fits_and_always_the_same_amount() {
        let at_start = visible_span(0.0, VIEW, CELL, 10_000);
        assert_eq!(at_start.first, 0);
        assert!(at_start.count as f32 <= VIEW / CELL + 2.0, "{at_start:?}");
        for offset in [1.0, 39.0, 40.0, 5_000.0, 399_270.0, 500_000.0, -80.0] {
            assert_eq!(
                visible_span(offset, VIEW, CELL, 10_000).count,
                at_start.count
            );
        }
    }

    #[test]
    fn the_last_cells_are_reached() {
        let span = visible_span(10_000.0 * CELL - VIEW, VIEW, CELL, 10_000);
        assert_eq!(span.first + span.count, 10_000);
    }

    #[test]
    fn a_small_table_is_drawn_whole() {
        assert_eq!(
            visible_span(0.0, VIEW, CELL, 3),
            Span { first: 0, count: 3 }
        );
    }

    #[test]
    fn without_room_or_without_cells_there_is_nothing_to_draw() {
        assert_eq!(visible_span(0.0, 0.0, CELL, 100).count, 0);
        assert_eq!(visible_span(0.0, VIEW, CELL, 0).count, 0);
        assert_eq!(visible_span(0.0, VIEW, 0.0, 100).count, 0);
    }
}

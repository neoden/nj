//! What a frame is drawn on: a grid of cells, how a cell is styled, and
//! the canvas — a rectangle of the grid handed to whoever has something to
//! show there. What becomes of the cells afterwards — the terminal, a
//! scenario's text — is the terminal layer's.

pub mod grid;
pub mod line;
pub mod style;

use crate::text::layout::{self, Glyph};
use grid::Grid;
use style::CellStyle;

/// A rectangle of the screen, in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Area {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

/// A rectangle of a grid, for one drawer to fill. Its coordinates are its
/// own, counted from zero at its top-left corner, and whatever does not
/// fit inside is dropped: nothing drawn here lands on a neighbour's cells.
#[derive(Debug)]
pub struct Canvas<'a> {
    grid: &'a mut Grid,
    area: Area,
}

impl<'a> Canvas<'a> {
    pub fn new(grid: &'a mut Grid, area: Area) -> Self {
        Self { grid, area }
    }

    pub fn width(&self) -> usize {
        self.area.width
    }

    pub fn height(&self) -> usize {
        self.area.height
    }

    /// Writes one cluster of `columns` width at `(x, y)`. A cluster that
    /// starts outside is dropped; one that reaches past the right edge
    /// keeps the columns that are inside.
    pub fn put(&mut self, x: usize, y: usize, cluster: &str, columns: usize, style: CellStyle) {
        if x >= self.area.width || y >= self.area.height {
            return;
        }
        let columns = columns.min(self.area.width - x);
        self.grid
            .put(self.area.x + x, self.area.y + y, cluster, columns, style);
    }

    /// Writes a string from `(x, y)` on, cluster by cluster, and returns
    /// how many columns it took, whether or not all of them fitted.
    pub fn put_str(&mut self, x: usize, y: usize, text: &str, style: CellStyle) -> usize {
        grid::lay(text, |column, cluster, width| {
            self.put(x + column, y, cluster, width, style)
        })
    }
}

/// Truncates or pads to exactly `width` columns, counting display width
/// rather than characters so that a path with wide glyphs cannot overflow
/// the line. A cluster that does not fit whole is left out.
pub fn pad(text: &str, width: usize) -> String {
    let mut out = String::with_capacity(width);
    let mut column = 0;

    for cell in layout::cells(text, grid::TAB_WIDTH) {
        if cell.end_column() > width {
            break;
        }
        match cell.glyph {
            Glyph::Text(text) => out.push_str(text),
            Glyph::Bare(text) => out.push_str(&grid::based(text)),
            _ => out.push(' '),
        }
        column = cell.end_column();
    }

    out.extend(std::iter::repeat_n(' ', width - column));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_counts_display_columns() {
        assert_eq!(pad("ab", 4), "ab  ");
        assert_eq!(pad("abcdef", 4), "abcd");
        assert_eq!(pad("日本", 3), "日 ");
        assert_eq!(pad("", 2), "  ");
    }

    /// A canvas in the middle of a grid: what is drawn at its corner lands
    /// at the corner of its area, and nothing leaves the area on any side.
    #[test]
    fn a_canvas_draws_inside_its_area_and_nowhere_else() {
        let mut grid = Grid::new(6, 3);
        let area = Area {
            x: 2,
            y: 1,
            width: 3,
            height: 1,
        };
        let mut canvas = Canvas::new(&mut grid, area);

        canvas.put_str(0, 0, "abcdef", CellStyle::default());
        // Below the area, and to the right of it.
        canvas.put_str(0, 1, "below", CellStyle::default());
        canvas.put_str(3, 0, "right", CellStyle::default());

        assert_eq!(grid.row_text(0), "      ");
        assert_eq!(grid.row_text(1), "  abc ");
        assert_eq!(grid.row_text(2), "      ");
    }

    /// A wide character at the right edge keeps only the column that is
    /// inside, and does not spill into the cell next to the area.
    #[test]
    fn a_wide_cluster_cut_by_the_edge_stays_inside() {
        let mut grid = Grid::new(4, 1);
        grid.put_str(0, 0, "....", CellStyle::default());
        let area = Area {
            x: 0,
            y: 0,
            width: 3,
            height: 1,
        };
        Canvas::new(&mut grid, area).put_str(2, 0, "日", CellStyle::default());

        assert_eq!(grid.row_text(0), "..日.");
    }
}

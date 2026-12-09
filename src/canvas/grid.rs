//! The grid: a frame is composed into cells first. What becomes of the
//! cells is for its readers in the terminal layer: `paint` sends what
//! differs from the frame before to the terminal, and `screen` turns the
//! grid into text, which is what a test looks at, since a stream of escape
//! sequences is not something one can compare with an expectation.

use super::style::CellStyle;
use crate::text::layout::{self, Glyph};

/// Drawn in place of a control character, which has no glyph of its own:
/// the replacement character, one cell in every font, and not a character
/// a text would hold on its own, so it cannot be mistaken for one.
pub const CONTROL_PLACEHOLDER: &str = "\u{fffd}";

/// The base a bare cluster is drawn on: the dotted circle Unicode charts
/// show an isolated combining mark on.
pub const BARE_BASE: &str = "\u{25cc}";

/// A bare cluster with its base, as one printable cluster.
pub fn based(cluster: &str) -> String {
    format!("{BARE_BASE}{cluster}")
}

/// What a cell shows. A cluster wider than one column takes the cells after
/// it as continuations, which print nothing of their own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Symbol {
    Char(char),
    Cluster(Box<str>),
    Continuation,
}

impl Symbol {
    fn of(cluster: &str) -> Self {
        let mut chars = cluster.chars();
        match (chars.next(), chars.next()) {
            (Some(character), None) => Symbol::Char(character),
            _ => Symbol::Cluster(cluster.into()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub symbol: Symbol,
    pub style: CellStyle,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            symbol: Symbol::Char(' '),
            style: CellStyle::default(),
        }
    }
}

/// Tabs in what is put on the grid are worth one column: the text area has
/// expanded its own already, and a panel's strings are one-line prose.
pub(super) const TAB_WIDTH: usize = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
}

impl Grid {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            cells: vec![Cell::default(); width * height],
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Every cell blank, ready for the next frame.
    pub fn clear(&mut self) {
        self.cells.fill(Cell::default());
    }

    pub fn cell(&self, x: usize, y: usize) -> Option<&Cell> {
        (x < self.width && y < self.height).then(|| &self.cells[y * self.width + x])
    }

    /// Writes one cluster of `columns` width at `(x, y)`; whatever does not
    /// fit on the row is dropped, so callers need not clip.
    pub fn put(&mut self, x: usize, y: usize, cluster: &str, columns: usize, style: CellStyle) {
        if y >= self.height || x >= self.width {
            return;
        }
        let row = y * self.width;
        self.cells[row + x] = Cell {
            symbol: Symbol::of(cluster),
            style,
        };
        for continuation in x + 1..(x + columns).min(self.width) {
            self.cells[row + continuation] = Cell {
                symbol: Symbol::Continuation,
                style,
            };
        }
    }

    /// Writes a string from `(x, y)` on, cluster by cluster, and returns how
    /// many columns it took.
    pub fn put_str(&mut self, x: usize, y: usize, text: &str, style: CellStyle) -> usize {
        lay(text, |column, cluster, width| {
            self.put(x + column, y, cluster, width, style)
        })
    }

    /// The text of a row, as it reads on the screen.
    pub fn row_text(&self, y: usize) -> String {
        let mut text = String::with_capacity(self.width);
        for x in 0..self.width {
            match &self.cells[y * self.width + x].symbol {
                Symbol::Char(character) => text.push(*character),
                Symbol::Cluster(cluster) => text.push_str(cluster),
                Symbol::Continuation => {}
            }
        }
        text
    }

    /// The cells of a row, left to right; none for a row the grid has not.
    pub fn row(&self, y: usize) -> &[Cell] {
        let start = y * self.width;
        self.cells.get(start..start + self.width).unwrap_or(&[])
    }
}

/// Lays a string out cluster by cluster. `put` is given, for each one, the
/// column it starts in counted from the start of the string, what to show
/// for it and how many columns it takes: a tab is a blank, a control
/// character its placeholder, a bare combining mark stands on a base.
/// Returns how many columns the string took.
pub(super) fn lay(text: &str, mut put: impl FnMut(usize, &str, usize)) -> usize {
    let mut columns = 0;
    for cell in layout::cells(text, TAB_WIDTH) {
        match cell.glyph {
            Glyph::Text(cluster) => put(cell.column, cluster, cell.width),
            Glyph::Tab => put(cell.column, " ", 1),
            Glyph::Control => put(cell.column, CONTROL_PLACEHOLDER, 1),
            Glyph::Bare(cluster) => put(cell.column, &based(cluster), 1),
        }
        columns = cell.end_column();
    }
    columns
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_cluster_takes_two_cells_and_reads_back_once() {
        let mut grid = Grid::new(6, 1);
        assert_eq!(grid.put_str(0, 0, "a日b", CellStyle::default()), 4);
        assert_eq!(grid.row_text(0), "a日b  ");
        assert_eq!(grid.cell(2, 0).unwrap().symbol, Symbol::Continuation);
        assert_eq!(grid.cell(3, 0).unwrap().symbol, Symbol::Char('b'));
    }

    #[test]
    fn what_does_not_fit_is_dropped() {
        let mut grid = Grid::new(3, 2);
        grid.put_str(1, 0, "abcdef", CellStyle::default());
        grid.put_str(0, 5, "off the grid", CellStyle::default());
        assert_eq!(grid.row_text(0), " ab");
        assert_eq!(grid.row_text(1), "   ");
    }

    #[test]
    fn combining_marks_stay_in_one_cell() {
        let mut grid = Grid::new(3, 1);
        grid.put_str(0, 0, "e\u{301}x", CellStyle::default());
        assert_eq!(grid.row_text(0), "e\u{301}x ");
        assert!(matches!(
            grid.cell(0, 0).unwrap().symbol,
            Symbol::Cluster(_)
        ));
    }
}

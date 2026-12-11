//! A line of text drawn on one row with marks by column: the text area
//! draws its rows this way, and so does a field of a panel.

use std::ops::Range;

use super::Canvas;
use super::grid::{CONTROL_PLACEHOLDER, based};
use super::style::{CellStyle, Face, Ink, Mark};
use crate::text::layout::{self, Glyph};

/// Where selections, carets, search hits and syntax tokens fall on one
/// line, in display columns. A cell under several marks takes the topmost;
/// a cell inside several tokens takes the innermost.
#[derive(Debug, Default)]
pub struct LineHighlight {
    pub matched: Vec<Range<usize>>,
    pub selected: Vec<Range<usize>>,
    pub carets: Vec<usize>,
    /// The line a lone bare cursor sits on.
    pub current: bool,
    /// In the order the query gave them: a token inside another comes
    /// after it.
    pub inks: Vec<(Range<usize>, Ink)>,
}

impl LineHighlight {
    /// One caret and what it has selected, as a field of a panel has.
    pub fn field(caret: usize, selected: Range<usize>) -> Self {
        Self {
            carets: vec![caret],
            selected: (!selected.is_empty())
                .then_some(selected)
                .into_iter()
                .collect(),
            ..Self::default()
        }
    }

    pub fn ink_at(&self, column: usize) -> Ink {
        self.inks
            .iter()
            .rev()
            .find(|(range, _)| range.contains(&column))
            .map_or(Ink::Text, |(_, ink)| *ink)
    }

    pub fn mark_at(&self, column: usize) -> Mark {
        if self.carets.contains(&column) {
            Mark::Cursor
        } else if self.selected.iter().any(|range| range.contains(&column)) {
            Mark::Selected
        } else if self.matched.iter().any(|range| range.contains(&column)) {
            Mark::Matched
        } else if self.current {
            Mark::CurrentLine
        } else {
            Mark::None
        }
    }
}

/// The display `columns` of a line, drawn on one row of the canvas starting
/// at `x`, blank where the line has nothing. A cluster cut by either edge
/// becomes blanks too, because half a character cannot be drawn. The line
/// is given as `(part, column)`: from a cell at or before the left edge
/// on, with the column that cell starts in — the whole line and zero, or
/// less of it where the line is long.
pub fn draw_row(
    canvas: &mut Canvas,
    x: usize,
    y: usize,
    columns: Range<usize>,
    (part, from): (&str, usize),
    tab_width: usize,
    highlight: &LineHighlight,
) {
    let Range {
        start: left,
        end: right,
    } = columns;
    let mut painter = Painter {
        canvas,
        x,
        y,
        left,
        highlight,
    };
    let mut column = left;

    for cell in layout::cells_from(part, from, tab_width) {
        if cell.end_column() <= left {
            continue;
        }
        if cell.column >= right {
            break;
        }

        let visible = cell.column.max(left)..cell.end_column().min(right);
        // A cluster spanning several columns may be cut by an edge, or be
        // half selected, so it goes down one column at a time.
        if cell.column < left || cell.end_column() > right {
            painter.blanks(visible.clone());
        } else {
            match cell.glyph {
                Glyph::Text(text) => painter.put(cell.column, text, cell.width),
                Glyph::Tab => painter.blanks(visible.clone()),
                Glyph::Control => painter.put(cell.column, CONTROL_PLACEHOLDER, 1),
                Glyph::Bare(text) => painter.put(cell.column, &based(text), 1),
            }
        }
        column = visible.end;
    }

    painter.blanks(column..right);
}

/// Puts the cells of one row on the canvas, addressed by display column of
/// the line, with the style the highlight gives that column.
struct Painter<'a, 'canvas> {
    canvas: &'a mut Canvas<'canvas>,
    x: usize,
    y: usize,
    /// The line column at the left edge of the row.
    left: usize,
    highlight: &'a LineHighlight,
}

impl Painter<'_, '_> {
    fn put(&mut self, column: usize, cluster: &str, width: usize) {
        let style = CellStyle {
            ink: self.highlight.ink_at(column),
            mark: self.highlight.mark_at(column),
            face: Face::empty(),
        };
        self.canvas
            .put(self.x + column - self.left, self.y, cluster, width, style);
    }

    fn blanks(&mut self, columns: Range<usize>) {
        for column in columns {
            self.put(column, " ", 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Area;
    use super::super::grid::Grid;
    use super::*;

    /// The `columns` of `line` drawn on a row, as it reads on the grid.
    fn drawn(line: &str, columns: Range<usize>) -> String {
        let mut grid = Grid::new(columns.len(), 1);
        let area = Area {
            x: 0,
            y: 0,
            width: columns.len(),
            height: 1,
        };
        let highlight = LineHighlight::default();
        let mut canvas = Canvas::new(&mut grid, area);
        draw_row(&mut canvas, 0, 0, columns, (line, 0), 4, &highlight);
        grid.row_text(0)
    }

    #[test]
    fn text_is_padded_to_the_full_width() {
        assert_eq!(drawn("ab", 0..8), "ab      ");
        assert_eq!(drawn("", 0..8), "        ");
    }

    #[test]
    fn tabs_are_expanded_in_place() {
        assert_eq!(drawn("a\tb", 0..8), "a   b   ");
    }

    #[test]
    fn a_row_starting_mid_line_clips_from_the_left() {
        assert_eq!(drawn("abcdefgh", 2..6), "cdef");
    }

    #[test]
    fn a_character_cut_by_an_edge_becomes_blanks() {
        // The wide character straddles the right edge, then the left one.
        assert_eq!(drawn("abc日", 0..4), "abc ");
        assert_eq!(drawn("日abc", 1..5), " abc");
    }

    #[test]
    fn control_characters_are_replaced() {
        assert_eq!(drawn("a\u{7}b", 0..3), "a\u{fffd}b");
    }

    /// A mark with no base of its own gets one, so that the terminal draws
    /// a cell for it where the layout counted one.
    #[test]
    fn a_bare_mark_is_drawn_on_a_base() {
        assert_eq!(drawn("\u{301}z", 0..2), "\u{25cc}\u{301}z");
    }
}

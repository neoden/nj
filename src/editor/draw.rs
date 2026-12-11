//! The editor drawing itself: the rows of text that are on screen, each
//! with its line number, its colours and whatever lies under it — the
//! current line, a selection, a search hit, a cursor.

use super::Editor;
use super::state::Window;
use crate::buffer::Buffer;
use crate::canvas::Canvas;
use crate::canvas::line::draw_row;
use crate::canvas::style::{CellStyle, Face, Ink, Mark};

impl Editor {
    /// Fills the canvas it is given with the text as it is scrolled now.
    /// The canvas is the editor's area of the screen; the gutter is drawn
    /// in its first columns.
    pub fn draw(&self, buffer: &Buffer, canvas: &mut Canvas) {
        for (row, y) in self.rows(buffer).zip(0..) {
            let columns = self.columns(buffer, row);
            let window = Window::of(buffer, row.line, columns.clone());
            // Only the tokens that show are read: a line may be far longer
            // than the screen is wide. An empty range is not asked about,
            // since to tree-sitter a range ending at zero has no end.
            let tokens = match buffer.syntax() {
                Some(syntax) if !window.bytes().is_empty() => {
                    syntax.tokens(buffer.text(), window.bytes())
                }
                _ => Vec::new(),
            };
            let highlight = self.highlight_line(buffer, &window, self.matches(), &tokens);
            // Wrapped continuations leave the gutter empty: the number
            // belongs to the logical line, not to every row it spans.
            let number = match row.index {
                0 => format!("{:>1$} ", row.line + 1, self.gutter - 1),
                _ => " ".repeat(self.gutter),
            };
            let gutter = CellStyle {
                ink: Ink::Gutter,
                mark: match highlight.current {
                    true => Mark::CurrentLine,
                    false => Mark::None,
                },
                face: Face::empty(),
            };
            canvas.put_str(0, y, &number, gutter);
            // A wrapped row may end short of the width, where a wide cell
            // did not fit. What is left is no column of the line, so it
            // has no mark of its own, only that of the line.
            let shown = columns.len();
            let spare = self.width().saturating_sub(shown);
            canvas.put_str(
                self.gutter + shown,
                y,
                &" ".repeat(spare),
                CellStyle {
                    ink: Ink::Text,
                    ..gutter
                },
            );
            draw_row(
                canvas,
                self.gutter,
                y,
                columns,
                window.shown(),
                buffer.tab_width(),
                &highlight,
            );
        }
    }
}

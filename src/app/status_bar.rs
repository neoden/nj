//! The status bar: one row with two halves. What they say is put together
//! by the application for every frame; how they share the row is decided
//! here.

use crate::canvas::style::{CellStyle, Ink};
use crate::canvas::{Canvas, pad};
use crate::text::layout;

/// The bar holds one-line strings rather than code, so a tab in one of
/// them is worth a single column.
const TAB_WIDTH: usize = 1;

/// What the status bar says in one frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusBar {
    /// Whatever is going on right now; empty when nothing is.
    pub left: String,
    /// The document: its name, language, size and where the cursor is.
    pub right: String,
}

impl StatusBar {
    /// Fills the first row of the canvas it is given, from edge to edge.
    pub fn draw(&self, canvas: &mut Canvas) {
        let line = self.line(canvas.width());
        canvas.put_str(0, 0, &line, CellStyle::of(Ink::Status));
    }

    /// The right half takes what the left does not need, but never more
    /// than half the screen while the left has something to say, and what
    /// does not fit is cut from its start: a path loses its first
    /// directories, not the line number at the end. A column at either
    /// edge keeps both off the screen's edges, and one between them, while
    /// the left has something to say, keeps the two apart.
    fn line(&self, width: usize) -> String {
        let message = layout::line_width(&self.left, TAB_WIDTH);
        let gap = match message {
            0 => "",
            _ => " ",
        };
        let room = width.saturating_sub(2 + gap.len());
        // The document's half of the bar includes its margin.
        let half = (width / 2).saturating_sub(1);
        let allowed = match message {
            0 => room,
            _ => half.max(room.saturating_sub(message)),
        };
        let right = tail(&self.right, allowed);
        let columns = layout::line_width(&right, TAB_WIDTH);
        let left = pad(&self.left, room - columns);
        format!(" {left}{gap}{right} ")
    }
}

/// The last `columns` of `text`, with an ellipsis where the rest was.
fn tail(text: &str, columns: usize) -> String {
    let width = layout::line_width(text, TAB_WIDTH);
    if width <= columns {
        return text.to_owned();
    }
    if columns == 0 {
        return String::new();
    }
    // Skip whole clusters until the remainder fits beside the ellipsis.
    let keep = columns - 1;
    let from = layout::cells(text, TAB_WIDTH)
        .find(|cell| width - cell.column <= keep)
        .map_or(text.len(), |cell| cell.byte);
    pad(&format!("…{}", &text[from..]), columns)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status_line(left: &str, right: &str, width: usize) -> String {
        StatusBar {
            left: left.to_owned(),
            right: right.to_owned(),
        }
        .line(width)
    }

    fn columns(line: &str) -> usize {
        layout::line_width(line, TAB_WIDTH)
    }

    #[test]
    fn the_status_bar_is_exactly_as_wide_as_the_screen() {
        assert_eq!(columns(&status_line("left", "right", 20)), 20);
        // Wide glyphs in a path are worth two columns each, which counting
        // characters would have missed.
        assert_eq!(columns(&status_line("left", "日本.rs", 20)), 20);
        // Both halves want more room than there is.
        assert_eq!(columns(&status_line("a long message", "日本語.rs", 12)), 12);
        assert_eq!(columns(&status_line("", "", 8)), 8);
    }

    /// D11: a long path used to take the whole bar and leave the message no
    /// room at all.
    #[test]
    fn a_long_path_gives_way_to_the_message_and_loses_its_start() {
        let line = status_line("changed", "/very/long/path/to/file.rs · Rust · 1:1", 40);
        assert_eq!(columns(&line), 40);
        assert!(line.starts_with(" changed "));
        assert!(line.ends_with("Rust · 1:1 "), "{line:?}");
        assert!(line.contains('…'));

        // With nothing to say on the left, the right may have it all but
        // the margins.
        let line = status_line("", "/very/long/path/to/file.rs · Rust · 1:1", 41);
        assert_eq!(line, " /very/long/path/to/file.rs · Rust · 1:1 ");

        // A message and a name that would fill the bar between them to the
        // last column are still kept apart.
        let line = status_line("Copied to copy.txt", "[stdin] · Text · 2 lines · 1:5", 50);
        assert_eq!(columns(&line), 50);
        assert!(line.contains("copy.txt …"), "{line:?}");

        // The left never pushes the right below half the screen.
        let line = status_line(&"m".repeat(60), "/p/file.rs · 1:1", 40);
        assert_eq!(columns(&line), 40);
        assert!(line.ends_with("/p/file.rs · 1:1 "));
        assert!(line.starts_with(" mmmm"));
    }

    #[test]
    fn a_tail_keeps_whole_clusters() {
        assert_eq!(tail("abcdef", 4), "…def");
        assert_eq!(tail("abc", 4), "abc");
        // `…日本` would be five columns; a wide cluster goes whole or not at all.
        assert_eq!(tail("ab日本", 4), "…本 ");
        assert_eq!(tail("abcdef", 1), "…");
        assert_eq!(tail("abcdef", 0), "");
    }
}

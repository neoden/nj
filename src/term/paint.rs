//! A grid on its way to the terminal: only what differs from the frame
//! before is sent, in the theme's colours. One of the two readers of a
//! grid; the other, `screen`, turns it into text for a scenario.

use std::io::Write;

use anyhow::Result;
use crossterm::style::{Attribute, Print, SetAttribute, SetBackgroundColor, SetForegroundColor};
use crossterm::{cursor, queue};

use super::theme;
use crate::canvas::grid::{Grid, Symbol};
use crate::canvas::style::{CellStyle, Face, Ink, Mark};

/// Sends what differs from `previous` to the terminal — everything, when
/// there is no previous frame to differ from, or it was of another size.
/// Each changed run of a row costs one cursor move; a style is set only
/// when it changes.
pub fn paint(out: &mut impl Write, grid: &Grid, previous: Option<&Grid>) -> Result<()> {
    let previous = previous.filter(|p| p.width() == grid.width() && p.height() == grid.height());
    let mut style = None;

    for y in 0..grid.height() {
        let row = grid.row(y);
        let before = previous.map(|previous| previous.row(y));
        let same = |x: usize| before.is_some_and(|before| before[x] == row[x]);

        let mut x = 0;
        while x < row.len() {
            if same(x) || row[x].symbol == Symbol::Continuation {
                x += 1;
                continue;
            }

            queue!(out, cursor::MoveTo(x as u16, y as u16))?;
            // The run goes on while cells keep differing; a continuation
            // is carried by the cell before it.
            while x < row.len() && !same(x) {
                let cell = &row[x];
                if style != Some(cell.style) {
                    set_style(out, cell.style)?;
                    style = Some(cell.style);
                }
                match &cell.symbol {
                    Symbol::Char(character) => queue!(out, Print(character))?,
                    Symbol::Cluster(cluster) => queue!(out, Print(cluster))?,
                    Symbol::Continuation => {}
                }
                x += 1;
            }
        }
    }

    queue!(out, SetAttribute(Attribute::Reset))?;
    out.flush()?;
    Ok(())
}

fn set_style(out: &mut impl Write, style: CellStyle) -> Result<()> {
    queue!(out, SetAttribute(Attribute::Reset))?;
    let ink = match style.ink {
        // A module is plain: any colour of its own was the keyword's blue
        // or close to it, and `use` stands right before it.
        Ink::Text | Ink::Module => None,
        // Where a function is defined, a call being plain.
        Ink::Function => Some(theme::FUNCTION),
        Ink::Type => Some(theme::TYPE),
        // The number of the current line is lit, the others stay dim.
        Ink::Gutter if style.mark == Mark::CurrentLine => Some(theme::FOREGROUND),
        Ink::Gutter | Ink::Rule => Some(theme::DIM),
        Ink::Status => {
            queue!(
                out,
                SetForegroundColor(theme::BACKGROUND.into()),
                SetBackgroundColor(theme::STATUS.into())
            )?;
            None
        }
        Ink::Comment => Some(theme::COMMENT),
        // A builtin is told from a keyword in the frames, not yet on the
        // screen.
        Ink::Keyword | Ink::Builtin => Some(theme::KEYWORD),
        Ink::String => Some(theme::STRING),
        Ink::Constant => Some(theme::CONSTANT),
        // Next to `break` and `continue`, so of the keyword's family, and
        // told from it.
        Ink::Label => Some(theme::LABEL),
        // As `git diff` colours them.
        Ink::Added => Some(theme::ADDED),
        Ink::Deleted => Some(theme::DELETED),
        Ink::Code => Some(theme::CODE),
    };
    if let Some(ink) = ink {
        queue!(out, SetForegroundColor(ink.into()))?;
    }
    match style.mark {
        Mark::None => {}
        Mark::CurrentLine => queue!(out, SetBackgroundColor(theme::CURRENT_LINE.into()))?,
        Mark::Selected => queue!(out, SetBackgroundColor(theme::SELECTION.into()))?,
        // Underlined rather than coloured, so that a hit reads the same
        // whatever the terminal's palette looks like.
        Mark::Matched => queue!(out, SetAttribute(Attribute::Underlined))?,
        // The same block on whatever it stands, a keyword or a string.
        Mark::Cursor => queue!(
            out,
            SetForegroundColor(theme::BACKGROUND.into()),
            SetBackgroundColor(theme::FOREGROUND.into())
        )?,
        Mark::Hint => queue!(
            out,
            SetForegroundColor(theme::BACKGROUND.into()),
            SetBackgroundColor(theme::HINT.into())
        )?,
    }
    for (face, attribute) in [
        (Face::BOLD, Attribute::Bold),
        (Face::ITALIC, Attribute::Italic),
        (Face::STRIKE, Attribute::CrossedOut),
        (Face::UNDERLINE, Attribute::Underlined),
    ] {
        if style.face.contains(face) {
            queue!(out, SetAttribute(attribute))?;
        }
    }
    Ok(())
}

/// What was sent to the terminal, with the escape sequences taken out, for
/// a test to read what a frame drew.
#[cfg(test)]
pub(crate) fn visible(sent: &[u8]) -> String {
    let mut text = String::new();
    let sent = String::from_utf8_lossy(sent);
    let mut chars = sent.chars();
    while let Some(character) = chars.next() {
        if character != '\x1b' {
            text.push(character);
            continue;
        }
        // A CSI sequence runs to its final byte, a letter.
        for byte in chars.by_ref() {
            if byte.is_ascii_alphabetic() {
                break;
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(grid: &Grid, previous: Option<&Grid>) -> String {
        let mut out = Vec::new();
        paint(&mut out, grid, previous).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn only_what_changed_is_sent() {
        let mut before = Grid::new(10, 2);
        before.put_str(0, 0, "hello", CellStyle::default());
        let mut after = before.clone();
        after.put_str(0, 0, "hallo", CellStyle::default());
        after.put_str(0, 1, "x", CellStyle::marked(Mark::Cursor));

        let sent = painted(&after, Some(&before));
        // Two moves, one per changed run: to the `a`, and to the `x`.
        assert!(sent.contains("\x1b[1;2H"));
        assert!(sent.contains("\x1b[2;1H"));
        assert_eq!(sent.matches('H').count(), 2);
        assert_eq!(visible(sent.as_bytes()), "ax");
    }

    #[test]
    fn a_first_frame_and_a_resize_send_everything() {
        let mut grid = Grid::new(4, 1);
        grid.put_str(0, 0, "ab", CellStyle::default());
        assert!(painted(&grid, None).contains("ab  "));

        let smaller = Grid::new(3, 1);
        assert!(painted(&grid, Some(&smaller)).contains("ab  "));
    }

    #[test]
    fn a_style_is_set_once_per_run_of_it() {
        let mut grid = Grid::new(6, 1);
        grid.put_str(0, 0, "abc", CellStyle::marked(Mark::Selected));
        grid.put_str(3, 0, "def", CellStyle::default());
        let sent = painted(&grid, None);
        // Reset, set once for the selection, reset once for the rest, and
        // the trailing reset.
        assert_eq!(sent.matches("\x1b[0m").count(), 3);
    }

    /// Each face is an attribute of the terminal: 1 bold, 3 italic, 9
    /// crossed out, 4 underlined. A cell with two faces gets both.
    #[test]
    fn a_face_is_sent_as_the_attributes_of_the_terminal() {
        let mut grid = Grid::new(4, 1);
        grid.put_str(0, 0, "a", CellStyle::faced(Face::BOLD | Face::ITALIC));
        grid.put_str(1, 0, "b", CellStyle::faced(Face::STRIKE));
        grid.put_str(2, 0, "c", CellStyle::faced(Face::UNDERLINE));
        let sent = painted(&grid, None);
        assert!(sent.contains("\x1b[1m\x1b[3ma"));
        assert!(sent.contains("\x1b[9mb"));
        assert!(sent.contains("\x1b[4mc"));
        // The plain cell after them is reset.
        assert!(sent.contains("\x1b[0m "));
    }
}

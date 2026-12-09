//! What was copied, and how it goes back in. Kept as one piece per cursor so
//! that a multi-cursor copy can be pasted into the same number of cursors;
//! taken as whole lines when nothing was selected, and put back as such.
//!
//! The clipboard is the application's, lent to whoever copies or pastes.
//! The desktop's clipboard stands behind it: what is put here goes there
//! as well, and what is taken from here is what the desktop holds if
//! someone else has copied since. Whoever is lent the clipboard sees none
//! of that.

use std::ops::Range;

use crate::text::Text;
use crate::text::selection::{Selection, SelectionSet};
use crate::text::transaction::{self, Change, CursorAfter, Transaction};

/// The clipboard outside the editor, whatever reaches it. A test can
/// stand in for the desktop.
pub trait Desktop {
    fn read(&mut self) -> Option<String>;
    fn write(&mut self, text: &str);
}

#[derive(Default)]
pub struct Clipboard {
    pieces: Vec<String>,
    /// Copied with nothing selected, meaning whole lines were taken and whole
    /// lines should be put back.
    lines: bool,
    /// Left out by default, so that tests never touch the real clipboard
    /// unless they hand in one of their own.
    desktop: Option<Box<dyn Desktop>>,
}

impl std::fmt::Debug for Clipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Clipboard")
            .field("pieces", &self.pieces)
            .field("lines", &self.lines)
            .field("desktop", &self.desktop.is_some())
            .finish()
    }
}

impl Clipboard {
    /// Puts the desktop's clipboard behind this one.
    pub fn connect(&mut self, desktop: impl Desktop + 'static) {
        self.desktop = Some(Box::new(desktop));
    }

    fn set(&mut self, pieces: Vec<String>, lines: bool) {
        self.pieces = pieces;
        self.lines = lines;
    }

    /// Brings the clipboard up to date before something is taken from it.
    /// Someone else may have copied since we did, and then our pieces are
    /// stale: what the desktop holds is one piece of text, and it is not
    /// made of lines.
    pub fn refresh(&mut self) {
        let Some(text) = self.desktop.as_mut().and_then(|desktop| desktop.read()) else {
            return;
        };
        if text != self.text() {
            self.set(vec![text], false);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    pub fn holds_lines(&self) -> bool {
        self.lines
    }

    pub fn text(&self) -> String {
        match self.lines {
            true => self.pieces.concat(),
            false => self.pieces.join("\n"),
        }
    }

    /// Cursor for cursor when the counts agree; otherwise every cursor gets
    /// the whole thing.
    pub fn pieces_for(&self, cursors: usize) -> Vec<String> {
        match self.pieces.len() == cursors {
            true => self.pieces.clone(),
            false => vec![self.text(); cursors],
        }
    }

    /// Takes what the cursors cover. With nothing selected, whole lines are
    /// taken, which is what every editor with this binding does; a line under
    /// several cursors is taken once, however many of them sit on it. What
    /// was taken goes to the desktop's clipboard as well.
    pub fn copy_from(&mut self, text: &Text, selections: &SelectionSet) {
        let lines = selections.iter().all(Selection::is_empty);
        let pieces = match lines {
            true => selections
                .touched_lines(text)
                .into_iter()
                .map(|line| {
                    let mut piece = text.substring(line_range(text, line));
                    if !piece.ends_with('\n') {
                        piece.push('\n');
                    }
                    piece
                })
                .collect(),
            false => selections
                .iter()
                .map(|selection| text.substring(selection.range()))
                .collect(),
        };
        self.set(pieces, lines);
        let copied = self.text();
        if let Some(desktop) = &mut self.desktop {
            desktop.write(&copied);
        }
    }

    /// Removes what `copy_from` just took. Lines go one change per line
    /// rather than per cursor: a line removed twice would take the line after
    /// it as well. `None` when there was nothing to remove.
    pub fn cut_from(&self, text: &Text, selections: &SelectionSet) -> Option<Transaction> {
        if !self.lines {
            let transaction =
                Transaction::edit(selections, CursorAfter::EndOfChange, |selection| {
                    (selection.range(), String::new())
                });
            return (!transaction.is_empty()).then_some(transaction);
        }

        let lines = selections.touched_lines(text);
        let changes: Vec<Change> = lines
            .iter()
            .enumerate()
            .map(|(index, &line)| {
                let mut range = line_range(text, line);
                // The last line has no break after it, so the one before it
                // goes instead — unless that break is the end of a line
                // being cut as well, which takes it itself.
                let last = line + 1 == text.line_count();
                let joined = index > 0 && lines[index - 1] + 1 == line;
                if last && !joined {
                    range.start = range.start.saturating_sub(1);
                }
                Change {
                    range,
                    text: String::new(),
                }
            })
            .collect();
        let after = selections
            .mapped(|selection| Selection::cursor(transaction::displace(selection.head, &changes)));
        Some(Transaction::over_lines(selections, changes, after))
    }

    /// Puts the pieces back. Whole lines land above the line a cursor is on,
    /// so cursors sharing a line share the one insertion, and only that one
    /// takes a piece.
    pub fn paste_into(&self, text: &Text, selections: &SelectionSet) -> Transaction {
        let leading = match self.lines {
            true => selections.first_on_each_line(text, |selection| selection.head),
            false => vec![true; selections.len()],
        };
        // Which cursors take a piece, and which piece: the pieces are handed
        // out in order to those that do, the rest get none.
        let mut pieces = self
            .pieces_for(leading.iter().filter(|&&first| first).count())
            .into_iter();
        let takes: Vec<Option<String>> = leading
            .into_iter()
            .map(|first| first.then(|| pieces.next().unwrap_or_default()))
            .collect();

        let cursor = match self.lines {
            true => CursorAfter::Displaced,
            false => CursorAfter::EndOfChange,
        };
        let changes = selections.iter().zip(takes).map(|(selection, piece)| {
            let Some(piece) = piece else {
                return (selection.head..selection.head, String::new());
            };
            let range = match self.lines {
                true => {
                    let start = text.line_start(text.line_of(selection.head));
                    start..start
                }
                false => selection.range(),
            };
            (range, piece)
        });
        Transaction::over(selections, cursor, changes)
    }
}

/// A whole line with the break after it, which is what a copy takes when
/// nothing is selected.
fn line_range(text: &Text, line: usize) -> Range<usize> {
    let start = text.line_start(line);
    start..(start + text.line_len(line) + 1).min(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clipboard(pieces: &[&str], lines: bool) -> Clipboard {
        let mut clipboard = Clipboard::default();
        clipboard.set(
            pieces.iter().map(|&piece| piece.to_owned()).collect(),
            lines,
        );
        clipboard
    }

    #[test]
    fn matching_cursor_counts_get_a_piece_each() {
        let clipboard = clipboard(&["one", "two"], false);
        assert_eq!(clipboard.pieces_for(2), ["one", "two"]);
    }

    #[test]
    fn a_lone_cursor_gets_everything() {
        let clipboard = clipboard(&["one", "two"], false);
        assert_eq!(clipboard.pieces_for(1), ["one\ntwo"]);
    }

    #[test]
    fn mismatched_counts_get_everything_each() {
        let clipboard = clipboard(&["one", "two"], false);
        assert_eq!(
            clipboard.pieces_for(3),
            ["one\ntwo", "one\ntwo", "one\ntwo"]
        );
    }

    #[test]
    fn copied_lines_already_carry_their_breaks() {
        let clipboard = clipboard(&["one\n", "two\n"], true);
        assert_eq!(clipboard.text(), "one\ntwo\n");
    }
}

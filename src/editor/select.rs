//! Commands that change what is selected and nothing else. The text is
//! only read.

use super::Editor;
use crate::buffer::Buffer;
use crate::text::Text;
use crate::text::selection::{Selection, SelectionSet};

/// What a click does with the cursors, one of three: the modifiers held
/// decide which, and nothing else about the mouse is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickKind {
    /// A cursor where the click landed, and no other.
    Place,
    /// One more cursor, the others kept — Alt.
    Add,
    /// The selection's head to the click, its anchor kept — Shift.
    Extend,
}

impl Editor {
    /// Replaces the selections outright. Offsets from outside are not
    /// trusted: a socket may send any number, and a number past the end or
    /// inside a character is a panic later.
    pub(super) fn set_selections(&mut self, buffer: &Buffer, selections: SelectionSet) {
        let text = buffer.text();
        let snapped = selections.mapped(|selection| Selection {
            anchor: text.snap(selection.anchor),
            head: text.snap(selection.head),
            goal_column: None,
        });
        self.place(buffer, snapped);
    }

    /// A click at a cell of the editor's area: `row` down from its top,
    /// `column` right from its left edge, the gutter included.
    pub(super) fn click(&mut self, buffer: &Buffer, row: usize, column: usize, kind: ClickKind) {
        let offset = self.offset_at_cell(buffer, row, column);
        let clicked = match kind {
            ClickKind::Place => SelectionSet::single(offset),
            ClickKind::Add => {
                let mut added = self.selections().clone();
                added.push(Selection::cursor(offset));
                added
            }
            // Extending is one selection's business: the primary keeps its
            // anchor, and any other cursor goes, as under a plain click.
            ClickKind::Extend => Selection {
                anchor: self.selections().primary().anchor,
                head: offset,
                goal_column: None,
            }
            .into(),
        };
        // The click landed on screen, so the screen stays: a cursor placed
        // on the top row must not pull the margin above it into view.
        self.put(clicked);
    }

    /// The pointer moved with the button held: the primary selection
    /// reaches from where it was anchored to the cell under the pointer.
    pub(super) fn drag(&mut self, buffer: &Buffer, row: usize, column: usize) {
        let dragged = Selection {
            anchor: self.selections().primary().anchor,
            head: self.offset_at_cell(buffer, row, column),
            goal_column: None,
        };
        self.place(buffer, dragged.into());
    }

    /// The place in the text under a cell of the editor's area. A cell in
    /// the gutter is the start of its row.
    fn offset_at_cell(&self, buffer: &Buffer, row: usize, column: usize) -> usize {
        self.offset_at_screen(buffer, row, column.saturating_sub(self.gutter))
    }

    /// Puts the cursor at a line and a column of it, both counted from
    /// zero. The column is in characters, as a compiler counts them, not in
    /// cells: a tab is one. Past the end of the text is its last line, and
    /// past the end of a line is that end.
    pub(super) fn go_to(&mut self, buffer: &Buffer, line: usize, column: usize) {
        let text = buffer.text();
        let line = line.min(text.line_count().saturating_sub(1));
        let start = text.line_start(line);
        let end = start + text.line_len(line);
        let bytes: usize = text
            .chunks_in(start..end)
            .flat_map(str::chars)
            .take(column)
            .map(char::len_utf8)
            .sum();
        self.place(buffer, Selection::cursor(start + bytes).into());
    }

    /// Selects whole lines, `first` to `last` counted from zero, with
    /// their breaks, as `select_line` takes them. The cursor is at the
    /// start of the first, so that lines taller than the screen are shown
    /// from where they begin. Lines past the end of the text are left out;
    /// with all of them past it nothing is selected, and the cursor is at
    /// the end of the text.
    pub(super) fn select_lines(&mut self, buffer: &Buffer, first: usize, last: usize) {
        let text = buffer.text();
        let count = text.line_count();
        let lines = match first < count {
            true => Selection {
                anchor: after_line(text, last.min(count - 1)),
                head: text.line_start(first),
                goal_column: None,
            },
            false => Selection::cursor(text.len()),
        };
        self.place(buffer, lines.into());
    }

    /// Scrolls so that the lines of the selection are in the middle of the
    /// screen, top to bottom. For a file opened at a place: moving there
    /// from the top would leave it at the bottom edge.
    pub(super) fn center_on_selection(&mut self, buffer: &Buffer) {
        let text = buffer.text();
        let selection = self.selections().primary();
        let (start, end) = (selection.min(), selection.max());
        let first = text.line_of(start);
        let last = text.line_of(end);
        // Whole lines selected end where the next line starts, and that
        // line is not one of them: the last of them ends a byte earlier,
        // at its line break.
        let end = match last > first && text.line_start(last) == end {
            true => end - 1,
            false => end,
        };
        self.center(buffer, start, end);
    }

    /// Keeps the primary cursor only.
    pub(super) fn remove_secondary_cursors(&mut self, buffer: &Buffer) {
        let primary = self.selections().primary();
        self.place(buffer, primary.into());
    }

    /// Collapses every selection to its cursor.
    pub(super) fn cancel_selection(&mut self) {
        let cursors = self
            .selections()
            .mapped(|selection| Selection::cursor(selection.head));
        self.put(cursors);
    }

    /// Takes the lines a selection touches, break included. Pressing again
    /// swallows the next line, because the selection now ends on its start.
    pub(super) fn select_line(&mut self, buffer: &Buffer) {
        let text = buffer.text();
        let lines = self.selections().mapped(|selection| Selection {
            anchor: text.line_start(text.line_of(selection.min())),
            head: after_line(text, text.line_of(selection.max())),
            goal_column: None,
        });
        self.place(buffer, lines);
    }

    /// The screen stays where it is: jumping to the end of the file is not
    /// what anyone wants from selecting everything.
    pub(super) fn select_all(&mut self, buffer: &Buffer) {
        let all = Selection {
            anchor: 0,
            head: buffer.text().len(),
            goal_column: None,
        };
        self.put(all.into());
    }
}

/// A line or a column as a person writes it, counting from one, turned
/// into one counted from zero. Digits and nothing else: `parse` alone would
/// take `+42` too. A number too large to hold is the largest there is, and
/// so past the end of any text, like any other number that is.
pub fn line_number(typed: &str) -> Option<usize> {
    if typed.is_empty() || !typed.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(
        typed
            .parse::<usize>()
            .unwrap_or(usize::MAX)
            .saturating_sub(1),
    )
}

/// Where a line ends, its break included: where the next one starts, or
/// the end of the text.
fn after_line(text: &Text, line: usize) -> usize {
    match line + 1 < text.line_count() {
        true => text.line_start(line + 1),
        false => text.len(),
    }
}

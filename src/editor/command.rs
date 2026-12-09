//! Everything the editor can be asked to do, as values, and the one place
//! they are carried out. Whoever holds the editor lends it the buffer and
//! the clipboard for the command and gets a reply back.

use bitflags::bitflags;

use super::clipboard::Clipboard;
use super::dialogue::Dialogue;
use super::select::ClickKind;
use super::{Editor, Outcome};
use crate::buffer::{Buffer, Editing};
use crate::canvas::Area;
use crate::form::Request;
use crate::text::layout;
use crate::text::movement::{Direction, Motion};
use crate::text::selection::SelectionSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Move {
        motion: Motion,
        extend: bool,
    },
    /// Rows; the cursors stay where they are, which may leave them off
    /// screen until something moves them again.
    Scroll(isize),
    /// Soft wrap, on or off.
    ToggleWrap,

    /// Text from the keyboard, in place of every selection.
    Type(String),
    Newline,
    Delete(Motion),
    Indent,
    Outdent,
    ToggleComment,
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,

    SelectAll,
    SelectLine,
    /// Collapses every selection to its cursor.
    CancelSelection,
    /// Keeps the primary cursor only.
    RemoveSecondary,
    AddCursor(Direction),
    NextOccurrence,
    /// Every hit of the search while one is going on; otherwise every
    /// whole-word occurrence of what is selected.
    AllOccurrences,
    /// Replaces the selections outright.
    SetSelections(SelectionSet),
    /// At a cell of the editor's area: `row` down from its top, `column`
    /// right from its left edge, the gutter included.
    Click {
        row: usize,
        column: usize,
        kind: ClickKind,
    },
    Drag {
        row: usize,
        column: usize,
    },

    /// The cursor to a line and a column of it, both counted from zero.
    /// For whoever knows the place already; `GoToLine` asks for it.
    PlaceCursor {
        line: usize,
        column: usize,
    },
    /// Whole lines selected, `first` to `last` counted from zero.
    SelectLines {
        first: usize,
        last: usize,
    },
    /// The lines of the selection to the middle of the screen.
    Center,

    /// The next hit of the search going on, or of the last one, brought
    /// back.
    FindNext(Direction),
    /// Puts out the highlighted hits, until `FindNext` brings them back.
    EndSearch,

    /// Goes to a line, which it asks for first.
    GoToLine,
    /// Searches for what it asks for first. Asking starts nothing and ends
    /// nothing: a search going on goes on until the answer puts another in
    /// its place.
    Find,
    /// Replaces the hits of a search one at a time: asks what to find and
    /// what to put in its place, then at each hit whether to.
    Replace,
}

/// What happened outside the editor that it has to know of. Not a command:
/// nobody asked the editor to do anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The form the editor needed was answered.
    Answered(Answer),
    /// The form the editor needed is gone without an answer: `Esc`, a
    /// click in the text, another form in its place.
    Closed,
    /// The area of the screen the editor has from now on. Said when it
    /// becomes another: the terminal changed size, a panel opened or
    /// closed, or the editor was just made and has none yet.
    Resized(Area),
    /// The text was changed from outside the editor: the file was read
    /// again. What changed is in the buffer's journal.
    TextChanged,
}

bitflags! {
    /// What the editor is in the middle of, for whoever turns keys into
    /// commands: a key may mean one thing while a search is going on and
    /// another when not. The application binds keys to these without
    /// knowing what they are.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Context: u8 {
        /// A search is in progress, whether or not it has found anything.
        const SEARCHING = 1;
        /// There is more than one cursor.
        const MULTIPLE_CURSORS = 2;
    }
}

/// The answer to a form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// What the fields held when they were submitted, top to bottom;
    /// `alternate` when by `Shift+Enter`.
    Fields {
        values: Vec<String>,
        alternate: bool,
    },
    /// The key of the answer chosen, one of those the question offered.
    Key(char),
    /// The label of the item picked from a list.
    Picked(String),
}

/// What comes back from the editor after a command or an event.
#[derive(Debug)]
#[must_use]
pub struct Reply {
    /// A line for the status bar.
    pub say: Option<String>,
    /// The form the editor needs shown now. Not a request to open one but
    /// the state of things: `None` means the editor needs no form, and one
    /// of its that is still on screen goes.
    pub form: Option<Request>,
    /// What the editor is in the middle of now.
    pub context: Context,
    /// The editor's part of the status bar.
    pub status: Status,
}

/// The editor's part of the status bar, as pieces of text for the
/// application to place. What they say is the editor's alone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    /// What is going on, piece by piece: a search and how far through its
    /// hits the cursor is, how many cursors there are. Empty when nothing
    /// is going on.
    pub activity: Vec<String>,
    /// Where the cursor is: its line and column, counted from one.
    pub position: String,
}

impl Editor {
    /// The editor of `buffer` as it starts, and the reply that says what
    /// state that is: whoever holds the editor learns its state from its
    /// replies, the first one included.
    pub fn start(buffer: &Buffer) -> (Self, Reply) {
        let editor = Self::new(buffer);
        let reply = editor.reply(buffer, Outcome::Done);
        (editor, reply)
    }

    /// The way a command reaches the editor. What each one means is
    /// decided in the method it is routed to.
    pub fn execute(
        &mut self,
        command: Command,
        mut buffer: Editing<'_>,
        clipboard: &mut Clipboard,
    ) -> Reply {
        let buffer = &mut buffer;
        // Most commands have nothing to say; the few that do say it here.
        let mut outcome = Outcome::Done;
        match command {
            Command::Move { motion, extend } => self.move_selections(buffer, motion, extend),
            Command::Scroll(rows) => self.scroll_rows(rows, buffer),
            Command::ToggleWrap => self.toggle_wrap(buffer),

            Command::Type(text) => self.type_text(buffer, &text),
            Command::Newline => self.insert_newline(buffer),
            Command::Delete(motion) => self.delete(buffer, motion),
            Command::Indent => self.indent(buffer),
            Command::Outdent => self.outdent(buffer),
            Command::ToggleComment => outcome = self.toggle_comment(buffer),
            Command::Undo => self.undo(buffer),
            Command::Redo => self.redo(buffer),
            Command::Copy => self.copy(buffer, clipboard),
            Command::Cut => self.cut(buffer, clipboard),
            Command::Paste => self.paste(buffer, clipboard),

            Command::SelectAll => self.select_all(buffer),
            Command::SelectLine => self.select_line(buffer),
            Command::CancelSelection => self.cancel_selection(),
            Command::RemoveSecondary => self.remove_secondary_cursors(buffer),
            Command::AddCursor(direction) => self.add_cursor(buffer, direction),
            Command::NextOccurrence => self.select_next_occurrence(buffer),
            // What is lit is what gets the cursors, wherever the cursor
            // happens to stand.
            Command::AllOccurrences => {
                outcome = match self.has_search() {
                    true => self.select_all_matches(buffer),
                    false => self.select_all_occurrences(buffer),
                }
            }
            Command::SetSelections(selections) => self.set_selections(buffer, selections),
            Command::Click { row, column, kind } => self.click(buffer, row, column, kind),
            Command::Drag { row, column } => self.drag(buffer, row, column),

            Command::PlaceCursor { line, column } => self.go_to(buffer, line, column),
            Command::SelectLines { first, last } => self.select_lines(buffer, first, last),
            Command::Center => self.center_on_selection(buffer),

            Command::FindNext(direction) => outcome = self.search_next(buffer, direction),
            Command::EndSearch => self.end_search(),

            Command::GoToLine => outcome = self.begin(Dialogue::GoToLine),
            Command::Find => {
                let seed = self.query_seed(buffer).unwrap_or_default();
                outcome = self.begin(Dialogue::Find { seed });
            }
            Command::Replace => {
                let seed = self.query_seed(buffer).unwrap_or_default();
                let last = self.search.last_replacement.clone().unwrap_or_default();
                outcome = self.begin(Dialogue::Replace { seed, last });
            }
        }
        self.reply(buffer, outcome)
    }

    /// The way an event reaches the editor.
    pub fn notify(&mut self, event: Event, mut buffer: Editing<'_>) -> Reply {
        let buffer = &mut buffer;
        let outcome = match event {
            Event::Answered(answer) => self.answer(buffer, answer),
            Event::Closed => self.break_off(),
            Event::Resized(area) => {
                self.resize(area, buffer);
                Outcome::Done
            }
            Event::TextChanged => {
                // A conversation that stands on the text as it was is over.
                let said = match &self.dialogue {
                    Some(dialogue) if !dialogue.outlives_text_change() => self.break_off(),
                    _ => Outcome::Done,
                };
                self.text_changed(buffer);
                said
            }
        };
        self.reply(buffer, outcome)
    }

    /// What the command or the event had to say, and the state the editor
    /// is left in, read off it in this one place.
    fn reply(&self, buffer: &Buffer, outcome: Outcome) -> Reply {
        let cursors = self.selections().len();
        let mut context = Context::empty();
        context.set(Context::SEARCHING, self.has_search());
        context.set(Context::MULTIPLE_CURSORS, cursors > 1);

        let head = self.selections().primary().head;
        let line = buffer.text().line_of(head);
        let column = layout::column_at(buffer.text(), head, buffer.tab_width());
        let activity = [
            self.search_status(),
            match cursors {
                1 => String::new(),
                count => format!("{count} cursors"),
            },
        ];

        Reply {
            say: match outcome {
                Outcome::Done => None,
                Outcome::Say(message) => Some(message),
            },
            form: self.request(),
            context,
            status: Status {
                activity: activity
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect(),
                position: format!("{}:{}", line + 1, column + 1),
            },
        }
    }
}

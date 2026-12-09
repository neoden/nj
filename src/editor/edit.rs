//! Commands that change the text. Each builds one transaction from the
//! cursors and the text as they are, and applies its changes through the
//! handle the buffer's owner lent for the command. The buffer's history
//! holds the text alone; where the cursors stood around each step of it
//! is kept here.

use std::collections::BTreeMap;

use super::clipboard::Clipboard;
use super::{Editor, Outcome, lines};
use crate::buffer::{Buffer, Editing, Revision};
use crate::text::anchor::Bias;
use crate::text::movement::{self, Class, Direction, Motion};
use crate::text::selection::SelectionSet;
use crate::text::transaction::{CursorAfter, Transaction};

/// What an edit was, for deciding whether the next one continues it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EditKind {
    Insert(Class),
    Delete(Direction),
    /// Never joins anything: pastes, line breaks, word deletions.
    Other,
}

/// Where this editor's cursors stood around the steps of the buffer's
/// history, by the name of the step. Undoing a step puts them back where
/// they were before it, redoing where they were after. A step this editor
/// knows nothing of — another editor made it — has no entry, and the
/// cursors are brought through it by the buffer's journal.
#[derive(Debug, Default)]
pub(super) struct CursorHistory {
    steps: BTreeMap<Revision, Around>,
    /// The last edit this editor made, and the step it went into.
    last: Option<(EditKind, Revision)>,
}

#[derive(Debug)]
struct Around {
    before: SelectionSet,
    after: SelectionSet,
}

impl Editor {
    /// Text from the keyboard, put in place of every selection. A single
    /// character joins the typing before it into one undo step; a paste or
    /// a line break stands alone.
    pub(super) fn type_text(&mut self, buffer: &mut Editing<'_>, typed: &str) {
        self.insert(buffer, typed, insert_kind(typed));
    }

    /// Text put in place of every selection, as an undo step of its own
    /// whatever the text: a replacement at a hit is not typing.
    pub(super) fn replace_selections(&mut self, buffer: &mut Editing<'_>, replacement: &str) {
        self.insert(buffer, replacement, EditKind::Other);
    }

    fn insert(&mut self, buffer: &mut Editing<'_>, inserted: &str, kind: EditKind) {
        let transaction =
            Transaction::edit(self.selections(), CursorAfter::EndOfChange, |selection| {
                (selection.range(), inserted.to_owned())
            });
        self.apply(buffer, transaction, kind);
    }

    pub(super) fn insert_newline(&mut self, buffer: &mut Editing<'_>) {
        let transaction = lines::newline(buffer.text(), self.selections());
        self.apply(buffer, transaction, EditKind::Other);
    }

    /// `Tab` indents whole lines when a selection crosses one, and otherwise
    /// moves every cursor to the next tab stop from where it stands.
    pub(super) fn indent(&mut self, buffer: &mut Editing<'_>) {
        let selecting = self
            .selections()
            .iter()
            .any(|selection| !selection.is_empty());
        let transaction = match selecting {
            true => lines::indent(buffer.text(), self.selections(), buffer.indent()),
            false => lines::tab_stops(
                buffer.text(),
                self.selections(),
                buffer.indent(),
                buffer.tab_width(),
            ),
        };
        self.apply(buffer, transaction, EditKind::Other);
    }

    pub(super) fn outdent(&mut self, buffer: &mut Editing<'_>) {
        if let Some(transaction) = lines::outdent(buffer.text(), self.selections(), buffer.indent())
        {
            self.apply(buffer, transaction, EditKind::Other);
        }
    }

    pub(super) fn toggle_comment(&mut self, buffer: &mut Editing<'_>) -> Outcome {
        let Some(token) = buffer.language().line_comment else {
            return Outcome::Say("No line comment for this language".to_owned());
        };
        if let Some(transaction) =
            lines::toggle_comment(buffer.text(), self.selections(), token, buffer.tab_width())
        {
            self.apply(buffer, transaction, EditKind::Other);
        }
        Outcome::Done
    }

    /// A cursor with nothing selected eats the neighbouring text instead.
    pub(super) fn delete(&mut self, buffer: &mut Editing<'_>, motion: Motion) {
        let text = buffer.text();
        let indent = buffer.indent();
        // Cursors are disjoint, but what each one reaches for is not: two
        // cursors in one word both want the whole word. What an earlier
        // cursor takes is not taken again.
        let mut taken = 0;
        let changes = self.selections().iter().map(|selection| {
            let head = selection.head;
            let range = if !selection.is_empty() {
                selection.range()
            } else if let Some(range) = lines::deletion_to_tab_stop(text, indent, motion, head) {
                range
            } else {
                let target = match motion {
                    Motion::Word(direction) => movement::word(text, head, direction),
                    Motion::LineEdge(direction) => movement::line_edge(text, head, direction),
                    Motion::Grapheme(direction) => movement::grapheme(text, head, direction),
                    _ => head,
                };
                head.min(target)..head.max(target)
            };
            let range = range.start.max(taken)..range.end.max(taken);
            taken = range.end;
            (range, String::new())
        });
        let transaction = Transaction::over(self.selections(), CursorAfter::EndOfChange, changes);

        let kind = match motion {
            Motion::Grapheme(direction) => EditKind::Delete(direction),
            _ => EditKind::Other,
        };
        if !transaction.is_empty() {
            self.apply(buffer, transaction, kind);
        }
    }

    /// Puts what the cursors cover on the clipboard, which the application
    /// lends for the command.
    pub(super) fn copy(&self, buffer: &Buffer, clipboard: &mut Clipboard) {
        clipboard.copy_from(buffer.text(), self.selections());
    }

    pub(super) fn cut(&mut self, buffer: &mut Editing<'_>, clipboard: &mut Clipboard) {
        self.copy(buffer, clipboard);
        if let Some(transaction) = clipboard.cut_from(buffer.text(), self.selections()) {
            self.apply(buffer, transaction, EditKind::Other);
        }
    }

    pub(super) fn paste(&mut self, buffer: &mut Editing<'_>, clipboard: &mut Clipboard) {
        clipboard.refresh();
        if clipboard.is_empty() {
            return;
        }
        let transaction = clipboard.paste_into(buffer.text(), self.selections());
        self.apply(buffer, transaction, EditKind::Other);
    }

    pub(super) fn undo(&mut self, buffer: &mut Editing<'_>) {
        if let Some(revision) = buffer.undo() {
            let before = self.history.steps.get(&revision).map(|step| &step.before);
            self.restored(buffer, before.cloned());
        }
    }

    pub(super) fn redo(&mut self, buffer: &mut Editing<'_>) {
        if let Some(revision) = buffer.redo() {
            let after = self.history.steps.get(&revision).map(|step| &step.after);
            self.restored(buffer, after.cloned());
        }
    }

    /// A step of the history has been undone or redone. The cursors go
    /// where they stood on that side of it, if this editor was there to
    /// remember; through the change by the journal if not.
    fn restored(&mut self, buffer: &Buffer, remembered: Option<SelectionSet>) {
        match remembered {
            Some(selections) => self.edited(buffer, selections),
            None => self.carry(buffer),
        }
    }

    /// The text was changed by something other than this editor: the file
    /// was read again. Nobody hands the cursors over, so they are brought
    /// through the change by the journal, and where they stood on both
    /// sides of it is remembered under the step, for undo and redo.
    pub(super) fn text_changed(&mut self, buffer: &Buffer) {
        // A file read again that held the same text left no step behind.
        if !self.is_behind(buffer) {
            return;
        }
        let before = self.selections().clone();
        self.carry(buffer);
        if let Some(revision) = buffer.revision() {
            let after = self.selections().clone();
            self.remember(buffer, revision, Around { before, after });
        }
    }

    /// Brings the cursors through whatever was done to the text since they
    /// were placed. A cursor inside a part that was replaced goes to its
    /// start, since the characters it stood between are gone.
    fn carry(&mut self, buffer: &Buffer) {
        self.fit_gutter(buffer);
        self.catch_up(buffer, Bias::Before);
        self.scroll_to_cursor(buffer);
        self.catch_up_search(buffer);
    }

    /// The editor changes the text here, in `undo` and in `redo`, and
    /// nowhere else.
    fn apply(&mut self, buffer: &mut Editing<'_>, transaction: Transaction, kind: EditKind) {
        let before = transaction.selections_before().clone();
        let after = transaction.selections_after().clone();
        // Typing continues a step only while the edit is still of the same
        // nature — the word boundary ends it — and nothing moved the
        // cursors since.
        let continues = self.history.last.and_then(|(last, revision)| {
            let unmoved = self
                .history
                .steps
                .get(&revision)
                .is_some_and(|step| step.after == before);
            (kind != EditKind::Other && last == kind && unmoved).then_some(revision)
        });

        let revision = buffer.apply(transaction.changes(), continues);
        match self.history.steps.get_mut(&revision) {
            // The step goes on: it began where it began, and ends here now.
            Some(step) if continues == Some(revision) => step.after = after.clone(),
            _ => {
                let around = Around {
                    before,
                    after: after.clone(),
                };
                self.remember(buffer, revision, around);
            }
        }
        self.history.last = Some((kind, revision));
        self.edited(buffer, after);
    }

    /// Keeps the cursors around a step that has just begun, and lets go of
    /// those around steps the buffer's history no longer has.
    fn remember(&mut self, buffer: &Buffer, revision: Revision, around: Around) {
        self.history
            .steps
            .retain(|revision, _| buffer.in_history(*revision));
        self.history.steps.insert(revision, around);
    }

    /// The text has just changed, and these are the cursors the change left
    /// behind. They are placed in the current text, so there is nothing to
    /// catch up on. Every change the editor makes comes through here, so
    /// this is where the hits of a search going on are found again.
    fn edited(&mut self, buffer: &Buffer, selections: SelectionSet) {
        self.fit_gutter(buffer);
        self.place(buffer, selections);
        self.mark_current(buffer);
        self.catch_up_search(buffer);
    }
}

/// Only single characters join a group; a paste or a line break stands alone.
fn insert_kind(inserted: &str) -> EditKind {
    let mut characters = inserted.chars();
    match (characters.next(), characters.next()) {
        (Some(character), None) if character != '\n' => EditKind::Insert(Class::of(character)),
        _ => EditKind::Other,
    }
}

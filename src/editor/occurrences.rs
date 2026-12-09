//! Selecting by what is selected: `Ctrl+D` adds the next occurrence of the
//! word under the cursor, `Ctrl+Shift+L` takes them all. The text is only
//! read.

use std::ops::Range;

use super::{Editor, Outcome};
use crate::buffer::Buffer;
use crate::text::Text;
use crate::text::movement::{self, Direction};
use crate::text::search::Query;
use crate::text::selection::{Selection, SelectionSet};

/// More cursors than this and every keystroke is an edit of that many
/// places. A command that would put a cursor on every hit refuses past it,
/// rather than quietly taking some of the hits (#30).
pub const MAX_CURSORS: usize = 10_000;

pub(super) fn too_many_hits() -> String {
    format!("More than {MAX_CURSORS} occurrences; select fewer")
}

/// A run of `Ctrl+D`: the cursors it left behind, so the next press can
/// tell whether it is the same run, and what it is hunting — settled when
/// the run began, so no press after that has to look at the text again.
/// `None` when the cursors took different words, which leaves nothing to
/// hunt.
#[derive(Debug)]
pub struct Occurrences {
    selections: SelectionSet,
    query: Option<Query>,
}

impl Editor {
    /// First press selects the word under each cursor; every press after that
    /// adds the next occurrence of it, wrapping around the document.
    pub(super) fn select_next_occurrence(&mut self, buffer: &Buffer) {
        let Some(query) = self.take_query(buffer) else {
            return;
        };

        let text = buffer.text();
        let selected = |hit: &Range<usize>| self.selections().iter().any(|s| s.range() == *hit);

        // Hits already under a cursor are passed over, not stopped at: the
        // primary need not be the last one added. Coming back round to the
        // first hit found means there is nothing left to add.
        let from = self.selections().primary().max();
        let Some(first) = query.find(text, from, Direction::Forward) else {
            return;
        };
        let mut hit = first.clone();
        while selected(&hit) {
            let Some(next) = query.find(text, hit.end, Direction::Forward) else {
                return;
            };
            if next == first {
                return;
            }
            hit = next;
        }

        // The new cursor is the one to show, not the primary, which stays
        // where it was.
        let mut added = self.selections().clone();
        added.push(Query::selection(hit.clone()));
        self.put(added);
        self.reveal(buffer, hit.end);
        self.remember_occurrences(query);
    }

    pub(super) fn select_all_occurrences(&mut self, buffer: &Buffer) -> Outcome {
        let Some(query) = self.take_query(buffer) else {
            return Outcome::Done;
        };

        // One past the limit is all it takes to know there are too many.
        let selections: Vec<_> = query
            .all(buffer.text())
            .take(MAX_CURSORS + 1)
            .map(Query::selection)
            .collect();
        if selections.len() > MAX_CURSORS {
            return Outcome::Say(too_many_hits());
        }

        // The primary stays the occurrence the person is on; the others are
        // added around it, as `Ctrl+D` would have added them one by one.
        let at = self.selections().primary().range();
        let primary = selections
            .iter()
            .position(|selection| selection.range() == at)
            .unwrap_or(0);
        self.place(buffer, SelectionSet::from_selections(selections, primary));
        self.remember_occurrences(query);
        Outcome::Done
    }

    /// Bare cursors first expand to the word they touch; only once something
    /// is selected is there anything to search for.
    fn take_query(&mut self, buffer: &Buffer) -> Option<Query> {
        let text = buffer.text();
        if self.selections().iter().any(Selection::is_empty) {
            let words = self.selections().mapped(|selection| {
                if !selection.is_empty() {
                    return selection;
                }
                let word = movement::word_around(text, selection.head);
                Selection {
                    anchor: word.start,
                    head: word.end,
                    goal_column: None,
                }
            });
            // A word is where its cursor was, so the screen has it already.
            self.put(words);
            // The run begins: it hunts the word, if the cursors took one.
            let query = agreed_text(text, self.selections()).map(Query::word);
            self.occurrences = Some(Occurrences {
                selections: self.selections().clone(),
                query,
            });
            return None;
        }

        // The same run going on: what it hunts was settled when it began.
        if let Some(hunt) = &self.occurrences
            && hunt.selections == *self.selections()
        {
            return hunt.query.clone();
        }

        // Anything else moving the cursors means the user chose this text,
        // exactly as it stands — if the selections agree on one.
        agreed_text(text, self.selections()).map(Query::literal)
    }

    fn remember_occurrences(&mut self, query: Query) {
        self.occurrences = Some(Occurrences {
            selections: self.selections().clone(),
            query: Some(query),
        });
    }
}

/// The text every selection holds, when they all hold the same; with
/// different texts there is no one thing to look for, and guessing — the
/// primary's, say — would be harder to predict than doing nothing.
fn agreed_text(text: &Text, selections: &SelectionSet) -> Option<String> {
    let needle = text.substring(selections.primary().range());
    selections
        .iter()
        .all(|selection| text.substring(selection.range()) == needle)
        .then_some(needle)
}

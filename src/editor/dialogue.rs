//! A conversation between the editor and the person at the keyboard: a
//! command that needs something typed or answered before it can be carried
//! out. The application shows the form and knows nothing of what it is
//! for. Here is which conversation is going on, the step it is at, what an
//! answer leads to and what breaking it off means.

use std::collections::VecDeque;
use std::ops::Range;

use super::command::Answer;
use super::select::line_number;
use super::{Editor, Outcome};
use crate::buffer::{Buffer, Editing};
use crate::form::{Choice, FieldSpec, Form, Layout, Request};
use crate::text::anchor::{Anchor, Bias, Version};
use crate::text::movement::Direction;
use crate::text::search::Query;
use crate::text::selection::SelectionSet;

/// The conversation going on, at the step it has reached. Each step holds
/// what it needs to show its form and to carry on from the answer.
#[derive(Debug)]
pub enum Dialogue {
    /// Waiting for a line number to go to.
    GoToLine,
    /// Waiting for what to search for. `seed` is what the field opens
    /// holding, settled when the conversation began.
    Find { seed: String },
    /// Waiting for what to find and what to put in its place. `seed` and
    /// `last` are what the two fields open holding.
    Replace { seed: String, last: String },
    /// Walking the hits of a replacement, asking at each. The hit asked
    /// about is the one selected.
    Replacing {
        replacement: String,
        /// The hits the walk has still to come to, after the selected one.
        /// They are the hits there were when the walk began, so what a
        /// replacement writes is never offered to itself, and the walk is
        /// one round: it is over when none is left.
        ahead: Places,
        /// How many hits were replaced, to say at the end.
        replaced: usize,
    },
}

/// What an answer at a hit of a replacement does.
#[derive(Debug, Clone, Copy)]
enum AtHit {
    Replace,
    Skip,
    ReplaceAll,
}

/// The answers to the question asked at each hit: the key, the label, and
/// what the answer does. One list, read both to show the question and to
/// carry the answer out, so that what is offered and what is done cannot
/// come apart.
const AT_HIT: [(char, &str, AtHit); 3] = [
    ('y', "Replace", AtHit::Replace),
    ('n', "Skip", AtHit::Skip),
    ('a', "Replace all", AtHit::ReplaceAll),
];

/// Places in the text that a conversation keeps while the text changes
/// under it, in the order it will come to them. They are positions in the
/// text as it was at `seen`, and are brought forward by the buffer's
/// journal, as cursors are.
#[derive(Debug)]
pub struct Places {
    ranges: VecDeque<Range<usize>>,
    seen: Version,
}

impl Places {
    fn new(buffer: &Buffer, ranges: impl IntoIterator<Item = Range<usize>>) -> Self {
        Self {
            ranges: ranges.into_iter().collect(),
            seen: buffer.version(),
        }
    }

    /// Brings the places up to the text as it is now. An edge that a
    /// change lands on stays at the start of the change, so that a place
    /// ending where a replacement begins does not grow over it. A place
    /// the journal no longer reaches is forgotten.
    fn catch_up(&mut self, buffer: &Buffer) {
        if self.seen == buffer.version() {
            return;
        }
        let resolve = |offset: usize| {
            buffer.resolve(Anchor {
                version: self.seen,
                offset,
                bias: Bias::Before,
            })
        };
        self.ranges = self
            .ranges
            .iter()
            .filter_map(|range| Some(resolve(range.start)?..resolve(range.end)?))
            .collect();
        self.seen = buffer.version();
    }

    /// The next place to come to, taken off the front.
    fn next(&mut self) -> Option<Range<usize>> {
        self.ranges.pop_front()
    }
}

/// What an answer leads to.
enum Step {
    /// The same form stays up, for the conversation as it is now.
    Stay(Dialogue),
    /// Another form takes its place.
    Next(Dialogue),
    /// The conversation is over, with this to say.
    End(Outcome),
}

impl Dialogue {
    /// What to show at this step.
    fn form(&self) -> Form {
        match self {
            Dialogue::GoToLine => Form::Fields {
                fields: vec![FieldSpec {
                    label: "Line:",
                    seed: String::new(),
                    select: true,
                }],
                alternate: false,
            },
            // The other way to submit searches backward.
            Dialogue::Find { seed } => Form::Fields {
                fields: vec![FieldSpec {
                    label: "Find:",
                    seed: seed.clone(),
                    select: true,
                }],
                alternate: true,
            },
            Dialogue::Replace { seed, last } => Form::Fields {
                fields: vec![
                    FieldSpec {
                        label: "Find:",
                        seed: seed.clone(),
                        select: true,
                    },
                    FieldSpec {
                        label: "Replace:",
                        seed: last.clone(),
                        select: true,
                    },
                ],
                alternate: false,
            },
            Dialogue::Replacing { replacement, .. } => Form::Question {
                text: format!("Replace with \"{replacement}\"?"),
                choices: AT_HIT
                    .iter()
                    .map(|&(key, label, _)| Choice { key, label })
                    .collect(),
                dismiss: "Stop",
                layout: Layout::Line,
            },
        }
    }

    /// The answer to this step's form has come.
    fn answer(self, editor: &mut Editor, buffer: &mut Editing<'_>, answer: Answer) -> Step {
        match (self, answer) {
            (Dialogue::GoToLine, Answer::Fields { values, .. }) => {
                let typed = values.first().map_or("", String::as_str);
                Step::End(match line_number(typed.trim()) {
                    Some(line) => {
                        editor.go_to(buffer, line, 0);
                        Outcome::Done
                    }
                    None => Outcome::Say("Not a line number".to_owned()),
                })
            }

            // What was typed becomes the search, and the selection goes to
            // its first hit from the cursor.
            (Dialogue::Find { .. }, Answer::Fields { values, alternate }) => {
                let needle = values.into_iter().next().unwrap_or_default();
                let direction = match alternate {
                    true => Direction::Backward,
                    false => Direction::Forward,
                };
                Step::End(editor.start_search(buffer, needle, direction))
            }

            // The search starts, and with a hit to stand on the question
            // is asked at it.
            (Dialogue::Replace { .. }, Answer::Fields { values, .. }) => {
                let mut values = values.into_iter();
                let needle = values.next().unwrap_or_default();
                let replacement = values.next().unwrap_or_default();
                let Some(hits) = editor.search_to_walk(buffer, needle) else {
                    return Step::End(Outcome::Done);
                };
                editor.search.last_replacement = Some(replacement.clone());
                // With nothing found there is nothing to walk. The search
                // stays on, and says so on the status bar.
                if hits.is_empty() {
                    return Step::End(Outcome::Say("Not found".to_owned()));
                }
                let ahead = Places::new(buffer, hits);
                // The walk comes to its first hit, and the question takes
                // the place of the fields.
                match walk_on(editor, buffer, replacement, ahead, 0) {
                    Step::Stay(dialogue) => Step::Next(dialogue),
                    step => step,
                }
            }

            (
                Dialogue::Replacing {
                    replacement,
                    ahead,
                    replaced,
                },
                Answer::Key(key),
            ) => match AT_HIT.iter().find(|(choice, _, _)| *choice == key) {
                // The selected hit becomes the replacement, as an undo
                // step of its own.
                Some((_, _, AtHit::Replace)) => {
                    editor.replace_selections(buffer, &replacement);
                    walk_on(editor, buffer, replacement, ahead, replaced + 1)
                }
                // The selected hit stays as it is.
                Some((_, _, AtHit::Skip)) => walk_on(editor, buffer, replacement, ahead, replaced),
                // Every hit not answered for yet becomes the replacement,
                // the selected one and those the walk had still to come
                // to. They become cursors and one insertion does the
                // rest, so it is one undo step. The screen does not follow
                // the cursors; it follows the insertion. The search ends
                // before the insertion, or it would be left looking for
                // what is no longer there.
                Some((_, _, AtHit::ReplaceAll)) => {
                    let selected = editor.selections().primary();
                    let rest = ahead.ranges.into_iter().map(Query::selection);
                    let all: Vec<_> = [selected].into_iter().chain(rest).collect();
                    let count = all.len();
                    editor.put(SelectionSet::from_selections(all, 0));
                    editor.end_search();
                    editor.replace_selections(buffer, &replacement);
                    Step::End(replaced_said(replaced + count))
                }
                // A key that is no answer changes nothing.
                None => Step::Stay(Dialogue::Replacing {
                    replacement,
                    ahead,
                    replaced,
                }),
            },

            // An answer of a kind the form at this step does not give
            // changes nothing.
            (dialogue, _) => Step::Stay(dialogue),
        }
    }

    /// Whether the conversation can go on after the text was changed from
    /// outside. A field waiting to be filled in can. A walk over the hits
    /// of a replacement cannot: what it was to ask about may no longer be
    /// what the text holds there.
    pub(super) fn outlives_text_change(&self) -> bool {
        match self {
            Dialogue::GoToLine | Dialogue::Find { .. } | Dialogue::Replace { .. } => true,
            Dialogue::Replacing { .. } => false,
        }
    }

    /// The conversation was broken off before its answer: `Esc`, a click
    /// in the text, another form in its place.
    fn cancel(self, editor: &mut Editor) -> Outcome {
        match self {
            // Opening the fields started nothing, so closing them ends
            // nothing: a search going on goes on.
            Dialogue::GoToLine | Dialogue::Find { .. } | Dialogue::Replace { .. } => Outcome::Done,
            // A replacement is over when its question goes, however it
            // goes, and its search with it.
            Dialogue::Replacing { replaced, .. } => {
                editor.end_search();
                replaced_said(replaced)
            }
        }
    }
}

/// The walk of a replacement moves on: the next hit it has still to come
/// to is selected and asked about, or the walk is over when there is none.
/// The hits ahead are the one record of what is left, so there is nothing
/// else to ask whether a hit is there.
fn walk_on(
    editor: &mut Editor,
    buffer: &Buffer,
    replacement: String,
    mut ahead: Places,
    replaced: usize,
) -> Step {
    // An answer may just have changed the text before them.
    ahead.catch_up(buffer);
    let Some(hit) = ahead.next() else {
        editor.end_search();
        return Step::End(replaced_said(replaced));
    };
    editor.select_hit(buffer, hit);
    Step::Stay(Dialogue::Replacing {
        replacement,
        ahead,
        replaced,
    })
}

fn replaced_said(replaced: usize) -> Outcome {
    Outcome::Say(format!("Replaced {replaced}"))
}

impl Editor {
    /// Starts a conversation. One going on already is broken off first,
    /// and what that has to say is said.
    pub(super) fn begin(&mut self, dialogue: Dialogue) -> Outcome {
        let said = self.break_off();
        self.enter(dialogue);
        said
    }

    /// Hands the answer to the conversation going on, which stays at its
    /// step, moves to the next or ends.
    pub(super) fn answer(&mut self, buffer: &mut Editing<'_>, answer: Answer) -> Outcome {
        let Some(dialogue) = self.dialogue.take() else {
            return Outcome::Done;
        };
        match dialogue.answer(self, buffer, answer) {
            Step::Stay(dialogue) => {
                self.dialogue = Some(dialogue);
                Outcome::Done
            }
            Step::Next(dialogue) => {
                self.enter(dialogue);
                Outcome::Done
            }
            Step::End(outcome) => outcome,
        }
    }

    /// Breaks off the conversation going on, if one is.
    pub(super) fn break_off(&mut self) -> Outcome {
        match self.dialogue.take() {
            Some(dialogue) => dialogue.cancel(self),
            None => Outcome::Done,
        }
    }

    /// The form the conversation needs shown now; `None` when there is no
    /// conversation. Read after every command and every event, so that
    /// what the application shows is what this says and nothing else.
    pub(super) fn request(&self) -> Option<Request> {
        self.dialogue.as_ref().map(|dialogue| Request {
            step: self.step,
            form: dialogue.form(),
        })
    }

    /// A step begins: it gets a number of its own, by which the
    /// application tells a new form from the one it is showing.
    fn enter(&mut self, dialogue: Dialogue) {
        self.step += 1;
        self.dialogue = Some(dialogue);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Text;
    use crate::text::selection::Selection;
    use crate::text::transaction::{CursorAfter, Transaction};

    /// Replaces `range` of the buffer's text with `with`, as an answer to
    /// the replace question does.
    fn replace(buffer: &mut Buffer, range: Range<usize>, with: &str) {
        let selection = Selection {
            anchor: range.start,
            head: range.end,
            goal_column: None,
        };
        let transaction = Transaction::edit(&selection.into(), CursorAfter::EndOfChange, |_| {
            (range.clone(), with.to_owned())
        });
        buffer.editing().apply(transaction.changes(), None);
    }

    fn ranges(places: &Places) -> Vec<Range<usize>> {
        places.ranges.iter().cloned().collect()
    }

    /// A walk that began in the middle has places both before and after
    /// the hit it replaces: those after move with the change, those before
    /// stay.
    #[test]
    fn places_after_a_change_move_and_places_before_it_stay() {
        let mut buffer = Buffer::from_text(Text::from_str("x x x"));
        let mut places = Places::new(&buffer, [4..5, 0..1]);

        replace(&mut buffer, 2..3, "long");
        places.catch_up(&buffer);

        assert_eq!(buffer.text().to_string(), "x long x");
        assert_eq!(ranges(&places), [7..8, 0..1]);
    }

    /// Hits that touch: a place right before the replaced hit does not
    /// grow over the replacement, and one right after it starts where the
    /// replacement ends.
    #[test]
    fn a_place_touching_a_change_keeps_to_its_own_text() {
        let mut buffer = Buffer::from_text(Text::from_str("xxx"));
        let mut places = Places::new(&buffer, [2..3, 0..1]);

        replace(&mut buffer, 1..2, "oo");
        places.catch_up(&buffer);

        assert_eq!(buffer.text().to_string(), "xoox");
        assert_eq!(ranges(&places), [3..4, 0..1]);
    }
}

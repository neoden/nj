//! The search going on in the editor's buffer: starting it, walking its
//! hits, turning them into cursors. One engine (`text::search`) does the
//! finding; here is what the editor keeps of it and where the hits go.

use std::ops::Range;

use super::occurrences::{MAX_CURSORS, too_many_hits};
use super::{Editor, Outcome};
use crate::buffer::Buffer;
use crate::text::layout;
use crate::text::movement::Direction;
use crate::text::search::{Query, Session};

/// What an editor keeps of searching.
#[derive(Debug, Default)]
pub struct Search {
    /// The search in progress. It stays when the field that started it
    /// closes, and its hits are found again whenever the text changes.
    session: Option<Session>,
    /// The query searched for last, for when no search is going on: `F3`
    /// brings it back, and the search field opens holding it.
    last: Option<Query>,
    /// What was replaced with last; the replace fields open holding it, so
    /// a walk that was stopped is picked up with `Enter`.
    pub(super) last_replacement: Option<String>,
}

impl Editor {
    /// The hits of the search in progress, for the renderer to underline.
    pub(super) fn matches(&self) -> &[Range<usize>] {
        self.search.session.as_ref().map_or(&[], Session::hits)
    }

    /// Whether a search is in progress, whether or not it has found
    /// anything.
    pub(super) fn has_search(&self) -> bool {
        self.search.session.is_some()
    }

    /// What a query field opens holding. A selection spanning lines means
    /// something else entirely, so only a fragment is taken; with nothing
    /// selected it is the query of the search going on, or of the last one.
    pub(super) fn query_seed(&self, buffer: &Buffer) -> Option<String> {
        let search = &self.search;
        let previous = search
            .session
            .as_ref()
            .map(Session::query)
            .or(search.last.as_ref())
            .map(|query| query.needle.clone());
        let primary = self.selections().primary();
        let selected = (!primary.is_empty()).then(|| buffer.text().substring(primary.range()));
        selected.filter(|text| !text.contains('\n')).or(previous)
    }

    /// The search's part of the status bar: which hit the cursor is on and
    /// what is searched for. Empty when no search is going on.
    pub(super) fn search_status(&self) -> String {
        let Some(session) = &self.search.session else {
            return String::new();
        };
        let needle = quoted(&session.query().needle);
        // A search with nothing to count is still on, and says so the way
        // the message did, rather than as a count of zero.
        if session.hits().is_empty() {
            return format!("Not found {needle}");
        }
        let count = session.count(self.selections().primary().min());
        format!("{count} {needle}")
    }

    /// `needle` becomes the search, and the selection goes to its first hit
    /// from the cursor. Nothing to search for starts no search.
    pub(super) fn start_search(
        &mut self,
        buffer: &Buffer,
        needle: String,
        direction: Direction,
    ) -> Outcome {
        let Some(session) = new_session(buffer, Query::literal(needle)) else {
            return Outcome::Done;
        };
        self.search.session = Some(session);
        self.go_to_match(buffer, direction)
    }

    /// Walks the hits of the search going on.
    pub(super) fn go_to_match(&mut self, buffer: &Buffer, direction: Direction) -> Outcome {
        // Past the primary selection going forward, before it going back,
        // so the hit that is selected is not found again.
        let primary = self.selections().primary();
        let from = match direction {
            Direction::Forward => primary.max(),
            Direction::Backward => primary.min(),
        };
        let hit = self
            .search
            .session
            .as_ref()
            .and_then(|session| session.next_hit(from, direction));
        match hit {
            Some(hit) => {
                self.select_hit(buffer, hit);
                Outcome::Done
            }
            None => Outcome::Say("Not found".to_owned()),
        }
    }

    /// `F3`: walks the search in progress, bringing back the one `Esc` ended
    /// if there is none.
    pub(super) fn search_next(&mut self, buffer: &Buffer, direction: Direction) -> Outcome {
        if self.search.session.is_none()
            && let Some(query) = self.search.last.take()
        {
            self.search.session = new_session(buffer, query);
        }
        match self.has_search() {
            true => self.go_to_match(buffer, direction),
            false => Outcome::Done,
        }
    }

    /// The query is kept for `F3` to bring back. The hits are not, so that
    /// a search nobody is looking at costs nothing to keep.
    pub(super) fn end_search(&mut self) {
        if let Some(session) = self.search.session.take() {
            self.search.last = Some(session.query().clone());
        }
    }

    /// Turns the hits into cursors. The search is over with that: its hits
    /// are what is selected now.
    pub(super) fn select_all_matches(&mut self, buffer: &Buffer) -> Outcome {
        let at = self.selections().primary().min();
        let Some(session) = &self.search.session else {
            return Outcome::Done;
        };
        if session.hits().is_empty() {
            return Outcome::Done;
        }
        if session.hits().len() > MAX_CURSORS {
            return Outcome::Say(too_many_hits());
        }

        let selections = session.selections(at);
        self.place(buffer, selections);
        self.end_search();
        Outcome::Done
    }

    /// For a replacement: `needle` becomes the search, and its hits are
    /// handed over in the order the walk will come to them. The first is
    /// looked for from where the selection begins, not past its end as
    /// `F3` looks: a hit that is selected is the one to ask about first,
    /// not last. `None` when there was nothing to search for and no search
    /// was started.
    pub(super) fn search_to_walk(
        &mut self,
        buffer: &Buffer,
        needle: String,
    ) -> Option<Vec<Range<usize>>> {
        let session = new_session(buffer, Query::literal(needle))?;
        let hits = session.walk(self.selections().primary().min());
        self.search.session = Some(session);
        Some(hits)
    }

    /// The text has changed: the hits are found again in it. The frame
    /// drawn next reads them as they are and cannot do this itself.
    pub(super) fn catch_up_search(&mut self, buffer: &Buffer) {
        if let Some(session) = &mut self.search.session {
            session.catch_up(buffer.text(), buffer.version());
        }
    }

    pub(super) fn select_hit(&mut self, buffer: &Buffer, hit: Range<usize>) {
        self.place(buffer, Query::selection(hit).into());
    }
}

/// A search for `query` in the buffer as it is now.
fn new_session(buffer: &Buffer, query: Query) -> Option<Session> {
    Session::new(query, buffer.text(), buffer.version())
}

/// Columns of a query the status bar has room for; the count beside it and
/// the document on the right matter more than the rest of a long one.
const QUERY_COLUMNS: usize = 24;

/// A query for the status bar: in quotes, so that a space at either end
/// shows, and cut at the end when it is long, since a query is told by how
/// it starts.
fn quoted(needle: &str) -> String {
    // A tab counts as one column, as it does everywhere on the status bar.
    if layout::line_width(needle, 1) <= QUERY_COLUMNS {
        return format!("\"{needle}\"");
    }
    let end = layout::byte_at_column(needle, QUERY_COLUMNS - 1, 1);
    format!("\"{}…\"", &needle[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_query_is_cut_short_in_the_status() {
        assert_eq!(quoted("foo "), "\"foo \"");
        assert_eq!(quoted(&"a".repeat(24)), format!("\"{}\"", "a".repeat(24)));
        assert_eq!(quoted(&"a".repeat(25)), format!("\"{}…\"", "a".repeat(23)));
        // A wide character goes whole or not at all.
        assert_eq!(
            quoted(&"日".repeat(13)),
            format!("\"{}…\"", "日".repeat(11))
        );
    }
}

use super::Asker;
use super::field::Field;
use super::fuzzy;
use crate::form::Item;

/// Rows of candidates shown at once. The query line sits above them.
pub const VISIBLE: usize = 10;

/// A list to pick from, narrowed by what is typed. The candidates are all
/// there from the start. What picking one means is the asker's; here is
/// only the narrowing and the walking.
pub struct Picker {
    pub asker: Asker,
    pub query: Field,
    candidates: Vec<Item>,
    /// The candidates the query matches, best first.
    matches: Vec<Match>,
    pub selected: usize,
}

/// A candidate that matched, with how well it did — kept together, so that
/// the ranking is one list rather than two in step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Match {
    /// Index into `candidates`.
    candidate: usize,
    score: i32,
}

impl Picker {
    /// With nothing typed yet every candidate matches, in the order given.
    pub fn new(asker: Asker, candidates: Vec<Item>) -> Self {
        let mut picker = Self {
            asker,
            query: Field {
                label: ">",
                ..Field::default()
            },
            candidates,
            matches: Vec::new(),
            selected: 0,
        };
        picker.refilter();
        picker
    }

    pub fn height(&self) -> usize {
        1 + self.matches.len().min(VISIBLE)
    }

    pub fn total(&self) -> usize {
        self.candidates.len()
    }

    /// How many candidates the query matches, of `total`.
    pub fn matched(&self) -> usize {
        self.matches.len()
    }

    pub fn selection(&self) -> Option<&Item> {
        let found = self.matches.get(self.selected)?;
        Some(&self.candidates[found.candidate])
    }

    /// The `rows` matches to show, kept around the selected one. How many
    /// rows there are is the screen's decision, which may be fewer than
    /// `VISIBLE` asked for.
    pub fn visible(&self, rows: usize) -> impl Iterator<Item = (usize, &Item)> {
        let first = self.selected.saturating_sub(rows.saturating_sub(1));
        self.matches
            .iter()
            .enumerate()
            .skip(first)
            .take(rows)
            .map(|(row, found)| (row, &self.candidates[found.candidate]))
    }

    /// Ranks the candidates against the query, best first. Among equals
    /// the one given earlier stays ahead.
    pub fn refilter(&mut self) {
        let query = self.query.contents();
        self.matches = self
            .candidates
            .iter()
            .enumerate()
            .filter_map(|(candidate, found)| {
                fuzzy::score(&found.label, &query).map(|score| Match { candidate, score })
            })
            .collect();
        self.matches
            .sort_by_key(|found| std::cmp::Reverse(found.score));
        self.selected = 0;
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.matches.is_empty() {
            return;
        }
        let last = self.matches.len() - 1;
        self.selected = self.selected.saturating_add_signed(delta).min(last);
    }
}

impl std::fmt::Debug for Picker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picker")
            .field("asker", &self.asker)
            .field("candidates", &self.candidates.len())
            .field("matches", &self.matches.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picker(items: &[&str]) -> Picker {
        let candidates = items.iter().map(|&item| Item::plain(item)).collect();
        Picker::new(Asker::App, candidates)
    }

    fn shown(picker: &Picker) -> Vec<&str> {
        picker
            .visible(VISIBLE)
            .map(|(_, item)| item.label.as_str())
            .collect()
    }

    #[test]
    fn everything_shows_until_something_is_typed() {
        let picker = picker(&["rust", "python", "go"]);
        assert_eq!(picker.matched(), 3);
    }

    #[test]
    fn typing_narrows_and_ranks() {
        let mut picker = picker(&["rust", "python", "typescript", "tidy"]);
        picker.query.insert("ty");
        picker.refilter();

        // `python` has no `y` after its `t`, so it is not a match at all.
        assert_eq!(shown(&picker), ["typescript", "tidy"]);
    }

    #[test]
    fn a_query_matching_nothing_leaves_an_empty_list() {
        let mut picker = picker(&["rust", "go"]);
        picker.query.insert("zzz");
        picker.refilter();

        assert_eq!(picker.matched(), 0);
        assert_eq!(picker.selection(), None);
    }

    /// The ranking is by how well a candidate matches, not by where it
    /// stands in the list; among equals the earlier one stays ahead.
    #[test]
    fn candidates_are_ranked_by_score_and_equals_keep_their_order() {
        let mut picker = picker(&["zebra", "go", "gopher", "ago", "go", "gopher"]);
        picker.query.insert("go");
        picker.refilter();

        assert_eq!(shown(&picker), ["go", "go", "gopher", "gopher", "ago"]);
    }

    #[test]
    fn a_short_strip_still_shows_the_selection() {
        let mut picker = picker(&["one", "two", "three", "four"]);
        picker.move_selection(3);
        let rows: Vec<_> = picker.visible(2).map(|(row, _)| row).collect();
        assert_eq!(rows, [2, 3]);
    }

    #[test]
    fn the_selection_walks_the_list_and_stops_at_its_ends() {
        let mut picker = picker(&["one", "two", "three"]);
        let chosen = |picker: &Picker| picker.selection().map(|c| c.label.clone());
        assert_eq!(chosen(&picker).as_deref(), Some("one"));

        picker.move_selection(1);
        assert_eq!(chosen(&picker).as_deref(), Some("two"));

        picker.move_selection(99);
        assert_eq!(chosen(&picker).as_deref(), Some("three"));

        picker.move_selection(-99);
        assert_eq!(chosen(&picker).as_deref(), Some("one"));
    }

    #[test]
    fn typing_starts_the_selection_over() {
        let mut picker = picker(&["rust", "python", "go"]);
        picker.move_selection(2);
        picker.query.insert("o");
        picker.refilter();

        assert_eq!(picker.selected, 0);
    }
}

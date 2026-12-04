//! What turns one text into another, as the changes a transaction carries.

use std::ops::Range;

use imara_diff::{Algorithm, Diff, IndentHeuristic, IndentLevel, InternedInput, Interner};

use super::Text;
use super::transaction::Change;

/// The changes that turn `old` into `new`: in order, disjoint, in the
/// coordinates of `old`. None when the two are equal.
///
/// The texts are compared line by line, so lines changed far apart are
/// changes of their own and everything between them stays where it is.
/// Each run of changed lines is then narrowed to the part that differs.
pub fn changes(old: &Text, new: &Text) -> Vec<Change> {
    // The lines compared are views into the two texts: neither is copied.
    let mut input = InternedInput {
        before: Vec::new(),
        after: Vec::new(),
        interner: Interner::new(old.line_count() + new.line_count()),
    };
    input.update_before(old.lines());
    input.update_after(new.lines());

    // Myers, not the library's default Histogram: with every other line
    // changed, Histogram took time as the square of the number of changes,
    // 46 seconds for 32 thousand of them where this takes milliseconds.
    // `cost/reload-is-linear-in-the-number-of-changes` holds it to that.
    let mut diff = Diff::compute(Algorithm::Myers, &input);
    // Where a run of changed lines could sit in more than one place, this
    // picks the one a reader would, going by indentation. It is the
    // library's `postprocess_lines`, given the bytes of a line itself.
    let indent = |line| IndentLevel::for_ascii_line(input.interner[line].bytes(), 8);
    diff.postprocess_with_heuristic(&input, IndentHeuristic::new(indent));

    diff.hunks()
        .map(|hunk| {
            let range = lines_to_bytes(old, hunk.before);
            let text = new.substring(lines_to_bytes(new, hunk.after));
            narrowed(range.start, &old.substring(range.clone()), &text)
        })
        .collect()
}

/// A line starts where the one before it ends, so the line past the last
/// starts at the end of the text.
fn lines_to_bytes(text: &Text, lines: Range<u32>) -> Range<usize> {
    text.line_start(lines.start as usize)..text.line_start(lines.end as usize)
}

/// `old`, which starts at byte `at` of its text, replaced by `new` — less
/// the start and the end the two share. A word changed in a line is then
/// that word and not the line, and a cursor elsewhere in the line stays.
fn narrowed(at: usize, old: &str, new: &str) -> Change {
    let prefix = shared(old.chars().zip(new.chars()));
    // Past the prefix, so that in `aa` against `a` the one shared `a` is
    // not counted from both ends.
    let (old_rest, new_rest) = (&old[prefix..], &new[prefix..]);
    let suffix = shared(old_rest.chars().rev().zip(new_rest.chars().rev()));
    Change {
        range: at + prefix..at + old.len() - suffix,
        text: new[prefix..new.len() - suffix].to_owned(),
    }
}

/// The bytes in the pairs of characters up to the first pair that differs.
/// Counted in whole characters: `é` and `è` share their first byte and
/// nothing that can be addressed.
fn shared(pairs: impl Iterator<Item = (char, char)>) -> usize {
    pairs
        .take_while(|(ours, theirs)| ours == theirs)
        .map(|(ours, _)| ours.len_utf8())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::selection::SelectionSet;
    use crate::text::transaction::Transaction;

    /// The changes, after checking that they do turn `old` into `new`.
    fn diff(old: &str, new: &str) -> Vec<Change> {
        let mut text = Text::from_str(old);
        let changes = changes(&text, &Text::from_str(new));

        let selections = SelectionSet::single(0);
        Transaction::over_lines(&selections, changes.clone(), selections.clone()).apply(&mut text);
        assert_eq!(text.to_string(), new);

        changes
    }

    fn change(range: std::ops::Range<usize>, text: &str) -> Change {
        Change {
            range,
            text: text.to_owned(),
        }
    }

    #[test]
    fn equal_texts_need_no_change() {
        assert_eq!(diff("a\nb\n", "a\nb\n"), vec![]);
        assert_eq!(diff("", ""), vec![]);
    }

    #[test]
    fn only_the_middle_that_differs_is_replaced() {
        assert_eq!(diff("a\nb\nc\n", "a\nX\nc\n"), vec![change(2..3, "X")]);
    }

    #[test]
    fn lines_changed_apart_are_changes_of_their_own() {
        assert_eq!(
            diff("one\ntwo\nthree\nfour\n", "ONE\ntwo\nthree\nFOUR!\n"),
            vec![change(0..3, "ONE"), change(14..18, "FOUR!")]
        );
    }

    /// Long enough to be stored in several pieces, cut at different places
    /// in the two texts: a line is the same line however it is stored. No
    /// longer than that: the sandbox's tests count the memory of the whole
    /// process, and a big text here shows up in their numbers.
    #[test]
    fn lines_are_compared_by_their_characters_not_by_how_they_are_stored() {
        let line = |n: usize| format!("line number {n} of a long text\n");
        let old: String = (0..500).map(line).collect();
        let new = old
            .replacen("line number 7 of", "line number seven of", 1)
            .replacen("line number 400 of", "line number 400 in", 1);

        let changes = diff(&old, &new);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].text, "seven");
        assert_eq!(changes[1].text, "in");
    }

    #[test]
    fn a_line_added_or_taken_away_is_just_that_line() {
        assert_eq!(diff("a\nc\n", "a\nb\nc\n"), vec![change(2..2, "b\n")]);
        assert_eq!(diff("a\nb\nc\n", "a\nc\n"), vec![change(2..4, "")]);
    }

    #[test]
    fn a_break_added_at_the_end_is_the_only_change() {
        assert_eq!(diff("a\nb", "a\nb\n"), vec![change(3..3, "\n")]);
    }

    #[test]
    fn a_text_with_nothing_in_common_is_replaced_whole() {
        assert_eq!(diff("old", "NEW!"), vec![change(0..3, "NEW!")]);
    }

    #[test]
    fn an_insertion_or_a_removal_is_just_that() {
        assert_eq!(diff("ac", "abc"), vec![change(1..1, "b")]);
        assert_eq!(diff("abc", "ac"), vec![change(1..2, "")]);
    }

    #[test]
    fn a_repeated_character_is_not_shared_twice() {
        assert_eq!(diff("aa", "a"), vec![change(1..2, "")]);
        assert_eq!(diff("a", "aa"), vec![change(1..1, "a")]);
    }

    #[test]
    fn a_character_is_never_cut() {
        // `é` and `è` share their first byte, `é` and `ǩ` their last.
        assert_eq!(diff("é", "è"), vec![change(0..2, "è")]);
        assert_eq!(diff("xéy", "xǩy"), vec![change(1..3, "ǩ")]);
    }
}

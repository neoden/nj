//! Tables. Everything that knows a table is a grid is here: how the width
//! is divided between the columns, how a cell wraps, how the rows of a
//! record are put together, and what the table looks like. The layout of
//! a page only calls `rows` for a record.
//!
//! A table is not a unit of the page. Each of its records is: the header,
//! and every row under it. So a long table costs what its records on the
//! screen cost. What the records have to agree on, the widths of the
//! columns, is worked out from one description of the table that they all
//! share. It is measured once, when the page is built.

use std::borrow::Cow;
use std::sync::Arc;

use super::layout::{self, Row, RowPiece};
use super::page::{Piece, Roles};
use crate::canvas::grid::TAB_WIDTH;
use crate::text;

/// What the records of one table share: what is known of each column
/// before the width of the page is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub columns: Vec<Column>,
}

/// What the cells of one column need, in display columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Column {
    /// The widest cell with nothing wrapped. The column is never wider.
    pub whole: usize,
    /// The longest word of any cell. Narrower than this, a word is cut.
    pub word: usize,
    /// The widest letter of any cell. The column is never narrower: there
    /// would be a letter that does not fit in it.
    pub letter: usize,
    /// Which side of the column its text stands at.
    pub align: Align,
}

/// Where the text of a cell stands in the width of its column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// One record of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The text of each cell, left to right.
    pub cells: Vec<Vec<Piece>>,
    pub table: Arc<Table>,
    /// Which record of its table this is. The header is 0.
    pub index: usize,
    /// The source byte the record starts at.
    pub start: usize,
}

/// When a rule is drawn between two records under the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // The look below picks one; the others are there to pick.
enum Between {
    Never,
    /// When some cell of the table is wrapped at this width. With one row
    /// to a record the records are told apart without rules.
    WhenWrapped,
    Always,
}

/// What a table looks like. A value in the code, not a setting.
struct Look {
    /// Empty columns on each side of the text of a cell. The cells at the
    /// edges of the table have them too.
    padding: usize,
    /// What stands between two cells.
    separator: &'static str,
    /// A rule under the header.
    header_rule: bool,
    between: Between,
    /// One column of a rule, and what a rule has where it crosses a
    /// separator.
    rule: &'static str,
    crossing: &'static str,
}

const LOOK: Look = Look {
    padding: 1,
    separator: "│",
    header_rule: true,
    between: Between::WhenWrapped,
    rule: "─",
    crossing: "┼",
};

impl Table {
    /// Measures the columns of a table from the cells of all its records.
    /// `aligns` is how the document says each column is aligned, left to
    /// right; a column it says nothing of is aligned left.
    pub fn measure<'a>(
        records: impl IntoIterator<Item = &'a Vec<Vec<Piece>>>,
        aligns: &[Align],
    ) -> Self {
        let mut columns: Vec<Column> = aligns
            .iter()
            .map(|align| Column {
                align: *align,
                ..Column::default()
            })
            .collect();
        for cells in records {
            if columns.len() < cells.len() {
                columns.resize(cells.len(), Column::default());
            }
            for (column, cell) in columns.iter_mut().zip(cells) {
                let clusters = layout::clusters(cell);
                // A cell is shown without the spaces at its ends.
                let from = clusters.iter().position(|cluster| !cluster.space);
                let to = clusters.iter().rposition(|cluster| !cluster.space);
                let (Some(from), Some(to)) = (from, to) else {
                    continue;
                };
                let shown = &clusters[from..=to];
                let whole: usize = shown.iter().map(|cluster| cluster.width).sum();
                let word = shown
                    .split(|cluster| cluster.space)
                    .map(|word| word.iter().map(|cluster| cluster.width).sum())
                    .max()
                    .unwrap_or(0);
                let letter = shown.iter().map(|cluster| cluster.width).max();
                column.whole = column.whole.max(whole);
                column.word = column.word.max(word);
                column.letter = column.letter.max(letter.unwrap_or(0));
            }
        }
        Self { columns }
    }
}

/// The width of the text of each column, in a table `width` columns wide.
///
/// Padding and separators are taken off first. If what is left holds every
/// column whole, each gets what it needs. Otherwise there is a level:
/// a column that needs less than the level gets what it needs, and the
/// others get the level, but never less than their longest word. The level
/// is the highest one that fits.
///
/// When the longest words alone do not fit, words are cut. The level is
/// found again, lower: a column gets the level, but no more than its
/// longest word and no less than its widest letter.
///
/// When the widest letters alone do not fit, each column gets its widest
/// letter and the table is wider than `width`. Whoever draws it cuts it at
/// the edge.
fn widths(columns: &[Column], width: usize) -> Vec<usize> {
    let count = columns.len();
    let separators = count.saturating_sub(1) * text::layout::line_width(LOOK.separator, TAB_WIDTH);
    let room = width.saturating_sub(count * 2 * LOOK.padding + separators);

    let whole = |column: &Column| column.whole;
    let word = |column: &Column| column.word;
    let letter = |column: &Column| column.letter;
    level(columns, room, word, whole)
        .or_else(|| level(columns, room, letter, word))
        .unwrap_or_else(|| columns.iter().map(letter).collect())
}

/// The widths of the columns at the highest level that fits in `room`: a
/// column gets the level, but no less than its `least` and no more than
/// its `most`. None when even the least of every column do not fit.
///
/// The higher the level, the more the columns take together, so the level
/// is found by halves: a table with a cell thousands of columns wide is
/// tried a dozen times, not thousands.
fn level(
    columns: &[Column],
    room: usize,
    least: impl Fn(&Column) -> usize,
    most: impl Fn(&Column) -> usize,
) -> Option<Vec<usize>> {
    let width = |column: &Column, level: usize| most(column).min(level.max(least(column)));
    let total = |level: usize| -> usize { columns.iter().map(|column| width(column, level)).sum() };
    if total(0) > room {
        return None;
    }
    // `fits` is a level known to fit, `over` the lowest level known not
    // to, or one past the highest there is. The gap between them halves
    // until they meet.
    let highest = columns.iter().map(&most).max().unwrap_or(0);
    let (mut fits, mut over) = (0, highest + 1);
    while over - fits > 1 {
        let middle = fits + (over - fits) / 2;
        match total(middle) <= room {
            true => fits = middle,
            false => over = middle,
        }
    }
    Some(columns.iter().map(|column| width(column, fits)).collect())
}

/// The rows of a record in a table `width` columns wide. Every row starts
/// where the record starts in the source: the cells stand side by side, so
/// their rows have no order in the source.
pub(super) fn rows(record: &Record, width: usize) -> Vec<Row<'_>> {
    let columns = &record.table.columns;
    let widths = widths(columns, width);
    let wrapped = widths
        .iter()
        .zip(columns)
        .any(|(width, column)| *width < column.whole);

    // Each cell wrapped in the width of its column.
    let mut cells: Vec<Vec<Row>> = widths
        .iter()
        .enumerate()
        .map(|(index, width)| match record.cells.get(index) {
            Some(cell) => layout::text_rows(cell, *width),
            None => Vec::new(),
        })
        .collect();
    let height = cells.iter().map(Vec::len).max().unwrap_or(0).max(1);

    let row_of = |pieces| Row {
        prefix: String::new(),
        pieces,
        start: record.start,
    };
    let mut rows = Vec::new();

    let ruled = match LOOK.between {
        Between::Never => false,
        Between::WhenWrapped => wrapped,
        Between::Always => true,
    };
    // The first record under the header has the header's rule above it.
    if ruled && record.index > 1 {
        rows.push(row_of(vec![rule(&widths)]));
    }

    for line in 0..height {
        let mut pieces = Vec::new();
        for (index, width) in widths.iter().enumerate() {
            if index > 0 {
                pieces.push(furniture(LOOK.separator.to_owned()));
            }
            let text = match cells[index].get_mut(line) {
                Some(row) => std::mem::take(&mut row.pieces),
                None => Vec::new(),
            };
            let used: usize = text
                .iter()
                .map(|piece| text::layout::line_width(&piece.text, TAB_WIDTH))
                .sum();
            // The columns the text does not fill go to its left, to its
            // right, or half to each side.
            let free = width.saturating_sub(used);
            let before = match columns[index].align {
                Align::Left => 0,
                Align::Center => free / 2,
                Align::Right => free,
            };
            pieces.push(blank(LOOK.padding + before));
            pieces.extend(text);
            pieces.push(blank(free - before + LOOK.padding));
        }
        rows.push(row_of(pieces));
    }

    if LOOK.header_rule && record.index == 0 {
        rows.push(row_of(vec![rule(&widths)]));
    }
    rows
}

/// A rule across a table with columns of these widths.
fn rule(widths: &[usize]) -> RowPiece<'static> {
    let columns: Vec<String> = widths
        .iter()
        .map(|width| LOOK.rule.repeat(width + 2 * LOOK.padding))
        .collect();
    furniture(columns.join(LOOK.crossing))
}

/// A part of the grid itself, a separator or a rule: dim, like the
/// editor's own rules.
fn furniture(text: String) -> RowPiece<'static> {
    RowPiece {
        text: Cow::Owned(text),
        roles: Roles::RULE,
        source: None,
        link: None,
        columns: 0..0,
    }
}

fn blank(columns: usize) -> RowPiece<'static> {
    RowPiece {
        text: Cow::Owned(" ".repeat(columns)),
        roles: Roles::empty(),
        source: None,
        link: None,
        columns: 0..0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(text: &str) -> Piece {
        Piece {
            text: text.to_string(),
            roles: Roles::empty(),
            link: None,
            source: 0..text.len(),
            verbatim: true,
        }
    }

    /// The records of a table whose cells are these texts, every column
    /// aligned left.
    fn table(records: &[&[&str]]) -> Vec<Record> {
        aligned(records, &[])
    }

    fn aligned(records: &[&[&str]], aligns: &[Align]) -> Vec<Record> {
        let cells: Vec<Vec<Vec<Piece>>> = records
            .iter()
            .map(|record| record.iter().map(|text| vec![piece(text)]).collect())
            .collect();
        let table = Arc::new(Table::measure(&cells, aligns));
        cells
            .into_iter()
            .enumerate()
            .map(|(index, cells)| Record {
                cells,
                table: table.clone(),
                index,
                start: index * 100,
            })
            .collect()
    }

    /// The rows of all the records as they read, trailing spaces cut.
    fn shown(records: &[&[&str]], width: usize) -> Vec<String> {
        read(&table(records), width)
    }

    fn read(records: &[Record], width: usize) -> Vec<String> {
        records
            .iter()
            .flat_map(|record| {
                rows(record, width)
                    .iter()
                    .map(|row| {
                        let text: String = row.pieces.iter().map(|piece| &*piece.text).collect();
                        text.trim_end().to_owned()
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn a_column_is_measured_by_its_widest_cell_and_its_longest_word() {
        let records = table(&[&["a", "one two"], &["bb cc", "three"], &["", " x "]]);
        assert_eq!(
            records[0].table.columns,
            [
                Column {
                    whole: 5,
                    word: 2,
                    letter: 1,
                    align: Align::Left,
                },
                // `one two` is the widest, `three` the longest word.
                Column {
                    whole: 7,
                    word: 5,
                    letter: 1,
                    align: Align::Left,
                },
            ]
        );
    }

    #[test]
    fn the_text_of_a_cell_stands_at_the_side_its_column_is_aligned_to() {
        let records = aligned(
            &[
                &["left", "centre", "right"],
                &["a", "b", "c"],
                &["aa", "bb", "cc"],
            ],
            &[Align::Left, Align::Center, Align::Right],
        );
        assert_eq!(
            read(&records, 40),
            [
                " left │ centre │ right",
                "──────┼────────┼───────",
                " a    │   b    │     c",
                " aa   │   bb   │    cc",
            ]
        );
    }

    #[test]
    fn a_table_that_fits_has_every_column_as_wide_as_its_widest_cell() {
        assert_eq!(
            shown(&[&["Name", "Meaning"], &["a", "one"], &["bb", "two"]], 40),
            [
                " Name │ Meaning",
                "──────┼─────────",
                " a    │ one",
                " bb   │ two",
            ]
        );
    }

    #[test]
    fn narrow_columns_keep_their_width_and_the_wide_ones_share_the_rest() {
        // Wholes of 2, 19 and 19. In 34 columns the text has 34 - 6 of
        // padding - 2 separators = 26. The first column keeps its 2, and
        // the level for the other two is 12.
        let long = "aaa bbb ccc ddd eee";
        assert_eq!(
            shown(&[&["n", "x", "y"], &["12", long, long]], 34),
            [
                " n  │ x            │ y",
                "────┼──────────────┼──────────────",
                " 12 │ aaa bbb ccc  │ aaa bbb ccc",
                "    │ ddd eee      │ ddd eee",
            ]
        );
    }

    #[test]
    fn a_column_is_not_narrower_than_its_longest_word() {
        // In 20 columns the text has 20 - 4 of padding - 1 separator = 15.
        // Shared evenly the first column would get 7, and its longest word
        // needs 9: it gets 9, and the second column the 6 that are left.
        assert_eq!(
            shown(&[&["a", "b"], &["ab abcdefghi", "one two three"]], 20),
            [
                " a         │ b",
                "───────────┼────────",
                " ab        │ one",
                " abcdefghi │ two",
                "           │ three",
            ]
        );
    }

    #[test]
    fn words_are_cut_when_the_longest_words_do_not_fit() {
        // Longest words of 2 and 8. In 12 columns the text has 12 - 4 of
        // padding - 1 separator = 7: the first column keeps its 2, and the
        // second gets 5, less than its word.
        assert_eq!(
            shown(&[&["n", "word"], &["12", "abcdefgh ij"]], 12),
            [
                " n  │ word",
                "────┼───────",
                " 12 │ abcde",
                "    │ fgh",
                "    │ ij",
            ]
        );
        // Both words are too long: they share what there is.
        assert_eq!(
            shown(&[&["abcdef", "uvwxyz"]], 11),
            [" abc │ uvw", " def │ xyz", "─────┼─────"]
        );
    }

    #[test]
    fn a_table_with_no_room_for_a_letter_in_each_column_is_wider_than_the_page() {
        // Three columns need 3 letters, 6 of padding and 2 separators: 11.
        // In 8 the table is laid out as if it had 11, a letter to a column.
        // The letters of `日本` are two columns wide.
        assert_eq!(
            shown(&[&["ab", "cd", "日本"]], 8),
            [" a │ c │ 日", " b │ d │ 本", "───┼───┼────"]
        );
    }

    #[test]
    fn records_have_rules_between_them_when_the_table_wraps() {
        let records: &[&[&str]] = &[&["h"], &["one two"], &["x"], &["y"]];
        // Whole: no rules but the header's.
        assert_eq!(
            shown(records, 20),
            [" h", "─────────", " one two", " x", " y"]
        );
        // Wrapped: a rule above every record after the first under the
        // header, the ones that are not wrapped too.
        assert_eq!(
            shown(records, 5),
            [" h", "─────", " one", " two", "─────", " x", "─────", " y"]
        );
    }

    #[test]
    fn every_row_of_a_record_starts_where_the_record_does() {
        let records = table(&[&["h"], &["one two"]]);
        let starts: Vec<usize> = rows(&records[1], 5).iter().map(|row| row.start).collect();
        assert_eq!(starts, [100, 100]);
    }
}

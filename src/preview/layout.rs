//! Turns one unit of a page into rows of a given width. It keeps no state
//! and knows nothing about markdown or about who draws the rows.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

use super::look;
use super::page::{Content, Level, Marker, Piece, Roles, Unit};
use super::table;
use crate::canvas::grid::TAB_WIDTH;
use crate::text::layout::{self, Glyph};

/// The part of a piece that landed on one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowPiece<'a> {
    /// The text as it is shown. It is the piece's own text, or that text
    /// in capitals if the look of the piece says so.
    pub text: Cow<'a, str>,
    pub roles: Roles,
    /// The source byte the text starts at, for a verbatim piece.
    pub source: Option<usize>,
    /// The address of the link the text is of. The parts of one link, on
    /// one row or on several, have the same address by identity: the
    /// same `Arc`, not only the same text.
    pub link: Option<&'a Arc<str>>,
    /// The columns the text takes, counted from the left edge of the row,
    /// where its prefix starts. `rows` sets them once the row is whole;
    /// whoever draws the row and whoever asks what a click landed on both
    /// read them, so the two cannot disagree.
    pub columns: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row<'a> {
    /// What stands to the left of the pieces: what the levels of the unit
    /// put there. The width given to `rows` includes it.
    pub prefix: String,
    pub pieces: Vec<RowPiece<'a>>,
    /// The source byte this row starts at.
    pub start: usize,
}

/// What a quote puts to the left of a row.
const QUOTE_BAR: &str = "▌ ";
/// How far apart the tab stops are in a line shown as written: a line of
/// code, mostly. The width a tab has in most code, and the one Markdown
/// itself counts with.
const LINE_TAB_STOP: usize = 4;
/// One column of a horizontal rule.
const RULE_LINE: &str = "─";
/// How many empty rows the page has after its last unit.
const ROWS_AFTER_END: usize = 5;
/// The marker of an item of a list with bullets.
const BULLET: &str = "•";

/// The rows of a unit at this width. There is always at least one, and
/// their `start`s do not go down. Text with nothing to show is one empty
/// row.
///
/// The content is laid out in the width that the prefix leaves. The first
/// row of the content has the markers of the items the unit starts; the
/// rows after it have indents in their place.
///
/// A unit with a gap has an empty row first. That row starts where the
/// unit starts, and has the prefix of the levels it is inside of.
pub fn rows(unit: &Unit, width: usize) -> Vec<Row<'_>> {
    let first = prefix(&unit.levels, true);
    let rest = prefix(&unit.levels, false);
    let width = width.saturating_sub(layout::line_width(&rest, TAB_WIDTH));
    let empty = |prefix: String| Row {
        prefix,
        pieces: Vec::new(),
        start: unit.start(),
    };

    let mut rows = Vec::new();
    if let Some(inside) = unit.gap {
        let above = prefix(&unit.levels[..inside.min(unit.levels.len())], false);
        rows.push(empty(above.trim_end().to_owned()));
    }
    let mut content = match &unit.content {
        Content::Text(pieces) => text_rows(pieces, width),
        Content::Line(piece) => line_rows(piece, width),
        Content::Record(record) => table::rows(record, width),
        // One row, filled with the line from edge to edge.
        Content::Rule(start) => vec![Row {
            prefix: String::new(),
            pieces: vec![RowPiece {
                text: Cow::Owned(RULE_LINE.repeat(width)),
                roles: Roles::RULE,
                source: None,
                link: None,
                columns: 0..0,
            }],
            start: *start,
        }],
        Content::End(_) => (0..ROWS_AFTER_END).map(|_| empty(String::new())).collect(),
    };
    if content.is_empty() {
        content.push(empty(String::new()));
    }
    for (index, row) in content.iter_mut().enumerate() {
        row.prefix = match index {
            0 => first.clone(),
            _ => rest.clone(),
        };
        place(row);
    }
    rows.extend(content);
    rows
}

/// Gives every piece of a row its columns: after the prefix, one after
/// another. A piece is as wide as `Canvas::put_str` makes it.
fn place(row: &mut Row) {
    let mut column = layout::line_width(&row.prefix, TAB_WIDTH);
    for piece in &mut row.pieces {
        let width = layout::line_width(&piece.text, TAB_WIDTH);
        piece.columns = column..column + width;
        column += width;
    }
}

/// What these levels put to the left of a row, the outermost first. With
/// `markers`, an item that has a marker shows it; without, every item is
/// an indent.
///
/// A marker stands at the right of its indent, with one column after it:
/// in a list numbered up to 10 the indent is four columns, ` 9. ` and
/// `10. `.
fn prefix(levels: &[Level], markers: bool) -> String {
    let mut prefix = String::new();
    for level in levels {
        match *level {
            Level::Quote => prefix.push_str(QUOTE_BAR),
            Level::Item { marker, indent } => {
                let marker = match marker.filter(|_| markers) {
                    Some(Marker::Bullet) => BULLET.to_owned(),
                    Some(Marker::Number(number)) => format!("{number}."),
                    Some(Marker::Task(false)) => "[ ]".to_owned(),
                    Some(Marker::Task(true)) => "[x]".to_owned(),
                    None => String::new(),
                };
                let width = indent.saturating_sub(1);
                prefix.push_str(&format!("{marker:>width$} "));
            }
        }
    }
    prefix
}

/// Cuts a line into rows between clusters. An empty line is one empty row.
/// A cluster wider than a row gets a row to itself.
///
/// A tab goes to the next tab stop, counted from the start of the line.
fn line_rows(piece: &Piece, width: usize) -> Vec<Row<'_>> {
    let mut rows = Vec::new();
    let mut row_start = 0;
    let mut row_width = 0;
    // The tabs of the row being read: where each is in the text, and how
    // many columns it takes.
    let mut tabs: Vec<(usize, usize)> = Vec::new();
    for cell in layout::cells(&piece.text, LINE_TAB_STOP) {
        if row_start < cell.byte && row_width + cell.width > width {
            rows.push(line_row(piece, row_start..cell.byte, &tabs));
            tabs.clear();
            row_start = cell.byte;
            row_width = 0;
        }
        if cell.glyph == Glyph::Tab {
            tabs.push((cell.byte, cell.width));
        }
        row_width += cell.width;
    }
    rows.push(line_row(piece, row_start..piece.text.len(), &tabs));
    rows
}

/// The row that shows bytes `range` of the piece's text. `tabs` are the
/// tabs among those bytes. Each is shown as the spaces it stands for: a
/// piece of its own, which is of no byte of the source. So the text
/// between the tabs stays as it is in the source, byte for byte, and can
/// be coloured by the tokens that lie on those bytes.
fn line_row<'a>(piece: &'a Piece, range: Range<usize>, tabs: &[(usize, usize)]) -> Row<'a> {
    let source_of = |byte: usize| piece.verbatim.then(|| piece.source.start + byte);
    let text = |bytes: Range<usize>| RowPiece {
        source: source_of(bytes.start),
        text: Cow::Borrowed(&piece.text[bytes]),
        roles: piece.roles,
        link: piece.link.as_ref(),
        columns: 0..0,
    };

    let mut pieces = Vec::new();
    let mut from = range.start;
    for (byte, columns) in tabs {
        if from < *byte {
            pieces.push(text(from..*byte));
        }
        pieces.push(RowPiece {
            text: Cow::Owned(" ".repeat(*columns)),
            roles: piece.roles,
            source: None,
            link: None,
            columns: 0..0,
        });
        from = byte + 1;
    }
    // The text after the last tab. A row with nothing in it still has one
    // piece, empty, so that it has a place in the source.
    if from < range.end || pieces.is_empty() {
        pieces.push(text(from..range.end));
    }
    Row {
        prefix: String::new(),
        start: source_of(range.start).unwrap_or(piece.source.start),
        pieces,
    }
}

/// One grapheme cluster of a unit's text.
pub(super) struct Cluster {
    /// Index of the piece it is in.
    piece: usize,
    /// Where it starts in the piece's text.
    byte: usize,
    pub(super) width: usize,
    pub(super) space: bool,
    /// A forced line break: the word after it starts a new row.
    breaks: bool,
}

/// Wraps text by words. A word is a run of clusters without a space, and it
/// may cross from one piece into the next.
///
/// A word goes on the current row when it fits there together with the
/// spaces before it. Otherwise it starts a new row, and those spaces are
/// dropped. A word wider than a row is cut between clusters. A cluster wider
/// than a row gets a row to itself.
///
/// A piece with the role of a break is a space that ends the row: the word
/// after it starts a new one, whether it would have fitted or not.
pub(super) fn text_rows(pieces: &[Piece], width: usize) -> Vec<Row<'_>> {
    let clusters = clusters(pieces);
    let mut rows = Vec::new();
    // The current row is `clusters[row_start..row_end]`.
    let mut row_start = 0;
    let mut row_end = 0;
    let mut row_width = 0;

    let mut next = 0;
    while next < clusters.len() {
        let word_start = next + run(&clusters[next..], true);
        let word_end = word_start + run(&clusters[word_start..], false);
        if word_start == word_end {
            // Spaces at the end of the unit.
            break;
        }
        let gap = &clusters[next..word_start];
        let gap_width = total_width(gap);
        let forced = gap.iter().any(|cluster| cluster.breaks);
        let word_width = total_width(&clusters[word_start..word_end]);
        next = word_end;

        let fits = row_width + gap_width + word_width <= width;
        if row_start < row_end && fits && !forced {
            row_end = word_end;
            row_width += gap_width + word_width;
            continue;
        }

        if row_start < row_end {
            rows.push(row(pieces, &clusters, row_start..row_end));
        }
        row_start = word_start;
        row_end = word_start;
        row_width = 0;
        for index in word_start..word_end {
            let cluster_width = clusters[index].width;
            if row_start < row_end && row_width + cluster_width > width {
                rows.push(row(pieces, &clusters, row_start..row_end));
                row_start = index;
                row_width = 0;
            }
            row_end = index + 1;
            row_width += cluster_width;
        }
    }

    if row_start < row_end {
        rows.push(row(pieces, &clusters, row_start..row_end));
    }
    rows
}

/// The clusters of all pieces in order. Each piece is measured on its own,
/// with the function `Canvas::put_str` uses, because that is how the pieces
/// are drawn: one `put_str` per piece.
///
/// A piece shown in capitals is measured in capitals: `ß` is one column
/// and `SS` is two. The cluster still points into the piece's own text.
pub(super) fn clusters(pieces: &[Piece]) -> Vec<Cluster> {
    let mut clusters = Vec::new();
    for (piece, content) in pieces.iter().enumerate() {
        let upper = look::of(content.roles).upper;
        for cell in layout::cells(&content.text, TAB_WIDTH) {
            let width = match cell.glyph {
                // ASCII is as wide in capitals as it is without them.
                Glyph::Text(cluster) if upper && !cluster.is_ascii() => {
                    layout::line_width(&cluster.to_uppercase(), TAB_WIDTH)
                }
                _ => cell.width,
            };
            clusters.push(Cluster {
                piece,
                byte: cell.byte,
                width,
                space: cell.glyph == Glyph::Text(" "),
                breaks: content.roles.contains(Roles::BREAK),
            });
        }
    }
    clusters
}

/// How many clusters at the start of `clusters` are spaces (`space` is
/// true) or are not (`space` is false).
fn run(clusters: &[Cluster], space: bool) -> usize {
    clusters
        .iter()
        .take_while(|cluster| cluster.space == space)
        .count()
}

fn total_width(clusters: &[Cluster]) -> usize {
    clusters.iter().map(|cluster| cluster.width).sum()
}

/// Builds the row that shows `clusters[range]`. The range is not empty.
fn row<'a>(pieces: &'a [Piece], clusters: &[Cluster], range: Range<usize>) -> Row<'a> {
    let first = &clusters[range.start];
    let first_piece = &pieces[first.piece];
    let start = if first_piece.verbatim {
        first_piece.source.start + first.byte
    } else {
        first_piece.source.start
    };

    let mut row_pieces = Vec::new();
    let mut from = range.start;
    while from < range.end {
        let index = clusters[from].piece;
        let mut to = from;
        while to < range.end && clusters[to].piece == index {
            to += 1;
        }
        let piece = &pieces[index];
        let begin = clusters[from].byte;
        // The slice ends where the next cluster of the same piece starts.
        let end = match clusters.get(to) {
            Some(next) if next.piece == index => next.byte,
            _ => piece.text.len(),
        };
        let text = &piece.text[begin..end];
        row_pieces.push(RowPiece {
            text: match look::of(piece.roles).upper {
                true => Cow::Owned(text.to_uppercase()),
                false => Cow::Borrowed(text),
            },
            roles: piece.roles,
            source: piece.verbatim.then(|| piece.source.start + begin),
            link: piece.link.as_ref(),
            columns: 0..0,
        });
        from = to;
    }

    Row {
        prefix: String::new(),
        pieces: row_pieces,
        start,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verbatim(text: &str, start: usize) -> Piece {
        Piece {
            text: text.to_string(),
            roles: Roles::empty(),
            link: None,
            source: start..start + text.len(),
            verbatim: true,
        }
    }

    fn replaced(text: &str, source: Range<usize>) -> Piece {
        Piece {
            text: text.to_string(),
            roles: Roles::empty(),
            link: None,
            source,
            verbatim: false,
        }
    }

    /// A text unit inside nothing, with no gap above it.
    fn text(pieces: Vec<Piece>) -> Unit {
        Unit {
            content: Content::Text(pieces),
            levels: Vec::new(),
            gap: None,
        }
    }

    /// Each row as it reads, the prefix and the text together, and its
    /// `start`.
    fn shown(unit: &Unit, width: usize) -> Vec<(String, usize)> {
        rows(unit, width)
            .iter()
            .map(|row| {
                let text: String = row.pieces.iter().map(|piece| &*piece.text).collect();
                (format!("{}{text}", row.prefix), row.start)
            })
            .collect()
    }

    #[test]
    fn a_unit_with_a_gap_has_an_empty_row_first() {
        let unit = Unit {
            gap: Some(0),
            ..text(vec![verbatim("one two", 10)])
        };
        // The empty row starts where the unit starts.
        assert_eq!(
            shown(&unit, 3),
            expected(&[("", 10), ("one", 10), ("two", 14)])
        );
    }

    #[test]
    fn a_quote_puts_a_bar_before_every_row_and_takes_its_width() {
        // A quote in a quote. Seven columns, four of them bars.
        let unit = Unit {
            levels: vec![Level::Quote, Level::Quote],
            ..text(vec![verbatim("one two", 0)])
        };
        assert_eq!(shown(&unit, 7), expected(&[("▌ ▌ one", 0), ("▌ ▌ two", 4)]));
    }

    #[test]
    fn the_marker_of_an_item_is_on_the_first_row_and_an_indent_on_the_rest() {
        let item = |marker| Unit {
            levels: vec![Level::Quote, Level::Item { marker, indent: 2 }],
            gap: Some(2),
            ..text(vec![verbatim("one two", 0)])
        };
        // The first unit of the item. The empty row above is inside the
        // item, where the indent shows nothing.
        assert_eq!(
            shown(&item(Some(Marker::Bullet)), 7),
            expected(&[("▌", 0), ("▌ • one", 0), ("▌   two", 4)])
        );
        // A later unit of the same item.
        assert_eq!(
            shown(&item(None), 7),
            expected(&[("▌", 0), ("▌   one", 0), ("▌   two", 4)])
        );
    }

    #[test]
    fn a_forced_break_ends_the_row_though_the_next_word_would_fit() {
        // `one two` then a break, then `three four`.
        let forced = Piece {
            roles: Roles::BREAK,
            ..replaced(" ", 7..10)
        };
        let pieces = vec![verbatim("one two", 0), forced, verbatim("three four", 10)];
        assert_eq!(
            laid(pieces.clone(), 40),
            expected(&[("one two", 0), ("three four", 10)])
        );
        // The rows on each side of it still wrap by words.
        assert_eq!(
            laid(pieces, 5),
            expected(&[("one", 0), ("two", 4), ("three", 10), ("four", 16)])
        );
    }

    #[test]
    fn a_rule_fills_the_width_its_levels_leave() {
        let rule = |levels| Unit {
            content: Content::Rule(7),
            levels,
            gap: None,
        };
        assert_eq!(shown(&rule(vec![]), 6), expected(&[("──────", 7)]));
        assert_eq!(
            shown(&rule(vec![Level::Quote]), 6),
            expected(&[("▌ ────", 7)])
        );
    }

    #[test]
    fn a_number_stands_at_the_right_of_its_indent() {
        // Items of a list numbered up to 10: the indent is four columns.
        let item = |number| Unit {
            levels: vec![Level::Item {
                marker: Some(Marker::Number(number)),
                indent: 4,
            }],
            ..text(vec![verbatim("one two", 0)])
        };
        assert_eq!(
            shown(&item(9), 7),
            expected(&[(" 9. one", 0), ("    two", 4)])
        );
        assert_eq!(
            shown(&item(10), 7),
            expected(&[("10. one", 0), ("    two", 4)])
        );
    }

    #[test]
    fn the_empty_row_above_has_the_bars_of_the_levels_it_is_inside_of() {
        let quoted = |gap| Unit {
            levels: vec![Level::Quote, Level::Quote],
            gap,
            ..text(vec![verbatim("one", 0)])
        };
        // The first block of the inner quote: the empty row is in the
        // outer quote only.
        assert_eq!(
            shown(&quoted(Some(1)), 20),
            expected(&[("▌", 0), ("▌ ▌ one", 0)])
        );
        // A later block of the inner quote.
        assert_eq!(
            shown(&quoted(Some(2)), 20),
            expected(&[("▌ ▌", 0), ("▌ ▌ one", 0)])
        );
        // The first block of both quotes.
        assert_eq!(
            shown(&quoted(Some(0)), 20),
            expected(&[("", 0), ("▌ ▌ one", 0)])
        );
    }

    /// Each row as its text and its `start`.
    fn laid(pieces: Vec<Piece>, width: usize) -> Vec<(String, usize)> {
        let unit = text(pieces);
        rows(&unit, width)
            .iter()
            .map(|row| {
                let text = row.pieces.iter().map(|piece| &*piece.text).collect();
                (text, row.start)
            })
            .collect()
    }

    fn expected(rows: &[(&str, usize)]) -> Vec<(String, usize)> {
        rows.iter()
            .map(|(text, start)| (text.to_string(), *start))
            .collect()
    }

    #[test]
    fn text_wraps_at_spaces() {
        // The paragraph starts at byte 10 of the source.
        assert_eq!(
            laid(vec![verbatim("one two three", 10)], 7),
            expected(&[("one two", 10), ("three", 18)])
        );
    }

    #[test]
    fn spaces_stay_inside_a_row_and_are_dropped_at_a_break() {
        assert_eq!(
            laid(vec![verbatim("a  b   c ", 0)], 4),
            expected(&[("a  b", 0), ("c", 7)])
        );
    }

    #[test]
    fn a_word_longer_than_a_row_starts_a_new_row_and_is_cut() {
        assert_eq!(
            laid(vec![verbatim("ab abcdefghij", 0)], 4),
            expected(&[("ab", 0), ("abcd", 3), ("efgh", 7), ("ij", 11)])
        );
    }

    #[test]
    fn a_wide_letter_that_does_not_fit_goes_to_the_next_row() {
        // `日` and `本` are two columns and three bytes each.
        assert_eq!(
            laid(vec![verbatim("a日本", 0)], 3),
            expected(&[("a日", 0), ("本", 4)])
        );
        assert_eq!(
            laid(vec![verbatim("a日本", 0)], 2),
            expected(&[("a", 0), ("日", 1), ("本", 4)])
        );
    }

    #[test]
    fn a_letter_wider_than_the_row_gets_a_row_to_itself() {
        assert_eq!(
            laid(vec![verbatim("日本", 0)], 1),
            expected(&[("日", 0), ("本", 3)])
        );
    }

    #[test]
    fn a_word_is_not_broken_between_pieces() {
        // `x ab**cd**`: the word `abcd` is in two pieces.
        let pieces = vec![verbatim("x ab", 0), verbatim("cd", 6)];
        assert_eq!(laid(pieces, 5), expected(&[("x", 0), ("abcd", 2)]));
    }

    #[test]
    fn a_row_keeps_its_pieces_and_where_they_are_in_the_source() {
        // `one &amp; two`, the `&` strong.
        let strong = Piece {
            roles: Roles::STRONG,
            ..replaced("&", 4..9)
        };
        let unit = text(vec![verbatim("one ", 0), strong, verbatim(" two", 9)]);
        let rows = rows(&unit, 5);
        assert_eq!(
            rows,
            vec![
                Row {
                    prefix: String::new(),
                    pieces: vec![
                        RowPiece {
                            text: "one ".into(),
                            roles: Roles::empty(),
                            source: Some(0),
                            link: None,
                            columns: 0..4,
                        },
                        RowPiece {
                            text: "&".into(),
                            roles: Roles::STRONG,
                            source: None,
                            link: None,
                            columns: 4..5,
                        },
                    ],
                    start: 0,
                },
                Row {
                    prefix: String::new(),
                    pieces: vec![RowPiece {
                        text: "two".into(),
                        roles: Roles::empty(),
                        source: Some(10),
                        link: None,
                        columns: 0..3,
                    }],
                    start: 10,
                },
            ]
        );
    }

    #[test]
    fn a_row_that_starts_with_replaced_text_starts_at_its_source() {
        let pieces = vec![
            verbatim("one ", 0),
            replaced("&", 4..9),
            verbatim(" two", 9),
        ];
        assert_eq!(
            laid(pieces, 3),
            expected(&[("one", 0), ("&", 4), ("two", 10)])
        );
    }

    #[test]
    fn text_in_capitals_is_wrapped_by_its_width_in_capitals() {
        // `straße` is six columns, `STRASSE` is seven.
        let heading = |text: &str| Piece {
            roles: Roles::HEADING_1,
            ..verbatim(text, 0)
        };
        assert_eq!(
            laid(vec![heading("a straße")], 8),
            expected(&[("A", 0), ("STRASSE", 2)])
        );
        // Without the role it fits on one row.
        assert_eq!(
            laid(vec![verbatim("a straße", 0)], 8),
            expected(&[("a straße", 0)])
        );
        // A word cut in capitals: the second row starts at the byte of `e`
        // in the source, after the two bytes of `ß`.
        assert_eq!(
            laid(vec![heading("straße")], 6),
            expected(&[("STRASS", 0), ("E", 6)])
        );
    }

    fn laid_line(text: &str, start: usize, width: usize) -> Vec<(String, usize)> {
        let unit = Unit {
            content: Content::Line(verbatim(text, start)),
            levels: Vec::new(),
            gap: None,
        };
        rows(&unit, width)
            .iter()
            .map(|row| {
                let text = row.pieces.iter().map(|piece| &*piece.text).collect();
                (text, row.start)
            })
            .collect()
    }

    #[test]
    fn a_tab_in_a_line_goes_to_the_next_tab_stop() {
        // Stops every four columns: after `a` three spaces, after `bcd`
        // one, and a tab at a stop takes four.
        assert_eq!(
            laid_line("a\tbcd\te\t\tf", 0, 40),
            expected(&[("a   bcd e       f", 0)])
        );
        // The stops are counted from the start of the line, also on the
        // rows after a cut.
        assert_eq!(
            laid_line("abcde\tf", 0, 5),
            expected(&[("abcde", 0), ("   f", 5)])
        );
    }

    #[test]
    fn the_text_between_tabs_keeps_its_place_in_the_source() {
        let unit = Unit {
            content: Content::Line(verbatim("\tab\tcd", 10)),
            levels: Vec::new(),
            gap: None,
        };
        let rows = rows(&unit, 40);
        let pieces: Vec<(&str, Option<usize>)> = rows[0]
            .pieces
            .iter()
            .map(|piece| (&*piece.text, piece.source))
            .collect();
        // The spaces of a tab are of no byte of the source.
        assert_eq!(
            pieces,
            [
                ("    ", None),
                ("ab", Some(11)),
                ("  ", None),
                ("cd", Some(14)),
            ]
        );
        assert_eq!(rows[0].start, 10);
    }

    #[test]
    fn a_line_is_cut_by_width_and_keeps_its_spaces() {
        assert_eq!(
            laid_line("  - a b c", 20, 4),
            expected(&[("  - ", 20), ("a b ", 24), ("c", 28)])
        );
        assert_eq!(
            laid_line("a日本", 0, 2),
            expected(&[("a", 0), ("日", 1), ("本", 4)])
        );
    }

    #[test]
    fn an_empty_line_is_one_empty_row() {
        assert_eq!(laid_line("", 7, 10), expected(&[("", 7)]));
    }

    #[test]
    fn text_with_nothing_to_show_is_one_empty_row() {
        assert_eq!(laid(vec![verbatim("  ", 5)], 10), expected(&[("", 5)]));
        assert_eq!(laid(vec![], 10), expected(&[("", 0)]));
    }
}

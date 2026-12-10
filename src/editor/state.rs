use std::borrow::Cow;
use std::ops::Range;

use super::dialogue::Dialogue;
use super::edit::CursorHistory;
use super::occurrences::Occurrences;
use super::search::Search;
use crate::buffer::Buffer;
use crate::buffer::syntax::Token;
use crate::canvas::Area;
use crate::canvas::line::LineHighlight;
use crate::canvas::style::Ink;
use crate::text::anchor::{Anchor, Bias, Version};
use crate::text::layout;
use crate::text::movement::{self, Direction, Motion};
use crate::text::selection::{Selection, SelectionSet};

/// Rows kept between the cursor and the edge of the screen while scrolling.
const SCROLL_MARGIN: usize = 2;

/// One row of the screen: the part of a logical line drawn on it.
///
/// Without soft wrap every line is exactly one row. With it, a long line
/// yields several rows.
///
/// Rows compare in the order they go down the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Row {
    pub line: usize,
    /// Which row of that line this is; zero for the first.
    pub index: usize,
    /// Display column of the line where this row begins.
    pub start_column: usize,
}

/// The part of one line that shows in a range of its display columns, laid
/// out once: the line is walked from its start to the right edge of the
/// range, and every offset asked about after that is looked up here.
#[derive(Debug)]
pub struct Window<'a> {
    line: usize,
    /// Where the line starts in the text.
    line_start: usize,
    /// The line from its start as far as it was read: to the right edge,
    /// or to its end where that comes first.
    content: Cow<'a, str>,
    /// Where each cell in the columns starts, as (byte of the line,
    /// column), and after them where the line goes on: the first cell past
    /// the right edge, or the end of the line.
    cells: Vec<(usize, usize)>,
}

impl<'a> Window<'a> {
    pub fn of(buffer: &'a Buffer, line: usize, columns: Range<usize>) -> Self {
        let text = buffer.text();
        // Not the whole line: it may be far longer than what shows. Where
        // no cell is past the right edge, this is the whole line after all,
        // and its length is where the line ends.
        let content = layout::line_until(text, line, columns.end, buffer.tab_width());
        let mut cells = Vec::new();
        let mut after = (content.len(), 0);
        for cell in layout::cells(&content, buffer.tab_width()) {
            if cell.column >= columns.end {
                after = (cell.byte, cell.column);
                break;
            }
            if cell.end_column() > columns.start {
                cells.push((cell.byte, cell.column));
            }
            after.1 = cell.end_column();
        }
        cells.push(after);
        Self {
            line,
            line_start: text.line_start(line),
            content,
            cells,
        }
    }

    /// The line from the first cell that shows, at least as far as the
    /// right edge, and the column that cell starts in: for drawing the
    /// window without reading the line again or walking up to it. A cell
    /// past the right edge is not for drawing.
    pub fn shown(&self) -> (&str, usize) {
        let (byte, column) = self.cells[0];
        (&self.content[byte..], column)
    }

    /// The bytes of the text that show.
    pub fn bytes(&self) -> Range<usize> {
        let (first, after) = (self.cells[0], self.cells[self.cells.len() - 1]);
        self.line_start + first.0..self.line_start + after.0
    }

    /// The display column of an offset in the text. An offset to either
    /// side takes the column of the nearer edge, so a range reaching out of
    /// the window is cut there.
    fn column_of(&self, offset: usize) -> usize {
        let shown = self.bytes();
        let byte = offset.clamp(shown.start, shown.end) - self.line_start;
        self.cells[self.cells.partition_point(|&(at, _)| at < byte)].1
    }
}

/// The editor of one buffer: the cursors in it, which part of it is on
/// screen, and the area of the screen it was given. Whatever is derived
/// from the buffer — the tab width, say — is read from the buffer, not kept
/// here. Declared in this file so that the fields stay private to it: the
/// commands, in the files beside it, move the cursors through `place` and
/// `put` only.
#[derive(Debug)]
pub struct Editor {
    /// Written only by `place` and `put`, so that a command cannot move the
    /// cursors and forget what the move owes the screen.
    selections: SelectionSet,
    /// The buffer version the selections are positions in. An editor that
    /// makes an edit stays current; another on the same buffer is brought
    /// up to date when it is next looked at.
    seen: Version,
    top_line: usize,
    /// Which row of `top_line` is the first on screen; zero without soft
    /// wrap. Read through `top`, since the line may have lost rows since.
    top_index: usize,
    pub(super) left_column: usize,
    /// Soft wrap: a line wider than the editor takes several rows.
    wrap: bool,
    /// Assigned from outside; the gutter is carved out of it.
    pub(super) area: Area,
    pub(super) gutter: usize,
    /// The run of `Ctrl+D` going on, if one is.
    pub(super) occurrences: Option<Occurrences>,
    pub(super) search: Search,
    /// Where the cursors stood around the steps of the buffer's history.
    pub(super) history: CursorHistory,
    /// The conversation going on with the person at the keyboard, if one
    /// is.
    pub(super) dialogue: Option<Dialogue>,
    /// How many steps of conversations have begun; the number of the one
    /// going on.
    pub(super) step: u64,
}

/// The gutter holds the line number and a space after it.
fn gutter_width(line_count: usize) -> usize {
    digits(line_count) + 1
}

impl Editor {
    /// Onto `buffer`, at its current version. The gutter is sized from the
    /// start, so a frame composed before the first `resize` still has one.
    pub fn new(buffer: &Buffer) -> Self {
        Self {
            selections: SelectionSet::single(0),
            seen: buffer.version(),
            top_line: 0,
            top_index: 0,
            left_column: 0,
            wrap: false,
            area: Area::default(),
            gutter: gutter_width(buffer.text().line_count()),
            occurrences: None,
            search: Search::default(),
            history: CursorHistory::default(),
            dialogue: None,
            step: 0,
        }
    }

    /// Carries the selections forward through whatever was done to the
    /// buffer since they were last placed, by the buffer's journal. `bias`
    /// says where a cursor goes when a change lands on it: to the start of
    /// what took the place of the text around it, or to the end. Cursors
    /// left behind for longer than the journal reaches lose their place and
    /// start over at the top.
    pub(super) fn catch_up(&mut self, buffer: &Buffer, bias: Bias) {
        if self.seen == buffer.version() {
            return;
        }
        let resolve = |offset: usize| {
            let anchor = Anchor {
                version: self.seen,
                offset,
                bias,
            };
            buffer.resolve(anchor).unwrap_or(0)
        };
        self.selections = self.selections.mapped(|selection| Selection {
            anchor: resolve(selection.anchor),
            head: resolve(selection.head),
            goal_column: None,
        });
        self.seen = buffer.version();
    }

    /// The selections were just placed in the buffer's current text, by
    /// whoever changed it; there is nothing to catch up on.
    pub(super) fn mark_current(&mut self, buffer: &Buffer) {
        self.seen = buffer.version();
    }

    /// Whether the text has changed since the selections were last placed.
    pub(super) fn is_behind(&self, buffer: &Buffer) -> bool {
        self.seen != buffer.version()
    }

    /// A new area means a new window onto the text, so what is scrolled
    /// into it is worked out again here rather than by whoever resized: a
    /// smaller screen must still show the cursor, a larger one must not
    /// keep a top line that leaves the bottom empty. An unchanged area
    /// changes nothing, or a wheel scroll would be undone.
    pub(super) fn resize(&mut self, area: Area, buffer: &Buffer) {
        let gutter = gutter_width(buffer.text().line_count());
        if area == self.area && gutter == self.gutter {
            return;
        }
        self.area = area;
        self.gutter = gutter;
        self.scroll_to_cursor(buffer);
    }

    /// The text has changed, and with it, perhaps, how many digits the
    /// line numbers take. Whoever calls this goes on to bring the cursor
    /// on screen, in the width that is left.
    pub(super) fn fit_gutter(&mut self, buffer: &Buffer) {
        self.gutter = gutter_width(buffer.text().line_count());
    }

    /// Columns of text, excluding the gutter.
    pub fn width(&self) -> usize {
        self.area.width.saturating_sub(self.gutter)
    }

    /// Rows of text.
    pub fn height(&self) -> usize {
        self.area.height
    }

    /// Rows filling the screen, top to bottom.
    pub fn rows<'a>(&'a self, buffer: &'a Buffer) -> impl Iterator<Item = Row> + 'a {
        std::iter::successors(self.top(buffer), move |row| self.next_row(buffer, *row))
            .take(self.height())
    }

    /// The display columns of its line that a row shows. Without soft wrap
    /// that is the width of the editor from where it is scrolled to. With
    /// it, a row ends where the next row of the line starts, which may be
    /// short of the width; the last row has the whole width.
    pub fn columns(&self, buffer: &Buffer, row: Row) -> Range<usize> {
        if !self.wrap {
            return self.left_column..self.left_column + self.width();
        }
        let end = self.row_end(buffer, row);
        row.start_column..end.unwrap_or(row.start_column + self.width())
    }

    /// The column of its line where a row stops and the next row of the
    /// line starts. None for the last row of a line, which goes on to the
    /// end of the line: without soft wrap that is every row.
    fn row_end(&self, buffer: &Buffer, row: Row) -> Option<usize> {
        if !self.wrap {
            return None;
        }
        self.row_starts(buffer, row.line)
            .get(row.index + 1)
            .copied()
    }

    /// The place in a row nearest to a column of its line. Where the row
    /// stops before that column, that is its last cell and not the column,
    /// which is on a later row of the line; on the last row of a line it is
    /// the end of the line.
    fn offset_in_row(&self, buffer: &Buffer, row: Row, column: usize) -> usize {
        let column = match self.row_end(buffer, row) {
            Some(end) => column.min(end - 1),
            None => column,
        };
        layout::offset_at(buffer.text(), row.line, column, buffer.tab_width())
    }

    /// The first row on screen, or none when the document ends above it.
    fn top(&self, buffer: &Buffer) -> Option<Row> {
        (self.top_line < buffer.text().line_count())
            .then(|| self.row(buffer, self.top_line, self.top_index))
    }

    /// The byte of the text that the first row on screen starts at, or the
    /// end of the text when the document ends above the screen. For the
    /// preview, which opens its page at the place the text was scrolled to.
    pub fn top_offset(&self, buffer: &Buffer) -> usize {
        let text = buffer.text();
        match self.top(buffer) {
            Some(row) => layout::offset_at(text, row.line, row.start_column, buffer.tab_width()),
            None => text.len(),
        }
    }

    fn set_top(&mut self, row: Row) {
        self.top_line = row.line;
        self.top_index = row.index;
    }

    /// The row `count` rows above `row`, or the first row of the document
    /// when there are not that many.
    fn rows_before(&self, buffer: &Buffer, row: Row, count: usize) -> Row {
        let mut row = row;
        for _ in 0..count {
            match self.previous_row(buffer, row) {
                Some(previous) => row = previous,
                None => break,
            }
        }
        row
    }

    /// The top row that puts the last row of the document at the bottom of
    /// the screen: scrolling stops there, so there is no empty space past
    /// the end of the document.
    fn max_top(&self, buffer: &Buffer) -> Row {
        let line = buffer.text().line_count() - 1;
        let last = self.row(buffer, line, usize::MAX);
        self.rows_before(buffer, last, self.height().saturating_sub(1))
    }

    fn next_row(&self, buffer: &Buffer, row: Row) -> Option<Row> {
        // The line's last row again when there is none after it.
        let next = self.row(buffer, row.line, row.index + 1);
        if next.index > row.index {
            return Some(next);
        }
        let line = row.line + 1;
        (line < buffer.text().line_count()).then(|| self.row(buffer, line, 0))
    }

    fn previous_row(&self, buffer: &Buffer, row: Row) -> Option<Row> {
        if row.index > 0 {
            return Some(self.row(buffer, row.line, row.index - 1));
        }
        let line = row.line.checked_sub(1)?;
        Some(self.row(buffer, line, usize::MAX))
    }

    /// The row an offset falls on: the last one that starts at its column
    /// or before it.
    fn row_of(&self, buffer: &Buffer, offset: usize) -> Row {
        let text = buffer.text();
        let line = text.line_of(offset);
        if !self.wrap {
            return self.row(buffer, line, 0);
        }
        let column = layout::column_at(text, offset, buffer.tab_width());
        let starts = self.row_starts(buffer, line);
        let index = starts.partition_point(|&start| start <= column) - 1;
        Row {
            line,
            index,
            start_column: starts[index],
        }
    }

    /// Row `index` of a line, or its last row when it has fewer: the only
    /// row without soft wrap. The first row starts at column zero whatever
    /// the line holds, so the line is laid out only for a later one.
    /// Horizontal scrolling is deliberately kept out of this: it belongs
    /// to the window, not to the layout of the line.
    fn row(&self, buffer: &Buffer, line: usize, index: usize) -> Row {
        if !self.wrap || index == 0 {
            return Row {
                line,
                index: 0,
                start_column: 0,
            };
        }
        let starts = self.row_starts(buffer, line);
        let index = index.min(starts.len() - 1);
        Row {
            line,
            index,
            start_column: starts[index],
        }
    }

    /// The columns where the rows of a wrapped line start. The whole line
    /// is read and laid out on every call.
    fn row_starts(&self, buffer: &Buffer, line: usize) -> Vec<usize> {
        let text = buffer.text();
        let content = text.line_prefix(line, text.line_len(line));
        layout::row_starts(&content, self.width(), buffer.tab_width())
    }

    /// Moves the screen `delta` rows down the document, or up it when
    /// negative, as far as there are rows to go.
    pub(super) fn scroll_rows(&mut self, delta: isize, buffer: &Buffer) {
        let max = self.max_top(buffer);
        let mut top = self.top(buffer).map_or(max, |top| top.min(max));
        if delta < 0 {
            top = self.rows_before(buffer, top, delta.unsigned_abs());
        }
        for _ in 0..delta {
            match self.next_row(buffer, top) {
                Some(next) if next <= max => top = next,
                _ => break,
            }
        }
        self.set_top(top);
    }

    /// Scrolls so that the rows from the one `start` is on to the one `end`
    /// is on are in the middle of the screen, top to bottom, as far as the
    /// text allows: no empty space is shown past either end of it. Rows
    /// that do not fit on the screen are shown from the first, under the
    /// margin.
    pub(super) fn center(&mut self, buffer: &Buffer, start: usize, end: usize) {
        let height = self.height();
        let first = self.row_of(buffer, start);
        let last = self.row_of(buffer, end);
        // Counted no further than it takes to see that they do not fit.
        let rows = std::iter::successors(Some(first), |row| self.next_row(buffer, *row))
            .take_while(|row| *row <= last)
            .take(height + 1)
            .count();
        let above = match rows > height {
            true => SCROLL_MARGIN.min(height.saturating_sub(1) / 2),
            false => (height - rows) / 2,
        };
        let top = self.rows_before(buffer, first, above);
        self.set_top(top.min(self.max_top(buffer)));
    }

    /// Turns soft wrap on or off. The rows are other rows now, so the
    /// screen is scrolled to the cursor again.
    pub(super) fn toggle_wrap(&mut self, buffer: &Buffer) {
        self.wrap = !self.wrap;
        self.scroll_to_cursor(buffer);
    }

    pub fn selections(&self) -> &SelectionSet {
        &self.selections
    }

    /// Puts the cursors somewhere else and brings the primary one on screen.
    /// A command that moves them goes through here, so that a cursor left
    /// off screen is not something it can forget.
    pub(super) fn place(&mut self, buffer: &Buffer, selections: SelectionSet) {
        self.selections = selections;
        self.scroll_to_cursor(buffer);
    }

    /// Puts the cursors somewhere else and leaves the screen where it is:
    /// for a command whose cursors are already on screen, or that must not
    /// move it. Calling this instead of `place` says so.
    pub(super) fn put(&mut self, selections: SelectionSet) {
        self.selections = selections;
    }

    pub(super) fn move_selections(&mut self, buffer: &Buffer, motion: Motion, extend: bool) {
        let moved = self
            .selections
            .mapped(|selection| self.move_selection(buffer, selection, motion, extend));
        self.selections = moved;
        self.scroll_to_cursor(buffer);
    }

    fn move_selection(
        &self,
        buffer: &Buffer,
        selection: Selection,
        motion: Motion,
        extend: bool,
    ) -> Selection {
        let text = buffer.text();
        // Left and Right over a selection only collapse it, to the side they
        // point at, as every editor with Shift-selection does; the step
        // itself is spent on the collapse.
        if !extend
            && !selection.is_empty()
            && let Motion::Grapheme(direction) = motion
        {
            let edge = match direction {
                Direction::Backward => selection.min(),
                Direction::Forward => selection.max(),
            };
            return Selection::cursor(edge);
        }
        let (head, goal_column) = match motion {
            Motion::Row(direction) => self.move_by_rows(buffer, &selection, direction, 1),
            Motion::Page(direction) => {
                let rows = self.height().saturating_sub(1).max(1);
                self.move_by_rows(buffer, &selection, direction, rows)
            }
            Motion::Grapheme(direction) => {
                (movement::grapheme(text, selection.head, direction), None)
            }
            Motion::Word(direction) => (movement::word(text, selection.head, direction), None),
            Motion::LineEdge(direction) => {
                (movement::line_edge(text, selection.head, direction), None)
            }
            Motion::Document(direction) => (movement::document_edge(text, direction), None),
        };

        Selection {
            anchor: if extend { selection.anchor } else { head },
            head,
            goal_column,
        }
    }

    fn move_by_rows(
        &self,
        buffer: &Buffer,
        selection: &Selection,
        direction: Direction,
        rows: usize,
    ) -> (usize, Option<usize>) {
        let text = buffer.text();
        let row = self.row_of(buffer, selection.head);
        let goal = selection
            .goal_column
            .unwrap_or_else(|| layout::column_at(text, selection.head, buffer.tab_width()));
        // How far into its row the cursor wants to be. The goal is never
        // left of the row the cursor is on, since the cursor is put at the
        // goal or short of it; only a selection set from outside could say
        // otherwise, and then it is the first cell.
        let cell = goal.saturating_sub(row.start_column);
        // A goal further on than a wrapped row is wide lies past the end
        // of the line. Its cell is the one it would be in were the line
        // that long, wrapping at every width of the editor on the way: a
        // guess, a cell off for every row above that ended short.
        let cell = match self.wrap {
            true => cell.checked_rem(self.width()).unwrap_or(0),
            false => cell,
        };

        // Running out of rows on the way stops at the last one reached, in
        // the goal column: a page from near the end lands on the last line.
        // Starting with no row to go to at all — Down on the last line —
        // goes to the edge of the text instead, as the key has to do
        // something.
        let mut target = row;
        for _ in 0..rows {
            let next = match direction {
                Direction::Backward => self.previous_row(buffer, target),
                Direction::Forward => self.next_row(buffer, target),
            };
            match next {
                Some(next) => target = next,
                None if target == row => {
                    return (movement::document_edge(text, direction), Some(goal));
                }
                None => break,
            }
        }

        // The same cell of the row arrived at, and the goal from now on is
        // that column of the line the cursor is now in.
        let goal = target.start_column + cell;
        (self.offset_in_row(buffer, target, goal), Some(goal))
    }

    /// Grows the column of cursors from the primary in `direction`, a line
    /// at a time whether the lines are wrapped or not — or,
    /// when the column has grown the other way, shrinks it from that end:
    /// `Up` after three `Down`s takes the lowest cursor back rather than
    /// adding a fourth above, as every editor with this binding does.
    pub(super) fn add_cursor(&mut self, buffer: &Buffer, direction: Direction) {
        let far = match direction {
            Direction::Forward => 0,
            Direction::Backward => self.selections.len() - 1,
        };
        if far != self.selections.primary_index() {
            self.selections.remove(far);
            return;
        }

        let text = buffer.text();
        let edge = match direction {
            Direction::Backward => self.selections.iter().next(),
            Direction::Forward => self.selections.iter().last(),
        };
        let Some(&edge) = edge else {
            return;
        };

        // The next line, not the next row: the cursors are a column in the
        // text, and stay one when soft wrap is turned off.
        let line = text.line_of(edge.head);
        let target = match direction {
            Direction::Backward => line.checked_sub(1),
            Direction::Forward => Some(line + 1).filter(|&next| next < text.line_count()),
        };
        let Some(target) = target else {
            return;
        };

        // The same column of the next line, and the new cursor wants it
        // too, so that a short line on the way does not lose it.
        let column = edge
            .goal_column
            .unwrap_or_else(|| layout::column_at(text, edge.head, buffer.tab_width()));
        let head = layout::offset_at(text, target, column, buffer.tab_width());

        self.selections.push(Selection {
            anchor: head,
            head,
            goal_column: Some(column),
        });
        self.reveal(buffer, head);
    }

    /// Brings the primary cursor back on screen, keeping a margin above and
    /// below it where the document allows.
    pub(super) fn scroll_to_cursor(&mut self, buffer: &Buffer) {
        self.reveal(buffer, self.selections.primary().head);
    }

    /// Scrolls as little as it takes for `offset` to be on screen, with the
    /// margin. The primary is not the only thing worth showing: a cursor
    /// just added below the screen is, too.
    pub(super) fn reveal(&mut self, buffer: &Buffer, offset: usize) {
        let row = self.row_of(buffer, offset);
        let margin = SCROLL_MARGIN.min(self.height().saturating_sub(1) / 2);

        // The top row that leaves the row at the bottom with the margin
        // under it, and the one that leaves it at the top with the margin
        // over it. Any top row between the two shows the row.
        let earliest = self.rows_before(buffer, row, self.height().saturating_sub(1 + margin));
        let latest = self.rows_before(buffer, row, margin);
        let top = self
            .top(buffer)
            .map_or(latest, |top| top.clamp(earliest, latest));
        self.set_top(top.min(self.max_top(buffer)));

        // A wrapped line has nothing to the side of the screen.
        if self.wrap {
            self.left_column = 0;
            return;
        }
        let column = layout::column_at(buffer.text(), offset, buffer.tab_width());
        if column < self.left_column {
            self.left_column = column;
        }
        if column >= self.left_column + self.width() {
            self.left_column = column + 1 - self.width();
        }
    }

    /// Selections, carets, search hits and tokens crossing the line of
    /// `window`, in display columns, as far as they show in it: what lies
    /// to either side is cut off or left out. A selection running past the
    /// end of a line highlights one extra column, to show that the line
    /// break itself is selected. `tokens` are sorted by start and may nest;
    /// those touching the bytes of the window are all that is needed.
    pub fn highlight_line(
        &self,
        buffer: &Buffer,
        window: &Window<'_>,
        matches: &[Range<usize>],
        tokens: &[Token<'_>],
    ) -> LineHighlight {
        let text = buffer.text();
        let line = window.line;
        let start = window.line_start;
        let end = start + text.line_len(line);
        let shown = window.bytes();
        let column_of = |offset: usize| window.column_of(offset);

        let cursor = self.selections.primary();
        let mut highlight = LineHighlight {
            current: self.selections.len() == 1
                && cursor.is_empty()
                && text.line_of(cursor.head) == line,
            ..LineHighlight::default()
        };
        // Sorted and disjoint, so the hits in the window are a run.
        let first = matches.partition_point(|found| found.end < shown.start);
        for found in matches[first..]
            .iter()
            .take_while(|found| found.start <= shown.end)
        {
            highlight
                .matched
                .push(column_of(found.start)..column_of(found.end));
        }

        // Nested, so not sorted by end: the cut-off is by start, and a token
        // over by then is skipped rather than searched for.
        for token in tokens
            .iter()
            .take_while(|token| token.range.start < shown.end)
            .filter(|token| token.range.end > shown.start)
        {
            let range = column_of(token.range.start)..column_of(token.range.end);
            highlight.inks.push((range, Ink::named(token.name)));
        }

        for selection in self.selections.touching(start..end) {
            let range = selection.range();
            if !selection.is_empty() {
                let from = column_of(range.start);
                let to = match range.end > end {
                    true => column_of(end) + 1,
                    false => column_of(range.end),
                };
                highlight.selected.push(from..to);
            }
            // A caret is a place, not a range: outside the window it is not
            // moved to the edge but left out.
            if (shown.start..=shown.end).contains(&selection.head) {
                highlight.carets.push(column_of(selection.head));
            }
        }
        highlight
    }

    /// Translates a click into a byte offset. Rows past the last one land on
    /// the last row, as they do in any editor.
    pub(super) fn offset_at_screen(&self, buffer: &Buffer, row: usize, column: usize) -> usize {
        let rows: Vec<Row> = self.rows(buffer).collect();
        let Some(row) = rows.get(row).or(rows.last()) else {
            return 0;
        };
        let column = row.start_column + self.left_column + column;
        self.offset_in_row(buffer, *row, column)
    }
}

fn digits(n: usize) -> usize {
    n.max(1).ilog10() as usize + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::style::Mark;
    use crate::text::Text;

    fn buf(content: &str) -> Buffer {
        Buffer::from_text(Text::from_str(content))
    }

    /// The editor a terminal of this size gives a one-line buffer, with no
    /// panel open: the status bar takes a row and the gutter two columns.
    fn editor(width: usize, height: usize) -> Editor {
        let buffer = Buffer::default();
        let mut editor = Editor::new(&buffer);
        fit(&mut editor, width, height, &buffer);
        editor
    }

    fn fit(editor: &mut Editor, width: usize, height: usize, buffer: &Buffer) {
        let area = Area {
            x: 0,
            y: 0,
            width,
            height: height - 1,
        };
        editor.resize(area, buffer);
    }

    /// Columns of text, whatever the gutter takes.
    fn set_width(editor: &mut Editor, columns: usize) {
        editor.area.width = editor.gutter + columns;
    }

    #[test]
    fn gutter_grows_with_the_line_count() {
        let mut editor = editor(80, 24);
        fit(&mut editor, 80, 24, &buf(&"x\n".repeat(8)));
        assert_eq!(editor.gutter, 2);
        assert_eq!(editor.width(), 78);
        assert_eq!(editor.height(), 23);

        fit(&mut editor, 80, 24, &buf(&"x\n".repeat(999)));
        assert_eq!(editor.gutter, 5);
        assert_eq!(editor.width(), 75);
    }

    /// The window changed, so what it shows is worked out again: a screen
    /// that shrank still shows the cursor, one that grew has no blank rows
    /// below the last line — and one that stayed the same leaves a wheel
    /// scroll alone.
    #[test]
    fn resizing_keeps_the_cursor_on_screen_and_the_document_on_it() {
        let buffer = buf(&"line\n".repeat(50));
        let mut editor = editor_of(&buffer, 0);
        editor.selections = SelectionSet::single(40 * 5);
        assert_eq!(editor.top_line, 0);

        fit(&mut editor, 80, 10, &buffer);
        assert!(editor.top_line + editor.height() > 40);
        assert!(editor.top_line <= 40);

        editor.scroll_rows(-10, &buffer);
        let scrolled = editor.top_line;
        fit(&mut editor, 80, 10, &buffer);
        assert_eq!(editor.top_line, scrolled);

        editor.scroll_rows(99, &buffer);
        fit(&mut editor, 80, 200, &buffer);
        assert_eq!(editor.top_line, 0);
    }

    fn visible_lines(editor: &Editor, buffer: &Buffer) -> Range<usize> {
        let rows: Vec<_> = editor.rows(buffer).collect();
        match (rows.first(), rows.last()) {
            (Some(first), Some(last)) => first.line..last.line + 1,
            _ => 0..0,
        }
    }

    #[test]
    fn visible_lines_stop_at_the_end_of_the_document() {
        let buffer = buf("1\n2\n3\n");
        let mut editor = editor(80, 25);
        assert_eq!(visible_lines(&editor, &buffer), 0..4);

        editor.area.height = 2;
        assert_eq!(visible_lines(&editor, &buffer), 0..2);

        editor.top_line = 3;
        assert_eq!(visible_lines(&editor, &buffer), 3..4);
    }

    #[test]
    fn scrolling_stops_with_the_last_line_at_the_bottom() {
        let buffer = buf("1\n2\n3\n4\n5\n6\n7\n8\n9\n10");
        let mut editor = editor(80, 5);
        assert_eq!(editor.height(), 4);

        editor.scroll_rows(-1, &buffer);
        assert_eq!(editor.top_line, 0);

        editor.scroll_rows(99, &buffer);
        assert_eq!(editor.top_line, 6);
        assert_eq!(visible_lines(&editor, &buffer), 6..10);
    }

    #[test]
    fn a_document_shorter_than_the_screen_does_not_scroll() {
        let buffer = buf("1\n2\n3");
        let mut editor = editor(80, 25);

        editor.scroll_rows(99, &buffer);
        assert_eq!(editor.top_line, 0);
    }

    #[test]
    fn the_screen_scrolls_sideways_for_the_cursor() {
        let buffer = buf("a very long line indeed");
        let mut editor = editor_of(&buffer, 0);
        set_width(&mut editor, 10);

        editor.move_selections(&buffer, Motion::LineEdge(Direction::Forward), false);
        assert_eq!(editor.left_column, buffer.text().len() + 1 - editor.width());

        editor.move_selections(&buffer, Motion::LineEdge(Direction::Backward), false);
        assert_eq!(editor.left_column, 0);
    }

    #[test]
    fn every_line_is_one_row_without_wrapping() {
        let buffer = buf("a\nb\nc");
        let editor = editor(80, 25);
        let rows: Vec<_> = editor.rows(&buffer).collect();

        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1].line, 1);
        assert!(
            rows.iter()
                .all(|row| row.index == 0 && row.start_column == 0)
        );
    }

    #[test]
    fn centering_puts_the_row_of_a_wrapped_line_in_the_middle() {
        // Thirteen rows of five columns, the last for the caret alone.
        let buffer = buf(&"0123456789".repeat(6));
        let mut editor = editor_of(&buffer, 0);
        editor.area.height = 4;
        set_width(&mut editor, 5);
        editor.wrap = true;
        let shown = |editor: &Editor| {
            editor
                .rows(&buffer)
                .map(|row| row.index)
                .collect::<Vec<_>>()
        };

        // Offset 32 is on row 6: one row over it, two under.
        editor.center(&buffer, 32, 32);
        assert_eq!(shown(&editor), [5, 6, 7, 8]);

        // Rows 2 to 9 do not fit: from the first, under the margin.
        editor.center(&buffer, 10, 49);
        assert_eq!(shown(&editor), [1, 2, 3, 4]);
    }

    #[test]
    fn rows_fill_the_screen_and_stop_at_the_document() {
        let buffer = buf("a\nb\nc\nd\ne\nf\ng\nh");
        let mut editor = editor(80, 4);
        assert_eq!(editor.rows(&buffer).count(), 3);

        editor.top_line = 6;
        assert_eq!(editor.rows(&buffer).count(), 2);
    }

    #[test]
    fn rows_walk_forwards_and_backwards() {
        let buffer = buf("a\nb\nc");
        let editor = editor(80, 25);

        let first = editor.row_of(&buffer, 0);
        assert_eq!(first.line, 0);
        assert_eq!(editor.previous_row(&buffer, first), None);

        let second = editor.next_row(&buffer, first).unwrap();
        assert_eq!(second.line, 1);
        assert_eq!(editor.previous_row(&buffer, second), Some(first));

        let last = editor.row_of(&buffer, 4);
        assert_eq!(last.line, 2);
        assert_eq!(editor.next_row(&buffer, last), None);
    }

    fn editor_of(buffer: &Buffer, offset: usize) -> Editor {
        let mut editor = editor(80, 25);
        fit(&mut editor, 80, 25, buffer);
        editor.selections = SelectionSet::single(offset);
        editor
    }

    #[test]
    fn vertical_movement_keeps_the_column() {
        let buffer = buf("hello\nworld");
        let mut editor = editor_of(&buffer, 3);

        editor.move_selections(&buffer, Motion::Row(Direction::Forward), false);
        assert_eq!(editor.selections.primary().head, 9);

        editor.move_selections(&buffer, Motion::Row(Direction::Backward), false);
        assert_eq!(editor.selections.primary().head, 3);
    }

    #[test]
    fn a_short_line_does_not_lose_the_goal_column() {
        let buffer = buf("longest line\nx\nanother long line");
        let mut editor = editor_of(&buffer, 8);

        editor.move_selections(&buffer, Motion::Row(Direction::Forward), false);
        assert_eq!(editor.selections.primary().head, 14);
        assert_eq!(editor.selections.primary().goal_column, Some(8));

        editor.move_selections(&buffer, Motion::Row(Direction::Forward), false);
        assert_eq!(editor.selections.primary().head, 15 + 8);
    }

    #[test]
    fn the_goal_column_is_measured_in_display_columns() {
        let buffer = buf("\tx\nyyyyy");
        let mut editor = editor_of(&buffer, 1);

        // The tab occupies columns 0..4, so `x` sits at column 4.
        editor.move_selections(&buffer, Motion::Row(Direction::Forward), false);
        assert_eq!(editor.selections.primary().head, 3 + 4);
    }

    #[test]
    fn horizontal_movement_forgets_the_goal_column() {
        let buffer = buf("hello\nworld");
        let mut editor = editor_of(&buffer, 3);

        editor.move_selections(&buffer, Motion::Row(Direction::Forward), false);
        assert!(editor.selections.primary().goal_column.is_some());

        editor.move_selections(&buffer, Motion::Grapheme(Direction::Forward), false);
        assert_eq!(editor.selections.primary().goal_column, None);
    }

    #[test]
    fn vertical_movement_falls_off_into_the_document_edges() {
        let buffer = buf("aaaa\nbbbb");
        let mut editor = editor_of(&buffer, 7);

        editor.move_selections(&buffer, Motion::Row(Direction::Forward), false);
        assert_eq!(editor.selections.primary().head, buffer.text().len());

        editor.move_selections(&buffer, Motion::Row(Direction::Backward), false);
        assert_eq!(editor.selections.primary().head, 2);
    }

    #[test]
    fn a_page_moves_a_screenful_of_rows_at_once() {
        let buffer = buf(&"line\n".repeat(100));
        let mut editor = editor_of(&buffer, 0);
        fit(&mut editor, 80, 11, &buffer);

        editor.move_selections(&buffer, Motion::Page(Direction::Forward), false);
        assert_eq!(
            buffer.text().line_of(editor.selections.primary().head),
            editor.height() - 1
        );

        editor.move_selections(&buffer, Motion::Page(Direction::Backward), false);
        assert_eq!(editor.selections.primary().head, 0);
    }

    /// Near the end a page lands on the last line in its column; a single
    /// row from the last line goes to the end of the text.
    #[test]
    fn a_page_short_of_rows_stops_on_the_last_line_in_its_column() {
        let buffer = buf(&("ab\n".repeat(11) + "ab"));
        // Twelve lines; line 8, column 1, in an editor of five rows per page.
        let mut editor = editor_of(&buffer, 8 * 3 + 1);
        fit(&mut editor, 80, 6, &buffer);

        editor.move_selections(&buffer, Motion::Page(Direction::Forward), false);
        assert_eq!(editor.selections.primary().head, 11 * 3 + 1);

        editor.move_selections(&buffer, Motion::Row(Direction::Forward), false);
        assert_eq!(editor.selections.primary().head, buffer.text().len());
    }

    #[test]
    fn extending_leaves_the_anchor_behind() {
        let buffer = buf("hello");
        let mut editor = editor_of(&buffer, 1);

        editor.move_selections(&buffer, Motion::Grapheme(Direction::Forward), true);
        assert_eq!(editor.selections.primary().anchor, 1);
        assert_eq!(editor.selections.primary().head, 2);

        editor.move_selections(&buffer, Motion::Grapheme(Direction::Forward), false);
        assert!(editor.selections.primary().is_empty());
    }

    /// The column of cursors grows from the primary and shrinks back to it
    /// from the far end; only once it is a single cursor again does the
    /// opposite key start adding on its own side.
    #[test]
    fn the_column_of_cursors_shrinks_before_it_grows_the_other_way() {
        let buffer = buf("a\nb\nc\nd");
        let heads =
            |editor: &Editor| -> Vec<usize> { editor.selections.iter().map(|s| s.head).collect() };
        let mut editor = editor_of(&buffer, 2);

        editor.add_cursor(&buffer, Direction::Forward);
        editor.add_cursor(&buffer, Direction::Forward);
        assert_eq!(heads(&editor), [2, 4, 6]);

        editor.add_cursor(&buffer, Direction::Backward);
        assert_eq!(heads(&editor), [2, 4]);
        editor.add_cursor(&buffer, Direction::Backward);
        assert_eq!(heads(&editor), [2]);
        editor.add_cursor(&buffer, Direction::Backward);
        assert_eq!(heads(&editor), [0, 2]);
        assert_eq!(editor.selections.primary().head, 2);

        editor.add_cursor(&buffer, Direction::Forward);
        assert_eq!(heads(&editor), [2]);
    }

    /// Right lands at the end of the selection and Left at its start, from
    /// either end; a row motion moves on from the head.
    #[test]
    fn an_arrow_over_a_selection_collapses_it_to_the_side_it_points_at() {
        let buffer = buf("hello\nworld");
        let mut editor = editor_of(&buffer, 1);
        editor.move_selections(&buffer, Motion::Word(Direction::Forward), true);
        assert_eq!(editor.selections.primary().range(), 1..5);

        editor.move_selections(&buffer, Motion::Grapheme(Direction::Forward), false);
        assert_eq!(editor.selections.primary(), Selection::cursor(5));

        editor.move_selections(&buffer, Motion::Word(Direction::Backward), true);
        assert_eq!(editor.selections.primary().range(), 0..5);
        editor.move_selections(&buffer, Motion::Grapheme(Direction::Backward), false);
        assert_eq!(editor.selections.primary(), Selection::cursor(0));

        editor.move_selections(&buffer, Motion::Word(Direction::Forward), true);
        editor.move_selections(&buffer, Motion::Row(Direction::Forward), false);
        assert_eq!(editor.selections.primary().head, 11);
    }

    #[test]
    fn the_screen_follows_the_cursor() {
        let buffer = buf(&"line\n".repeat(100));
        let mut editor = editor_of(&buffer, 0);
        fit(&mut editor, 80, 11, &buffer);

        for _ in 0..20 {
            editor.move_selections(&buffer, Motion::Row(Direction::Forward), false);
        }
        assert_eq!(buffer.text().line_of(editor.selections.primary().head), 20);
        assert_eq!(editor.top_line, 20 + SCROLL_MARGIN + 1 - editor.height());

        editor.move_selections(&buffer, Motion::Document(Direction::Backward), false);
        assert_eq!(editor.top_line, 0);
    }

    #[test]
    fn a_caret_and_a_selection_style_their_columns() {
        let buffer = buf("hello");
        let mut editor = editor_of(&buffer, 0);
        editor.selections = Selection {
            anchor: 1,
            head: 3,
            goal_column: None,
        }
        .into();

        let highlight = editor.highlight_line(
            &buffer,
            &Window::of(&buffer, 0, 0..editor.width()),
            &[],
            &[],
        );
        let marks: Vec<_> = (0..5).map(|column| highlight.mark_at(column)).collect();
        assert_eq!(
            marks,
            [
                Mark::None,
                Mark::Selected,
                Mark::Selected,
                Mark::Cursor,
                Mark::None,
            ]
        );
    }

    #[test]
    fn the_current_line_needs_a_lone_bare_cursor() {
        let buffer = buf("one\ntwo\n");
        let mut editor = editor_of(&buffer, 0);

        assert!(
            editor
                .highlight_line(
                    &buffer,
                    &Window::of(&buffer, 0, 0..editor.width()),
                    &[],
                    &[]
                )
                .current
        );
        assert!(
            !editor
                .highlight_line(
                    &buffer,
                    &Window::of(&buffer, 1, 0..editor.width()),
                    &[],
                    &[]
                )
                .current
        );

        editor.selections = Selection {
            anchor: 0,
            head: 2,
            goal_column: None,
        }
        .into();
        assert!(
            !editor
                .highlight_line(
                    &buffer,
                    &Window::of(&buffer, 0, 0..editor.width()),
                    &[],
                    &[]
                )
                .current
        );

        editor.selections = SelectionSet::single(0);
        editor.selections.push(Selection::cursor(4));
        assert!(
            !editor
                .highlight_line(
                    &buffer,
                    &Window::of(&buffer, 0, 0..editor.width()),
                    &[],
                    &[]
                )
                .current
        );
    }

    #[test]
    fn tokens_are_laid_out_in_columns_and_the_inner_one_wins() {
        // A tab before the token shifts it by the tab's width, not its byte.
        let buffer = buf("\tfoo!(x)\n");
        let editor = editor_of(&buffer, 0);
        let tokens = [
            Token {
                range: 1..5,
                name: "function.macro",
            },
            Token {
                range: 4..5,
                name: "punctuation.bracket",
            },
            Token {
                range: 9..10,
                name: "keyword",
            },
        ];

        let highlight = editor.highlight_line(
            &buffer,
            &Window::of(&buffer, 0, 0..editor.width()),
            &[],
            &tokens,
        );
        let inks: Vec<_> = (0..9).map(|column| highlight.ink_at(column)).collect();
        assert_eq!(
            inks,
            [
                Ink::Text,
                Ink::Text,
                Ink::Text,
                Ink::Text,
                Ink::Function,
                Ink::Function,
                Ink::Function,
                Ink::Text,
                Ink::Text,
            ]
        );
    }

    /// Scrolled sideways, the columns are still the line's own: what starts
    /// left of the window is cut at its edge, and a caret left of it is not
    /// drawn on it.
    #[test]
    fn a_window_scrolled_sideways_cuts_what_reaches_out_of_it() {
        let buffer = buf("\tfoo!(x)\n");
        let mut editor = editor_of(&buffer, 0);
        editor.selections.push(Selection {
            anchor: 2,
            head: 7,
            goal_column: None,
        });
        let tokens = [Token {
            range: 1..5,
            name: "function.macro",
        }];

        // `oo!(` of the line: the tab and the `f` are off to the left.
        let highlight = editor.highlight_line(&buffer, &Window::of(&buffer, 0, 5..9), &[], &tokens);
        let inks: Vec<_> = (5..9).map(|column| highlight.ink_at(column)).collect();
        assert_eq!(
            inks,
            [Ink::Function, Ink::Function, Ink::Function, Ink::Text]
        );
        let marks: Vec<_> = (5..9).map(|column| highlight.mark_at(column)).collect();
        assert_eq!(marks, [Mark::Selected; 4]);
    }

    #[test]
    fn the_current_line_runs_to_the_edge_of_the_screen() {
        let buffer = buf("one\ntwo\n");
        let mut editor = editor_of(&buffer, 1);
        set_width(&mut editor, 6);

        let highlight = editor.highlight_line(
            &buffer,
            &Window::of(&buffer, 0, 0..editor.width()),
            &[],
            &[],
        );
        assert!((0..editor.width()).all(|column| highlight.mark_at(column) != Mark::None));
    }

    #[test]
    fn clicks_land_on_the_byte_under_them() {
        let buffer = buf("hello\n\tмир");
        let editor = editor(80, 25);

        assert_eq!(editor.offset_at_screen(&buffer, 0, 3), 3);
        // The tab covers columns 0..4, so column 5 is the second letter.
        assert_eq!(editor.offset_at_screen(&buffer, 1, 5), 6 + 1 + 2);
        // Clicking past the last row lands on the last row.
        assert_eq!(editor.offset_at_screen(&buffer, 99, 0), 6);
    }

    #[test]
    fn a_click_reads_a_long_line_only_as_far_as_its_column() {
        // Wide characters of three bytes, far more of them than a click
        // can reach: each takes columns 2n and 2n + 1.
        let buffer = buf(&"日".repeat(1000));
        let editor = editor(80, 25);

        assert_eq!(editor.offset_at_screen(&buffer, 0, 40), 20 * 3);
        // The second half of a character is still that character.
        assert_eq!(editor.offset_at_screen(&buffer, 0, 41), 20 * 3);
        // Past the end of a short line: the end of it.
        assert_eq!(editor.offset_at_screen(&buf("日本"), 0, 40), 6);
    }

    /// Two editors on one buffer keep their own cursors, and the one that
    /// did not make an edit is carried through it when it catches up.
    #[test]
    fn an_editor_left_behind_catches_up_with_the_buffer() {
        let mut buffer = buf("abc def");
        let mut first = Editor::new(&buffer);
        let mut second = Editor::new(&buffer);
        second.put(SelectionSet::single(4));

        // Through the first editor, insert at the very start.
        first.type_text(&mut buffer.editing(), "___");
        assert_eq!(first.selections().primary().head, 3);

        // The second editor still says 4 — until it catches up.
        assert_eq!(second.selections().primary().head, 4);
        second.catch_up(&buffer, Bias::Before);
        assert_eq!(second.selections().primary().head, 7);
        assert_eq!(first.selections().primary().head, 3);
    }

    /// The history is the buffer's and holds the text alone. An editor
    /// that undoes a step another one made has no cursors of its own to go
    /// back to, and is brought through the change like any other; the one
    /// that made it gets its own back when it redoes.
    #[test]
    fn undoing_another_editors_step_does_not_take_its_cursors() {
        let mut buffer = buf("abc def");
        let mut first = Editor::new(&buffer);
        let mut second = Editor::new(&buffer);
        second.put(SelectionSet::single(4));

        first.type_text(&mut buffer.editing(), "___");
        second.catch_up(&buffer, Bias::Before);

        second.undo(&mut buffer.editing());
        assert_eq!(buffer.text().to_string(), "abc def");
        assert_eq!(second.selections().primary().head, 4);

        first.redo(&mut buffer.editing());
        assert_eq!(buffer.text().to_string(), "___abc def");
        assert_eq!(first.selections().primary().head, 3);
    }
}

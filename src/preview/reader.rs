//! Shows a page. The page can be read and scrolled, and nothing else.
//!
//! The reader keeps where the top of the screen is as a place in the
//! source, not as a row number. Rows depend on the width, and the reader
//! is given the area on every call, so nothing here goes stale when the
//! terminal changes size.

use super::layout::{self, Row, RowPiece};
use super::look;
use super::page::{Content, Page, Roles, Unit};
use crate::buffer::Buffer;
use crate::buffer::syntax::Token;
use crate::canvas::style::{CellStyle, Ink, Mark};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::canvas::grid::TAB_WIDTH;
use crate::canvas::{Area, Canvas};
use crate::text;
use crate::text::anchor::{Anchor, Bias, Version};

/// Empty columns on each side of the text.
const MARGIN: usize = 2;
/// The text is never wider than this, however wide the screen is.
const MAX_WIDTH: usize = 100;
/// The letters the links on the screen are given, in this order. With
/// more links than letters on one screen, the links take the letters a
/// batch at a time.
const LABELS: &str = "abcdefghijklmnopqrstuvwxyz";

/// How to scroll the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    /// By this many rows; down when positive.
    Rows(isize),
    /// By this many screens; down when positive.
    Screens(isize),
    Start,
    End,
}

pub struct Reader {
    /// Builds the page from the text of the buffer.
    build: fn(&str) -> Page,
    page: Page,
    /// The version of the buffer's text the page was built from.
    version: Version,
    top: Position,
    /// The link that is selected: its address, the very one the pieces of
    /// the link in the page hold. A link is told from another with the
    /// same address by that. Scrolling keeps the selection; building the
    /// page again drops it, since the page it was a part of is gone.
    selected: Option<Arc<str>>,
    /// The links on the screen show letters, to be picked by their keys.
    /// There are as many letters as the alphabet has, so the links are
    /// taken in batches of that many: the number says which batch shows
    /// its letters, counted from zero. `None` while no letters are shown.
    labels: Option<usize>,
    /// Where the rows of units start, as far as they have been laid out.
    starts: RefCell<Starts>,
}

/// The source bytes the rows of units start at, at one width: what finding
/// a row and moving by rows need, without the text of the rows. A unit is
/// laid out for them once, and not again for every step of scrolling and
/// every frame. Only drawing lays a unit out for its text.
///
/// Kept for one width, the last asked for: another width drops them all.
/// So does building the page again. No more than `STARTS_KEPT` units are
/// kept, so that scrolling through a long page does not keep growing it.
#[derive(Default)]
struct Starts {
    width: usize,
    units: HashMap<usize, Rc<[usize]>>,
}

/// How many units the starts of rows are kept for. Many screens' worth.
const STARTS_KEPT: usize = 1024;

/// The row at the top of the screen.
#[derive(Debug, Clone, Copy, Default)]
struct Position {
    /// The source byte the row starts at.
    start: usize,
    /// Which one it is among the rows of its unit that start at that byte,
    /// counted from zero; a number past the last of them means the last.
    /// Several rows start at one byte when a unit has an empty row above
    /// its first, when text that is not verbatim is cut over them, and in
    /// a record of a table, where all the rows do.
    nth: usize,
}

/// A row of the page at one width: the unit, and the row in the unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    unit: usize,
    row: usize,
}

impl Reader {
    /// A reader that shows the buffer as `build` makes a page of it, from
    /// the place in the text that `top` is at: the byte the top row of the
    /// text on the screen starts at.
    pub fn new(build: fn(&str) -> Page, buffer: &Buffer, top: usize) -> Self {
        let page = page_of(build, buffer);
        let top = opening(&page, buffer, top);
        Self {
            build,
            page,
            version: buffer.version(),
            top,
            selected: None,
            labels: None,
            starts: RefCell::default(),
        }
    }

    /// The address of the selected link, for the status bar.
    pub fn link(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// Whether the letters of the links are shown.
    pub fn labels(&self) -> bool {
        self.labels.is_some()
    }

    /// Shows the letters of the next batch of links on the page shown in
    /// `area`: of the first batch if none are shown, and of none after
    /// the last. So with no more links on the screen than there are
    /// letters, this shows the letters and takes them away in turn.
    ///
    /// With no link on the screen there is nothing to give a letter to.
    /// Then no letters are shown, and this returns false, for the caller
    /// to say so: otherwise the reader would wait for a letter with
    /// nothing on the screen to show that it does.
    pub fn next_labels(&mut self, area: Area) -> bool {
        let screen = self.screen(area);
        let (next, found) = match self.labels {
            None => (screen.has_links().then_some(0), screen.has_links()),
            Some(_) => (screen.next_batch, true),
        };
        self.labels = next;
        found
    }

    /// Takes the letters away, whichever batch shows them.
    pub fn hide_labels(&mut self) {
        self.labels = None;
    }

    /// A key pressed while the letters are shown, on the page shown in
    /// `area`. The link with that letter is selected, and the letters go:
    /// they have done what they were shown for. A key that is no link's
    /// letter changes nothing.
    pub fn pick(&mut self, letter: char, area: Area) {
        let picked = self.screen(area).labelled(letter).cloned();
        if let Some(link) = picked {
            self.selected = Some(link);
            self.labels = None;
        }
    }

    /// Lets the selected link go.
    pub fn release(&mut self) {
        self.selected = None;
    }

    /// A click on a cell of the page shown in `area`, counted from the
    /// corner of the area. On a link it selects the link; anywhere else it
    /// lets the selected one go.
    ///
    /// A click on the link that was selected already asks for it to be
    /// opened: its address is returned. The reader opens nothing itself.
    /// So a link is opened with two clicks, and its address is on the
    /// status bar between them.
    pub fn click(&mut self, row: usize, column: usize, area: Area) -> Option<Arc<str>> {
        let clicked = self.screen(area).link_at(row, column).cloned();
        let again = match (&clicked, &self.selected) {
            (Some(clicked), Some(selected)) => Arc::ptr_eq(clicked, selected),
            _ => false,
        };
        // A link picked with the mouse is picked: the letters have nothing
        // left to do.
        if clicked.is_some() {
            self.labels = None;
        }
        self.selected = clicked.clone();
        clicked.filter(|_| again)
    }

    /// Scrolls to the heading a link names after `#`. The top of the
    /// screen is the empty row above the heading, so the heading is on
    /// the second row; a heading with no empty row above it is on the
    /// first. The selected link is let go: it may be off the screen now.
    /// With no heading of that name nothing changes, and this returns
    /// false.
    ///
    /// As in a browser, no name at all is the start of the page, and so
    /// is `top` when no heading has that name. The names of headings are
    /// in lower case, so the case of the link's letters does not matter.
    pub fn go_to(&mut self, name: &str) -> bool {
        let name = name.to_lowercase();
        let named = |(anchor, start): &(String, usize)| (*anchor == name).then_some(*start);
        let found = match name.as_str() {
            "" => None,
            _ => self.page.anchors.iter().find_map(named),
        };
        self.top = match found {
            // The first of the rows that start at the heading's byte:
            // the empty row above it, if there is one.
            Some(start) => Position { start, nth: 0 },
            None if name.is_empty() || name == "top" => Position::default(),
            None => return false,
        };
        self.selected = None;
        true
    }

    /// The text of the buffer is not what the page was built from. The
    /// page is built again, whole. The top of the screen stays at the same
    /// place in the text: its byte is carried through the edits made since
    /// the page was built, as the editor's cursors are. If those edits are
    /// no longer in the buffer's journal, the page goes to its start.
    pub fn text_changed(&mut self, buffer: &Buffer) {
        let top = Anchor {
            version: self.version,
            offset: self.top.start,
            bias: Bias::Before,
        };
        self.top = match buffer.resolve(top) {
            Some(start) => Position {
                start,
                nth: self.top.nth,
            },
            None => Position::default(),
        };
        self.page = page_of(self.build, buffer);
        self.version = buffer.version();
        self.selected = None;
        self.labels = None;
        self.starts = RefCell::default();
    }

    /// Scrolls the page shown in `area`, from the row that is at the top
    /// of the screen now. Scrolling down stops at the last row of the
    /// page; `screen` then shows the last screen.
    pub fn scroll(&mut self, scroll: Scroll, area: Area) {
        let Some(last) = self.page.units.len().checked_sub(1) else {
            return;
        };
        let width = text_width(area.width);
        let Some(top) = self.shown_top(width, area.height) else {
            return;
        };
        let by_rows = |rows: isize| match rows < 0 {
            true => self.up(top, rows.unsigned_abs(), width),
            false => self.down(top, rows.unsigned_abs(), width),
        };
        let moved = match scroll {
            Scroll::Rows(rows) => by_rows(rows),
            Scroll::Screens(screens) => by_rows(screens * area.height as isize),
            Scroll::Start => Place { unit: 0, row: 0 },
            Scroll::End => Place {
                unit: last,
                row: self.starts(last, width).len() - 1,
            },
        };
        self.top = self.position_of(moved, width);
    }

    /// What an area of this size shows of the page. This is worked out
    /// once for a frame: the rows to draw and the percent for the status
    /// bar come from the same layout.
    ///
    /// The rows go down from the row the position names. If the page ends
    /// before the area is full, the rows above the position fill it, so
    /// there is no empty space after the end of the page. The position
    /// itself is not changed: on a taller screen more of the end shows,
    /// and going back to the smaller one shows what was there.
    ///
    /// Only the units in the area are laid out, and one more below it.
    pub fn screen(&self, area: Area) -> Screen<'_> {
        let width = text_width(area.width);
        let height = area.height;
        let Some(top) = self.shown_top(width, height) else {
            return Screen {
                rows: Vec::new(),
                percent: 100,
                selected: None,
                labelled: Vec::new(),
                next_batch: None,
            };
        };

        // One row more than fits, to know whether the page goes on below.
        let mut rows: Vec<Row> = (top.unit..self.page.units.len())
            .flat_map(|unit| self.rows(unit, width))
            .skip(top.row)
            .take(height + 1)
            .collect();
        let next = rows.get(height).map(|row| row.start);
        rows.truncate(height);

        // How much of the text is above the screen, out of what is not on
        // the screen at all: 0 at the start of the page, 100 at its end. A
        // page that is all on the screen is at its end.
        let first = Place { unit: 0, row: 0 };
        let above = match rows.first() {
            Some(row) if top != first => row.start - self.page.units[0].start(),
            _ => 0,
        };
        let below = next.map_or(0, |next| self.page.end - next);
        let percent = match above + below {
            0 => 100,
            hidden => above * 100 / hidden,
        };
        let mut labelled: Vec<&Arc<str>> = Vec::new();
        let mut next_batch = None;
        if let Some(batch) = self.labels {
            // The links on the screen, each once, in the order they are
            // read: down the rows, and along each.
            let mut links: Vec<&Arc<str>> = Vec::new();
            for link in rows
                .iter()
                .flat_map(|row| &row.pieces)
                .filter_map(|piece| piece.link)
            {
                if !links.iter().any(|seen| Arc::ptr_eq(seen, link)) {
                    links.push(link);
                }
            }
            // The batch that shows its letters. Scrolling may have left
            // fewer links on the screen than the batch asked for needs:
            // then it is the last batch there is. The reader's own number
            // is not changed here, as its position is not.
            let size = LABELS.len();
            let last = links.len().saturating_sub(1) / size;
            let shown = batch.min(last);
            next_batch = (shown < last).then_some(shown + 1);
            labelled = links.into_iter().skip(shown * size).take(size).collect();
        }
        Screen {
            rows,
            percent,
            selected: self.selected.as_ref(),
            labelled,
            next_batch,
        }
    }

    fn rows(&self, unit: usize, width: usize) -> Vec<Row<'_>> {
        layout::rows(&self.page.units[unit], width)
    }

    /// The source bytes the rows of a unit start at, at this width.
    fn starts(&self, unit: usize, width: usize) -> Rc<[usize]> {
        let mut kept = self.starts.borrow_mut();
        if kept.width != width {
            *kept = Starts {
                width,
                units: HashMap::new(),
            };
        }
        if let Some(starts) = kept.units.get(&unit) {
            return starts.clone();
        }
        if kept.units.len() >= STARTS_KEPT {
            kept.units.clear();
        }
        let starts: Rc<[usize]> = self.rows(unit, width).iter().map(|row| row.start).collect();
        kept.units.insert(unit, starts.clone());
        starts
    }

    /// The row to show at the top of a screen of this size: the row the
    /// position names, or a row above it if the page ends before the
    /// screen is full. `None` for a page with no units.
    fn shown_top(&self, width: usize, height: usize) -> Option<Place> {
        let named = self.place(width)?;
        let mut below = 0;
        for unit in named.unit..self.page.units.len() {
            let skipped = if unit == named.unit { named.row } else { 0 };
            below += self.starts(unit, width).len() - skipped;
            if below >= height {
                return Some(named);
            }
        }
        Some(self.up(named, height - below, width))
    }

    /// The row the position names at this width. The unit is the last one
    /// that starts at the position's byte or before it. The row is the
    /// last one in that unit that starts at the byte or before it; if
    /// several rows start there, `nth` picks among them.
    fn place(&self, width: usize) -> Option<Place> {
        let units = &self.page.units;
        if units.is_empty() {
            return None;
        }
        let after = units.partition_point(|unit| unit.start() <= self.top.start);
        let unit = after.saturating_sub(1);
        let starts = self.starts(unit, width);
        let reached = starts.partition_point(|start| *start <= self.top.start);
        let Some(last) = reached.checked_sub(1) else {
            return Some(Place { unit, row: 0 });
        };
        let first = first_with_start(&starts, starts[last]);
        Some(Place {
            unit,
            row: first.saturating_add(self.top.nth).min(last),
        })
    }

    /// The position that names this row.
    fn position_of(&self, place: Place, width: usize) -> Position {
        let starts = self.starts(place.unit, width);
        let start = starts[place.row];
        Position {
            start,
            nth: place.row - first_with_start(&starts, start),
        }
    }

    /// The row `count` rows below `place`, or the last row of the page.
    fn down(&self, mut place: Place, mut count: usize, width: usize) -> Place {
        loop {
            let rows = self.starts(place.unit, width).len();
            let below = rows - 1 - place.row;
            if count <= below {
                place.row += count;
                return place;
            }
            if place.unit + 1 == self.page.units.len() {
                place.row = rows - 1;
                return place;
            }
            count -= below + 1;
            place = Place {
                unit: place.unit + 1,
                row: 0,
            };
        }
    }

    /// The row `count` rows above `place`, or the first row of the page.
    fn up(&self, mut place: Place, mut count: usize, width: usize) -> Place {
        loop {
            if count <= place.row {
                place.row -= count;
                return place;
            }
            if place.unit == 0 {
                place.row = 0;
                return place;
            }
            count -= place.row + 1;
            place.unit -= 1;
            place.row = self.starts(place.unit, width).len() - 1;
        }
    }
}

/// What an area shows of the page, laid out.
pub struct Screen<'a> {
    /// The rows, top to bottom. No more than the area is high.
    rows: Vec<Row<'a>>,
    /// How far the page is scrolled: 0 at its start, 100 at its end.
    pub percent: usize,
    /// The address of the selected link, the very one its pieces hold.
    selected: Option<&'a Arc<str>>,
    /// The links that show a letter, in the order of `LABELS`: the first
    /// has `a`. Empty while the letters are not shown.
    labelled: Vec<&'a Arc<str>>,
    /// The batch of links after the one that shows its letters, if the
    /// screen has more links than that. `None` while no letters are shown
    /// and when the last batch shows them.
    next_batch: Option<usize>,
}

impl<'a> Screen<'a> {
    /// The link a cell of the area shows a part of, if it shows one. The
    /// cell is counted from the corner of the area, so the margin is in
    /// front of the columns of the pieces.
    fn link_at(&self, row: usize, column: usize) -> Option<&'a Arc<str>> {
        let column = column.checked_sub(MARGIN)?;
        self.rows
            .get(row)?
            .pieces
            .iter()
            .find(|piece| piece.columns.contains(&column))
            .and_then(|piece| piece.link)
    }

    /// The link that shows this letter, if one does.
    fn labelled(&self, letter: char) -> Option<&'a Arc<str>> {
        let index = LABELS.chars().position(|label| label == letter)?;
        self.labelled.get(index).copied()
    }

    /// The letter a link shows, if the letters are shown and it has one.
    fn label_of(&self, link: &Arc<str>) -> Option<char> {
        let index = self
            .labelled
            .iter()
            .position(|labelled| Arc::ptr_eq(labelled, link))?;
        LABELS.chars().nth(index)
    }

    /// Whether any row shows a part of a link.
    fn has_links(&self) -> bool {
        self.rows
            .iter()
            .flat_map(|row| &row.pieces)
            .any(|piece| piece.link.is_some())
    }

    /// Whether a piece is a part of the selected link.
    fn is_selected(&self, piece: &RowPiece) -> bool {
        match (self.selected, piece.link) {
            (Some(selected), Some(link)) => Arc::ptr_eq(selected, link),
            _ => false,
        }
    }

    /// Draws the rows. The buffer is the one the page was built from: the
    /// lines of code are coloured by its syntax tree, as it is now. The
    /// page does not keep the colours, so a tree that comes later colours
    /// the next frame and the page is not built again. Before the first
    /// parse the code has no colours.
    pub fn draw(&self, buffer: &Buffer, canvas: &mut Canvas) {
        let tokens = self.code_tokens(buffer);
        // The links whose letter is on the screen already: a link shows
        // its letter once, before its first cell.
        let mut lettered: Vec<&Arc<str>> = Vec::new();
        for (y, row) in self.rows.iter().enumerate() {
            // The bars of quotes are dim, like the editor's own rules.
            let prefix = CellStyle::of(Ink::Rule);
            canvas.put_str(MARGIN, y, &row.prefix, prefix);
            // How many columns the cluster just to the left of a piece
            // takes: one in the margin, or the last of the prefix or of
            // the piece before.
            let mut left = last_width(&row.prefix).unwrap_or(1);
            for piece in &row.pieces {
                let x = MARGIN + piece.columns.start;
                let look = look::of(piece.roles);
                if let Some(start) = code_start(piece) {
                    put_code(canvas, x, y, &piece.text, start, look.ink, &tokens);
                    left = last_width(&piece.text).unwrap_or(left);
                    continue;
                }
                let style = CellStyle {
                    ink: look.ink,
                    // The selected link lies on what a selection lies on.
                    mark: match self.is_selected(piece) {
                        true => Mark::Selected,
                        false => Mark::None,
                    },
                    face: look.face,
                };
                canvas.put_str(x, y, &piece.text, style);
                // The letter goes over the cluster to the left of the link,
                // on a background of its own, so the text of the link stays
                // whole. There is always one there: at the start of a row
                // it is in the margin or in the prefix. Inside a row it is
                // the space before the link, or the last letter of what the
                // link is written right after. A cluster of two columns,
                // a wide letter, is covered whole: the letter and a blank,
                // so that no half of it is left.
                let first = piece
                    .link
                    .filter(|link| !lettered.iter().any(|seen| Arc::ptr_eq(seen, link)));
                if let Some((link, label)) =
                    first.and_then(|link| Some((link, self.label_of(link)?)))
                {
                    // Shown as a capital; picked by the key, shifted or not.
                    let label = format!("{:<left$}", label.to_ascii_uppercase());
                    canvas.put_str(x - left, y, &label, CellStyle::marked(Mark::Hint));
                    lettered.push(link);
                }
                left = last_width(&piece.text).unwrap_or(left);
            }
        }
    }

    /// The tokens of the code on the screen. The syntax is asked once, for
    /// the bytes from the first line of code shown to the last. It gives
    /// the tokens of the languages the blocks are written in, and none of
    /// the document's own.
    fn code_tokens<'b>(&self, buffer: &'b Buffer) -> Vec<Token<'b>> {
        let code = || {
            self.rows
                .iter()
                .flat_map(|row| &row.pieces)
                .filter_map(|piece| Some((code_start(piece)?, piece.text.len())))
        };
        let first = code().map(|(start, _)| start).min();
        let last = code().map(|(start, len)| start + len).max();
        match (buffer.syntax(), first, last) {
            (Some(syntax), Some(first), Some(last)) => {
                syntax.inner_tokens(buffer.text(), first..last)
            }
            _ => Vec::new(),
        }
    }
}

/// How many columns the last cluster of a text takes; none for no text.
fn last_width(text: &str) -> Option<usize> {
    text::layout::cells(text, TAB_WIDTH)
        .last()
        .map(|cell| cell.width)
}

/// The source byte a piece starts at, if it is of a line of code.
fn code_start(piece: &RowPiece) -> Option<usize> {
    piece
        .source
        .filter(|_| piece.roles.contains(Roles::CODE_LINE))
}

/// Writes a piece of a line of code, each part in the colour of the token
/// it is in. `start` is the source
/// byte of the first byte of `text`. A byte inside several tokens takes
/// the last of them, the innermost, as it does in the editor's text. A
/// byte in no token has the ink `plain`, which is that of the look of the
/// line.
fn put_code(
    canvas: &mut Canvas,
    x: usize,
    y: usize,
    text: &str,
    start: usize,
    plain: Ink,
    tokens: &[Token],
) {
    let mut inks = vec![plain; text.len()];
    for token in tokens {
        let from = token.range.start.max(start);
        let to = token.range.end.min(start + text.len());
        if from < to {
            inks[from - start..to - start].fill(Ink::named(token.name));
        }
    }

    // One `put_str` for each run of bytes of one ink.
    let mut width = 0;
    let mut from = 0;
    while from < text.len() {
        let ink = inks[from];
        let mut to = from + 1;
        while to < text.len() && (inks[to] == ink || !text.is_char_boundary(to)) {
            to += 1;
        }
        width += canvas.put_str(x + width, y, &text[from..to], CellStyle::of(ink));
        from = to;
    }
}

/// Where a page opens when the top row of the text on the screen starts at
/// the byte `top`. It is worked out by lines of the text, not by bytes: a
/// line of the source often starts with what the page does not show, a
/// `#`, a `- `, a `> `, so the text of a unit starts some bytes after its
/// line does.
///
/// The unit to open at is the one whose lines `top` is on: the last that
/// starts at `top` or before, if it goes on to the line of `top`. If it
/// ends on a line above, it was scrolled past, and the page opens at the
/// next unit. So a blank line between two blocks, a fence of a block of
/// code, the line of dashes under a heading all open at what comes after
/// them. A unit that starts on the line of `top` opens at its first row,
/// below the empty row above it.
///
/// On a line of a paragraph after its first, the page opens at the row
/// with the text the line goes on with. That text starts after what the
/// line has in front of it, a `> ` of a quote, the indent of an item.
fn opening(page: &Page, buffer: &Buffer, top: usize) -> Position {
    let text = buffer.text();
    let top = top.min(text.len());
    let line = text.line_of(top);
    let line_of = |byte: usize| text.line_of(byte.min(text.len()));
    // The text from its first line is the page from its top, the empty
    // row above the first unit included.
    if line == 0 {
        return Position::default();
    }
    let first_row = |unit: &Unit| Position {
        start: unit.start(),
        nth: usize::from(unit.gap.is_some()),
    };

    let after = page.units.partition_point(|unit| unit.start() <= top);
    let here = after
        .checked_sub(1)
        .map(|index| &page.units[index])
        .filter(|unit| line_of(unit.end()) >= line);
    match (here, page.units.get(after)) {
        (Some(unit), _) if line_of(unit.start()) == line => first_row(unit),
        (Some(unit), _) => Position {
            start: unit.text_from(top).unwrap_or(top),
            nth: 0,
        },
        (None, Some(next)) => first_row(next),
        // Below the last unit: the end of the page.
        (None, None) => Position { start: top, nth: 0 },
    }
}

/// How wide the text is in an area of this width.
fn text_width(area: usize) -> usize {
    area.saturating_sub(2 * MARGIN).min(MAX_WIDTH)
}

/// The index of the first row that starts at this byte, of rows that start
/// at `starts`.
fn first_with_start(starts: &[usize], start: usize) -> usize {
    starts.partition_point(|row| *row < start)
}

/// The page of the buffer's text, with an empty row above the first unit
/// and the empty rows of its end after the last one.
fn page_of(build: fn(&str) -> Page, buffer: &Buffer) -> Page {
    let text = buffer.text();
    let mut page = build(&text.substring(0..text.len()));
    if let Some(first) = page.units.first_mut() {
        first.gap.get_or_insert(0);
    }
    page.units.push(Unit {
        content: Content::End(page.end),
        levels: Vec::new(),
        gap: None,
    });
    page
}

//! Shows a page. The page can be read and scrolled, and nothing else.
//!
//! The reader keeps where the top of the screen is as a place in the
//! source, not as a row number. Rows depend on the width, and the reader
//! is given the area on every call, so nothing here goes stale when the
//! terminal changes size.

use super::layout::{self, Row, RowPiece};
use super::look;
use super::page::{Page, Roles};
use crate::buffer::Buffer;
use crate::buffer::syntax::Token;
use crate::canvas::style::{CellStyle, Ink, Mark};
use crate::canvas::{Area, Canvas};
use crate::text::anchor::{Anchor, Bias, Version};

/// Empty columns on each side of the text.
const MARGIN: usize = 2;
/// The text is never wider than this, however wide the screen is.
const MAX_WIDTH: usize = 100;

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
}

/// The row at the top of the screen.
#[derive(Debug, Clone, Copy, Default)]
struct Position {
    /// The source byte the row starts at.
    start: usize,
    /// Which one it is among the rows of its unit that start at that byte,
    /// counted from zero; a number past the last of them means the last.
    /// Several rows start at one byte when a unit has an empty row above
    /// its first, and when text that is not verbatim is cut over them.
    nth: usize,
}

/// A row of the page at one width: the unit, and the row in the unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    unit: usize,
    row: usize,
}

impl Reader {
    /// A reader that shows the buffer as `build` makes a page of it. The
    /// top of the screen is the row of the page that `top`, a byte of the
    /// text, is in. If several rows start at that byte, it is the last of
    /// them: the first row of a block, not the empty row above it.
    pub fn new(build: fn(&str) -> Page, buffer: &Buffer, top: usize) -> Self {
        Self {
            build,
            page: page_of(build, buffer),
            version: buffer.version(),
            top: Position {
                start: top,
                nth: usize::MAX,
            },
        }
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
    }

    /// Scrolls the page shown in `area`, from the row that is at the top
    /// of the screen now. Scrolling down stops at the last row of the
    /// page; `screen` then shows the last screen.
    pub fn scroll(&mut self, scroll: Scroll, area: Area) {
        let Some(last) = self.page.units.len().checked_sub(1) else {
            return;
        };
        let width = text_width(area.width);
        let top = self.screen(area).top;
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
                row: self.rows(last, width).len() - 1,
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
        let Some(named) = self.place(width) else {
            return Screen {
                rows: Vec::new(),
                top: Place { unit: 0, row: 0 },
                percent: 100,
            };
        };
        let from = |top: Place| {
            (top.unit..self.page.units.len())
                .flat_map(move |unit| self.rows(unit, width))
                .skip(top.row)
        };

        // One row more than fits, to know whether the page goes on below.
        let mut rows: Vec<Row> = from(named).take(height + 1).collect();
        let mut top = named;
        if rows.len() < height {
            top = self.up(named, height - rows.len(), width);
            rows = from(top).take(height).collect();
        }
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
        Screen { rows, top, percent }
    }

    fn rows(&self, unit: usize, width: usize) -> Vec<Row<'_>> {
        layout::rows(&self.page.units[unit], width)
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
        let rows = self.rows(unit, width);
        let reached = rows.partition_point(|row| row.start <= self.top.start);
        let Some(last) = reached.checked_sub(1) else {
            return Some(Place { unit, row: 0 });
        };
        let first = first_with_start(&rows, rows[last].start);
        Some(Place {
            unit,
            row: first.saturating_add(self.top.nth).min(last),
        })
    }

    /// The position that names this row.
    fn position_of(&self, place: Place, width: usize) -> Position {
        let rows = self.rows(place.unit, width);
        let start = rows[place.row].start;
        Position {
            start,
            nth: place.row - first_with_start(&rows, start),
        }
    }

    /// The row `count` rows below `place`, or the last row of the page.
    fn down(&self, mut place: Place, mut count: usize, width: usize) -> Place {
        loop {
            let rows = self.rows(place.unit, width).len();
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
            place.row = self.rows(place.unit, width).len() - 1;
        }
    }
}

/// What an area shows of the page, laid out.
pub struct Screen<'a> {
    /// The rows, top to bottom. No more than the area is high.
    rows: Vec<Row<'a>>,
    /// The row at the top.
    top: Place,
    /// How far the page is scrolled: 0 at its start, 100 at its end.
    pub percent: usize,
}

impl Screen<'_> {
    /// Draws the rows. The buffer is the one the page was built from: the
    /// lines of code are coloured by its syntax tree, as it is now. The
    /// page does not keep the colours, so a tree that comes later colours
    /// the next frame and the page is not built again. Before the first
    /// parse the code has no colours.
    pub fn draw(&self, buffer: &Buffer, canvas: &mut Canvas) {
        let tokens = self.code_tokens(buffer);
        for (y, row) in self.rows.iter().enumerate() {
            // The bars of quotes are dim, like the editor's own rules.
            let prefix = CellStyle::of(Ink::Rule);
            let mut x = MARGIN + canvas.put_str(MARGIN, y, &row.prefix, prefix);
            for piece in &row.pieces {
                let look = look::of(piece.roles);
                if let Some(start) = code_start(piece) {
                    x += put_code(canvas, x, y, &piece.text, start, look.ink, &tokens);
                    continue;
                }
                let style = CellStyle {
                    ink: look.ink,
                    mark: Mark::None,
                    face: look.face,
                };
                x += canvas.put_str(x, y, &piece.text, style);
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

/// The source byte a piece starts at, if it is of a line of code.
fn code_start(piece: &RowPiece) -> Option<usize> {
    piece
        .source
        .filter(|_| piece.roles.contains(Roles::CODE_LINE))
}

/// Writes a piece of a line of code, each part in the colour of the token
/// it is in, and returns how many columns it took. `start` is the source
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
) -> usize {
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
    width
}

/// How wide the text is in an area of this width.
fn text_width(area: usize) -> usize {
    area.saturating_sub(2 * MARGIN).min(MAX_WIDTH)
}

/// The index of the first row that starts at this byte.
fn first_with_start(rows: &[Row], start: usize) -> usize {
    rows.partition_point(|row| row.start < start)
}

fn page_of(build: fn(&str) -> Page, buffer: &Buffer) -> Page {
    let text = buffer.text();
    build(&text.substring(0..text.len()))
}

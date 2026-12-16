use std::ops::Range;
use std::sync::Arc;

use bitflags::bitflags;

use super::table::Record;

bitflags! {
    /// What a piece of text is in the document. A piece can be several of
    /// these at once. How a role looks on the screen is not said here: see
    /// `look`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct Roles: u16 {
        const EMPHASIS = 1;
        const STRONG = 2;
        const STRUCK = 4;
        /// Code inside a line of prose.
        const CODE = 8;
        /// The text of a link. The piece has the address in `link`.
        const LINK = 16;
        /// The text of a heading of this level.
        const HEADING_1 = 1 << 5;
        const HEADING_2 = 1 << 6;
        const HEADING_3 = 1 << 7;
        const HEADING_4 = 1 << 8;
        const HEADING_5 = 1 << 9;
        const HEADING_6 = 1 << 10;
        /// The line of a horizontal rule. No piece of a page has it: the
        /// layout gives it to the row it makes for a rule.
        const RULE = 1 << 11;
        /// A line of a block of code. The reader colours it by the tokens
        /// of the language the block is written in.
        const CODE_LINE = 1 << 12;
        /// The text of a cell of the header of a table.
        const TABLE_HEAD = 1 << 13;
        /// A forced line break inside a paragraph: the piece is a space,
        /// and the text after it starts a new row.
        const BREAK = 1 << 14;
        /// Something the page does not show another way, put there as
        /// its source: an image, a tag of HTML inside a line. It is not
        /// part of what the text says.
        const SOURCE = 1 << 15;
    }
}

/// A run of text inside a unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub roles: Roles,
    /// Where the link leads, if the piece is part of the text of one. The
    /// pieces of one link share the address.
    pub link: Option<Arc<str>>,
    /// The bytes of the source this piece was made from.
    pub source: Range<usize>,
    /// True when the text is the source bytes unchanged: byte `i` of `text`
    /// is byte `source.start + i` of the source. False for text the source
    /// spells another way, like `&` written as `&amp;`. Such a piece counts
    /// as standing at `source.start` as a whole.
    pub verbatim: bool,
}

/// One part of a page. A unit is laid out whole and does not depend on the
/// units around it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub content: Content,
    /// What the unit is inside of, the outermost first. Each level puts
    /// something to the left of every row of the unit. The page is a flat
    /// row of units: this is all that is left of the nesting.
    pub levels: Vec<Level>,
    /// An empty row stands above the unit: it is set apart from what is
    /// before it. The row is the unit's own, so the unit is still laid out
    /// without looking at its neighbours. The number says how many of the
    /// unit's levels, counted from the outermost, the empty row is inside
    /// of: a second paragraph of a quote has the quote's bar on the empty
    /// row above it, and the first paragraph has not.
    pub gap: Option<usize>,
}

/// One thing a unit is inside of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// A quote: a bar to the left of every row.
    Quote,
    /// An item of a list: an indent to the left of every row, `indent`
    /// columns wide. The first unit of the item has the item's marker,
    /// which stands in the indent of the unit's first row, at its right
    /// with one column after it. The other units of the item have none.
    ///
    /// The indent is the same for all the items of one list: it is as
    /// wide as the widest marker of the list needs.
    Item {
        marker: Option<Marker>,
        indent: usize,
    },
}

/// What marks the start of an item of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    Bullet,
    /// The number of the item in a numbered list.
    Number(u64),
    /// The box of a task, ticked or not. It stands in place of the bullet
    /// or the number.
    Task(bool),
}

/// What a unit shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// A paragraph, a heading, or one paragraph of a list item.
    Text(Vec<Piece>),
    /// One line shown as written: a line of a block of code, or a line of
    /// the source of a block the page does not show another way. It is not
    /// wrapped by words: spaces are kept, and a line wider than the page
    /// is cut and continues on the next row.
    Line(Piece),
    /// A horizontal rule, as wide as the page. The number is the source
    /// byte it starts at.
    Rule(usize),
    /// One record of a table: its header, or one of the rows under it.
    Record(Record),
    /// Empty rows after the last unit, so that the last screen shows the
    /// document has ended. The number is the length of the source.
    End(usize),
}

impl Unit {
    /// The source byte the unit starts at. The units of a page are in the
    /// order of their starts.
    pub fn start(&self) -> usize {
        match &self.content {
            Content::Text(pieces) => pieces.first().map_or(0, |piece| piece.source.start),
            Content::Line(piece) => piece.source.start,
            Content::Rule(start) | Content::End(start) => *start,
            Content::Record(record) => record.start,
        }
    }

    /// The source byte the text of the unit ends at: the end of its last
    /// piece. A rule has no text, and ends where it starts.
    pub fn end(&self) -> usize {
        let last = |pieces: &[Piece]| pieces.last().map(|piece| piece.source.end);
        match &self.content {
            Content::Text(pieces) => last(pieces).unwrap_or_else(|| self.start()),
            Content::Line(piece) => piece.source.end,
            Content::Rule(start) | Content::End(start) => *start,
            Content::Record(record) => record
                .cells
                .iter()
                .rev()
                .find_map(|cell| last(cell))
                .unwrap_or(record.start),
        }
    }

    /// The first piece of the text that starts at `byte` or after it, if
    /// the unit is text. For a byte in the middle of a paragraph: where
    /// the text goes on after it.
    pub fn text_from(&self, byte: usize) -> Option<usize> {
        let Content::Text(pieces) = &self.content else {
            return None;
        };
        pieces
            .iter()
            .map(|piece| piece.source.start)
            .find(|start| *start >= byte)
    }
}

/// A document ready to be shown: its units in the order of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub units: Vec<Unit>,
    /// The places a link inside the document can lead to: the name the
    /// link gives after `#`, and the source byte the unit with that name
    /// starts at. In the order of the source.
    pub anchors: Vec<(String, usize)>,
    /// The length of the source in bytes: where the document ends.
    pub end: usize,
}

//! Builds a page from markdown. The page depends on the text only.

use std::collections::HashMap;
use std::iter::Peekable;
use std::ops::Range;
use std::sync::{Arc, LazyLock};

use regex::Regex;

use pulldown_cmark::{
    Alignment, CodeBlockKind, Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd,
};

use super::page::{Content, Level, Marker, Page, Piece, Roles, Unit};
use super::table::{Align, Record, Table};

/// A paragraph or a heading becomes a text unit; a block of code or of
/// HTML, a line unit for each of its lines; a rule, a rule unit; a table,
/// a record unit for each of its records. A quote and a list are not
/// units: the blocks inside them are, and each has the quote or the item
/// of the list among its levels.
///
/// A block of any other kind is put on the page as its source lines, with
/// no levels, even inside a quote: the lines are shown as written, `>`
/// and all. With the extensions of the parser asked for here there is no
/// such block. The rule is for one that an extension turned on later
/// brings.
///
/// A block has a gap above it, except the first block of the page and the
/// blocks of a tight list.
pub fn build(source: &str) -> Page {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut events = Parser::new_ext(source, options)
        .into_offset_iter()
        .peekable();
    let mut builder = Builder {
        source,
        units: Vec::new(),
        open: Vec::new(),
    };
    let plain = Marks {
        roles: Roles::empty(),
        link: None,
    };
    let mut anchors = Vec::new();
    // The names given so far, each with how many times it was asked for
    // again after it was taken.
    let mut taken: HashMap<String, usize> = HashMap::new();

    while let Some((next, _)) = events.peek() {
        // The box of a task, in an item of a tight list.
        if let Event::TaskListMarker(done) = next {
            builder.task(*done);
            events.next();
            continue;
        }
        // Text right inside an item of a list, with no paragraph around
        // it. That is how the parser gives the items of a tight list.
        if is_inline(next) {
            builder.list_is(Spacing::Tight);
            let at = events.peek().map_or(source.len(), |(_, range)| range.start);
            let pieces = inline(source, &mut events, plain.clone());
            builder.text(shown_at(source, pieces, at));
            continue;
        }
        let Some((event, range)) = events.next() else {
            break;
        };
        match event {
            Event::Start(Tag::Paragraph) => {
                builder.list_is(Spacing::Loose);
                // The box of a task, in an item of a loose list: there it
                // comes inside the paragraph.
                if let Some((Event::TaskListMarker(done), _)) = events.peek() {
                    builder.task(*done);
                    events.next();
                }
                let pieces = inline(source, &mut events, plain.clone());
                // The end of the paragraph.
                events.next();
                builder.text(shown_at(source, pieces, range.start));
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let roles = match level {
                    HeadingLevel::H1 => Roles::HEADING_1,
                    HeadingLevel::H2 => Roles::HEADING_2,
                    HeadingLevel::H3 => Roles::HEADING_3,
                    HeadingLevel::H4 => Roles::HEADING_4,
                    HeadingLevel::H5 => Roles::HEADING_5,
                    HeadingLevel::H6 => Roles::HEADING_6,
                };
                let pieces = inline(source, &mut events, Marks { roles, link: None });
                events.next();
                // A heading with no text, `#` alone, has nothing to show.
                if let Some(first) = pieces.first() {
                    // The second heading with the same name gets `-1`
                    // after it, the third `-2`. A name made this way may
                    // be taken too, by a heading that reads `A-1`: then
                    // the number goes up until the name is free.
                    let plain = anchor_name(&pieces);
                    let mut name = plain.clone();
                    while taken.contains_key(&name) {
                        let repeats = taken.entry(plain.clone()).or_insert(0);
                        *repeats += 1;
                        name = format!("{plain}-{repeats}");
                    }
                    taken.insert(name.clone(), 0);
                    anchors.push((name, first.source.start));
                    builder.text(pieces);
                }
            }
            Event::Start(Tag::BlockQuote(_)) => builder.open(Kind::Quote),
            Event::Start(Tag::List(first)) => builder.open(Kind::List {
                spacing: None,
                items: 0,
                first,
                widest: 0,
                units: builder.units.len(),
            }),
            Event::Start(Tag::Item) => builder.open_item(range.start),
            Event::End(TagEnd::Item) => builder.close_item(),
            Event::End(TagEnd::List(_)) => builder.close_list(),
            // Every other block reads its own end, so this is the end of
            // a quote or of a list.
            Event::End(_) => {
                builder.open.pop();
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                // A block that names its language is that language's to
                // colour. One that names none is plain code all through:
                // it has the role of code besides. The editor draws the
                // source of the two the same way.
                let roles = match kind {
                    CodeBlockKind::Fenced(language) if !language.is_empty() => Roles::CODE_LINE,
                    _ => Roles::CODE_LINE | Roles::CODE,
                };
                let mut texts = Vec::new();
                while let Some((Event::Text(_), _)) = events.peek() {
                    texts.extend(events.next().map(|(_, range)| range));
                }
                // The end of the block.
                events.next();
                builder.code(texts, roles);
            }
            // A block of HTML is not shown as what it describes. Its lines
            // are put on the page as written, like the lines of code with
            // no language, but with no role: they are not code.
            Event::Start(Tag::HtmlBlock) => {
                let mut texts = Vec::new();
                while let Some((Event::Html(_) | Event::Text(_), _)) = events.peek() {
                    texts.extend(events.next().map(|(_, range)| range));
                }
                // The end of the block.
                events.next();
                builder.code(texts, Roles::empty());
            }
            Event::Rule => builder.add(Content::Rule(range.start), builder.gap()),
            Event::Start(Tag::Table(alignments)) => {
                let aligns: Vec<Align> = alignments
                    .iter()
                    .map(|alignment| match alignment {
                        Alignment::None | Alignment::Left => Align::Left,
                        Alignment::Center => Align::Center,
                        Alignment::Right => Align::Right,
                    })
                    .collect();
                // Each record: where it starts, and the text of its cells.
                let mut records: Vec<(usize, Vec<Vec<Piece>>)> = Vec::new();
                // The role of the text of the cells being read.
                let mut roles = Roles::empty();
                while let Some((event, range)) = events.next() {
                    match event {
                        Event::End(TagEnd::Table) => break,
                        Event::Start(Tag::TableHead) => {
                            roles = Roles::TABLE_HEAD;
                            records.push((range.start, Vec::new()));
                        }
                        Event::Start(Tag::TableRow) => {
                            roles = Roles::empty();
                            records.push((range.start, Vec::new()));
                        }
                        Event::Start(Tag::TableCell) => {
                            let marks = Marks { roles, link: None };
                            let cell = inline(source, &mut events, marks);
                            if let Some((_, cells)) = records.last_mut() {
                                cells.push(cell);
                            }
                        }
                        // The ends of the cells, the rows and the header.
                        _ => {}
                    }
                }
                builder.table(records, &aligns);
            }
            Event::Start(_) => {
                skip(&mut events);
                builder.source_lines(range);
            }
            _ => builder.source_lines(range),
        }
    }
    Page {
        units: builder.units,
        anchors,
        end: source.len(),
    }
}

/// What is left out of the text of a heading to make its name. The same
/// set as the `github-slugger` package builds its own from: numbers that
/// are not digits, punctuation except the connecting kind (`_`), symbols,
/// separators, and what has no letter to show. Anything alphabetic, the
/// space and `-` are taken back out of the set. So letters, the marks
/// that combine with them, digits and `_` stay.
static LEFT_OUT: LazyLock<Regex> = LazyLock::new(|| {
    let set = r"[\p{No}\p{Pe}\p{Pf}\p{Pi}\p{Ps}\p{Po}\p{Pd}\p{S}\p{Cc}\p{Co}\p{Cf}\p{Cn}\p{Z}--[\p{Alphabetic} \-]]";
    Regex::new(set).expect("the pattern is written here")
});

/// The name a link finds a heading by, made from the text of the heading
/// the way GitHub makes it: in lower case, without the characters of
/// `LEFT_OUT`, and then with `-` for every space. An image or a tag of
/// HTML in the heading is not its text and gives the name nothing.
fn anchor_name(pieces: &[Piece]) -> String {
    let text: String = pieces
        .iter()
        .filter(|piece| !piece.roles.contains(Roles::SOURCE))
        .map(|piece| piece.text.as_str())
        .collect();
    LEFT_OUT
        .replace_all(&text.to_lowercase(), "")
        .replace(' ', "-")
}

/// Whether a list has empty rows between its items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spacing {
    Tight,
    Loose,
}

/// Something the blocks being read are inside of.
struct Open {
    kind: Kind,
    /// A block inside it is on the page already.
    begun: bool,
}

enum Kind {
    Quote,
    /// A list. Its items are open inside it, one at a time. The list
    /// itself puts nothing to the left of a row.
    List {
        /// Not known until the first text of an item is read.
        spacing: Option<Spacing>,
        /// How many of its items have been opened.
        items: u64,
        /// The number of its first item, if the list is numbered.
        first: Option<u64>,
        /// The widest indent that a marker of its items needs, so far.
        widest: usize,
        /// How many units the page had when the list was opened: the
        /// units from there on are in the list.
        units: usize,
    },
    Item {
        /// Where the item starts in the source.
        start: usize,
        marker: Marker,
    },
}

/// How wide the indent of an item has to be for this marker: the marker
/// and one column after it.
fn indent_for(marker: Marker) -> usize {
    match marker {
        Marker::Bullet => 2,
        Marker::Number(number) => number.to_string().len() + 2,
        Marker::Task(_) => 4,
    }
}

/// The page being built, and where in the document the reading is.
struct Builder<'a> {
    source: &'a str,
    units: Vec<Unit>,
    /// What the next block is inside of, the outermost first.
    open: Vec<Open>,
}

impl Builder<'_> {
    fn open(&mut self, kind: Kind) {
        self.open.push(Open { kind, begun: false });
    }

    /// Opens an item of the list that is open. Its marker is a bullet, or
    /// its number in a numbered list.
    fn open_item(&mut self, start: usize) {
        let mut marker = Marker::Bullet;
        if let Some(Open {
            kind:
                Kind::List {
                    items,
                    first,
                    widest,
                    ..
                },
            ..
        }) = self.open.last_mut()
        {
            if let Some(first) = first {
                marker = Marker::Number(*first + *items);
            }
            *items += 1;
            *widest = (*widest).max(indent_for(marker));
        }
        self.open(Kind::Item { start, marker });
    }

    /// The item that is open is a task. Its box takes the place of the
    /// marker it had. The parser says so before anything else of the item.
    fn task(&mut self, done: bool) {
        let [.., list, item] = &mut self.open[..] else {
            return;
        };
        if let (Kind::List { widest, .. }, Kind::Item { marker, .. }) =
            (&mut list.kind, &mut item.kind)
        {
            *marker = Marker::Task(done);
            *widest = (*widest).max(indent_for(*marker));
        }
    }

    /// Closes the list that is open. Only now is the widest marker of the
    /// list known: `10.` after `9.`, or the box of a task among bullets.
    /// Every unit of the list gets the indent that marker needs, so that
    /// the text of all the items starts in one column.
    fn close_list(&mut self) {
        let Some(Open {
            kind: Kind::List { widest, units, .. },
            ..
        }) = self.open.pop()
        else {
            return;
        };
        let indent = widest;
        // A list of bullets and nothing else: every unit has this indent
        // already.
        if indent == indent_for(Marker::Bullet) {
            return;
        }
        // The items of this list are the level right under everything
        // that is still open.
        let depth = self.levels_open();
        for unit in &mut self.units[units..] {
            if let Some(Level::Item { indent: its, .. }) = unit.levels.get_mut(depth) {
                *its = indent;
            }
        }
    }

    /// How many levels the next block would have: the quotes and items
    /// that are open.
    fn levels_open(&self) -> usize {
        self.open
            .iter()
            .filter(|open| !matches!(open.kind, Kind::List { .. }))
            .count()
    }

    /// Closes the item that is open. An item with nothing in it still
    /// shows its marker: it gets an empty text unit.
    fn close_item(&mut self) {
        if let Some(Open {
            kind: Kind::Item { start, .. },
            begun: false,
        }) = self.open.last()
        {
            let nothing = verbatim(self.source, *start..*start);
            self.text(vec![nothing]);
        }
        self.open.pop();
    }

    /// Says what the spacing of the list is, when the next block is right
    /// inside an item of it and the list does not know yet.
    fn list_is(&mut self, found: Spacing) {
        let [.., list, item] = &mut self.open[..] else {
            return;
        };
        if let (Kind::List { spacing, .. }, Kind::Item { .. }) = (&mut list.kind, &item.kind) {
            spacing.get_or_insert(found);
        }
    }

    /// Adds a text unit with these pieces, inside everything that is open.
    fn text(&mut self, pieces: Vec<Piece>) {
        self.add(Content::Text(pieces), self.gap());
    }

    /// Adds the lines of a block of code, one unit per line. `texts` are
    /// the ranges of the source that the parser gives as the code. Each is
    /// one line or several, without what the quotes and lists around the
    /// block put before a line. The fences are not among them.
    ///
    /// A line is the bytes from its first up to the line break. An empty
    /// line of the code is a unit too. Every line has `roles`.
    fn code(&mut self, texts: Vec<Range<usize>>, roles: Roles) {
        let line_of = |range| Piece {
            roles,
            ..verbatim(self.source, range)
        };
        let source = self.source;
        let mut gap = self.gap();
        // The line being read: where it starts and where it has got to.
        let mut line: Option<Range<usize>> = None;
        for text in texts {
            let mut at = text.start;
            for part in source[text].split_inclusive('\n') {
                let end = at + part.trim_end_matches(['\n', '\r']).len();
                let whole = match line.take() {
                    // Only the line break of a line read before. With
                    // line breaks of two bytes the parser gives the first
                    // of them to neither text.
                    Some(line) if end == at => line,
                    Some(line) => line.start..end,
                    None => at..end,
                };
                at += part.len();
                if !part.ends_with('\n') {
                    // The rest of the line is in the next text.
                    line = Some(whole);
                    continue;
                }
                let piece = line_of(whole);
                self.add(Content::Line(piece), gap);
                gap = None;
            }
        }
        if let Some(last) = line {
            let piece = line_of(last);
            self.add(Content::Line(piece), gap);
        }
    }

    /// Adds the records of a table, one unit per record. Each is given
    /// where it starts and the text of its cells; the first is the header.
    /// The columns are measured here, once, from all the records, and
    /// every record gets the same description of the table.
    fn table(&mut self, records: Vec<(usize, Vec<Vec<Piece>>)>, aligns: &[Align]) {
        let cells = records.iter().map(|(_, cells)| cells);
        let table = Arc::new(Table::measure(cells, aligns));
        let mut gap = self.gap();
        for (index, (start, cells)) in records.into_iter().enumerate() {
            let record = Record {
                cells,
                table: table.clone(),
                index,
                start,
            };
            self.add(Content::Record(record), gap);
            gap = None;
        }
    }

    /// Adds a unit inside everything that is open.
    fn add(&mut self, content: Content, gap: Option<usize>) {
        let levels = self
            .open
            .iter()
            .filter_map(|open| match open.kind {
                Kind::Quote => Some(Level::Quote),
                Kind::List { .. } => None,
                // The marker goes to the first unit of the item. In a
                // numbered list the indent is set again when the list is
                // closed.
                Kind::Item { marker, .. } => Some(Level::Item {
                    marker: (!open.begun).then_some(marker),
                    indent: indent_for(marker),
                }),
            })
            .collect();
        self.units.push(Unit {
            content,
            levels,
            gap,
        });
        self.begin();
    }

    /// Adds the source lines that a block takes, one unit per line. The
    /// units have no levels: the lines are shown as written, with what the
    /// quotes and lists around them put there in the source. The first
    /// line is taken from its start, so the indentation before the block
    /// is kept. The parser counts the blank lines after a list as part of
    /// the list; they are left out. The gap above the block is on its
    /// first line.
    fn source_lines(&mut self, block: Range<usize>) {
        let source = self.source;
        let mut start = source[..block.start].rfind('\n').map_or(0, |at| at + 1);
        let lines = source[start..block.end].trim_end_matches(['\n', '\r']);
        let mut gap = self.gap().map(|_| 0);
        for line in lines.split_inclusive('\n') {
            let text = line.strip_suffix('\n').unwrap_or(line);
            let text = text.strip_suffix('\r').unwrap_or(text);
            self.units.push(Unit {
                content: Content::Line(verbatim(source, start..start + text.len())),
                levels: Vec::new(),
                gap,
            });
            gap = None;
            start += line.len();
        }
        self.begin();
    }

    /// A block has been added: everything that is open has one now.
    fn begin(&mut self) {
        self.open.iter_mut().for_each(|open| open.begun = true);
    }

    /// The gap above the next block: none if there is no empty row there,
    /// or how many levels of the block the empty row is inside of. The row
    /// is inside the quotes and items that have a block already. A quote
    /// or an item that the block is the first one of starts below the row.
    fn gap(&self) -> Option<usize> {
        if self.units.is_empty() || !self.set_apart() {
            return None;
        }
        let inside = self
            .open
            .iter()
            .filter(|open| open.begun && !matches!(open.kind, Kind::List { .. }))
            .count();
        Some(inside)
    }

    /// Whether an empty row stands above the next block. It does, except
    /// inside a tight list: there the items follow each other, and so does
    /// what is in an item.
    ///
    /// The first block of the first item of a list is the start of the
    /// list itself. Whether it is set apart is decided by what the list is
    /// in, so the walk goes on outwards from there.
    fn set_apart(&self) -> bool {
        let mut open = &self.open[..];
        loop {
            let [around @ .., list, item] = open else {
                return true;
            };
            let (Kind::List { spacing, items, .. }, Kind::Item { .. }) = (&list.kind, &item.kind)
            else {
                // The block is not right inside an item.
                return true;
            };
            if *spacing == Some(Spacing::Loose) {
                return true;
            }
            if item.begun || *items > 1 {
                return false;
            }
            open = around;
        }
    }
}

/// Whether the event is a part of a line of text, and not a block or the
/// end of one.
fn is_inline(event: &Event) -> bool {
    match event {
        Event::Start(tag) => matches!(
            tag,
            Tag::Emphasis
                | Tag::Strong
                | Tag::Strikethrough
                | Tag::Link { .. }
                | Tag::Image { .. }
                | Tag::Superscript
                | Tag::Subscript
        ),
        Event::End(_) | Event::Rule | Event::Html(_) => false,
        _ => true,
    }
}

/// Reads the text of a block: the events from here up to the first one
/// that is not a part of a line of text. That one is left unread: it is
/// the end of the block, or the start of a block inside an item of a list.
/// All of the text has the marks `block`. The markers of emphasis and links
/// are left out, and the text between them gets their marks too. An image
/// is shown as its source.
fn inline<'a>(
    source: &str,
    events: &mut Peekable<impl Iterator<Item = (Event<'a>, Range<usize>)>>,
    block: Marks,
) -> Vec<Piece> {
    let mut pieces = Vec::new();
    // One entry per span that is open, the innermost last. An entry is
    // what text at that depth gets: the marks of the span and of all the
    // spans around it. A span that gives nothing repeats the entry under
    // it, so that every end closes the span it belongs to.
    let mut open: Vec<Marks> = Vec::new();
    loop {
        // With a span open, its end is still part of the text.
        match events.peek() {
            Some((next, _)) if !open.is_empty() || is_inline(next) => {}
            _ => break,
        }
        let Some((event, range)) = events.next() else {
            break;
        };
        let marks = open.last().unwrap_or(&block).clone();
        match event {
            Event::Start(Tag::Image { .. }) => {
                skip(events);
                pieces.push(as_source(source, range, marks));
            }
            Event::Start(tag) => {
                let mut inside = marks;
                match tag {
                    Tag::Emphasis => inside.roles |= Roles::EMPHASIS,
                    Tag::Strong => inside.roles |= Roles::STRONG,
                    Tag::Strikethrough => inside.roles |= Roles::STRUCK,
                    Tag::Link {
                        link_type,
                        dest_url,
                        ..
                    } => {
                        inside.roles |= Roles::LINK;
                        // The parser gives `<a@b.c>` as the bare address.
                        let address = match link_type {
                            LinkType::Email => format!("mailto:{dest_url}"),
                            _ => dest_url.to_string(),
                        };
                        inside.link = Some(Arc::from(address));
                    }
                    _ => {}
                }
                open.push(inside);
            }
            Event::End(_) => {
                open.pop();
            }
            Event::Text(text) => pieces.push(piece(source, &text, range, &marks)),
            Event::Code(text) => {
                // The range includes the backticks, the same number on
                // both sides.
                let ticks = source[range.clone()]
                    .bytes()
                    .take_while(|byte| *byte == b'`')
                    .count();
                let inside = range.start + ticks..range.end - ticks;
                let code = Marks {
                    roles: marks.roles | Roles::CODE,
                    ..marks
                };
                pieces.push(piece(source, &text, inside, &code));
            }
            // A line break in the source is a space on the page.
            Event::SoftBreak => pieces.push(Piece {
                verbatim: false,
                ..piece(source, " ", range, &marks)
            }),
            // One that the source forces, with two spaces or a `\` at
            // the end of the line, is a space that ends the row.
            Event::HardBreak => pieces.push(Piece {
                verbatim: false,
                roles: marks.roles | Roles::BREAK,
                ..piece(source, " ", range, &marks)
            }),
            _ => pieces.push(as_source(source, range, marks)),
        }
    }
    pieces
}

/// A piece that is its own source, for what a line has that the page
/// does not show another way.
fn as_source(source: &str, range: Range<usize>, marks: Marks) -> Piece {
    let marks = Marks {
        roles: marks.roles | Roles::SOURCE,
        ..marks
    };
    piece(source, &source[range.clone()], range, &marks)
}

/// What the spans around a piece of text give it.
#[derive(Debug, Clone)]
struct Marks {
    roles: Roles,
    /// The address of the link the text is in.
    link: Option<Arc<str>>,
}

/// The pieces of a block that has text, or one empty piece at `at` if it
/// shows nothing: `[](https://x)` alone. The unit has a place in the
/// source either way, which the order of the units on the page needs.
fn shown_at(source: &str, pieces: Vec<Piece>, at: usize) -> Vec<Piece> {
    match pieces.is_empty() {
        true => vec![verbatim(source, at..at)],
        false => pieces,
    }
}

/// A piece that is these bytes of the source as they are, with no roles.
fn verbatim(source: &str, range: Range<usize>) -> Piece {
    Piece {
        text: source[range.clone()].to_string(),
        roles: Roles::empty(),
        link: None,
        source: range,
        verbatim: true,
    }
}

/// A piece with this text and these marks, made from these bytes of the
/// source. It is verbatim when the text and the bytes are the same.
fn piece(source: &str, text: &str, range: Range<usize>, marks: &Marks) -> Piece {
    Piece {
        text: text.to_string(),
        roles: marks.roles,
        link: marks.link.clone(),
        verbatim: source[range.clone()] == *text,
        source: range,
    }
}

/// Reads events up to and including the end of the block or span whose
/// start was just read.
fn skip<'a>(events: &mut impl Iterator<Item = (Event<'a>, Range<usize>)>) {
    let mut depth = 1;
    for (event, _) in events {
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each unit in short: `T` and its pieces for text, `L` for a line. A
    /// piece is its text and where it starts in the source; a piece that is
    /// not verbatim has `~` before the text.
    fn built(source: &str) -> Vec<String> {
        shown(&build(source).units)
    }

    fn shown(units: &[Unit]) -> Vec<String> {
        let show = |piece: &Piece| {
            let mark = if piece.verbatim { "" } else { "~" };
            format!("{mark}{:?}@{}", piece.text, piece.source.start)
        };
        units
            .iter()
            .map(|unit| match &unit.content {
                Content::Text(pieces) => {
                    let pieces: Vec<String> = pieces.iter().map(show).collect();
                    format!("T {}", pieces.join(" "))
                }
                Content::Line(piece) => format!("L {}", show(piece)),
                Content::Rule(start) => format!("R @{start}"),
                Content::Record(record) => {
                    let cells: Vec<String> = record
                        .cells
                        .iter()
                        .map(|cell| cell.iter().map(show).collect::<Vec<_>>().join(" "))
                        .collect();
                    format!("| {} |@{}", cells.join(" | "), record.start)
                }
                Content::End(start) => format!("E @{start}"),
            })
            .collect()
    }

    /// The pieces of the first unit, which is text.
    fn first_text(page: &Page) -> &[Piece] {
        match &page.units[0].content {
            Content::Text(pieces) => pieces,
            _ => panic!("the first block is text"),
        }
    }

    #[test]
    fn every_block_but_the_first_has_a_gap_above_it() {
        // A heading, a paragraph, an HTML block of two lines, a paragraph.
        let page = build("# a\n\nb\n\n<p>\nc\n\ne\n");
        let gaps: Vec<bool> = page.units.iter().map(|unit| unit.gap.is_some()).collect();
        // The second line of the HTML is the same block as the first.
        assert_eq!(gaps, [false, true, true, false, true]);
    }

    /// Each unit as its levels and its gap. A level is `>` for a quote,
    /// `*` for an item with its marker, `.` for an item without. The gap
    /// is `-` for none, or the number of levels it is inside of.
    fn nesting(source: &str) -> Vec<String> {
        build(source)
            .units
            .iter()
            .map(|unit| {
                let levels: String = unit
                    .levels
                    .iter()
                    .map(|level| match level {
                        Level::Quote => '>',
                        Level::Item {
                            marker: Some(_), ..
                        } => '*',
                        Level::Item { marker: None, .. } => '.',
                    })
                    .collect();
                let gap = unit.gap.map_or("-".to_owned(), |gap| gap.to_string());
                let text = match &unit.content {
                    Content::Text(pieces) => pieces.iter().map(|piece| &*piece.text).collect(),
                    Content::Line(piece) => piece.text.clone(),
                    Content::Rule(_) => "---".to_owned(),
                    Content::Record(record) => format!("record {}", record.index),
                    Content::End(_) => "end".to_owned(),
                };
                format!("{levels} {gap} {text}")
            })
            .collect()
    }

    #[test]
    fn the_items_of_a_tight_list_follow_each_other() {
        // The list is set apart from the paragraphs around it. Nothing in
        // it is set apart, a nested list included.
        assert_eq!(
            nesting("p\n\n- a\n- b\n  - c\n  - d\n- e\n\nq\n"),
            [
                " - p", "* 0 a", "* - b", ".* - c", ".* - d", "* - e", " 0 q"
            ]
        );
    }

    #[test]
    fn the_blocks_of_a_loose_list_are_set_apart() {
        // Two items; the first has two paragraphs and a tight list. The
        // empty row above a block is inside the items that have a block
        // already.
        assert_eq!(
            nesting("- a\n\n  b\n\n  - c\n  - d\n\n- e\n"),
            ["* - a", ". 1 b", ".* 1 c", ".* - d", "* 0 e"]
        );
    }

    #[test]
    fn an_item_that_starts_with_a_list_has_both_markers_on_one_row() {
        assert_eq!(
            nesting("- - a\n  - b\n- c\n"),
            ["** - a", ".* - b", "* - c"]
        );
    }

    #[test]
    fn an_item_with_nothing_in_it_still_has_its_marker() {
        assert_eq!(nesting("- a\n-\n- c\n"), ["* - a", "* - ", "* - c"]);
    }

    /// The item levels of each unit: the marker and the indent.
    fn items(source: &str) -> Vec<Vec<(Option<Marker>, usize)>> {
        build(source)
            .units
            .iter()
            .map(|unit| {
                unit.levels
                    .iter()
                    .filter_map(|level| match *level {
                        Level::Item { marker, indent } => Some((marker, indent)),
                        Level::Quote => None,
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_numbered_list_counts_from_its_first_number() {
        // The numbers written after the first do not matter.
        assert_eq!(
            items("3. a\n1. b\n1. c\n"),
            [
                [(Some(Marker::Number(3)), 3)],
                [(Some(Marker::Number(4)), 3)],
                [(Some(Marker::Number(5)), 3)],
            ]
        );
    }

    #[test]
    fn every_item_of_a_numbered_list_has_the_indent_of_its_widest_marker() {
        // `10.` needs four columns, so `9.` gets four too. So do the
        // second paragraph of an item and the list of bullets inside one;
        // the bullets keep their own indent of two.
        let bullet = Some(Marker::Bullet);
        assert_eq!(
            items("9. a\n\n   b\n\n   - c\n\n10. d\n"),
            [
                vec![(Some(Marker::Number(9)), 4)],
                vec![(None, 4)],
                vec![(None, 4), (bullet, 2)],
                vec![(Some(Marker::Number(10)), 4)],
            ]
        );
    }

    #[test]
    fn a_numbered_list_inside_bullets_keeps_the_indent_of_the_bullets() {
        let bullet = |marker| (marker, 2);
        assert_eq!(
            items("- a\n\n  9. b\n  10. c\n"),
            [
                vec![bullet(Some(Marker::Bullet))],
                vec![bullet(None), (Some(Marker::Number(9)), 4)],
                vec![bullet(None), (Some(Marker::Number(10)), 4)],
            ]
        );
    }

    #[test]
    fn a_task_has_a_box_in_place_of_its_marker() {
        // Tight, loose and numbered. The box is not part of the text.
        let open = Some(Marker::Task(false));
        let done = Some(Marker::Task(true));
        assert_eq!(items("- [ ] a\n- [x] b\n"), [[(open, 4)], [(done, 4)]]);
        assert_eq!(items("- [x] a\n\n- [ ] b\n"), [[(done, 4)], [(open, 4)]]);
        assert_eq!(items("1. [x] a\n"), [[(done, 4)]]);
        assert_eq!(nesting("- [ ] a\n- [x] b\n"), ["* - a", "* - b"]);
    }

    #[test]
    fn a_task_among_bullets_widens_the_indent_of_the_whole_list() {
        assert_eq!(
            items("- a\n- [ ] b\n- c\n"),
            [
                [(Some(Marker::Bullet), 4)],
                [(Some(Marker::Task(false)), 4)],
                [(Some(Marker::Bullet), 4)],
            ]
        );
    }

    #[test]
    fn a_list_in_a_quote_has_the_bar_before_its_marker() {
        assert_eq!(
            nesting("> p\n>\n> - a\n>   b\n> - c\n"),
            ["> - p", ">* 1 a b", ">* - c"]
        );
    }

    #[test]
    fn a_block_in_a_quote_has_the_quote_among_its_levels() {
        // A paragraph, a quote of two paragraphs with a quote of one
        // inside it, and a paragraph after.
        let page = build("a\n\n> b\n>\n> c\n>\n> > d\n\ne\n");
        let units: Vec<(usize, Option<usize>)> = page
            .units
            .iter()
            .map(|unit| (unit.levels.len(), unit.gap))
            .collect();
        assert_eq!(
            units,
            [
                (0, None),
                // The first block of the quote: the gap is outside it.
                (1, Some(0)),
                (1, Some(1)),
                // The first block of the inner quote: the gap is in the
                // outer one.
                (2, Some(1)),
                (0, Some(0)),
            ]
        );
    }

    #[test]
    fn a_block_of_html_is_its_lines_inside_what_it_is_written_in() {
        // The lines as written, without the `>` of the quote: the quote
        // is their level.
        assert_eq!(built("> <p>\n> a\n"), [r#"L "<p>"@2"#, r#"L "a"@8"#]);
        assert_eq!(nesting("> <p>\n> a\n"), ["> - <p>", "> - a"]);
        // They are not code: they have no role.
        let page = build("<div>\nx\n</div>\n");
        let plain = page.units.iter().all(|unit| match &unit.content {
            Content::Line(piece) => piece.roles.is_empty(),
            _ => false,
        });
        assert!(plain);
    }

    /// The units of a block that the builder puts on the page as its
    /// source. No block the parser gives now is shown that way, so the
    /// builder is asked for it here, with the bytes of the block.
    fn as_source(source: &str, block: Range<usize>) -> Vec<Unit> {
        let mut builder = Builder {
            source,
            units: Vec::new(),
            open: Vec::new(),
        };
        builder.source_lines(block);
        builder.units
    }

    #[test]
    fn a_block_shown_as_source_is_its_whole_lines_with_no_levels() {
        // The block is the two lines after the paragraph, from the `<` on.
        let source = "text\n\n  <x>\n  y\n\n";
        let units = as_source(source, 8..15);
        // The first line is taken from its start, indentation and all,
        // and the empty line after the block is left out.
        assert_eq!(shown(&units), [r#"L "  <x>"@6"#, r#"L "  y"@12"#]);
        assert!(units.iter().all(|unit| unit.levels.is_empty()));
    }

    #[test]
    fn text_inside_markers_gets_their_roles() {
        // The line break is inside the strong span and is strong too.
        let page = build("a *b **c\nd** e* ~~f~~\n");
        let pieces = first_text(&page);
        let roles: Vec<(&str, Roles)> = pieces
            .iter()
            .map(|piece| (piece.text.as_str(), piece.roles))
            .collect();
        let both = Roles::EMPHASIS | Roles::STRONG;
        assert_eq!(
            roles,
            [
                ("a ", Roles::empty()),
                ("b ", Roles::EMPHASIS),
                ("c", both),
                (" ", both),
                ("d", both),
                (" e", Roles::EMPHASIS),
                (" ", Roles::empty()),
                ("f", Roles::STRUCK),
            ]
        );
    }

    #[test]
    fn the_text_of_a_link_has_its_address() {
        // An inline link with emphasis inside, a link by reference, and a
        // bare address.
        let page = build("a [b *c*](http://x) [d][r] <http://y>\n\n[r]: http://z\n");
        let pieces = first_text(&page);
        let links: Vec<(&str, Option<&str>, bool)> = pieces
            .iter()
            .map(|piece| {
                let link = piece.roles.contains(Roles::LINK);
                (piece.text.as_str(), piece.link.as_deref(), link)
            })
            .collect();
        assert_eq!(
            links,
            [
                ("a ", None, false),
                ("b ", Some("http://x"), true),
                ("c", Some("http://x"), true),
                (" ", None, false),
                ("d", Some("http://z"), true),
                (" ", None, false),
                ("http://y", Some("http://y"), true),
            ]
        );
    }

    #[test]
    fn paragraphs_are_text_units_in_order() {
        assert_eq!(
            built("one two\n\nthree\n"),
            [r#"T "one two"@0"#, r#"T "three"@9"#]
        );
    }

    #[test]
    fn a_block_that_shows_nothing_still_has_its_place_in_the_source() {
        // A paragraph and an item of nothing but an empty link: each is a
        // unit with one empty piece where its block starts, and the units
        // stay in the order of the source.
        let page = build("a\n\n[](http://x)\n\n- [](http://y)\n- b\n");
        let starts: Vec<usize> = page.units.iter().map(Unit::start).collect();
        assert_eq!(starts, [0, 3, 19, 34]);
        assert!(starts.is_sorted());
    }

    #[test]
    fn an_address_of_mail_in_angle_brackets_is_a_link_to_mail() {
        let page = build("write to <a@b.c>\n");
        let links: Vec<Option<&str>> = first_text(&page)
            .iter()
            .map(|piece| piece.link.as_deref())
            .collect();
        assert_eq!(links, [None, Some("mailto:a@b.c")]);
    }

    #[test]
    fn a_line_break_inside_a_paragraph_is_a_space() {
        assert_eq!(built("one\ntwo\n"), [r#"T "one"@0 ~" "@3 "two"@4"#]);
    }

    #[test]
    fn a_forced_line_break_is_a_space_with_the_role_of_a_break() {
        // Forced with two spaces at the end of the line, and with `\`.
        for source in ["one  \ntwo\n", "one\\\ntwo\n"] {
            let page = build(source);
            let roles: Vec<(&str, Roles)> = first_text(&page)
                .iter()
                .map(|piece| (piece.text.as_str(), piece.roles))
                .collect();
            assert_eq!(
                roles,
                [
                    ("one", Roles::empty()),
                    (" ", Roles::BREAK),
                    ("two", Roles::empty()),
                ],
                "{source:?}"
            );
        }
        // A break that is not forced has no role.
        let page = build("one\ntwo\n");
        assert!(first_text(&page).iter().all(|piece| piece.roles.is_empty()));
    }

    #[test]
    fn an_entity_is_a_piece_that_is_not_verbatim() {
        assert_eq!(built("a &amp; b\n"), [r#"T "a "@0 ~"&"@2 " b"@7"#]);
    }

    #[test]
    fn markers_of_emphasis_code_and_links_are_left_out() {
        assert_eq!(
            built("a *b* `c` [d](http://e) f\n"),
            [r#"T "a "@0 "b"@3 " "@5 "c"@7 " "@9 "d"@11 " f"@23"#]
        );
    }

    #[test]
    fn an_image_is_shown_as_its_source() {
        assert_eq!(built("a ![b](c.png)\n"), [r#"T "a "@0 "![b](c.png)"@2"#]);
    }

    #[test]
    fn the_units_of_a_page_are_in_the_order_of_the_source() {
        assert_eq!(
            // Two blocks of HTML, a paragraph between them, and a rule.
            built("<div>\n\ntext\n\n<p>\nx\n</p>\n\n---\n"),
            [
                r#"L "<div>"@0"#,
                r#"T "text"@7"#,
                r#"L "<p>"@13"#,
                r#"L "x"@17"#,
                r#"L "</p>"@19"#,
                r#"R @25"#,
            ]
        );
    }

    #[test]
    fn a_block_of_code_is_a_line_unit_for_each_of_its_lines() {
        // The fences are not shown. The empty line and the indentation
        // inside the code are kept.
        assert_eq!(
            built("```rust\nfn a() {\n\n    b\n}\n```\n"),
            [
                r#"L "fn a() {"@8"#,
                r#"L ""@17"#,
                r#"L "    b"@18"#,
                r#"L "}"@24"#,
            ]
        );
        // Written with an indent in place of fences.
        assert_eq!(
            built("    one\n      two\n"),
            [r#"L "one"@4"#, r#"L "  two"@12"#]
        );
        // No line break after the last line.
        assert_eq!(built("```\nlast"), [r#"L "last"@4"#]);
        // Line breaks of two bytes.
        assert_eq!(
            built("```\r\none\r\ntwo\r\n```\r\n"),
            [r#"L "one"@5"#, r#"L "two"@10"#]
        );
    }

    #[test]
    fn code_in_a_quote_or_a_list_has_their_levels_and_not_their_markers() {
        // The `>` and the indent of the item are not in the lines. The
        // gap is above the first line only.
        assert_eq!(
            nesting("> ```\n> one\n>\n>   two\n> ```\n"),
            ["> - one", "> - ", "> -   two"]
        );
        assert_eq!(
            nesting("- a\n\n  ```\n  one\n  two\n  ```\n"),
            ["* - a", ". 1 one", ". - two"]
        );
        // Code as the first block of an item: the marker is on its first
        // line.
        assert_eq!(
            nesting("- ```\n  one\n  two\n  ```\n"),
            ["* - one", ". - two"]
        );
    }

    #[test]
    fn a_table_is_a_record_unit_for_its_header_and_each_of_its_rows() {
        // The line of dashes under the header is not a record. The marks
        // inside a cell are read as in a paragraph.
        assert_eq!(
            built("| a | b |\n|---|---|\n| *c* | d |\n"),
            [r#"| "a"@2 | "b"@6 |@0"#, r#"| "c"@23 | "d"@28 |@20"#,]
        );
        // The gap is above the header only. In a quote every record has
        // the quote's level.
        assert_eq!(
            nesting("p\n\n> | a |\n> |---|\n> | b |\n"),
            [" - p", "> 0 record 0", "> - record 1"]
        );
    }

    #[test]
    fn the_records_of_a_table_share_what_is_known_of_its_columns() {
        let page = build("| a | b |\n|---|---|\n| one two | c |\n");
        let tables: Vec<_> = page
            .units
            .iter()
            .map(|unit| match &unit.content {
                Content::Record(record) => record.table.clone(),
                _ => panic!("every unit here is a record"),
            })
            .collect();
        assert!(Arc::ptr_eq(&tables[0], &tables[1]));
        let wholes: Vec<usize> = tables[0]
            .columns
            .iter()
            .map(|column| column.whole)
            .collect();
        assert_eq!(wholes, [7, 1]);
    }

    #[test]
    fn a_rule_is_a_unit_inside_what_it_is_written_in() {
        assert_eq!(
            nesting("a\n\n---\n\n> ***\n"),
            [" - a", " 0 ---", "> 0 ---"]
        );
    }

    #[test]
    fn a_heading_is_text_with_the_role_of_its_level() {
        // Both ways of writing a heading, and one with no text.
        let page = build("# One *two*\n\nThree\n-----\n\n###\n\n###### Six\n");
        let units: Vec<Vec<(&str, Roles)>> = page
            .units
            .iter()
            .map(|unit| match &unit.content {
                Content::Text(pieces) => pieces
                    .iter()
                    .map(|piece| (piece.text.as_str(), piece.roles))
                    .collect(),
                _ => panic!("every block here is a heading"),
            })
            .collect();
        assert_eq!(
            units,
            [
                vec![
                    ("One ", Roles::HEADING_1),
                    ("two", Roles::HEADING_1 | Roles::EMPHASIS),
                ],
                vec![("Three", Roles::HEADING_2)],
                vec![("Six", Roles::HEADING_6)],
            ]
        );
    }

    #[test]
    fn a_heading_has_a_name_a_link_finds_it_by() {
        let source = "# Hello, *World*!\n\ntext\n\n## Заголовок 2_a-b\n\n# Hello, World!\n\n#\n";
        let page = build(source);
        let anchors: Vec<(&str, &str)> = page
            .anchors
            .iter()
            .map(|(name, start)| (name.as_str(), &source[*start..*start + 2]))
            .collect();
        // Each with the first two bytes of its text: where it leads. The
        // heading with no text has no name.
        assert_eq!(
            anchors,
            [
                ("hello-world", "He"),
                ("заголовок-2_a-b", "З"),
                ("hello-world-1", "He"),
            ]
        );
    }

    fn names(source: &str) -> Vec<String> {
        let anchors = build(source).anchors;
        anchors.into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn a_name_made_for_a_repeat_is_not_given_twice() {
        // The third heading reads as the name the second was given.
        assert_eq!(names("# A\n\n# A\n\n# A-1\n\n# A\n"), ["a", "a-1", "a-1-1", "a-2"]);
    }

    #[test]
    fn an_image_or_a_tag_in_a_heading_is_not_in_its_name() {
        assert_eq!(
            names("# ![logo](logo.png) nj\n\n## Install <a name=\"install\"></a>\n\n## A `b_c` [d](http://e)\n"),
            ["-nj", "install-", "a-b_c-d"]
        );
    }

    #[test]
    fn the_name_keeps_what_letters_are_made_of_and_drops_the_rest() {
        assert_eq!(
            names(concat!(
                // Marks that combine with a letter stay with it.
                "# हिन्दी и\u{306}\n\n",
                // Digits stay; a number that is not a digit does not.
                "# 1 ½ ² Ⅳ\n\n",
                // Only the plain dash and the plain space are kept.
                "# a – b\u{a0}c\tд_e\n\n",
                "# 😄 What's *new*?\n\n",
                "# Σίσυφος ΑΣ\n",
            )),
            ["हिन्दी-и\u{306}", "1---ⅳ", "a--bcд_e", "-whats-new", "σίσυφος-ας"]
        );
    }
}

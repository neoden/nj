//! How a cell is drawn, as whoever draws it sees it. Three independent
//! channels: what the text is, which decides its colour; what state lies
//! under it; and the face its letters are drawn in. Kept apart so that a
//! keyword stays a keyword inside a selection and on the current line,
//! without a variant for every combination. The terminal layer that paints
//! these does not care what they mean.

use bitflags::bitflags;

/// What the text in a cell is: a part of the editor's own furniture, or a
/// kind of token in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ink {
    #[default]
    Text,
    Gutter,
    Rule,
    Status,
    Keyword,
    String,
    Comment,
    Type,
    Function,
    Constant,
    /// What the language provides by name: `self`, `len`, `None`.
    Builtin,
    /// The name of a loop to break out of: `'outer` in Rust.
    Label,
    /// A module where the grammar can tell it from a variable: `config` in
    /// Go's `config.Config`, a name in Python's `import`.
    Module,
    /// A line a diff adds, and one it takes away: the whole line, as
    /// `git diff` colours it, not the code in it.
    Added,
    Deleted,
    /// Code on the page of the preview that no language colours: code
    /// inside a line of prose, and the part of a block of code that is in
    /// no token. Not a token of any language itself.
    Code,
}

impl Ink {
    /// The ink for a token as a highlight query names it. The names are
    /// the queries' in `queries`, dotted from general to specific —
    /// `function.method`, `comment.documentation` — and the longest start
    /// of the name known here decides, counted in whole parts:
    /// `function.method` is a function, `function.builtin` a builtin. A
    /// name not known here is plain text, so a query is never wrong, only
    /// less colourful.
    pub fn named(name: &str) -> Self {
        let mut name = name;
        loop {
            if let Some(ink) = Self::known(name) {
                return ink;
            }
            match name.rsplit_once('.') {
                Some((general, _)) => name = general,
                None => return Ink::Text,
            }
        }
    }

    fn known(name: &str) -> Option<Self> {
        Some(match name {
            "variable.builtin" | "function.builtin" | "constant.builtin" => Ink::Builtin,
            // A function is coloured where it is defined, and a call to it
            // is as plain as any other use of a name.
            "function.call" | "function.method.call" | "function.macro.call" => Ink::Text,
            "label" => Ink::Label,
            "module" => Ink::Module,
            "diff.plus" => Ink::Added,
            "diff.minus" => Ink::Deleted,
            // Documentation reads as a comment, though Python writes it as
            // a string.
            "string.documentation" => Ink::Comment,
            // The structure of a document, as a keyword is of a program.
            "markup.heading" | "markup.list" | "markup.quote" => Ink::Keyword,
            "markup.raw" | "markup.link.url" => Ink::String,
            // A tag is a word of the markup itself: `div` in HTML and in a
            // CSS selector.
            "keyword" | "attribute" | "tag" => Ink::Keyword,
            "string" | "escape" => Ink::String,
            "comment" => Ink::Comment,
            "type" | "constructor" => Ink::Type,
            "function" => Ink::Function,
            "constant" | "number" | "boolean" => Ink::Constant,
            _ => return None,
        })
    }
}

/// What lies under the text: a state of whoever draws, not of the text. A
/// cell under several of them takes one, the topmost; the order is
/// `LineHighlight`'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mark {
    #[default]
    None,
    CurrentLine,
    Matched,
    Selected,
    Cursor,
    /// The letter a link of the preview's page is picked by.
    Hint,
}

bitflags! {
    /// How the letters in a cell are drawn, in any combination. The
    /// editor's text uses none; the page of the preview does.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct Face: u8 {
        const BOLD = 1;
        const ITALIC = 2;
        const STRIKE = 4;
        const UNDERLINE = 8;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CellStyle {
    pub ink: Ink,
    pub mark: Mark,
    pub face: Face,
}

impl CellStyle {
    /// Text of `ink` with nothing under it.
    pub const fn of(ink: Ink) -> Self {
        Self {
            ink,
            mark: Mark::None,
            face: Face::empty(),
        }
    }

    /// Ordinary text with `mark` under it.
    pub const fn marked(mark: Mark) -> Self {
        Self {
            ink: Ink::Text,
            mark,
            face: Face::empty(),
        }
    }

    /// Ordinary text drawn in `face`.
    pub const fn faced(face: Face) -> Self {
        Self {
            ink: Ink::Text,
            mark: Mark::None,
            face,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_known_by_the_longest_start_of_its_name() {
        assert_eq!(Ink::named("keyword"), Ink::Keyword);
        assert_eq!(Ink::named("function.method"), Ink::Function);
        assert_eq!(Ink::named("comment.documentation"), Ink::Comment);
        assert_eq!(Ink::named("punctuation.bracket"), Ink::Text);
        assert_eq!(Ink::named("variable"), Ink::Text);
        // The whole name is known, so it wins over its general part.
        assert_eq!(Ink::named("function.builtin"), Ink::Builtin);
        assert_eq!(Ink::named("variable.builtin"), Ink::Builtin);
        // Not known whole, so the part before the last dot decides.
        assert_eq!(Ink::named("function.builtin.extra"), Ink::Builtin);
        assert_eq!(Ink::named("type.builtin"), Ink::Type);
        assert_eq!(Ink::named("type.lifetime"), Ink::Type);
        // A call is plain, where a definition is a function's.
        assert_eq!(Ink::named("function.call"), Ink::Text);
        assert_eq!(Ink::named("function.method.call"), Ink::Text);
        assert_eq!(Ink::named("function.macro.call"), Ink::Text);
        assert_eq!(Ink::named("function.macro"), Ink::Function);
        assert_eq!(Ink::named("label"), Ink::Label);
        assert_eq!(Ink::named("module"), Ink::Module);
        assert_eq!(Ink::named("tag"), Ink::Keyword);
        assert_eq!(Ink::named("diff.plus"), Ink::Added);
        assert_eq!(Ink::named("diff.minus"), Ink::Deleted);
        // A diff's other parts are not lines it changes.
        assert_eq!(Ink::named("diff"), Ink::Text);
        assert_eq!(Ink::named("string.documentation"), Ink::Comment);
        assert_eq!(Ink::named("string.special.key"), Ink::String);
        assert_eq!(Ink::named("markup.heading.marker"), Ink::Keyword);
        assert_eq!(Ink::named("markup.raw.block"), Ink::String);
        assert_eq!(Ink::named("markup.link.label"), Ink::Text);
        // Parts are whole: a name is never cut inside a part.
        assert_eq!(Ink::named("functional"), Ink::Text);
    }
}

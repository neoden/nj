//! The preview: a document shown as a page instead of its source.
//!
//! `page` is what a builder makes from the text of a buffer. `markdown` is
//! the builder for markdown. `layout` turns one unit of a page into rows of
//! a given width; for a record of a table it calls `table`. `look` says how
//! each role of the text is shown. `reader` holds a page and draws it.

pub mod layout;
pub mod look;
pub mod markdown;
pub mod page;
pub mod reader;
pub mod table;

use crate::buffer::language::Language;
use page::Page;

/// The function that builds a page from text in this language. `None` for a
/// language that has no preview.
pub fn builder(language: &Language) -> Option<fn(&str) -> Page> {
    match language.name {
        "Markdown" => Some(markdown::build),
        _ => None,
    }
}

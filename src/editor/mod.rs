//! Text editing: the cursors in a buffer, what an edit does to the text,
//! searching, and the editor's own conversations. Reached through `execute`
//! and `notify`.

pub mod clipboard;
mod command;
mod dialogue;
mod draw;
mod edit;
mod lines;
pub mod occurrences;
mod search;
pub mod select;
pub mod state;

pub use command::{Answer, Command, Context, Event, Reply, Status};
pub use state::Editor;

/// What a command has to say once it is carried out, inside the editor:
/// the methods that carry commands out return it, and `Reply` hands it on.
/// The editor keeps nothing of it: a message is for the application to
/// show.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
enum Outcome {
    Done,
    /// A line for the status bar.
    Say(String),
}

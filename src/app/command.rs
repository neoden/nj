//! Everything the application can be asked to do, as values. The keymap
//! produces them, the palette lists them, a socket's keys become them; the
//! application executes them and nothing else reaches it.
//!
//! There are four lists, one for each component that takes commands: the
//! editor's own, which is carried here as it is; the open panel's; the
//! preview's; and the application's. `Command` is one of any of them. A key bound to a
//! command is bound in a context of that command's component: see
//! `keymap`. Nothing here borrows: a command is plain data that can be
//! stored, sent and later parsed from a configuration file.

use std::path::PathBuf;

use super::dialogue::After;
use crate::editor::Command as EditorCommand;
use crate::editor::select::ClickKind;
use crate::preview::reader::Scroll;
use crate::text::movement::{Direction, Motion};

/// A command of one of the four components.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Handed on as it is: the application does not look inside.
    Editor(EditorCommand),
    Panel(PanelCommand),
    Reader(ReaderCommand),
    Program(ProgramCommand),
}

impl From<ReaderCommand> for Command {
    fn from(command: ReaderCommand) -> Self {
        Command::Reader(command)
    }
}

impl From<EditorCommand> for Command {
    fn from(command: EditorCommand) -> Self {
        Command::Editor(command)
    }
}

impl From<PanelCommand> for Command {
    fn from(command: PanelCommand) -> Self {
        Command::Panel(command)
    }
}

impl From<ProgramCommand> for Command {
    fn from(command: ProgramCommand) -> Self {
        Command::Program(command)
    }
}

/// What the application itself does, whatever else is going on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramCommand {
    File(File),
    /// Asks for the path of a file to open.
    OpenFile,
    /// Asks for a name to save under; carries what the save is for.
    SaveAs(After),
    /// Opens the command palette: every command that can be asked for by
    /// name.
    Palette,
    /// Opens the list of languages to pick the buffer's from.
    PickLanguage,
    /// Shows the buffer as a page in place of its text, or takes the page
    /// away if it is shown.
    Preview,
    Quit,
    /// Leaves with a failure code and writes nothing, so that whatever is
    /// waiting on the editor — a commit, a pipeline — does not go on.
    Abort,

    /// The left button going down while the text is shown, in screen
    /// cells. In the text it is the editor's, and closes whatever panel
    /// was open.
    Click {
        row: usize,
        column: usize,
        kind: ClickKind,
    },
    /// The pointer moving with the button held, in screen cells.
    Drag {
        row: usize,
        column: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum File {
    Save,
    /// Under this name from now on. A pipeline buffer writes a copy instead.
    SaveAs(PathBuf),
    /// In place of the buffer in focus, which asks first if it has unsaved
    /// changes. A path with no file behind it opens empty, like `nj newfile`.
    Open(PathBuf),
    /// The text of the buffer in focus as its file holds it now, which asks
    /// first if there are unsaved changes.
    Reload,
    /// By name, since a language is a table entry rather than a value.
    SetLanguage(String),
}

/// What the panel that is open does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelCommand {
    /// `Enter` in fields: what they hold goes to whoever asked for them.
    /// `alternate` is `Shift+Enter`, the other way of two for the fields
    /// that have one.
    Submit {
        alternate: bool,
    },
    Close,
    /// Takes the highlighted item of a list.
    Pick,
    /// A single-key answer to a question.
    Answer(char),
    /// The keyboard to the next of several fields.
    NextField,
    /// What the keyboard does to the text of the field it is in.
    Input(TextInput),
    /// What the clipboard holds, typed into the field all at once.
    Paste,
    /// Moves the picker's highlight; positive is away from the query.
    MoveChoice(isize),
}

/// What the preview does while its page is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReaderCommand {
    /// Takes the page away. The text is shown again as it was.
    Close,
    /// The left button going down while the page is shown, in screen
    /// cells.
    Click {
        row: usize,
        column: usize,
    },
    Scroll(Scroll),
    /// Shows a letter beside every link on the screen. There are as many
    /// letters as the alphabet has: with more links than that, each time
    /// this shows the letters of the next lot of links. After the last
    /// lot it takes the letters away.
    NextLabels,
    /// Takes the letters away.
    HideLabels,
    /// A key pressed while the letters are shown: selects the link that
    /// has this letter. The letter is read off the physical key, so it
    /// works in any keyboard layout.
    PickLink(char),
    /// Opens the link that is selected.
    OpenLink,
    /// Lets the selected link go.
    ReleaseLink,
}

/// What the keyboard does to the text of a one-line field of a panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextInput {
    Move { motion: Motion, extend: bool },
    Insert(String),
    Delete(Motion),
    SelectAll,
}

/// What the palette can list: every command worth asking for by name.
/// Movement is not — nobody opens a palette to go left — and neither is
/// anything that only makes sense inside a panel. The palette shows the
/// ones whose component is active when it opens.
pub fn palette() -> Vec<(&'static str, Command)> {
    use Direction::{Backward, Forward};
    use EditorCommand as Edit;
    use ProgramCommand as Program;

    fn entry(name: &'static str, command: impl Into<Command>) -> (&'static str, Command) {
        (name, command.into())
    }

    vec![
        entry("Open file", Program::OpenFile),
        entry("Save", Program::File(File::Save)),
        entry("Save as", Program::SaveAs(After::Stay)),
        entry("Reload from disk", Program::File(File::Reload)),
        entry("Quit", Program::Quit),
        entry("Abort", Program::Abort),
        entry("Undo", Edit::Undo),
        entry("Redo", Edit::Redo),
        entry("Cut", Edit::Cut),
        entry("Copy", Edit::Copy),
        entry("Paste", Edit::Paste),
        entry("Indent", Edit::Indent),
        entry("Outdent", Edit::Outdent),
        entry("Toggle comment", Edit::ToggleComment),
        entry("Find", Edit::Find),
        entry("Replace", Edit::Replace),
        entry("Find next", Edit::FindNext(Forward)),
        entry("Find previous", Edit::FindNext(Backward)),
        entry("Go to line", Edit::GoToLine),
        entry("Select all", Edit::SelectAll),
        entry("Select line", Edit::SelectLine),
        entry("Select next occurrence", Edit::NextOccurrence),
        entry("Select all occurrences", Edit::AllOccurrences),
        entry("Add cursor above", Edit::AddCursor(Backward)),
        entry("Add cursor below", Edit::AddCursor(Forward)),
        entry("Toggle soft wrap", Edit::ToggleWrap),
        entry("Set language", Program::PickLanguage),
        entry("Toggle preview", Program::Preview),
    ]
}

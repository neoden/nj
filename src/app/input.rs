//! What the application takes from the outside: keystrokes, the mouse,
//! pasted text — in its own terms, so that where they come from is the
//! terminal's business alone. Turning any of it into a command is decided
//! here, with the application's state at hand.

use super::command::{Command, ProgramCommand, ReaderCommand};
use super::key::{Keystroke, Mods};
use super::{App, keymap};
use crate::editor::Command as EditorCommand;
use crate::editor::select::ClickKind;
use crate::preview::reader::Scroll;

const MOUSE_SCROLL_LINES: isize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Key(Keystroke),
    Mouse(Mouse),
    /// Bracketed paste: the whole text at once instead of a replay of
    /// keystrokes.
    Paste(String),
    /// The terminal changed size. Nothing for the application to do, but
    /// the loop has to wake up and draw a frame that fits.
    Resized,
}

/// The mouse speaks in screen cells; the application knows whose area they
/// fall in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mouse {
    pub kind: MouseKind,
    pub mods: Mods,
    pub row: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    ScrollUp,
    ScrollDown,
    /// The left button going down.
    Press,
    /// The pointer moving with the left button held.
    Drag,
}

impl Input {
    /// The command this means right now, if it means one.
    pub fn into_command(self, app: &App) -> Option<Command> {
        match self {
            Input::Key(stroke) => keymap::resolve(stroke, app),
            Input::Mouse(mouse) => mouse.command(app),
            Input::Paste(text) => keymap::typed(text, app),
            Input::Resized => None,
        }
    }
}

impl Mouse {
    /// What the mouse means depends on what is shown: the text, or the
    /// page of the preview in its place.
    fn command(self, app: &App) -> Option<Command> {
        match app.reader() {
            Some(_) => self.on_page(),
            None => Some(self.on_text()),
        }
    }

    /// The mouse while the page is shown. Nothing on the page is dragged.
    fn on_page(self) -> Option<Command> {
        let Mouse { row, column, .. } = self;
        let command = match self.kind {
            MouseKind::ScrollUp => ReaderCommand::Scroll(Scroll::Rows(-MOUSE_SCROLL_LINES)),
            MouseKind::ScrollDown => ReaderCommand::Scroll(Scroll::Rows(MOUSE_SCROLL_LINES)),
            MouseKind::Press => ReaderCommand::Click { row, column },
            MouseKind::Drag => return None,
        };
        Some(command.into())
    }

    /// The mouse while the text is shown.
    fn on_text(self) -> Command {
        let Mouse { row, column, .. } = self;
        match self.kind {
            MouseKind::ScrollUp => EditorCommand::Scroll(-MOUSE_SCROLL_LINES).into(),
            MouseKind::ScrollDown => EditorCommand::Scroll(MOUSE_SCROLL_LINES).into(),
            // Shift and Alt together mean neither: a plain click.
            MouseKind::Press => ProgramCommand::Click {
                row,
                column,
                kind: match (
                    self.mods.contains(Mods::SHIFT),
                    self.mods.contains(Mods::ALT),
                ) {
                    (true, false) => ClickKind::Extend,
                    (false, true) => ClickKind::Add,
                    _ => ClickKind::Place,
                },
            }
            .into(),
            MouseKind::Drag => ProgramCommand::Drag { row, column }.into(),
        }
    }
}

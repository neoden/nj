//! One table resolves every keystroke. A binding is a key, the context it
//! holds in, and the command it means.
//!
//! A context names a component that takes commands from the keyboard —
//! a panel, the editor, the preview, the application itself — sometimes in
//! a state of its own: the editor while a search is going on. At any moment
//! each context is active or it is not. A key means the command of the
//! first binding for it whose context is active, and the command goes to
//! the component that context names. So who gets a key is said in one
//! place, the context of its row, and the rows go from the topmost
//! component down: panels, the editor, the preview, the application.
//!
//! The editor and the preview are never active together: while the page
//! of the preview is shown, the editor's contexts are not active.
//!
//! A context takes the commands of its own component and no others: a
//! row that binds a key in a panel to a command of the editor's does not
//! compile.
//!
//! A panel is modal: while one is open, every key is its. The keys it has
//! no binding for mean nothing, and do not reach what lies under it.

use std::sync::LazyLock;

use super::App;
use super::command::{Command, File, PanelCommand, ProgramCommand, ReaderCommand, TextInput};
use super::dialogue::After;
use super::key::{Key, KeyCode, Keystroke, Mods};
use super::panel::Panel;
use super::panel::picker;
use crate::editor::{Command as Edit, Context as EditorContext};
use crate::preview::reader::{Reader, Scroll};
use crate::text::movement::{Direction, Motion};

/// What a binding is written with for its context: which component the
/// context is of, by the commands it takes, and when it is active.
trait Scope {
    /// The commands of the component.
    type Command: Into<Command>;

    fn context(self) -> Context;
}

/// A context of the open panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InPanel {
    /// A panel of any kind is open.
    Any,
    /// Fields to be filled in are open, whoever asked for them.
    Fields,
    Picker,
    /// The open panel has a one-line field that is typed into: fields, or
    /// the query of a picker.
    Field,
}

/// The context of the editor, whatever it is in the middle of.
#[derive(Debug, Clone, Copy)]
struct Text;

/// A context of the preview, whose page is shown in place of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InPreview {
    /// The page is shown, whatever else.
    Any,
    /// The letters of the links are shown.
    Labels,
    /// A link is selected.
    Link,
}

/// The context of the application itself, whatever else is going on.
#[derive(Debug, Clone, Copy)]
struct Program;

impl Scope for InPanel {
    type Command = PanelCommand;

    fn context(self) -> Context {
        Context::Panel(self)
    }
}

impl Scope for Text {
    type Command = Edit;

    fn context(self) -> Context {
        Context::Editor(EditorContext::empty())
    }
}

/// The editor, while it says it is in the middle of this. What it is the
/// keymap does not know: a binding names it, and the editor says when it
/// holds.
impl Scope for EditorContext {
    type Command = Edit;

    fn context(self) -> Context {
        Context::Editor(self)
    }
}

impl Scope for InPreview {
    type Command = ReaderCommand;

    fn context(self) -> Context {
        Context::Reader(self)
    }
}

impl Scope for Program {
    type Command = ProgramCommand;

    fn context(self) -> Context {
        Context::Program
    }
}

/// Where a binding applies, as the table keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Context {
    Panel(InPanel),
    /// The editor, in the middle of all of these; of none, always.
    Editor(EditorContext),
    Reader(InPreview),
    Program,
}

impl Context {
    /// Whether the component is there to take a key, and in the state the
    /// context names.
    fn active(self, app: &App) -> bool {
        match self {
            Context::Panel(InPanel::Any) => app.panel().is_some(),
            Context::Panel(InPanel::Fields) => matches!(app.panel(), Some(Panel::Fields(_))),
            Context::Panel(InPanel::Picker) => matches!(app.panel(), Some(Panel::Picker(_))),
            Context::Panel(InPanel::Field) => app.panel().is_some_and(Panel::has_field),
            // The editor takes no keys while the page is shown over it.
            Context::Editor(context) => {
                app.reader().is_none() && app.editor_context().contains(context)
            }
            Context::Reader(InPreview::Any) => app.reader().is_some(),
            Context::Reader(InPreview::Labels) => app.reader().is_some_and(Reader::labels),
            Context::Reader(InPreview::Link) => {
                app.reader().is_some_and(|reader| reader.link().is_some())
            }
            Context::Program => true,
        }
    }

    /// A modal component takes every key while it is active: what it has
    /// no binding for goes no further.
    fn modal(self) -> bool {
        matches!(self, Context::Panel(_))
    }

    /// Whether every state this context holds in is one `other` holds in
    /// too — in which case a binding in `self` listed before one in `other`
    /// for the same key leaves the latter unreachable.
    #[cfg(test)]
    fn covers(self, other: Context) -> bool {
        use InPanel::*;
        match (self, other) {
            (Context::Panel(Any), Context::Panel(_)) => true,
            (Context::Panel(Field), Context::Panel(Fields | Picker)) => true,
            // The editor in the middle of more is in the middle of less.
            (Context::Editor(less), Context::Editor(more)) => more.contains(less),
            (Context::Reader(InPreview::Any), Context::Reader(_)) => true,
            (Context::Program, other) => !other.modal(),
            _ => self == other,
        }
    }
}

#[derive(Debug)]
struct Binding {
    key: Key,
    context: Context,
    command: Command,
}

/// The key a command is reached by when no panel is open, for the palette
/// to show beside its name. The first binding is the one listed, so a
/// command bound twice shows its preferred key.
pub fn key_for(command: &Command) -> Option<Key> {
    let always = [Text.context(), Program.context()];
    KEYMAP
        .iter()
        .find(|binding| binding.command == *command && always.contains(&binding.context))
        .map(|binding| binding.key)
}

/// Whether a command can be carried out right now: the component it is of
/// is active. The palette lists the commands this holds for, so it offers
/// what a key could reach and nothing else.
pub fn available(command: &Command, app: &App) -> bool {
    let context = match command {
        Command::Editor(_) => Text.context(),
        Command::Panel(_) => InPanel::Any.context(),
        Command::Reader(_) => InPreview::Any.context(),
        Command::Program(_) => Program.context(),
    };
    context.active(app)
}

/// The command a keystroke means right now. A key nothing is bound to
/// types its text where text is taken, or answers an open question.
pub fn resolve(stroke: Keystroke, app: &App) -> Option<Command> {
    // The panel is the one modal component there is.
    let modal = InPanel::Any.context().active(app);
    let bound = KEYMAP
        .iter()
        .filter(|binding| binding.context.modal() || !modal)
        .find(|binding| binding.key == stroke.key && binding.context.active(app))
        .map(|binding| binding.command.clone());
    if bound.is_some() {
        return bound;
    }

    // Two places wait for a letter rather than text: a question in the
    // panel, and the page while the letters of its links are shown and no
    // panel is over it. The letter is read off the key rather than the
    // text, so that a shifted letter still counts and a layout the keymap
    // does not know still works. A letter held with Ctrl or Alt is none:
    // it means nothing there.
    let question = matches!(app.panel(), Some(Panel::Question(_)));
    let labels = !modal && InPreview::Labels.context().active(app);
    if question || labels {
        let combination = stroke.key.mods.intersects(Mods::CTRL.union(Mods::ALT));
        let KeyCode::Char(letter) = stroke.key.code else {
            return typed_letter(stroke, app);
        };
        if combination {
            return None;
        }
        return Some(match question {
            true => PanelCommand::Answer(letter).into(),
            false => ReaderCommand::PickLink(letter).into(),
        });
    }

    typed_letter(stroke, app)
}

/// The command that types what a keystroke types, if it types anything.
fn typed_letter(stroke: Keystroke, app: &App) -> Option<Command> {
    stroke
        .text
        .and_then(|character| typed(character.to_string(), app))
}

/// The command that types `text`: into the field of the open panel, or
/// into the editor when no panel is open. A panel without a field takes
/// no text, and being modal lets none through. The page of the preview
/// takes no text either.
pub fn typed(text: String, app: &App) -> Option<Command> {
    match app.panel() {
        Some(panel) if panel.has_field() => {
            Some(PanelCommand::Input(TextInput::Insert(text)).into())
        }
        Some(_) => None,
        None if app.reader().is_some() => None,
        None => Some(Edit::Type(text).into()),
    }
}

const NONE: Mods = Mods::empty();
const CTRL: Mods = Mods::CTRL;
const SHIFT: Mods = Mods::SHIFT;
const CTRL_SHIFT: Mods = Mods::CTRL.union(Mods::SHIFT);
const ALT: Mods = Mods::ALT;
const SHIFT_ALT: Mods = Mods::SHIFT.union(Mods::ALT);

/// One row of the table. The command has to be one of the component the
/// context is of.
fn bind<S: Scope>(code: KeyCode, mods: Mods, scope: S, command: S::Command) -> Binding {
    Binding {
        key: Key { code, mods },
        context: scope.context(),
        command: command.into(),
    }
}

/// The editor's command that moves the cursors by `motion`, dropping what
/// is selected.
fn moving(motion: Motion) -> Edit {
    Edit::Move {
        motion,
        extend: false,
    }
}

/// The editor's command that moves the cursors by `motion`, the selection
/// reaching after them.
fn extending(motion: Motion) -> Edit {
    Edit::Move {
        motion,
        extend: true,
    }
}

/// The panel's command that moves the caret of its field by `motion`, with
/// the selection dropped or reaching after it.
fn caret(motion: Motion, extend: bool) -> PanelCommand {
    PanelCommand::Input(TextInput::Move { motion, extend })
}

/// The two things the editor may be in the middle of that keys are bound
/// to here.
const SEARCHING: EditorContext = EditorContext::SEARCHING;
const MULTIPLE_CURSORS: EditorContext = EditorContext::MULTIPLE_CURSORS;

use Direction::{Backward, Forward};
use InPanel::{Any as AnyPanel, Field as InField, Fields as InFields, Picker as InPicker};
use InPreview::{Any as Preview, Labels as PreviewLabels, Link as PreviewLink};
use KeyCode::{
    Backspace, Char, Delete, Down, End, Enter, Esc, F, Home, Left, PageDown, PageUp, Right, Tab, Up,
};
use Motion::{Document, Grapheme, LineEdge, Page, Row, Word};

/// Built once, the first time a key is looked up.
static KEYMAP: LazyLock<Vec<Binding>> = LazyLock::new(|| {
    vec![
        // Panels. `Esc` always means "never mind".
        bind(Esc, NONE, AnyPanel, PanelCommand::Close),
        bind(
            Enter,
            NONE,
            InFields,
            PanelCommand::Submit { alternate: false },
        ),
        bind(
            Enter,
            SHIFT,
            InFields,
            PanelCommand::Submit { alternate: true },
        ),
        bind(Tab, NONE, InFields, PanelCommand::NextField),
        bind(Enter, NONE, InPicker, PanelCommand::Pick),
        // The list grows upwards from the query, so moving up the screen
        // means moving away from the best match.
        bind(Up, NONE, InPicker, PanelCommand::MoveChoice(1)),
        bind(Down, NONE, InPicker, PanelCommand::MoveChoice(-1)),
        bind(
            PageUp,
            NONE,
            InPicker,
            PanelCommand::MoveChoice(picker::VISIBLE as isize),
        ),
        bind(
            PageDown,
            NONE,
            InPicker,
            PanelCommand::MoveChoice(-(picker::VISIBLE as isize)),
        ),
        // A question is answered by a bare letter, which `resolve` handles;
        // no binding is needed.
        //
        // The one-line field of a panel. It has one line, so nothing here
        // goes up or down.
        bind(Char('v'), CTRL, InField, PanelCommand::Paste),
        bind(
            Char('a'),
            CTRL,
            InField,
            PanelCommand::Input(TextInput::SelectAll),
        ),
        bind(
            Backspace,
            CTRL,
            InField,
            PanelCommand::Input(TextInput::Delete(Word(Backward))),
        ),
        bind(
            Delete,
            CTRL,
            InField,
            PanelCommand::Input(TextInput::Delete(Word(Forward))),
        ),
        bind(
            Backspace,
            NONE,
            InField,
            PanelCommand::Input(TextInput::Delete(Grapheme(Backward))),
        ),
        bind(
            Delete,
            NONE,
            InField,
            PanelCommand::Input(TextInput::Delete(Grapheme(Forward))),
        ),
        bind(Left, CTRL, InField, caret(Word(Backward), false)),
        bind(Left, CTRL_SHIFT, InField, caret(Word(Backward), true)),
        bind(Right, CTRL, InField, caret(Word(Forward), false)),
        bind(Right, CTRL_SHIFT, InField, caret(Word(Forward), true)),
        bind(Left, NONE, InField, caret(Grapheme(Backward), false)),
        bind(Left, SHIFT, InField, caret(Grapheme(Backward), true)),
        bind(Right, NONE, InField, caret(Grapheme(Forward), false)),
        bind(Right, SHIFT, InField, caret(Grapheme(Forward), true)),
        bind(Home, CTRL, InField, caret(Document(Backward), false)),
        bind(Home, CTRL_SHIFT, InField, caret(Document(Backward), true)),
        bind(End, CTRL, InField, caret(Document(Forward), false)),
        bind(End, CTRL_SHIFT, InField, caret(Document(Forward), true)),
        bind(Home, NONE, InField, caret(LineEdge(Backward), false)),
        bind(Home, SHIFT, InField, caret(LineEdge(Backward), true)),
        bind(End, NONE, InField, caret(LineEdge(Forward), false)),
        bind(End, SHIFT, InField, caret(LineEdge(Forward), true)),
        // The editor. `Esc` gives up one thing at a time: the search, then
        // the extra cursors, then what is selected.
        bind(Esc, NONE, SEARCHING, Edit::EndSearch),
        bind(Esc, NONE, MULTIPLE_CURSORS, Edit::RemoveSecondary),
        bind(Esc, NONE, Text, Edit::CancelSelection),
        bind(Enter, NONE, Text, Edit::Newline),
        bind(Tab, SHIFT, Text, Edit::Outdent),
        bind(Tab, NONE, Text, Edit::Indent),
        bind(Char('z'), CTRL_SHIFT, Text, Edit::Redo),
        bind(Char('y'), CTRL, Text, Edit::Redo),
        bind(Char('z'), CTRL, Text, Edit::Undo),
        bind(Char('g'), CTRL, Text, Edit::GoToLine),
        bind(Char('f'), CTRL, Text, Edit::Find),
        bind(Char('h'), CTRL, Text, Edit::Replace),
        bind(Char('c'), CTRL, Text, Edit::Copy),
        bind(Char('x'), CTRL, Text, Edit::Cut),
        bind(Char('v'), CTRL, Text, Edit::Paste),
        bind(Char('d'), CTRL, Text, Edit::NextOccurrence),
        bind(Char('l'), CTRL, Text, Edit::SelectLine),
        bind(Char('/'), CTRL, Text, Edit::ToggleComment),
        // Shift+Alt, not Ctrl+Alt: a desktop keeps Ctrl+Alt+arrows for
        // itself, and they never reach the terminal.
        bind(Up, SHIFT_ALT, Text, Edit::AddCursor(Backward)),
        bind(Down, SHIFT_ALT, Text, Edit::AddCursor(Forward)),
        bind(Up, CTRL, Text, Edit::Scroll(-1)),
        bind(Down, CTRL, Text, Edit::Scroll(1)),
        bind(Char('z'), ALT, Text, Edit::ToggleWrap),
        bind(F(3), SHIFT, Text, Edit::FindNext(Backward)),
        bind(F(3), NONE, Text, Edit::FindNext(Forward)),
        bind(Char('l'), CTRL_SHIFT, Text, Edit::AllOccurrences),
        bind(Char('a'), CTRL, Text, Edit::SelectAll),
        bind(Backspace, CTRL, Text, Edit::Delete(Word(Backward))),
        bind(Delete, CTRL, Text, Edit::Delete(Word(Forward))),
        bind(Backspace, NONE, Text, Edit::Delete(Grapheme(Backward))),
        bind(Delete, NONE, Text, Edit::Delete(Grapheme(Forward))),
        bind(Left, CTRL, Text, moving(Word(Backward))),
        bind(Left, CTRL_SHIFT, Text, extending(Word(Backward))),
        bind(Right, CTRL, Text, moving(Word(Forward))),
        bind(Right, CTRL_SHIFT, Text, extending(Word(Forward))),
        bind(Left, NONE, Text, moving(Grapheme(Backward))),
        bind(Left, SHIFT, Text, extending(Grapheme(Backward))),
        bind(Right, NONE, Text, moving(Grapheme(Forward))),
        bind(Right, SHIFT, Text, extending(Grapheme(Forward))),
        bind(Up, NONE, Text, moving(Row(Backward))),
        bind(Up, SHIFT, Text, extending(Row(Backward))),
        bind(Down, NONE, Text, moving(Row(Forward))),
        bind(Down, SHIFT, Text, extending(Row(Forward))),
        bind(Home, CTRL, Text, moving(Document(Backward))),
        bind(Home, CTRL_SHIFT, Text, extending(Document(Backward))),
        bind(End, CTRL, Text, moving(Document(Forward))),
        bind(End, CTRL_SHIFT, Text, extending(Document(Forward))),
        bind(Home, NONE, Text, moving(LineEdge(Backward))),
        bind(Home, SHIFT, Text, extending(LineEdge(Backward))),
        bind(End, NONE, Text, moving(LineEdge(Forward))),
        bind(End, SHIFT, Text, extending(LineEdge(Forward))),
        bind(PageUp, NONE, Text, moving(Page(Backward))),
        bind(PageUp, SHIFT, Text, extending(Page(Backward))),
        bind(PageDown, NONE, Text, moving(Page(Forward))),
        bind(PageDown, SHIFT, Text, extending(Page(Forward))),
        // The preview. A key with no row here goes on to the application's
        // rows.
        bind(Up, NONE, Preview, ReaderCommand::Scroll(Scroll::Rows(-1))),
        bind(Down, NONE, Preview, ReaderCommand::Scroll(Scroll::Rows(1))),
        bind(
            PageUp,
            NONE,
            Preview,
            ReaderCommand::Scroll(Scroll::Screens(-1)),
        ),
        bind(
            PageDown,
            NONE,
            Preview,
            ReaderCommand::Scroll(Scroll::Screens(1)),
        ),
        bind(Home, NONE, Preview, ReaderCommand::Scroll(Scroll::Start)),
        bind(End, NONE, Preview, ReaderCommand::Scroll(Scroll::End)),
        // The same with Ctrl, as the edges of the document are reached in
        // the text.
        bind(Home, CTRL, Preview, ReaderCommand::Scroll(Scroll::Start)),
        bind(End, CTRL, Preview, ReaderCommand::Scroll(Scroll::End)),
        bind(Tab, NONE, Preview, ReaderCommand::NextLabels),
        // A letter with the labels shown picks a link; `resolve` handles
        // it, as it does the answer to a question.
        bind(Enter, NONE, PreviewLink, ReaderCommand::OpenLink),
        // `Esc` gives up one thing at a time: the letters, then the
        // selected link, then the page.
        bind(Esc, NONE, PreviewLabels, ReaderCommand::HideLabels),
        bind(Esc, NONE, PreviewLink, ReaderCommand::ReleaseLink),
        bind(Esc, NONE, Preview, ReaderCommand::Close),
        // The application.
        bind(Char('v'), ALT, Program, ProgramCommand::Preview),
        bind(Char('q'), CTRL, Program, ProgramCommand::Quit),
        bind(Char('q'), CTRL_SHIFT, Program, ProgramCommand::Abort),
        bind(Char('s'), CTRL, Program, ProgramCommand::File(File::Save)),
        bind(
            Char('s'),
            CTRL_SHIFT,
            Program,
            ProgramCommand::SaveAs(After::Stay),
        ),
        bind(Char('o'), CTRL, Program, ProgramCommand::OpenFile),
        bind(Char('p'), CTRL_SHIFT, Program, ProgramCommand::Palette),
    ]
});

#[cfg(test)]
mod tests {
    use super::*;

    /// First match wins, so a binding is dead if an earlier one for the same
    /// key holds wherever it does: the same context twice, or a wider one
    /// listed first. Cheap to check, and exactly the slip a new binding
    /// invites.
    #[test]
    fn no_binding_is_shadowed_by_an_earlier_one() {
        for (later, binding) in KEYMAP.iter().enumerate() {
            let shadow = KEYMAP[..later].iter().find(|earlier| {
                earlier.key == binding.key && earlier.context.covers(binding.context)
            });
            assert!(
                shadow.is_none(),
                "{:?} in {:?} is unreachable behind {:?}",
                binding.key,
                binding.context,
                shadow.unwrap()
            );
        }
    }

    #[test]
    fn contexts_cover_what_they_contain() {
        let text = Text.context();
        let searching = SEARCHING.context();
        let cursors = MULTIPLE_CURSORS.context();
        let panel = InPanel::Any.context();
        let field = InPanel::Field.context();
        let program = Program.context();

        assert!(text.covers(cursors));
        assert!(!cursors.covers(text));
        assert!(text.covers(searching));
        assert!(!searching.covers(cursors));
        assert!(panel.covers(field));
        assert!(field.covers(InPanel::Picker.context()));
        assert!(!field.covers(panel));
        assert!(!InPanel::Fields.context().covers(InPanel::Picker.context()));
        assert!(!text.covers(panel));
        assert!(program.covers(text));
        assert!(!program.covers(panel));
        assert!(!text.covers(program));
    }

    /// While a panel is open a key it has no binding for means nothing,
    /// though the editor and the application under it are as active as
    /// ever and have bindings for it.
    #[test]
    fn an_open_panel_lets_no_key_through() {
        let undo = Keystroke::new(Char('z'), CTRL);
        let quit = Keystroke::new(Char('q'), CTRL);
        let mut app = App::new(crate::buffer::Buffer::default());
        assert_eq!(resolve(undo, &app), Some(Edit::Undo.into()));
        assert_eq!(resolve(quit, &app), Some(ProgramCommand::Quit.into()));

        app.execute(ProgramCommand::Palette);
        assert_eq!(resolve(undo, &app), None);
        assert_eq!(resolve(quit, &app), None);
        // What the panel does bind is its own.
        let left = Keystroke::new(Left, NONE);
        assert_eq!(
            resolve(left, &app),
            Some(caret(Grapheme(Backward), false).into())
        );
    }

    /// The rows go from the topmost component down, so that reading the
    /// table top to bottom is reading who gets a key first.
    #[test]
    fn the_rows_go_from_the_panels_down_to_the_application() {
        let order = |context| match context {
            Context::Panel(_) => 0,
            Context::Editor(_) => 1,
            Context::Reader(_) => 2,
            Context::Program => 3,
        };
        let components: Vec<_> = KEYMAP
            .iter()
            .map(|binding| order(binding.context))
            .collect();
        assert!(components.is_sorted());
    }
}

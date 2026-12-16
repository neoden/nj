//! The application as a whole: the buffer and its editor, the panel, files,
//! the clipboard, keys, and the screen divided between them. Editing the
//! text is the editor's.

pub mod command;
mod dialogue;
mod file;
pub mod input;
pub mod job;
pub mod key;
pub mod keymap;
pub mod links;
mod panel;
mod status_bar;
mod ui_layout;

use std::sync::mpsc::{Receiver, Sender};

use crate::buffer::Buffer;
use crate::buffer::language::{self, Language};
use crate::canvas::Canvas;
use crate::canvas::grid::Grid;
use crate::editor::clipboard::{Clipboard, Desktop};
use crate::editor::select::ClickKind;
use crate::editor::{
    Answer, Command as EditorCommand, Context as EditorContext, Editor, Event, Reply, Status,
};
use crate::form::Request;
use crate::preview;
use crate::preview::reader::Reader;
use command::{Command, File, PanelCommand, ProgramCommand, ReaderCommand, TextInput};
use dialogue::{After, Dialogue};
use job::{JobId, Jobs, Message, Report};
use links::Opener;
use panel::{Asker, Panel};
use status_bar::StatusBar;
use ui_layout::UiLayout;

/// How the editor is leaving: the usual way, handing on what was saved, or
/// aborting — nothing written, and a failure code for whoever is waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Quit,
    Abort,
}

/// The application behind its boundary: commands go in through
/// `execute`, reports from its own workers through `receive`, and what comes
/// out is read-only. No `&mut` to anything inside leaves this type, and no
/// thread but the one holding it ever touches it.
pub struct App {
    /// The text, its history and where it came from.
    buffer: Buffer,
    /// The cursors in the buffer, how far it is scrolled, and the area of
    /// the screen it was given.
    editor: Editor,
    /// What the editor said it is in the middle of, when it last replied.
    /// Keys are bound to it; what it means is the editor's.
    editor_context: EditorContext,
    /// The editor's part of the status bar, as it last gave it.
    editor_status: Status,
    /// How the terminal was last divided; where the editor's area came
    /// from.
    ui_layout: UiLayout,
    /// Lent to the editor for every command; the desktop's clipboard
    /// stands behind it once one is connected.
    clipboard: Clipboard,
    panel: Option<Panel>,
    /// The preview. While it is there, its page is shown in place of the
    /// text, and the editor gets no keys.
    reader: Option<Reader>,
    /// What opens the links of the preview's page, once one is connected.
    opener: Option<Box<dyn Opener>>,
    /// The conversation of the application's own that is going on, if one
    /// is: the question in the panel is its.
    dialogue: Option<Dialogue>,
    /// Shown on the status bar until the next command.
    message: Option<String>,
    /// Set once the loop should stop; how says what the process ends with.
    exit: Option<Exit>,
    jobs: Jobs,
    /// The job keeping an eye on the buffer's file, to be cancelled when
    /// the buffer gets another file or gives way to another buffer.
    watcher: Option<JobId>,
    /// Where everything arrives: input forwarded from the terminal, and the
    /// reports of the jobs.
    inbox: Receiver<Message>,
}

impl App {
    pub fn new(buffer: Buffer) -> Self {
        let (jobs, inbox) = Jobs::new();
        let (editor, reply) = Editor::start(&buffer);
        let mut app = Self {
            editor,
            editor_context: EditorContext::empty(),
            editor_status: Status::default(),
            buffer,
            ui_layout: UiLayout::default(),
            clipboard: Clipboard::default(),
            panel: None,
            reader: None,
            opener: None,
            dialogue: None,
            message: None,
            exit: None,
            jobs,
            watcher: None,
            inbox,
        };
        app.watch();
        // The buffer comes unparsed. Later ones are opened by a command,
        // and `execute` starts their parse.
        app.parse();
        // The editor's reply is how the state it starts in is learned.
        app.take(reply);
        app
    }

    /// For whoever else has something to put in the inbox: the thread
    /// reading the terminal.
    pub fn sender(&self) -> Sender<Message> {
        self.jobs.sender()
    }

    /// Blocks until something arrives. `None` only if every sender is gone,
    /// which cannot happen while the jobs hold one.
    pub fn wait(&self) -> Option<Message> {
        self.inbox.recv().ok()
    }

    /// Whatever else has arrived already, without waiting.
    pub fn pending(&self) -> Option<Message> {
        self.inbox.try_recv().ok()
    }

    /// The application's own work coming back to it. Whether it is still
    /// wanted is decided here: the buffer it was about may be gone.
    pub fn receive(&mut self, report: Report) {
        match report {
            Report::FileChanged => {
                // The report may have been on its way when another file
                // took the buffer's place: the buffer compares the stamp
                // of its own file, so a report about another's is nothing.
                if self.buffer.notice_gone() {
                    self.message = Some("File deleted on disk".to_owned());
                } else if self.buffer.changed_on_disk() {
                    match self.panel {
                        // Whatever is open is being typed into, and is not
                        // taken away: saving will ask.
                        Some(_) => self.message = Some("File changed on disk".to_owned()),
                        None => self.ask(Dialogue::Changed { saving: None }),
                    }
                }
            }
            Report::Parsed(fresh) => {
                // A tree parsed for a buffer that has since given way to
                // another is not one this buffer waits for, and it leaves
                // it alone.
                self.buffer.take_syntax(fresh);
                // An edit made meanwhile has left the tree behind again:
                // the next parse starts now.
                self.parse();
            }
            Report::Said(message) => self.say(message),
            Report::Looked(job) => self.jobs.looked(job),
            Report::Ended(job) => self.jobs.ended(job),
        }
    }

    /// Handles every report the tasks in flight will send, and returns when
    /// they have all ended and every watcher has had a look. For tests,
    /// which want the syntax tree parsed and a file changed under the
    /// editor noticed before the next frame; the loop never needs it.
    /// Whatever else arrives meanwhile is dropped — a remote line with it,
    /// which closes that connection, since a client waits for each answer
    /// before it sends the next line and so has nothing in flight while
    /// this runs.
    pub fn finish_jobs(&mut self) {
        self.jobs.look_now();
        while self.jobs.any_pending() {
            match self.wait() {
                Some(Message::Report(report)) => self.receive(report),
                Some(Message::Input(_) | Message::Remote(_) | Message::Terminate) => {}
                None => return,
            }
        }
    }

    /// The buffer, for the launch: its name, and what it hands down a
    /// pipeline.
    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    fn buffer_mut(&mut self) -> &mut Buffer {
        &mut self.buffer
    }

    fn panel(&self) -> Option<&Panel> {
        self.panel.as_ref()
    }

    fn reader(&self) -> Option<&Reader> {
        self.reader.as_ref()
    }

    /// What the editor said it is in the middle of, when it last replied.
    fn editor_context(&self) -> EditorContext {
        self.editor_context
    }

    /// Draws the whole screen on the grid. The application divides it and
    /// hands each part to whoever draws there: the text to the editor, or
    /// to the preview when its page is shown; the rows above the status bar
    /// to the panel if one is open; the last row to the status bar.
    pub fn draw(&self, grid: &mut Grid) {
        let ui_layout = &self.ui_layout;
        let mut text = Canvas::new(grid, ui_layout.text);
        // The page is laid out once: the rows drawn here and the percent
        // on the status bar are of the same layout.
        let page = self
            .reader
            .as_ref()
            .map(|reader| reader.screen(ui_layout.text));
        match &page {
            Some(page) => page.draw(&self.buffer, &mut text),
            None => self.editor.draw(&self.buffer, &mut text),
        }
        // What the panel asked for is not what it got: its area is what the
        // screen had left over, which may be nothing at all.
        if let Some(panel) = &self.panel {
            panel.draw(&mut Canvas::new(grid, ui_layout.panel()));
        }
        self.status(page.map(|page| page.percent))
            .draw(&mut Canvas::new(grid, ui_layout.status()));
    }

    /// Set once the loop should stop, and how the process then ends.
    pub fn exit(&self) -> Option<Exit> {
        self.exit
    }

    /// Something the process wants the user to know, from outside any
    /// command: the terminal's shortcomings, say.
    pub fn say(&mut self, message: impl Into<String>) {
        self.message = Some(message.into());
    }

    /// Divides the screen, and tells the editor its share when that has
    /// become another: the terminal changed size, or a panel opened or
    /// closed. Called before every frame; an editor whose area is what it
    /// was is not told anything.
    pub fn resize(&mut self, term_width: usize, term_height: usize) {
        let panel = self.panel_height();
        let before = self.ui_layout.text;
        self.ui_layout = UiLayout::divide(term_width, term_height, panel);
        if self.ui_layout.text != before {
            self.notify(Event::Resized(self.ui_layout.text));
        }
    }

    /// The only way in. Routes to the method that does the work;
    /// what a command means is decided here and nowhere else.
    pub fn execute(&mut self, command: impl Into<Command>) {
        let command = command.into();
        // A message answers the last command; the next one supersedes it.
        // Scrolling answers nothing, and a wheel tick must not take the
        // message with it.
        let scrolling = matches!(
            command,
            Command::Editor(EditorCommand::Scroll(_)) | Command::Reader(ReaderCommand::Scroll(_))
        );
        if !scrolling {
            self.message = None;
        }

        // Each command to the component it is of.
        match command {
            Command::Editor(command) => self.edit(command),
            Command::Panel(command) => self.panel_command(command),
            Command::Reader(command) => self.reader_command(command),
            Command::Program(command) => self.program_command(command),
        }
        // The syntax tree is not caught up here: an edit left it with the
        // structure of the text before, the frame draws from it as it is,
        // and the parse that brings it up to the text is a job.
        self.parse();
    }

    /// A command of the open panel's. One for a kind of panel that is not
    /// the one open has nothing to act on.
    fn panel_command(&mut self, command: PanelCommand) {
        match command {
            PanelCommand::Submit { alternate } => self.submit_fields(alternate),
            PanelCommand::Close => self.close_panel(),
            PanelCommand::Pick => self.pick(),
            PanelCommand::Answer(answer) => self.answer(answer),
            PanelCommand::Input(input) => self.field_input(input),
            PanelCommand::Paste => self.paste_into_field(),
            PanelCommand::NextField => {
                if let Some(Panel::Fields(fields)) = &mut self.panel {
                    fields.focus_next();
                }
            }
            PanelCommand::MoveChoice(delta) => {
                if let Some(Panel::Picker(picker)) = &mut self.panel {
                    picker.move_selection(delta);
                }
            }
        }
    }

    /// A command of the preview's, while its page is shown: the reader's,
    /// given the area the page is shown in. Closing the preview, a click
    /// and opening a link need the application as well.
    fn reader_command(&mut self, command: ReaderCommand) {
        let area = self.ui_layout.text;
        let Some(reader) = &mut self.reader else {
            return;
        };
        match command {
            ReaderCommand::Close => self.reader = None,
            ReaderCommand::Click { row, column } => self.click_page(row, column),
            ReaderCommand::Scroll(scroll) => reader.scroll(scroll, area),
            ReaderCommand::NextLabels => {
                if !reader.next_labels(area) {
                    self.say("No links on the screen");
                }
            }
            ReaderCommand::HideLabels => reader.hide_labels(),
            // Read off the physical key: the letter `a` is under `ф` in
            // a Cyrillic layout.
            ReaderCommand::PickLink(letter) => {
                reader.pick(key::physical_key(key::lowercase(letter)), area);
            }
            ReaderCommand::ReleaseLink => reader.release(),
            ReaderCommand::OpenLink => {
                if let Some(address) = reader.link().map(str::to_owned) {
                    self.follow_link(&address);
                }
            }
        }
    }

    /// A command of the application's own.
    fn program_command(&mut self, command: ProgramCommand) {
        match command {
            ProgramCommand::Click { row, column, kind } => self.click(row, column, kind),
            ProgramCommand::Drag { row, column } => self.drag(row, column),
            ProgramCommand::Quit => self.request_quit(),
            ProgramCommand::Abort => self.request_abort(),

            ProgramCommand::File(File::Save) => self.save(After::Stay),
            ProgramCommand::File(File::SaveAs(path)) => self.save_as(path, After::Stay),
            ProgramCommand::File(File::Open(path)) => self.open(path),
            ProgramCommand::File(File::Reload) => self.request_reload(),
            ProgramCommand::File(File::SetLanguage(name)) => match language::named(&name) {
                Some(language) => self.set_language(language),
                None => self.message = Some(format!("No language called {name}")),
            },

            ProgramCommand::OpenFile => self.ask(Dialogue::Open),
            ProgramCommand::SaveAs(after) => self.ask_name(after),
            ProgramCommand::Palette => self.ask_palette(),
            ProgramCommand::PickLanguage => self.ask(Dialogue::Language),
            ProgramCommand::Preview => self.toggle_preview(),
        }
    }

    /// Shows the buffer as a page, or takes the page away. The page is
    /// built here from the text as it is now, and opens at the place the
    /// text is scrolled to. The editor is only read: it is not told, and
    /// nothing in it changes.
    fn toggle_preview(&mut self) {
        if self.reader.take().is_some() {
            return;
        }
        let language = self.buffer.language();
        let Some(build) = preview::builder(language) else {
            self.message = Some(format!("No preview for {}", language.name));
            return;
        };
        let top = self.editor.top_offset(&self.buffer);
        self.reader = Some(Reader::new(build, &self.buffer, top));
    }

    /// Starts the parse of the buffer's text on a worker, if the text was
    /// edited since the last parse and no parse of it is running. The tree
    /// comes back as a report.
    fn parse(&mut self) {
        let Some(work) = self.buffer.syntax_work() else {
            return;
        };
        self.jobs.spawn(move |worker| {
            worker.report(Report::Parsed(work.run()));
        });
    }

    /// Text input for the field of the open panel. There is nothing to do
    /// with it when no panel is open or the panel has no field.
    fn field_input(&mut self, input: TextInput) {
        let field = self.panel.as_mut().and_then(Panel::field_mut);
        if field.is_some_and(|field| field.take(&input)) {
            self.field_edited();
        }
    }

    /// An edited query sifts a picker's list as it is typed. The fields of
    /// the other forms drive nothing until `Enter`.
    fn field_edited(&mut self) {
        if let Some(Panel::Picker(picker)) = &mut self.panel {
            picker.refilter();
        }
    }

    /// A screen cell in the text area's own coordinates: down from its
    /// top, right from its left edge. A cell outside the text is nobody's.
    fn cell_in_text(&self, row: usize, column: usize) -> Option<(usize, usize)> {
        let area = self.ui_layout.text;
        let row = row.checked_sub(area.y)?;
        (row < area.height).then(|| (row, column.saturating_sub(area.x)))
    }

    fn click(&mut self, row: usize, column: usize, kind: ClickKind) {
        let Some((row, column)) = self.cell_in_text(row, column) else {
            return;
        };
        // A click in the text takes the keyboard back there, and whatever
        // panel was up — a field, a list, a question — gives way to it, as
        // it would to Esc. The click is then a click: it puts the cursor
        // where it landed, so that a drag from it has a cursor to start at.
        self.close_panel();
        self.edit(EditorCommand::Click { row, column, kind });
    }

    /// A click while the page of the preview is shown. On the page it
    /// closes whatever panel is open, as a click on the text does, and
    /// then it is the preview's: it selects the link it landed on. A click
    /// on the link that is selected already opens it.
    ///
    /// A click that closed a panel opens nothing, though it landed on the
    /// selected link: it was aimed at the panel going away, not at the
    /// link. It still selects, as a click that closes a panel over the
    /// text still puts the cursor.
    fn click_page(&mut self, row: usize, column: usize) {
        let Some((row, column)) = self.cell_in_text(row, column) else {
            return;
        };
        let closed_a_panel = self.panel.is_some();
        self.close_panel();
        let Some(reader) = &mut self.reader else {
            return;
        };
        let again = reader.click(row, column, self.ui_layout.text);
        if let Some(address) = again.filter(|_| !closed_a_panel) {
            self.follow_link(&address);
        }
    }

    /// A drag follows a click, which closed any panel there was. One still
    /// open means the button went down outside the text, and so the drag
    /// has no cursor to start at.
    fn drag(&mut self, row: usize, column: usize) {
        if self.panel.is_some() {
            return;
        }
        let Some((row, column)) = self.cell_in_text(row, column) else {
            return;
        };
        self.edit(EditorCommand::Drag { row, column });
    }

    /// `Enter` in fields: what they hold goes to whoever asked for them.
    /// For the editor's, whether the form then stays, goes or gives way to
    /// another is in the editor's reply. `Shift+Enter` submits only the
    /// fields that were said to take it.
    fn submit_fields(&mut self, alternate: bool) {
        let Some(Panel::Fields(fields)) = &self.panel else {
            return;
        };
        if alternate && !fields.alternate {
            return;
        }
        let values = fields.values();
        match fields.asker {
            Asker::Editor { .. } => {
                self.notify(Event::Answered(Answer::Fields { values, alternate }))
            }
            Asker::App => self.submit_own(values),
        }
    }

    /// Tells the editor of something that happened outside it, and takes
    /// what it says back.
    fn notify(&mut self, event: Event) {
        let reply = self.editor.notify(event, self.buffer.editing());
        self.take(reply);
    }

    /// What the editor says back after a command or an event: a line for
    /// the status bar, and the form it needs now. The panel is brought in
    /// line with the latter here and nowhere else, so the editor's word is
    /// the one record of whether a form of its is open.
    fn take(&mut self, reply: Reply) {
        if let Some(message) = reply.say {
            self.message = Some(message);
        }
        self.editor_context = reply.context;
        self.editor_status = reply.status;
        // The step of the editor's conversation that is on screen, if a
        // form of its is.
        let shown = match self.asker() {
            Some(Asker::Editor { step }) => Some(step),
            _ => None,
        };
        match reply.form {
            // The form on screen is the one needed: what is typed stays.
            Some(request) if shown == Some(request.step) => {}
            Some(Request { step, form }) => {
                self.drop_panel();
                self.panel = Some(Panel::of(Asker::Editor { step }, form));
            }
            None if shown.is_some() => self.panel = None,
            None => {}
        }
    }

    /// Whose form is in the panel, if one is.
    fn asker(&self) -> Option<Asker> {
        self.panel.as_ref().map(Panel::asker)
    }

    /// A key pressed at a question. The letters are answers, not text, so
    /// they are read off the physical key rather than the current keyboard
    /// layout; a key that answers nothing is nothing. The answer goes to
    /// whoever asked.
    fn answer(&mut self, key: char) {
        let Some(Panel::Question(question)) = &self.panel else {
            return;
        };
        let key = key::physical_key(key);
        if !question.takes(key) {
            return;
        }
        match question.asker {
            Asker::Editor { .. } => self.notify(Event::Answered(Answer::Key(key))),
            Asker::App => self.answer_own(key),
        }
    }

    /// Begins a conversation of the application's own: its question takes
    /// the panel. Whatever was there gives way, and the editor is told if
    /// it was a form of its.
    pub(super) fn ask(&mut self, dialogue: Dialogue) {
        self.close_panel();
        self.panel = Some(Panel::of(Asker::App, dialogue.form()));
        self.dialogue = Some(dialogue);
    }

    /// Opens the palette with the commands that can be carried out now.
    /// With the page of the preview shown, the editor's are not among
    /// them. The list is made before the palette opens: the palette is a
    /// panel, and with it open no component under it is active.
    fn ask_palette(&mut self) {
        let commands = command::palette()
            .into_iter()
            .filter(|(_, command)| keymap::available(command, self))
            .collect();
        self.ask(Dialogue::Palette(commands));
    }

    /// Asks for a name to save under, carrying what the save is for.
    pub(super) fn ask_name(&mut self, after: After) {
        let seed = self
            .buffer()
            .path()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        self.ask(Dialogue::Name { seed, after });
    }

    /// `Enter` in a list: the item under the highlight goes to whoever
    /// asked for the list. With nothing matching there is nothing to pick.
    fn pick(&mut self) {
        let Some(Panel::Picker(picker)) = &self.panel else {
            return;
        };
        let Some(chosen) = picker.selection() else {
            return;
        };
        let label = chosen.label.clone();
        match picker.asker {
            Asker::Editor { .. } => self.notify(Event::Answered(Answer::Picked(label))),
            Asker::App => self.picked_own(&label),
        }
    }

    fn panel_height(&self) -> usize {
        self.panel.as_ref().map_or(0, Panel::height)
    }

    /// The two halves of the status bar. The right one is the document,
    /// always in the same place. The left one is whatever is going on right
    /// now, so the eye only goes there when something is happening: a
    /// message, or else how much of a list being picked from is left and
    /// what the editor says it is doing. The editor's pieces are placed as
    /// they come; what they say is the editor's.
    ///
    /// While the page of the preview is shown, the editor's pieces are
    /// left out: the cursor is not on the screen. The left half says
    /// "Preview" in their place, and the right one ends with how far down
    /// the page is scrolled: `scrolled`, in percent, which is given when
    /// the page is what is shown.
    fn status(&self, scrolled: Option<usize>) -> StatusBar {
        let buffer = &self.buffer;
        let mut right = format!(
            "{}{} · {} · {} lines",
            buffer.name(),
            if buffer.is_modified() { "*" } else { "" },
            buffer.language().name,
            buffer.text().line_count(),
        );
        let mut doing = Vec::new();
        let picking = match &self.panel {
            Some(Panel::Picker(picker)) => Some(format!("{}/{}", picker.matched(), picker.total())),
            _ => None,
        };
        doing.extend(picking.as_deref());
        match scrolled {
            Some(percent) => {
                // While the letters of the links are shown, the bar says
                // that a letter is waited for. The letters may be off the
                // screen after scrolling, and the keys still pick by them.
                // Otherwise the address of the selected link, so that it
                // is seen before the link is opened.
                let reader = self.reader.as_ref();
                let link = reader.and_then(Reader::link);
                doing.push(match reader.is_some_and(Reader::labels) {
                    true => "Pick a link",
                    false => link.unwrap_or("Preview"),
                });
                right = format!("{right} · {percent}%");
            }
            None => {
                right = format!("{right} · {}", self.editor_status.position);
                doing.extend(self.editor_status.activity.iter().map(String::as_str));
            }
        }
        let left = match &self.message {
            Some(message) => message.clone(),
            None => doing.join(" · "),
        };
        StatusBar { left, right }
    }

    /// Closes the panel. A search going on is not the panel's, and stays.
    /// A form the editor needed is not taken away here: the editor is told
    /// it was closed, and its reply, saying it needs none, takes it away.
    fn close_panel(&mut self) {
        match self.asker() {
            Some(Asker::Editor { .. }) => self.notify(Event::Closed),
            _ => self.drop_panel(),
        }
    }

    /// Takes one of the application's own forms away, and with it the
    /// conversation it was part of. None of the application's
    /// conversations has anything to undo when it is broken off, so
    /// forgetting it is all there is to do.
    pub(super) fn drop_panel(&mut self) {
        self.dialogue = None;
        self.panel = None;
    }

    /// The preview is closed: its page was built for the language the
    /// buffer had.
    fn set_language(&mut self, language: &'static Language) {
        self.buffer_mut().set_language(language);
        self.reader = None;
    }

    /// Puts the desktop's clipboard behind the application's. Left out by
    /// default, so that tests never touch the real clipboard unless they
    /// hand in one of their own.
    pub fn with_desktop(mut self, desktop: impl Desktop + 'static) -> Self {
        self.clipboard.connect(desktop);
        self
    }

    /// Pastes into the field of the open panel, as text typed all at once.
    /// An empty clipboard is nothing to type, and must not replace what is
    /// selected in the field.
    fn paste_into_field(&mut self) {
        self.clipboard.refresh();
        if !self.clipboard.is_empty() {
            self.field_input(TextInput::Insert(self.clipboard.text()));
        }
    }

    /// Hands a command to the editor, with the buffer and the clipboard
    /// lent for it, and takes what the editor says back.
    fn edit(&mut self, command: EditorCommand) {
        let reply = self
            .editor
            .execute(command, self.buffer.editing(), &mut self.clipboard);
        self.take(reply);
    }
}

#[cfg(test)]
mod draw_tests;
#[cfg(test)]
mod tests;

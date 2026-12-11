//! The application's dealings with files: saving, saving as, opening another
//! file in place of this one, leaving — and the questions any of those may
//! raise on the way. What a save was for is carried through the question
//! and picked up again once the text has reached the disk.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;

use super::dialogue::{After, Answer, Blocked, Dialogue};
use super::job::Report;
use super::{App, Exit};
use crate::buffer::{Backing, Buffer, Stamp};
use crate::editor::{Editor, Event};

/// How often the file behind a buffer is looked at. Seconds are plenty: the
/// check is a `stat`, and the save it guards asks again anyway.
const WATCH_INTERVAL: Duration = Duration::from_secs(1);

impl App {
    /// Keeps an eye on the file behind the buffer, so that another writer
    /// is noticed before `Ctrl+S` runs into them (#12). The worker only says
    /// that the stamp moved; whether it matters is checked on arrival.
    pub(super) fn watch(&mut self) {
        // Whatever file the buffer had before is no longer its concern.
        self.unwatch();
        let Backing::File { path, on_disk } = self.buffer.backing() else {
            return;
        };
        let (path, mut seen) = (path.clone(), *on_disk);
        let job = self.jobs.watch(WATCH_INTERVAL, move || {
            let now = Stamp::of(&path);
            (now != seen).then(|| {
                seen = now;
                Report::FileChanged
            })
        });
        self.watcher = Some(job);
    }

    fn unwatch(&mut self) {
        if let Some(job) = self.watcher.take() {
            self.jobs.cancel(job);
        }
    }

    /// Saves, and carries on with what the save was for once the text has
    /// reached the disk — and not before, since saving may ask first.
    pub(super) fn save(&mut self, after: After) {
        // A buffer with no name yet is asked for one; what the save was for
        // rides along.
        if self.buffer().is_unnamed() {
            return self.ask_name(after);
        }
        if self.write(after.clone()) {
            self.proceed(after);
        }
    }

    /// Writes the buffer where it came from, unless another writer got
    /// there first: then it asks rather than overwriting their work blindly,
    /// and the answer carries `after` on. True once written.
    fn write(&mut self, after: After) -> bool {
        if self.buffer().changed_on_disk() {
            self.ask(Dialogue::Changed {
                saving: Some(after),
            });
            return false;
        }
        self.write_anyway()
    }

    /// The write the question above leads to.
    fn write_anyway(&mut self) -> bool {
        let outcome = self.buffer_mut().save();
        self.report(outcome)
    }

    /// A failed save says why and goes no further, rather than losing the
    /// text that could not be written.
    fn report(&mut self, outcome: Result<()>) -> bool {
        match outcome {
            Ok(()) => true,
            Err(error) => {
                self.message = Some(format!("{error:#}"));
                false
            }
        }
    }

    fn proceed(&mut self, after: After) {
        match after {
            After::Stay => {}
            After::Quit => self.exit = Some(Exit::Quit),
            After::Open(path) => self.replace(path),
        }
    }

    /// Asks before saving over a file that is already there — before the
    /// buffer is renamed, so that declining leaves nothing half done. The
    /// buffer's own file is not "there" in that sense: that is a plain save,
    /// with the question a plain save asks.
    pub(super) fn save_as(&mut self, path: PathBuf, after: After) {
        if self.buffer().path() == Some(path.as_path()) {
            return self.save(after);
        }
        // Not a file that could be overwritten, so not worth the question.
        if path.is_dir() {
            self.message = Some(format!("{} is a directory", path.display()));
            return;
        }
        if path.exists() {
            self.ask(Dialogue::Exists { path, after });
            return;
        }
        self.save_under(path, after);
    }

    fn save_under(&mut self, path: PathBuf, after: After) {
        let copy = self.buffer().is_pipeline();
        let name = path.display().to_string();
        let language = self.buffer().language().name;
        let outcome = self.buffer_mut().save_as(path);
        if !self.report(outcome) {
            return;
        }
        // The new name may be of another language, and the page was built
        // for the one the buffer had.
        if self.buffer().language().name != language {
            self.reader = None;
        }
        self.watch();
        if copy {
            self.message = Some(format!("Copied to {name}"));
        }
        self.proceed(after);
    }

    /// The process has been asked to end — a signal, the terminal going
    /// away. The one exit that does not ask: there is nobody to ask, and
    /// the terminal may already be gone. Nothing is written; what was last
    /// saved is what stands, as after `q` to the quit question.
    pub fn terminate(&mut self) {
        self.exit = Some(Exit::Quit);
    }

    /// Nothing is ever discarded without being asked about first.
    pub(super) fn request_quit(&mut self) {
        match self.buffer().is_modified() {
            false => self.exit = Some(Exit::Quit),
            true => self.ask(Dialogue::Unsaved(Blocked::Quit)),
        }
    }

    /// Nothing is written and the process fails — on purpose, so it is
    /// still asked about when there is something to lose.
    pub(super) fn request_abort(&mut self) {
        match self.buffer().is_modified() {
            false => self.exit = Some(Exit::Abort),
            true => self.ask(Dialogue::Unsaved(Blocked::Abort)),
        }
    }

    /// Another file in place of this one. A pipeline buffer stays: its text
    /// is owed to standard output and has no other copy.
    pub(super) fn open(&mut self, path: PathBuf) {
        if self.buffer().is_pipeline() {
            self.message = Some("A pipeline buffer cannot be replaced".to_owned());
            return;
        }
        match self.buffer().is_modified() {
            false => self.replace(path),
            true => self.ask(Dialogue::Unsaved(Blocked::Open(path))),
        }
    }

    /// Undo would bring unsaved changes back, but they are still asked
    /// about: the question is what says they were there. A buffer with no
    /// file is not asked, since no answer could reload it: it goes
    /// straight to the reload, which says so.
    pub(super) fn request_reload(&mut self) {
        let buffer = self.buffer();
        match buffer.path().is_some() && buffer.is_modified() {
            false => self.reload(),
            true => self.ask(Dialogue::Unsaved(Blocked::Reload)),
        }
    }

    /// The text as the file holds it now, taken in as one edit. The editor
    /// is told the text changed and brings its own cursors through it. The
    /// preview, if its page is shown, is told too and builds the page again.
    /// What it has to say about that — a replacement broken off — is said
    /// after the application's own word.
    fn reload(&mut self) {
        match self.buffer.reload() {
            Ok(()) => {
                self.message = None;
                self.notify(Event::TextChanged);
                if let Some(reader) = &mut self.reader {
                    reader.text_changed(&self.buffer);
                }
                let reloaded = "Reloaded from disk";
                self.message = Some(match self.message.take() {
                    Some(said) => format!("{reloaded} · {said}"),
                    None => reloaded.to_owned(),
                });
            }
            Err(error) => self.message = Some(format!("{error:#}")),
        }
    }

    /// Whatever referred to the old text goes with it.
    fn replace(&mut self, path: PathBuf) {
        let buffer = match Buffer::open(&path) {
            Ok(buffer) => buffer,
            Err(error) => {
                self.message = Some(format!("{error:#}"));
                return;
            }
        };
        self.close_panel();
        self.message = None;
        self.unwatch();
        // The page of the preview was built from the old text.
        self.reader = None;
        // The new buffer gets an editor of its own, which starts over —
        // cursors, scrolling — on the same area of the screen. Its reply
        // to being told the area is what replaces the state the old
        // editor last said it was in.
        self.editor = Editor::new(&buffer);
        self.buffer = buffer;
        self.notify(Event::Resized(self.ui_layout.text));
        self.watch();
    }

    /// `Enter` in a field the application asked for: the path typed there
    /// is opened, or saved under. The conversation is over before that is
    /// carried out, since carrying it out may begin another. With nothing
    /// typed there is nothing to do, and what a save was for is dropped
    /// with the field.
    pub(super) fn submit_own(&mut self, values: Vec<String>) {
        let dialogue = self.dialogue.take();
        self.drop_panel();
        let typed = values.into_iter().next().unwrap_or_default();
        let typed = typed.trim();
        if typed.is_empty() {
            return;
        }
        match dialogue {
            Some(Dialogue::Open) => self.open(PathBuf::from(typed)),
            Some(Dialogue::Name { after, .. }) => self.save_as(PathBuf::from(typed), after),
            // The other conversations ask questions, and have no field.
            _ => {}
        }
    }

    /// An answer to a question of the application's own. The conversation
    /// is over before the answer is carried out, since carrying it out may
    /// begin another.
    pub(super) fn answer_own(&mut self, key: char) {
        let Some(answer) = self
            .dialogue
            .as_ref()
            .and_then(|dialogue| dialogue.answer(key))
        else {
            return;
        };
        self.drop_panel();
        self.carry_out(answer);
    }

    /// `Enter` in a list of the application's own: the item picked is
    /// carried out. The conversation is over before that, as with an
    /// answer, since the choice may begin another.
    pub(super) fn picked_own(&mut self, label: &str) {
        let Some(answer) = self
            .dialogue
            .as_ref()
            .and_then(|dialogue| dialogue.picked(label))
        else {
            return;
        };
        self.drop_panel();
        self.carry_out(answer);
    }

    fn carry_out(&mut self, answer: Answer) {
        match answer {
            Answer::Save(after) => self.save(after),
            Answer::Quit => self.exit = Some(Exit::Quit),
            Answer::Open(path) => self.replace(path),
            Answer::Reload => self.reload(),
            Answer::Overwrite(after) => {
                if self.write_anyway() {
                    self.proceed(after);
                }
            }
            Answer::Replace(path, after) => self.save_under(path, after),
            Answer::Abort => self.exit = Some(Exit::Abort),
            Answer::Run(command) => self.execute(command),
        }
    }
}

//! An open text with everything around it: where it came from, how to write
//! it back, its history, its language, and the journal that lets a position
//! taken earlier be found again.

pub mod grammar;
pub mod indent;
pub mod language;
pub mod syntax;

use std::collections::VecDeque;
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result};

use crate::text::anchor::{self, Anchor, Splice, Version};
use crate::text::transaction::{self, Change};
use crate::text::{Text, TextBuilder, diff};
use language::{Indent, Language};
use syntax::Syntax;

const BOM: &str = "\u{feff}";

/// Every step holds the text it removed, so the history is bounded.
const UNDO_LIMIT: usize = 1000;

/// Steps the journal keeps. An anchor older than that cannot be resolved,
/// which is said rather than answered wrongly. A step is a few
/// ranges, so this is cheap to keep long.
const JOURNAL_LIMIT: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnding {
    #[default]
    Lf,
    Crlf,
}

impl LineEnding {
    /// Mixed files are saved with whichever ending came first.
    fn detect(text: &str) -> Self {
        match text.find('\n') {
            Some(idx) if text[..idx].ends_with('\r') => LineEnding::Crlf,
            _ => LineEnding::Lf,
        }
    }
}

/// How the bytes were framed when read, and so how they are written back.
/// A buffer created empty gets the defaults: LF, no BOM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Framing {
    pub line_ending: LineEnding,
    pub has_bom: bool,
}

/// What the disk held when the file was last read or written, so that a save
/// can tell whether someone else wrote to it in between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    modified: SystemTime,
    len: u64,
}

impl Stamp {
    pub fn of(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        Some(Self {
            modified: metadata.modified().ok()?,
            len: metadata.len(),
        })
    }
}

/// What stands behind the buffer outside the process: where the text came
/// from and where a save goes. The two are coupled, which is why this is one
/// enum rather than a source and a sink.
#[derive(Debug)]
pub enum Backing {
    /// Created empty. A save needs a path first.
    Scratch,
    /// Read from a file and written back to it.
    File {
        path: PathBuf,
        /// `None` while the file does not exist on disk yet, or no longer
        /// does.
        on_disk: Option<Stamp>,
    },
    /// Read from standard input; what was last saved goes to standard output
    /// when the editor exits, so it can stand in a pipeline. Starts as the
    /// input, so quitting without saving passes the text through.
    Stdio { committed: Text },
}

/// One open text: what is being edited, plus everything needed to write it
/// back where it came from.
///
/// The text is private, and the one call that changes it writes the journal:
/// a position taken at some version can then be brought forward to
/// the current one, however long ago and by whomever it was taken.
#[derive(Debug)]
pub struct Buffer {
    text: Text,
    framing: Framing,
    backing: Backing,
    language: &'static Language,
    /// Derived from `language` by `set_language`, so the two are never
    /// written separately.
    indent: Indent,
    /// Likewise from `language`, and `None` for one without a grammar.
    /// Told of every edit by `splice`; parsed by whoever takes the work
    /// of `syntax_work`, the first time as after an edit.
    syntax: Option<Syntax>,
    /// Bounded, so the oldest step falls off the front.
    undo_stack: VecDeque<Group>,
    redo_stack: Vec<Group>,
    /// Whether the newest step may still be continued by the next edit.
    /// A save, an undo, a redo and a reload each close it.
    open: bool,
    next_revision: u64,
    saved: Saved,
    /// Goes up by one per edit applied, undo and redo included: they are
    /// edits like any other, not a rewind.
    version: Version,
    /// What each edit did, oldest first; the front entry took the text
    /// from `version - journal.len()` to the version after it. Geometry only,
    /// so it is not the undo stack and cannot be.
    journal: VecDeque<Vec<Splice>>,
}

/// Names a step of the history: what one undo takes back. Saving remembers
/// which one reached the disk, and an editor keeps under it where its
/// cursors stood before the step and after. Undone and redone, a step
/// keeps its name. Later steps have greater names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Revision(u64);

/// Which state of the text the backing holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Saved {
    /// The revision named, or with `None` the document as it was opened.
    At(Option<Revision>),
    /// None of them: the file was there and has gone from disk, so no
    /// undo or redo can bring the buffer back in step with it.
    Nowhere,
}

/// One undo step: everything that will be undone together, in the order
/// it was done. Running the group means running it backwards. Only the
/// text is here: no cursor is part of the history, whoever made the step.
#[derive(Debug)]
struct Group {
    revision: Revision,
    /// Each edit of the step, as the changes that undo it.
    edits: Vec<Vec<Change>>,
    /// Set by a reload, which changes the conventions along with the text:
    /// the ones the buffer had before the step. Running the step puts them
    /// back and keeps the ones they replace, so undo and redo swap them as
    /// they swap the text.
    conventions: Option<Conventions>,
}

/// What goes with a file's text without being in it: how its bytes are
/// framed, and what it is indented with.
#[derive(Debug, Clone, Copy)]
struct Conventions {
    framing: Framing,
    indent: Indent,
}

impl Default for Buffer {
    fn default() -> Self {
        Self {
            text: Text::default(),
            framing: Framing::default(),
            backing: Backing::Scratch,
            language: &language::PLAIN,
            indent: language::PLAIN.indent,
            syntax: None,
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            open: false,
            next_revision: 0,
            saved: Saved::At(None),
            version: 0,
            journal: VecDeque::new(),
        }
    }
}

/// What an editor edits a buffer through. Everything about the buffer can
/// be read from it, and the text changes in three ways: by an edit, by undo
/// and by redo. Saving, reloading and setting the language take the buffer
/// itself, which only its owner has.
pub struct Editing<'a>(&'a mut Buffer);

impl std::ops::Deref for Editing<'_> {
    type Target = Buffer;

    fn deref(&self) -> &Buffer {
        self.0
    }
}

impl Editing<'_> {
    /// Changes the text and returns the step of the history the edit is
    /// part of. `continues` names the step the edit would go on with, as
    /// typing goes on with the letters before it: it does when that step
    /// is the newest and still open, and is a step of its own otherwise.
    pub fn apply(&mut self, changes: &[Change], continues: Option<Revision>) -> Revision {
        self.0.apply(changes, continues)
    }

    /// The step taken back; `None` when there is none to undo.
    pub fn undo(&mut self) -> Option<Revision> {
        self.0.undo()
    }

    /// The step done again; `None` when there is none to redo.
    pub fn redo(&mut self) -> Option<Revision> {
        self.0.redo()
    }
}

impl Buffer {
    pub fn editing(&mut self) -> Editing<'_> {
        Editing(self)
    }

    pub fn from_text(text: Text) -> Self {
        Self {
            text,
            ..Self::default()
        }
    }

    pub fn text(&self) -> &Text {
        &self.text
    }

    pub fn version(&self) -> Version {
        self.version
    }

    /// A position in the current text, from a position taken at an earlier
    /// version. `None` when that version has left the journal.
    pub fn resolve(&self, anchor: Anchor) -> Option<usize> {
        let behind = self.version.checked_sub(anchor.version)?;
        let steps = usize::try_from(behind).ok()?;
        if steps > self.journal.len() {
            return None;
        }
        let since = self.journal.len() - steps;
        Some(
            self.journal
                .range(since..)
                .fold(anchor.offset, |offset, step| {
                    anchor::displace(offset, step.iter().cloned(), anchor.bias)
                }),
        )
    }

    /// The one place the text changes: whatever is applied is journaled, and
    /// the version moves on.
    fn splice(&mut self, changes: &[Change]) -> Vec<Change> {
        let splices = transaction::splices(changes).collect();
        let undo = transaction::apply(changes, &mut self.text);
        if let Some(syntax) = &mut self.syntax {
            syntax.edit(&self.text, &undo);
        }
        self.journal.push_back(splices);
        if self.journal.len() > JOURNAL_LIMIT {
            self.journal.pop_front();
        }
        self.version += 1;
        undo
    }

    /// A step of the history that starts a group of its own, from the
    /// changes that undo it.
    fn begin_group(&mut self, undo: Vec<Change>, conventions: Option<Conventions>) -> Revision {
        self.next_revision += 1;
        let revision = Revision(self.next_revision);
        self.undo_stack.push_back(Group {
            revision,
            edits: vec![undo],
            conventions,
        });
        if self.undo_stack.len() > UNDO_LIMIT {
            self.undo_stack.pop_front();
        }
        revision
    }

    /// The newest step of the history that is done, not undone.
    pub fn revision(&self) -> Option<Revision> {
        self.undo_stack.back().map(|group| group.revision)
    }

    /// Whether the step can still be undone or redone. One that cannot is
    /// gone for good: it fell off the far end of the history, or was
    /// undone and then left behind by a new edit.
    pub fn in_history(&self, revision: Revision) -> bool {
        // Both are in the order the steps were made: the undone ones newest
        // first, since the newest is undone first.
        self.undo_stack
            .binary_search_by_key(&revision, |group| group.revision)
            .is_ok()
            || self
                .redo_stack
                .binary_search_by_key(&std::cmp::Reverse(revision), |group| {
                    std::cmp::Reverse(group.revision)
                })
                .is_ok()
    }

    /// The file at `path`, as it is on disk: a path with no file behind it
    /// is a mistake, not a request for one.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let file = fs::File::open(path).with_context(|| cannot_read(path))?;
        Self::from_file(path, file, None)
    }

    /// The file at `path` if there is one, else an empty buffer to be
    /// written there: `nj newfile` starts a file that is not there yet.
    /// In `language` if one is given, else in the one its name says.
    pub fn open_or_new(
        path: impl AsRef<Path>,
        language: Option<&'static Language>,
    ) -> Result<Self> {
        let path = path.as_ref();
        match fs::File::open(path) {
            Ok(file) => Self::from_file(path, file, language),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(Self::default().at(path, language)),
            Err(err) => Err(err).with_context(|| cannot_read(path)),
        }
    }

    fn from_file(path: &Path, file: fs::File, language: Option<&'static Language>) -> Result<Self> {
        let buffer = Self::read(file).with_context(|| cannot_read(path))?;
        Ok(buffer.at(path, language))
    }

    /// Backed by the file at `path`, whether or not it is there yet, and in
    /// `language`, else the one its name says.
    fn at(mut self, path: &Path, language: Option<&'static Language>) -> Self {
        self.backing = Backing::File {
            path: path.to_path_buf(),
            on_disk: Stamp::of(path),
        };
        self.set_language(language.unwrap_or_else(|| language_of(path)));
        self
    }

    /// The text of a pipeline, to be handed on when the editor exits.
    pub fn from_pipe(pipe: impl Read) -> Result<Self> {
        let mut buffer = Self::read(pipe).context("cannot read standard input")?;
        buffer.backing = Backing::Stdio {
            committed: buffer.text.clone(),
        };
        Ok(buffer)
    }

    fn read(reader: impl Read) -> io::Result<Self> {
        let (text, framing) = read_text(reader)?;
        Ok(Self {
            framing,
            ..Self::from_text(text)
        })
    }

    #[cfg(test)]
    fn parse(content: &str) -> Self {
        Self::read(content.as_bytes()).expect("reading from memory cannot fail")
    }

    /// The one place a language change is applied: indentation is
    /// re-detected, everything else is read through the language.
    pub fn set_language(&mut self, language: &'static Language) {
        self.language = language;
        self.indent = indent::detect(&self.text, language.indent);
        self.syntax = Syntax::new(language);
    }

    /// A parse of the text to be done, when it was not parsed yet or was
    /// edited since the last parse, and no parse is out already. An edit
    /// only tells the tree
    /// where things have moved to; until the work is run and its tree
    /// given to `take_syntax`, the tree has the structure of the text
    /// before the edit.
    pub fn syntax_work(&mut self) -> Option<syntax::Work> {
        self.syntax.as_mut()?.hand_out(&self.text)
    }

    /// Takes the tree a work of `syntax_work` built.
    pub fn take_syntax(&mut self, fresh: syntax::Fresh) {
        if let Some(syntax) = &mut self.syntax {
            syntax.take(fresh);
        }
    }

    /// Parses the text again in place, if there is a parse to be done.
    /// For the tests of the tree: the editor runs the work as a job.
    #[cfg(test)]
    pub fn reparse(&mut self) {
        if let Some(work) = self.syntax_work() {
            self.take_syntax(work.run());
        }
    }

    /// The syntax tree, for languages that have a grammar.
    pub fn syntax(&self) -> Option<&Syntax> {
        self.syntax.as_ref()
    }

    pub fn language(&self) -> &'static Language {
        self.language
    }

    pub fn indent(&self) -> Indent {
        self.indent
    }

    pub fn backing(&self) -> &Backing {
        &self.backing
    }

    pub fn tab_width(&self) -> usize {
        self.language.tab_width
    }

    /// The file behind the buffer, when a file is what it has.
    pub fn path(&self) -> Option<&Path> {
        match &self.backing {
            Backing::File { path, .. } => Some(path),
            _ => None,
        }
    }

    /// Created empty and never saved: a save has to ask for a name first.
    pub fn is_unnamed(&self) -> bool {
        matches!(self.backing, Backing::Scratch)
    }

    /// Read from standard input and owed to standard output: neither
    /// replaced by another file nor renamed to one.
    pub fn is_pipeline(&self) -> bool {
        matches!(self.backing, Backing::Stdio { .. })
    }

    /// What the status bar calls this buffer.
    pub fn name(&self) -> String {
        match &self.backing {
            Backing::Scratch => "[scratch]".to_owned(),
            Backing::File { path, .. } => path.display().to_string(),
            Backing::Stdio { .. } => "[stdin]".to_owned(),
        }
    }

    /// True while the buffer holds something other than what is on disk.
    /// Undoing back to the edit that was saved clears it again, which is why
    /// this is a comparison rather than a flag.
    pub fn is_modified(&self) -> bool {
        self.saved != Saved::At(self.revision())
    }

    /// From outside this is reached through `Editing`, as are `undo` and
    /// `redo`. Whether an edit is of a kind that continues the one before
    /// it is for whoever makes it to say; whether the step it names can
    /// still be continued is decided here.
    fn apply(&mut self, changes: &[Change], continues: Option<Revision>) -> Revision {
        let joins = self.open && continues.is_some() && continues == self.revision();
        let undo = self.splice(changes);

        let revision = match self.undo_stack.back_mut().filter(|_| joins) {
            Some(group) => {
                group.edits.push(undo);
                group.revision
            }
            None => self.begin_group(undo, None),
        };

        self.redo_stack.clear();
        self.open = true;
        revision
    }

    fn undo(&mut self) -> Option<Revision> {
        let group = self.undo_stack.pop_back()?;
        let inverse = self.apply_group(group);
        let revision = inverse.revision;
        self.redo_stack.push(inverse);
        self.open = false;
        Some(revision)
    }

    fn redo(&mut self) -> Option<Revision> {
        let group = self.redo_stack.pop()?;
        let inverse = self.apply_group(group);
        let revision = inverse.revision;
        self.undo_stack.push_back(inverse);
        self.open = false;
        Some(revision)
    }

    /// Runs the group backwards, newest edit first, and hands back the
    /// group that reverses it: the inverses in the order they were
    /// applied, which running backwards again puts right. It carries the
    /// same revision, so that undoing and redoing across a save is
    /// recognized as arriving where it started.
    fn apply_group(&mut self, group: Group) -> Group {
        let edits = group
            .edits
            .into_iter()
            .rev()
            .map(|changes| self.splice(&changes))
            .collect();
        let conventions = group.conventions.map(|theirs| self.adopt(theirs));

        Group {
            revision: group.revision,
            edits,
            conventions,
        }
    }

    /// Takes these conventions and hands back the ones they replace.
    fn adopt(&mut self, conventions: Conventions) -> Conventions {
        let replaced = Conventions {
            framing: self.framing,
            indent: self.indent,
        };
        self.framing = conventions.framing;
        self.indent = conventions.indent;
        replaced
    }

    /// Whether the disk holds something other than what was last read or
    /// written: a file changed by another writer, or one that has appeared
    /// where there was none. A file that has gone missing is no conflict —
    /// the buffer is then the only copy, and saving simply puts it back.
    pub fn changed_on_disk(&self) -> bool {
        let Backing::File { path, on_disk } = &self.backing else {
            return false;
        };
        match (Stamp::of(path), on_disk) {
            (Some(now), Some(seen)) => now != *seen,
            (Some(_), None) => true,
            (None, _) => false,
        }
    }

    /// Whether the file behind the buffer has gone from disk since it was
    /// last seen there. If so, the buffer is the only copy of the text and
    /// counts as unsaved until a save puts the file back. True once, when
    /// the loss is first noticed; a file that never existed is not lost.
    pub fn notice_gone(&mut self) -> bool {
        let Backing::File { path, on_disk } = &mut self.backing else {
            return false;
        };
        if on_disk.is_none() || Stamp::of(path).is_some() {
            return false;
        }
        *on_disk = None;
        self.saved = Saved::Nowhere;
        true
    }

    /// Writes the text where it came from, whatever the disk holds by now —
    /// the check for that is the caller's, since only it can ask. For a
    /// pipeline this is not a write but a promise: the text is only handed
    /// on when the editor exits.
    pub fn save(&mut self) -> Result<()> {
        match &mut self.backing {
            Backing::Scratch => return Err(anyhow::anyhow!("buffer has no path")),
            Backing::File { path, on_disk } => {
                write_atomically(path, &self.framing.encode(&self.text))
                    .with_context(|| format!("cannot write {}", path.display()))?;
                *on_disk = Stamp::of(path);
            }
            Backing::Stdio { committed } => *committed = self.text.clone(),
        }
        self.mark_saved();
        Ok(())
    }

    /// Takes in what the file holds now, as an edit like any other: undo
    /// brings back the text that was here, unsaved changes included, and
    /// with it the line endings, the BOM and the indentation it had.
    /// Whoever holds positions in the text brings them through the change
    /// by the journal.
    pub fn reload(&mut self) -> Result<()> {
        let Backing::File { path, on_disk } = &mut self.backing else {
            return Err(anyhow::anyhow!("buffer has no file"));
        };
        // Taken before the read: a writer arriving during it leaves this
        // stamp behind what the disk has, and is noticed like any other.
        let stamp = Stamp::of(path);
        let file = fs::File::open(&*path).with_context(|| cannot_read(path))?;
        let (text, framing) = read_text(file).with_context(|| cannot_read(path))?;
        *on_disk = stamp;
        // The file's conventions come with its text, as when it is opened.
        let replaced = self.adopt(Conventions {
            framing,
            indent: indent::detect(&text, self.language.indent),
        });

        let changes = diff::changes(&self.text, &text);
        // A file touched but not changed leaves no step to undo.
        if !changes.is_empty() {
            // A step of its own, which no typing joins. It keeps the
            // conventions the reload replaced, for undo.
            let undo = self.splice(&changes);
            self.begin_group(undo, Some(replaced));
            self.redo_stack.clear();
            self.open = false;
        }
        self.mark_saved();
        Ok(())
    }

    /// What is in the buffer now is what the backing holds.
    fn mark_saved(&mut self) {
        self.saved = Saved::At(self.revision());
        // Typing after a save starts a group of its own, or it would go on
        // extending the revision that just reached the disk.
        self.open = false;
    }

    /// Writes the text to `path` and makes that the file behind the buffer —
    /// in that order, so that a write that fails leaves the buffer as it
    /// was. The language follows the new name, as it would have on opening.
    /// A pipeline buffer is not rebound: its text is owed to standard
    /// output, so it gets a copy written and stays what it is.
    pub fn save_as(&mut self, path: PathBuf) -> Result<()> {
        write_atomically(&path, &self.framing.encode(&self.text))
            .with_context(|| format!("cannot write {}", path.display()))?;
        if matches!(self.backing, Backing::Stdio { .. }) {
            return Ok(());
        }
        self.set_language(language_of(&path));
        self.backing = Backing::File {
            on_disk: Stamp::of(&path),
            path,
        };
        self.mark_saved();
        Ok(())
    }

    /// What a pipeline downstream receives once the editor has exited: the
    /// last saved text, or the input itself when nothing was saved.
    pub fn finish(&self, out: &mut impl Write) -> io::Result<()> {
        if let Backing::Stdio { committed } = &self.backing {
            out.write_all(self.framing.encode(committed).as_bytes())?;
            out.flush()?;
        }
        Ok(())
    }
}

impl Framing {
    fn encode(&self, text: &Text) -> String {
        let body = text.to_string();
        let body = match self.line_ending {
            LineEnding::Lf => body,
            LineEnding::Crlf => body.replace('\n', "\r\n"),
        };
        match self.has_bom {
            true => format!("{BOM}{body}"),
            false => body,
        }
    }
}

/// Builds the buffer as the file arrives, normalizing on the way, so the text
/// never exists twice over. Returns what the file has to be written back with.
///
/// Every CRLF goes, not just those of the ending that was detected: a file
/// whose first break happens to be bare would otherwise keep the carriage
/// returns of all the others. A lone CR stays, being data.
/// The language the file at `path` is in, by the whole of the path: a
/// chart's template is known by its `templates` directory, which a path
/// typed from inside it does not say. Made absolute by the working
/// directory alone, without asking the disk.
fn language_of(path: &Path) -> &'static Language {
    language::detect(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()))
}

fn cannot_read(path: &Path) -> String {
    format!("cannot read {}", path.display())
}

fn read_text(mut reader: impl Read) -> io::Result<(Text, Framing)> {
    const BUFFER: usize = 64 * 1024;
    let invalid = || io::Error::new(ErrorKind::InvalidData, "not valid UTF-8");

    let mut builder = TextBuilder::default();
    let mut buffer = vec![0u8; BUFFER];
    let mut filled = 0;
    let mut line_ending = None;
    let mut has_bom = false;
    let mut first = true;

    loop {
        let read = reader.read(&mut buffer[filled..])?;
        filled += read;

        let mut valid = match std::str::from_utf8(&buffer[..filled]) {
            Ok(_) => filled,
            Err(error) => error.valid_up_to(),
        };
        if read > 0 {
            // A trailing CR may be half of a CRLF whose LF has not arrived.
            if valid > 0 && buffer[valid - 1] == b'\r' {
                valid -= 1;
            }
            if first && valid < BOM.len() {
                continue;
            }
        }

        if valid > 0 {
            let mut chunk = std::str::from_utf8(&buffer[..valid]).map_err(|_| invalid())?;
            if first {
                if let Some(rest) = chunk.strip_prefix(BOM) {
                    has_bom = true;
                    chunk = rest;
                }
                first = false;
            }
            if line_ending.is_none() && chunk.contains('\n') {
                line_ending = Some(LineEnding::detect(chunk));
            }
            match chunk.contains('\r') {
                true => builder.append(&chunk.replace("\r\n", "\n")),
                false => builder.append(chunk),
            }
        }

        if valid < filled {
            buffer.copy_within(valid..filled, 0);
        }
        filled -= valid;

        if read == 0 {
            return match filled {
                0 => Ok((
                    builder.finish(),
                    Framing {
                        line_ending: line_ending.unwrap_or_default(),
                        has_bom,
                    },
                )),
                _ => Err(invalid()),
            };
        }
    }
}

/// Stages the contents beside the original and renames over it, so that an
/// interrupted save leaves the old file rather than a truncated one. The
/// staging file is a sibling because a rename is only atomic within one
/// filesystem.
fn write_atomically(path: &Path, contents: &str) -> Result<()> {
    // A symlink is followed: the file it points to is what gets replaced,
    // and the link stays a link. A path with nothing behind it yet stays as
    // it is.
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path = resolved.as_path();
    let name = path
        .file_name()
        .context("path names no file")?
        .to_string_lossy();
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let staging = directory.join(format!(".{name}.nj-{}", std::process::id()));

    let staged = stage(&staging, path, contents);
    if staged.is_err() {
        let _ = fs::remove_file(&staging);
        return staged;
    }
    fs::rename(&staging, path).map_err(|error| {
        let _ = fs::remove_file(&staging);
        error.into()
    })
}

fn stage(staging: &Path, original: &Path, contents: &str) -> Result<()> {
    // A file that already existed keeps the mode it had; a new one keeps
    // whatever it was created with.
    let permissions = fs::metadata(original)
        .ok()
        .map(|metadata| metadata.permissions());

    let mut options = fs::File::options();
    options.write(true).create(true).truncate(true);
    // Created with that mode from the start, so that a private file is
    // never readable by others for even a moment. The umask may narrow it,
    // which is put right below once the contents are in.
    #[cfg(unix)]
    if let Some(permissions) = &permissions {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(permissions.mode());
    }

    let mut file = options.open(staging)?;
    file.write_all(contents.as_bytes())?;
    // Renaming over the original is only safe once the new contents have
    // reached the disk, or a crash could leave an empty file in its place.
    file.sync_all()?;

    if let Some(permissions) = permissions {
        let _ = fs::set_permissions(staging, permissions);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::anchor::Bias;

    #[test]
    fn detects_line_endings() {
        assert_eq!(LineEnding::detect("a\nb"), LineEnding::Lf);
        assert_eq!(LineEnding::detect("a\r\nb"), LineEnding::Crlf);
        assert_eq!(LineEnding::detect("no breaks"), LineEnding::Lf);
        assert_eq!(LineEnding::detect("a\r\nb\nc"), LineEnding::Crlf);
    }

    #[test]
    fn buffer_holds_no_carriage_returns() {
        assert_eq!(Buffer::parse("a\r\nb\r\n").text.to_string(), "a\nb\n");
    }

    #[test]
    fn a_mixed_file_still_loses_every_carriage_return() {
        // The first break is bare, so the ending reads as LF — the CRLF that
        // comes later has to go all the same.
        let buffer = Buffer::parse("a\nb\r\nc");
        assert_eq!(buffer.framing.line_ending, LineEnding::Lf);
        assert_eq!(buffer.text.to_string(), "a\nb\nc");
    }

    #[test]
    fn a_lone_carriage_return_is_left_alone() {
        assert_eq!(Buffer::parse("a\rb\n").text.to_string(), "a\rb\n");
    }

    #[test]
    fn bom_is_stripped_from_the_buffer() {
        let buffer = Buffer::parse("\u{feff}text");
        assert!(buffer.framing.has_bom);
        assert_eq!(buffer.text.to_string(), "text");
    }

    #[test]
    fn encoding_restores_the_original_bytes() {
        for content in ["a\nb\n", "a\r\nb\r\n", "\u{feff}a\r\nb", "", "no breaks"] {
            let buffer = Buffer::parse(content);
            assert_eq!(buffer.framing.encode(&buffer.text), content);
        }
    }

    /// Hands out one byte per call, so every boundary the reader has to cope
    /// with — a split codepoint, a CRLF, a BOM — lands between two reads.
    struct Trickle<'a>(&'a [u8]);

    impl Read for Trickle<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() || buffer.is_empty() {
                return Ok(0);
            }
            buffer[0] = self.0[0];
            self.0 = &self.0[1..];
            Ok(1)
        }
    }

    #[test]
    fn a_dribbling_reader_produces_the_same_document() {
        for content in [
            "a\r\nb\r\n",
            "\u{feff}a\r\nb",
            "a\nb\r\nc",
            "a\rb\n",
            "привет\r\nмир",
            "\u{feff}",
            "ab",
            "",
        ] {
            let whole = Buffer::parse(content);
            let dribbled = Buffer::read(Trickle(content.as_bytes())).unwrap();

            assert_eq!(
                dribbled.text.to_string(),
                whole.text.to_string(),
                "{content:?}"
            );
            assert_eq!(dribbled.framing, whole.framing, "{content:?}");
        }
    }

    #[test]
    fn invalid_utf8_is_refused() {
        assert!(Buffer::read(&[0xff, 0xfe][..]).is_err());
        assert!(Buffer::read(Trickle(&[b'a', 0xc3])).is_err());
    }

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("nj-{}-{name}", std::process::id()))
    }

    /// An edit the way an editor makes them, so that the history and the
    /// journal see it.
    fn insert(buffer: &mut Buffer, at: usize, text: &str) {
        let change = Change {
            range: at..at,
            text: text.to_owned(),
        };
        buffer.apply(&[change], None);
    }

    #[test]
    fn saving_writes_the_contents_back() {
        let path = scratch("save");
        fs::write(&path, "old\n").unwrap();

        let mut buffer = Buffer::open(&path).unwrap();
        insert(&mut buffer, 3, " and new");
        buffer.save().unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "old and new\n");
        assert!(!buffer.is_modified());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_file_that_did_not_exist_is_created() {
        let path = scratch("new");
        let _ = fs::remove_file(&path);

        let mut buffer = Buffer::open_or_new(&path, None).unwrap();
        assert!(matches!(
            buffer.backing,
            Backing::File { on_disk: None, .. }
        ));
        insert(&mut buffer, 0, "fresh\n");
        buffer.save().unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "fresh\n");
        assert!(matches!(
            buffer.backing,
            Backing::File {
                on_disk: Some(_),
                ..
            }
        ));

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn another_writer_is_noticed_and_a_save_catches_up() {
        let path = scratch("stamp");
        fs::write(&path, "old\n").unwrap();

        let mut buffer = Buffer::open(&path).unwrap();
        assert!(!buffer.changed_on_disk());

        // A different length, so the verdict does not hang on the clock.
        fs::write(&path, "rewritten elsewhere\n").unwrap();
        assert!(buffer.changed_on_disk());

        buffer.save().unwrap();
        assert!(!buffer.changed_on_disk());

        // Gone is not changed: nothing is there to be lost.
        fs::remove_file(&path).unwrap();
        assert!(!buffer.changed_on_disk());
    }

    #[test]
    fn a_file_gone_from_disk_leaves_the_buffer_unsaved_until_saved() {
        let path = scratch("gone");
        fs::write(&path, "only copy\n").unwrap();

        let mut buffer = Buffer::open(&path).unwrap();
        assert!(!buffer.notice_gone());

        fs::remove_file(&path).unwrap();
        assert!(buffer.notice_gone());
        assert!(buffer.is_modified());
        // Said once.
        assert!(!buffer.notice_gone());

        buffer.save().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "only copy\n");
        assert!(!buffer.is_modified());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_file_that_never_existed_is_not_gone() {
        let path = scratch("never");
        let _ = fs::remove_file(&path);

        let mut buffer = Buffer::open_or_new(&path, None).unwrap();
        assert!(!buffer.notice_gone());
        assert!(!buffer.is_modified());
    }

    #[test]
    fn a_file_appearing_under_a_new_buffer_counts_as_changed() {
        let path = scratch("appeared");
        let _ = fs::remove_file(&path);

        let buffer = Buffer::open_or_new(&path, None).unwrap();
        assert!(!buffer.changed_on_disk());

        fs::write(&path, "someone else\n").unwrap();
        assert!(buffer.changed_on_disk());

        let _ = fs::remove_file(&path);
    }

    /// Line endings, the BOM and the indentation are the file's, not the
    /// text's: a reload takes them from the file, and undoing it brings
    /// back the ones the text was read with.
    #[test]
    fn undoing_a_reload_brings_back_the_conventions_of_the_text() {
        let path = scratch("reload-conventions");
        fs::write(&path, "\u{feff}if a:\r\n\tb\r\n\tc\r\n").unwrap();

        let mut buffer = Buffer::open(&path).unwrap();
        assert_eq!(buffer.indent(), Indent::Tabs);

        fs::write(&path, "if a:\n  b\n  c\n").unwrap();
        buffer.reload().unwrap();
        assert_eq!(buffer.indent(), Indent::Spaces(2));
        assert_eq!(buffer.framing, Framing::default());

        buffer.undo().unwrap();
        assert_eq!(buffer.indent(), Indent::Tabs);
        buffer.save().unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "\u{feff}if a:\r\n\tb\r\n\tc\r\n"
        );

        buffer.redo().unwrap();
        assert_eq!(buffer.indent(), Indent::Spaces(2));
        buffer.save().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "if a:\n  b\n  c\n");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn reloading_a_file_that_holds_the_same_text_leaves_nothing_to_undo() {
        let path = scratch("reload-same");
        fs::write(&path, "same\n").unwrap();

        let mut buffer = Buffer::open(&path).unwrap();
        let version = buffer.version();
        buffer.reload().unwrap();

        assert_eq!(buffer.version(), version);
        assert!(!buffer.is_modified());
        assert!(buffer.undo().is_none());

        let _ = fs::remove_file(&path);
    }

    fn anchor(buffer: &Buffer, offset: usize, bias: Bias) -> Anchor {
        Anchor {
            version: buffer.version(),
            offset,
            bias,
        }
    }

    fn typed(buffer: &mut Buffer, text: &str, continues: Option<Revision>) -> Revision {
        let at = buffer.text().len();
        let change = Change {
            range: at..at,
            text: text.to_owned(),
        };
        buffer.apply(&[change], continues)
    }

    /// An edit goes on with the step it names while that step is the
    /// newest and nothing has closed it. One undo then takes both back.
    #[test]
    fn an_edit_continues_the_step_it_names_while_that_step_is_open() {
        let mut buffer = Buffer::parse("");
        let first = typed(&mut buffer, "a", None);
        assert_eq!(typed(&mut buffer, "b", Some(first)), first);
        // Naming no step, or one that is not the newest, starts another.
        let second = typed(&mut buffer, "c", None);
        assert_ne!(second, first);
        assert_ne!(typed(&mut buffer, "d", Some(first)), first);

        // Undone and redone, a step keeps its name and is closed.
        let mut buffer = Buffer::parse("");
        let first = typed(&mut buffer, "a", None);
        assert_eq!(typed(&mut buffer, "b", Some(first)), first);
        assert_eq!(buffer.undo(), Some(first));
        assert_eq!(buffer.text().to_string(), "");
        assert_eq!(buffer.redo(), Some(first));
        assert_eq!(buffer.text().to_string(), "ab");
        assert_ne!(typed(&mut buffer, "c", Some(first)), first);
    }

    #[test]
    fn a_step_undone_and_left_behind_by_an_edit_is_out_of_the_history() {
        let mut buffer = Buffer::parse("");
        let first = typed(&mut buffer, "a", None);
        let second = typed(&mut buffer, "b", None);
        buffer.undo();
        // Undone, it can still be redone.
        assert!(buffer.in_history(first));
        assert!(buffer.in_history(second));

        let third = typed(&mut buffer, "c", None);
        assert!(buffer.in_history(first));
        assert!(!buffer.in_history(second));
        assert!(buffer.in_history(third));
    }

    #[test]
    fn every_transaction_moves_the_version_on_including_undo() {
        let mut buffer = Buffer::parse("abc");
        assert_eq!(buffer.version(), 0);

        insert(&mut buffer, 1, "X");
        assert_eq!(buffer.version(), 1);
        buffer.undo();
        assert_eq!(buffer.version(), 2);
        buffer.redo();
        assert_eq!(buffer.version(), 3);
    }

    #[test]
    fn an_anchor_is_carried_through_the_edits_since_its_version() {
        let mut buffer = Buffer::parse("abcdef");
        let e = anchor(&buffer, 4, Bias::After);
        let start = anchor(&buffer, 0, Bias::Before);

        insert(&mut buffer, 0, "__");
        insert(&mut buffer, 3, "X");
        assert_eq!(buffer.text().to_string(), "__aXbcdef");
        assert_eq!(buffer.resolve(e), Some(7));
        assert_eq!(buffer.resolve(start), Some(0));

        // A current anchor resolves to itself.
        assert_eq!(buffer.resolve(anchor(&buffer, 5, Bias::After)), Some(5));
    }

    #[test]
    fn an_anchor_survives_an_undo_because_undo_is_an_edit_too() {
        let mut buffer = Buffer::parse("abcdef");
        insert(&mut buffer, 0, "___");
        let d = anchor(&buffer, 6, Bias::After);

        buffer.undo();
        assert_eq!(buffer.text().to_string(), "abcdef");
        assert_eq!(buffer.resolve(d), Some(3));
    }

    #[test]
    fn an_anchor_older_than_the_journal_cannot_be_resolved() {
        let mut buffer = Buffer::parse("");
        let old = anchor(&buffer, 0, Bias::After);
        for _ in 0..JOURNAL_LIMIT {
            insert(&mut buffer, 0, "x");
        }
        assert_eq!(buffer.resolve(old), Some(JOURNAL_LIMIT));

        insert(&mut buffer, 0, "x");
        assert_eq!(buffer.resolve(old), None);
        // The one after it is still in reach.
        let next = Anchor { version: 1, ..old };
        assert_eq!(buffer.resolve(next), Some(JOURNAL_LIMIT));
    }

    #[test]
    fn a_scratch_buffer_has_nowhere_to_be_saved() {
        let mut buffer = Buffer::default();
        assert_eq!(buffer.name(), "[scratch]");
        assert!(buffer.save().is_err());
    }

    #[test]
    fn saving_as_gives_a_buffer_its_file_and_its_language() {
        let path = scratch("save-as.rs");
        let _ = fs::remove_file(&path);

        let mut buffer = Buffer::default();
        insert(&mut buffer, 0, "fn main() {}\n");
        buffer.save_as(path.clone()).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "fn main() {}\n");
        assert_eq!(buffer.name(), path.display().to_string());
        assert_eq!(buffer.language.name, "Rust");
        assert!(!buffer.is_modified());
        // Watched from here on, like a file that was opened.
        assert!(!buffer.changed_on_disk());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_save_as_that_fails_leaves_the_buffer_as_it_was() {
        let path = scratch("missing-directory").join("below.rs");
        let mut buffer = Buffer::default();
        insert(&mut buffer, 0, "text");

        assert!(buffer.save_as(path).is_err());
        assert_eq!(buffer.name(), "[scratch]");
        assert_eq!(buffer.language.name, "Text");
        assert!(buffer.is_modified());
    }

    #[test]
    fn a_pipeline_saved_as_writes_a_copy_and_stays_a_pipeline() {
        let path = scratch("pipeline-copy");
        let _ = fs::remove_file(&path);

        let mut buffer = Buffer::from_pipe("in\n".as_bytes()).unwrap();
        insert(&mut buffer, 0, "edited ");
        buffer.save_as(path.clone()).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "edited in\n");
        assert_eq!(buffer.name(), "[stdin]");
        // Not committed: what goes downstream is still the input.
        assert!(buffer.is_modified());
        let mut out = Vec::new();
        buffer.finish(&mut out).unwrap();
        assert_eq!(out, b"in\n");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_pipeline_hands_on_what_was_last_saved() {
        let mut buffer = Buffer::from_pipe("in\r\n".as_bytes()).unwrap();

        // Nothing saved: the input passes through, framing included.
        let mut out = Vec::new();
        buffer.finish(&mut out).unwrap();
        assert_eq!(out, b"in\r\n");

        insert(&mut buffer, 0, "edited ");
        let mut out = Vec::new();
        buffer.finish(&mut out).unwrap();
        assert_eq!(out, b"in\r\n");

        buffer.save().unwrap();
        let mut out = Vec::new();
        buffer.finish(&mut out).unwrap();
        assert_eq!(out, b"edited in\r\n");
    }

    #[cfg(unix)]
    #[test]
    fn saving_through_a_symlink_writes_the_target_and_keeps_the_link() {
        let target = scratch("link-target");
        let link = scratch("link");
        fs::write(&target, "old\n").unwrap();
        let _ = fs::remove_file(&link);
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let mut buffer = Buffer::open(&link).unwrap();
        insert(&mut buffer, 0, "new ");
        buffer.save().unwrap();

        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&target).unwrap(), "new old\n");
        assert!(!buffer.changed_on_disk());

        let _ = fs::remove_file(&link);
        let _ = fs::remove_file(&target);
    }

    #[cfg(unix)]
    #[test]
    fn saving_keeps_the_file_mode() {
        use std::os::unix::fs::PermissionsExt;

        let path = scratch("mode");
        fs::write(&path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();

        let mut buffer = Buffer::open(&path).unwrap();
        insert(&mut buffer, 0, "# edited\n");
        buffer.save().unwrap();

        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o755
        );

        let _ = fs::remove_file(&path);
    }
}

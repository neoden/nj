//! The application's own conversations with the person at the keyboard:
//! the names it asks for, the lists it offers, and the questions that
//! saving, opening, reloading and leaving raise on the way. Which one is
//! going on is kept here, not in the panel that shows it; the panel knows
//! only how a form looks.

use std::path::PathBuf;

use super::command::{Command, File, ProgramCommand};
use super::keymap;
use crate::buffer::language;
use crate::form::{Choice, FieldSpec, Form, Item, Layout};

/// The conversation going on.
#[derive(Debug)]
pub enum Dialogue {
    /// Waiting for the path of a file to open.
    Open,
    /// Waiting for a name to save under. `seed` is what the field opens
    /// holding: the file's own name is the likeliest start of the new one.
    /// `after` is what the save is for, since a buffer with no name yet
    /// may be asked for one on the way out.
    Name { seed: String, after: After },
    /// Unsaved changes stand in the way of this.
    Unsaved(Blocked),
    /// The file changed on disk since it was read. `saving` is what the
    /// save that ran into it was for; `None` when another writer was
    /// noticed while nothing was being saved. That is asked of a buffer
    /// without changes as well, so that the text never moves on its own.
    Changed { saving: Option<After> },
    /// Saving under a name that a file already has.
    Exists { path: PathBuf, after: After },
    /// Picking a command from the palette. These are the commands it
    /// offers, by name: the ones that could be carried out when it opened.
    Palette(Vec<(&'static str, Command)>),
    /// Picking the buffer's language from the list of them.
    Language,
}

/// What a save was in aid of, to be carried on with once it has gone
/// through — and not before, since it may raise a question of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum After {
    Stay,
    Quit,
    Open(PathBuf),
}

/// What unsaved changes stand in the way of.
#[derive(Debug)]
pub enum Blocked {
    Quit,
    /// Leaving with a failure, changes and all.
    Abort,
    /// Another file taking this one's place.
    Open(PathBuf),
    /// What the file holds replacing the changes.
    Reload,
}

/// What answering a question does. Every variant is an action the
/// application carries out as it is, with no question left to ask which
/// one was meant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Save, then carry on with what the save was for.
    Save(After),
    /// Leave the changes behind.
    Quit,
    /// Leave the changes behind and open this file instead.
    Open(PathBuf),
    /// Take in what the file holds now, over the changes.
    Reload,
    /// Write over what another writer put on disk, then carry on.
    Overwrite(After),
    /// Save under this name although a file is there already.
    Replace(PathBuf, After),
    /// Leave with a failure, changes and all.
    Abort,
    /// Carry out a command, as if it had been asked for by its key.
    Run(Command),
}

impl Dialogue {
    /// What to show: a field to type a path into, a question with an
    /// answer on each row, or a list to pick from. `Esc` always means
    /// "never mind".
    pub fn form(&self) -> Form {
        match self {
            Dialogue::Open => field("Open:", ""),
            Dialogue::Name { seed, .. } => field("Save as:", seed),
            Dialogue::Unsaved(_) => self.question("Unsaved changes"),
            Dialogue::Changed { .. } => self.question("File changed on disk"),
            Dialogue::Exists { .. } => self.question("File exists"),
            Dialogue::Palette(_) | Dialogue::Language => Form::List {
                items: self
                    .items()
                    .into_iter()
                    .map(|(label, detail, _)| Item { label, detail })
                    .collect(),
            },
        }
    }

    /// The items of a list: the label, the detail beside it, and what
    /// picking the item does. One list, read both to show the items and to
    /// carry the choice out. A conversation that shows no list has none.
    fn items(&self) -> Vec<(String, String, Answer)> {
        match self {
            // Each command with the key it is bound to beside it.
            Dialogue::Palette(commands) => commands
                .iter()
                .map(|(name, command)| {
                    let key = keymap::key_for(command).map_or(String::new(), |key| key.to_string());
                    ((*name).to_owned(), key, Answer::Run(command.clone()))
                })
                .collect(),
            // Every language, and plain text. Picking one is the command
            // that sets a language by its name.
            Dialogue::Language => language::LANGUAGES
                .iter()
                .chain([&language::PLAIN])
                .map(|language| {
                    let name = language.name.to_owned();
                    let set = ProgramCommand::File(File::SetLanguage(name.clone()));
                    (name, String::new(), Answer::Run(set.into()))
                })
                .collect(),
            Dialogue::Open
            | Dialogue::Name { .. }
            | Dialogue::Unsaved(_)
            | Dialogue::Changed { .. }
            | Dialogue::Exists { .. } => Vec::new(),
        }
    }

    /// What picking the item with this label does, if the list has it.
    pub fn picked(&self, label: &str) -> Option<Answer> {
        self.items()
            .into_iter()
            .find(|(item, _, _)| item == label)
            .map(|(_, _, answer)| answer)
    }

    fn question(&self, text: &str) -> Form {
        Form::Question {
            text: text.to_owned(),
            choices: self
                .choices()
                .into_iter()
                .map(|(key, label, _)| Choice { key, label })
                .collect(),
            dismiss: "Cancel",
            layout: Layout::Rows,
        }
    }

    /// The answers to a question: the key, the label, and what the answer
    /// does. One list, read both to show the question and to carry the
    /// answer out, so that what is offered and what is done cannot come
    /// apart. A conversation waiting for something typed has none.
    fn choices(&self) -> Vec<(char, &'static str, Answer)> {
        match self {
            Dialogue::Open | Dialogue::Name { .. } | Dialogue::Palette(_) | Dialogue::Language => {
                Vec::new()
            }

            Dialogue::Unsaved(Blocked::Quit) => vec![
                ('s', "Save and quit", Answer::Save(After::Quit)),
                ('q', "Quit anyway", Answer::Quit),
            ],
            Dialogue::Unsaved(Blocked::Abort) => vec![('a', "Abort anyway", Answer::Abort)],
            Dialogue::Unsaved(Blocked::Open(path)) => vec![
                (
                    's',
                    "Save and open",
                    Answer::Save(After::Open(path.clone())),
                ),
                ('d', "Discard and open", Answer::Open(path.clone())),
            ],
            Dialogue::Unsaved(Blocked::Reload) => vec![('r', "Reload anyway", Answer::Reload)],

            Dialogue::Changed { saving: None } => vec![('r', "Reload", Answer::Reload)],
            // Asked on the way out as well, when "save and quit" runs into
            // it. Reloading drops what the save was for: the text is new,
            // and has to be looked at first.
            Dialogue::Changed {
                saving: Some(after),
            } => vec![
                ('o', "Overwrite", Answer::Overwrite(after.clone())),
                ('r', "Reload", Answer::Reload),
            ],

            Dialogue::Exists { path, after } => vec![(
                'o',
                "Overwrite",
                Answer::Replace(path.clone(), after.clone()),
            )],
        }
    }

    /// What `key` answers, if it answers anything.
    pub fn answer(&self, key: char) -> Option<Answer> {
        self.choices()
            .into_iter()
            .find(|(choice, _, _)| *choice == key)
            .map(|(_, _, answer)| answer)
    }
}

/// One field for a path. What it opens holding is not selected: the caret
/// stands after it, since a name is more often added to than replaced.
fn field(label: &'static str, seed: &str) -> Form {
    Form::Fields {
        fields: vec![FieldSpec {
            label,
            seed: seed.to_owned(),
            select: false,
        }],
        alternate: false,
    }
}

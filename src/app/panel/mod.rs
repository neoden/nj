//! The strip above the status bar: a form of one kind or another. The
//! kinds are few and know only how they look and which keys they take;
//! what a form is for is known to whoever asked for it.

mod draw;
pub mod field;
pub mod fields;
mod fuzzy;
pub mod picker;
pub mod question;

use crate::form::Form;
use field::Field;
use fields::Fields;
use picker::Picker;
use question::Question;

/// Whose form is in the panel, and so who gets what is typed or answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asker {
    /// The application, for a conversation of its own.
    App,
    /// The editor, at this step of its conversation.
    Editor { step: u64 },
}

/// The strip above the status bar. Whatever is open here owns the keyboard:
/// the keymap binds text commands outside a panel only, and the commands
/// that mean something in both places go to the panel's field first.
#[derive(Debug)]
pub enum Panel {
    /// Fields to be filled in and handed back to whoever asked.
    Fields(Fields),
    /// A question to be answered by one key.
    Question(Question),
    /// A list to pick one item from.
    Picker(Picker),
}

impl Panel {
    /// The panel that shows `form` for `asker`.
    pub fn of(asker: Asker, form: Form) -> Self {
        match form {
            Form::Fields { fields, alternate } => {
                Panel::Fields(Fields::new(asker, fields, alternate))
            }
            Form::Question {
                text,
                choices,
                dismiss,
                layout,
            } => Panel::Question(Question {
                asker,
                text,
                choices,
                dismiss,
                layout,
            }),
            Form::List { items } => Panel::Picker(Picker::new(asker, items)),
        }
    }

    /// Who asked for the form.
    pub fn asker(&self) -> Asker {
        match self {
            Panel::Fields(fields) => fields.asker,
            Panel::Question(question) => question.asker,
            Panel::Picker(picker) => picker.asker,
        }
    }

    /// Includes the rules above and below, which keep the contents off both
    /// the text and the status bar.
    pub fn height(&self) -> usize {
        2 + match self {
            Panel::Fields(fields) => fields.fields.len(),
            Panel::Question(question) => question.rows().len(),
            Panel::Picker(picker) => picker.height(),
        }
    }

    /// Whether the panel has a one-line field that takes what is typed.
    pub fn has_field(&self) -> bool {
        !matches!(self, Panel::Question(_))
    }

    /// The one-line field with the keyboard, for panels that have one.
    pub fn field_mut(&mut self) -> Option<&mut Field> {
        match self {
            Panel::Fields(fields) => fields.field_mut(),
            Panel::Picker(picker) => Some(&mut picker.query),
            Panel::Question(_) => None,
        }
    }
}

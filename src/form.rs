//! What whoever needs input asks the application to show. The application
//! knows how a form looks and which keys it takes; what the form is for is
//! known only to whoever asked, and comes back to them with the answer.

/// A form as its asker needs it shown now. It is stated again after every
/// command, so `step` is what tells a new form from the one already on
/// screen: while the step is the same the application keeps what has been
/// typed, and when it changes the form starts over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub step: u64,
    pub form: Form,
}

/// A form to show in the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Form {
    /// One-line fields, one under another. `Enter` submits them all.
    Fields {
        fields: Vec<FieldSpec>,
        /// Whether `Shift+Enter` submits too, as the other way of two.
        alternate: bool,
    },
    /// A question answered by one key: the text, each answer with its key,
    /// and what `Esc` does.
    Question {
        text: String,
        choices: Vec<Choice>,
        /// What `Esc` is said to do: stop, cancel.
        dismiss: &'static str,
        layout: Layout,
    },
    /// A list to pick one item from, narrowed by what is typed. All the
    /// items are given at once.
    List { items: Vec<Item> },
}

/// One thing to choose from in a list. The label is what is matched and
/// what is chosen; the detail is only shown beside it — the key a command
/// is bound to, say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub detail: String,
}

impl Item {
    pub fn plain(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            detail: String::new(),
        }
    }
}

/// How a question is laid out in the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// All on one row, for a question asked many times in a row.
    Line,
    /// The text on a row of its own and an answer on each row under it.
    Rows,
}

/// One answer to a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The key that gives this answer, as a US layout has it.
    pub key: char,
    pub label: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldSpec {
    pub label: &'static str,
    /// What the field holds when it opens.
    pub seed: String,
    /// Whether the seed is selected, so that typing replaces it — a query
    /// offered again — or the caret stands after it, to be added to — a
    /// file's name.
    pub select: bool,
}

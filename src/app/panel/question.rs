use super::Asker;
use crate::form::{Choice, Layout};

/// A question answered by one key. What the answers do is the asker's;
/// here is only how it looks and which keys it takes.
#[derive(Debug)]
pub struct Question {
    pub asker: Asker,
    pub text: String,
    pub choices: Vec<Choice>,
    /// What `Esc` is said to do.
    pub dismiss: &'static str,
    pub layout: Layout,
}

impl Question {
    /// Whether `key` gives one of the answers.
    pub fn takes(&self, key: char) -> bool {
        self.choices.iter().any(|choice| choice.key == key)
    }

    /// The rows the question takes, as text. Height and drawing read the
    /// same list, so they cannot disagree.
    pub fn rows(&self) -> Vec<String> {
        match self.layout {
            Layout::Line => vec![self.line()],
            Layout::Rows => self.stacked(),
        }
    }

    /// The question and its keys on one row.
    fn line(&self) -> String {
        let answers: String = self
            .choices
            .iter()
            .map(|choice| format!("   {} {}", choice.key, choice.label))
            .collect();
        format!(" {}{answers}   esc {}", self.text, self.dismiss)
    }

    /// The question and its answers, one per row, with the labels lined up.
    fn stacked(&self) -> Vec<String> {
        let answers: Vec<(String, &str)> = self
            .choices
            .iter()
            .map(|choice| (choice.key.to_string(), choice.label))
            .chain([("esc".to_owned(), self.dismiss)])
            .collect();

        let keys = answers
            .iter()
            .map(|(key, _)| key.chars().count())
            .max()
            .unwrap_or(0);

        [format!(" {}", self.text)]
            .into_iter()
            .chain(
                answers
                    .iter()
                    .map(|(key, label)| format!("   {key:keys$}   {label}")),
            )
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(layout: Layout) -> Question {
        Question {
            asker: Asker::App,
            text: "Replace with \"b\"?".to_owned(),
            choices: vec![
                Choice {
                    key: 'y',
                    label: "Replace",
                },
                Choice {
                    key: 'n',
                    label: "Skip",
                },
            ],
            dismiss: "Stop",
            layout,
        }
    }

    #[test]
    fn a_question_on_one_line_has_its_keys_beside_it() {
        let question = question(Layout::Line);
        assert_eq!(
            question.rows(),
            [" Replace with \"b\"?   y Replace   n Skip   esc Stop"]
        );
        assert!(question.takes('n'));
        assert!(!question.takes('a'));
    }

    #[test]
    fn a_question_in_rows_lines_its_labels_up() {
        assert_eq!(
            question(Layout::Rows).rows(),
            [
                " Replace with \"b\"?",
                "   y     Replace",
                "   n     Skip",
                "   esc   Stop",
            ]
        );
    }
}

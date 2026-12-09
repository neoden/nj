use super::Asker;
use super::field::Field;
use crate::form::FieldSpec;

/// One-line fields, one under another, that whoever asked for them gets
/// back filled in. `Enter` submits them; what that means is the asker's.
#[derive(Debug)]
pub struct Fields {
    pub asker: Asker,
    pub fields: Vec<Field>,
    /// Which of them has the keyboard.
    pub focused: usize,
    /// Whether `Shift+Enter` submits too.
    pub alternate: bool,
}

impl Fields {
    pub fn new(asker: Asker, specs: Vec<FieldSpec>, alternate: bool) -> Self {
        let fields = specs
            .into_iter()
            .map(|spec| {
                let mut field = Field {
                    label: spec.label,
                    ..Field::default()
                };
                field.insert(&spec.seed);
                if spec.select {
                    field.select_all();
                }
                field
            })
            .collect();
        Self {
            asker,
            fields,
            focused: 0,
            alternate,
        }
    }

    pub fn field_mut(&mut self) -> Option<&mut Field> {
        self.fields.get_mut(self.focused)
    }

    /// The keyboard goes to the next field, and from the last to the first.
    pub fn focus_next(&mut self) {
        self.focused = (self.focused + 1) % self.fields.len().max(1);
    }

    /// What the fields hold, top to bottom.
    pub fn values(&self) -> Vec<String> {
        self.fields.iter().map(Field::contents).collect()
    }
}

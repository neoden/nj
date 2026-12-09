//! The panel drawing itself: a rule above, a rule below, and between them
//! the rows of whichever form is open.

use super::Panel;
use super::field::Field;
use super::picker::Picker;
use crate::canvas::line::{LineHighlight, draw_row};
use crate::canvas::style::{CellStyle, Ink, Mark};
use crate::canvas::{Canvas, pad};
use crate::text::layout;

/// A panel holds one-line strings rather than code, so a tab in one of
/// them is worth a single column.
const TAB_WIDTH: usize = 1;

impl Panel {
    /// Fills the canvas it is given, which is the rows the screen granted
    /// the panel: not always as many as it asked for, so what does not fit
    /// between the rules is left out.
    pub fn draw(&self, canvas: &mut Canvas) {
        let width = canvas.width();
        let Some(body) = canvas.height().checked_sub(2).filter(|body| *body > 0) else {
            return;
        };
        rule(canvas, 0);
        match self {
            Panel::Fields(fields) => {
                for (row, field) in fields.fields.iter().take(body).enumerate() {
                    draw_field(canvas, field, row == fields.focused, 1 + row);
                }
            }
            Panel::Question(question) => {
                for (row, line) in question.rows().iter().take(body).enumerate() {
                    canvas.put_str(0, 1 + row, &pad(line, width), CellStyle::default());
                }
            }
            Panel::Picker(picker) => draw_picker(canvas, picker, body),
        }
        rule(canvas, body + 1);
    }
}

fn rule(canvas: &mut Canvas, y: usize) {
    let line = "─".repeat(canvas.width());
    canvas.put_str(0, y, &line, CellStyle::of(Ink::Rule));
}

/// The query sits at the bottom, right above the lower rule, and the list
/// grows upwards from it. That way neither the field nor the best candidate
/// moves as the list changes size.
fn draw_picker(canvas: &mut Canvas, picker: &Picker, height: usize) {
    let width = canvas.width();
    // The query keeps the bottom row; candidates take what is left of a strip
    // that may be shorter than the list, best matches nearest the query.
    let rows = picker.visible(height - 1).count();

    for (row, (index, candidate)) in picker.visible(rows).enumerate() {
        let style = CellStyle::marked(match index == picker.selected {
            true => Mark::Selected,
            false => Mark::None,
        });
        // Indented to line up with the text of the query below; the detail,
        // if any, sits at the right edge with the same space the status bar
        // keeps there.
        let y = rows - row;
        let line = pad(&format!("   {}", candidate.label), width);
        canvas.put_str(0, y, &line, style);
        if !candidate.detail.is_empty() {
            let detail = format!("{} ", candidate.detail);
            let columns = layout::line_width(&detail, TAB_WIDTH);
            if let Some(at) = width.checked_sub(columns) {
                canvas.put_str(at, y, &detail, style);
            }
        }
    }

    draw_field(canvas, &picker.query, true, 1 + rows);
}

/// A field is a one-line text drawn through a window, the way a row of the
/// text is, with the window sliding so that the caret stays in it. The
/// caret and the selection are painted by us, since the terminal's own
/// cursor stays hidden everywhere in this editor.
fn draw_field(canvas: &mut Canvas, field: &Field, active: bool, y: usize) {
    let width = canvas.width();
    let contents = field.contents();
    let label = format!(" {} ", field.label);
    let offset = layout::line_width(&label, TAB_WIDTH).min(width);
    canvas.put_str(0, y, &pad(&label, offset), CellStyle::default());

    let room = width - offset;
    let column_of = |byte| layout::column_of_byte(&contents, byte, TAB_WIDTH);
    let caret = column_of(field.cursor);
    let left = (caret + 1).saturating_sub(room);

    let selection = field.selection();
    let highlight = match active {
        true => LineHighlight::field(caret, column_of(selection.start)..column_of(selection.end)),
        false => LineHighlight::default(),
    };
    draw_row(
        canvas,
        offset,
        y,
        left..left + room,
        (&contents, 0),
        TAB_WIDTH,
        &highlight,
    );
}

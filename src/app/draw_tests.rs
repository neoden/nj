//! What the application draws: the whole frame on a grid, read back cell
//! by cell. How a frame reaches the terminal is `term::render`.

use super::*;
use crate::canvas::style::{CellStyle, Ink, Mark};
use crate::text::Text;
use crate::text::movement::{Direction, Motion};
use crate::text::selection::Selection;

/// The columns the line numbers take in a file of a few lines: one digit
/// and a blank.
const GUTTER: usize = 2;

fn app_of(content: &str, width: usize, height: usize) -> App {
    let mut app = App::new(Buffer::from_text(Text::from_str(content)));
    app.resize(width, height);
    app
}

/// The command that hands `input` to the field of the open panel.
fn in_field(input: TextInput) -> PanelCommand {
    PanelCommand::Input(input)
}

fn drawn(app: &App, width: usize, height: usize) -> Grid {
    let mut grid = Grid::new(width, height);
    app.draw(&mut grid);
    grid
}

fn style_at(grid: &Grid, x: usize, y: usize) -> CellStyle {
    grid.cell(x, y).unwrap().style
}

#[test]
#[cfg(feature = "rust")]
fn tokens_colour_the_text_under_the_marks() {
    let mut buffer = Buffer::from_text(Text::from_str("fn main() {}\n"));
    buffer.set_language(crate::buffer::language::detect(std::path::Path::new(
        "x.rs",
    )));
    let mut app = App::new(buffer);
    // The tree is parsed by a job.
    app.finish_jobs();
    app.resize(80, 3);
    let grid = drawn(&app, 80, 3);

    // `fn` is a keyword on the current line, under the cursor's mark too.
    assert_eq!(
        style_at(&grid, GUTTER, 0),
        CellStyle {
            ink: Ink::Keyword,
            mark: Mark::Cursor,
            ..CellStyle::default()
        }
    );
    assert_eq!(
        style_at(&grid, GUTTER + 1, 0),
        CellStyle {
            ink: Ink::Keyword,
            mark: Mark::CurrentLine,
            ..CellStyle::default()
        }
    );
    assert_eq!(style_at(&grid, GUTTER + 3, 0).ink, Ink::Function);
    assert_eq!(style_at(&grid, GUTTER + 7, 0).ink, Ink::Text);
}

/// The window a row is drawn through follows the editor's scrolling: with
/// four columns for the text and the cursor past the `h`, the row shows
/// the end of the line and the cell the cursor stands on.
#[test]
fn a_scrolled_editor_draws_the_line_from_its_left_column() {
    let mut app = app_of("abcdefgh\n", 6, 3);
    app.execute(EditorCommand::Move {
        motion: Motion::LineEdge(Direction::Forward),
        extend: false,
    });
    let grid = drawn(&app, 6, 3);

    assert_eq!(grid.row_text(0), "1 fgh ");
    assert_eq!(style_at(&grid, 5, 0), CellStyle::marked(Mark::Cursor));
}

#[test]
fn a_caret_and_a_selection_style_their_cells() {
    let mut app = app_of("hello", 80, 5);
    app.execute(EditorCommand::SetSelections(
        Selection {
            anchor: 1,
            head: 3,
            goal_column: None,
        }
        .into(),
    ));
    let grid = drawn(&app, 80, 5);

    let styles: Vec<_> = (0..5)
        .map(|column| style_at(&grid, GUTTER + column, 0))
        .collect();
    assert_eq!(
        styles,
        [
            CellStyle::default(),
            CellStyle::marked(Mark::Selected),
            CellStyle::marked(Mark::Selected),
            CellStyle::marked(Mark::Cursor),
            CellStyle::default(),
        ]
    );
}

#[test]
fn the_text_starts_at_the_left_edge_with_the_status_bar_on_the_last_row() {
    let app = app_of("hello\n", 200, 4);

    let grid = drawn(&app, 200, 4);
    assert!(grid.row_text(0).starts_with("1 hello"));
    assert!(grid.row_text(1).starts_with("2 "));
    assert_eq!(grid.row_text(2).trim(), "");
    assert!(grid.row_text(3).trim_end().ends_with("2 lines · 1:1"));
    assert_eq!(style_at(&grid, 0, 3), CellStyle::of(Ink::Status));
}

/// The loop resizes before it draws, but nothing else guarantees the
/// order: an application that has not divided a screen yet has no area
/// for anything, draws nothing, and must not fall over doing so.
#[test]
fn a_frame_can_be_drawn_before_the_first_resize() {
    let app = App::new(Buffer::from_text(Text::from_str("one\n")));
    let grid = drawn(&app, 30, 3);
    assert!((0..3).all(|y| grid.row_text(y).trim().is_empty()));
}

#[test]
fn only_the_current_line_paints_its_gutter() {
    let app = app_of("one\ntwo\n", 80, 5);
    let grid = drawn(&app, 80, 5);

    assert_eq!(
        style_at(&grid, 0, 0),
        CellStyle {
            ink: Ink::Gutter,
            mark: Mark::CurrentLine,
            ..CellStyle::default()
        }
    );
    assert_eq!(style_at(&grid, 2, 0), CellStyle::marked(Mark::Cursor));
    assert_eq!(style_at(&grid, 3, 0), CellStyle::marked(Mark::CurrentLine));
    assert_eq!(style_at(&grid, 0, 1), CellStyle::of(Ink::Gutter));
    assert_eq!(style_at(&grid, 3, 1), CellStyle::default());
}

#[test]
fn a_prompt_takes_its_rows_from_the_text_and_carries_its_caret() {
    let mut app = app_of("one\ntwo\n", 40, 8);
    app.execute(EditorCommand::Find);
    app.execute(in_field(TextInput::Insert("tw".to_owned())));
    // `Enter` starts the search and closes the strip; opened again, it
    // holds the hit that is selected.
    app.execute(PanelCommand::Submit { alternate: false });
    app.execute(EditorCommand::Find);
    app.resize(40, 8);
    let grid = drawn(&app, 40, 8);

    assert!(grid.row_text(4).starts_with("───"));
    assert_eq!(style_at(&grid, 0, 4), CellStyle::of(Ink::Rule));
    assert!(grid.row_text(5).starts_with(" Find: tw"));
    assert_eq!(style_at(&grid, 9, 5), CellStyle::marked(Mark::Cursor));
    assert!(grid.row_text(6).starts_with("───"));
    // A search going on reports in the left half of the status bar.
    assert!(grid.row_text(7).starts_with(" 1/1 "));
    assert_eq!(style_at(&grid, 0, 7), CellStyle::of(Ink::Status));

    // The hit the search landed on is selected in the text above.
    assert_eq!(style_at(&grid, 2, 1), CellStyle::marked(Mark::Selected));
}

/// A field slides under its caret, as the text does: what is typed past
/// the right edge stays in view with the caret on the last column.
#[test]
fn a_field_longer_than_the_strip_keeps_its_caret_in_view() {
    let mut app = app_of("one\n", 20, 8);
    app.execute(EditorCommand::Find);
    app.execute(in_field(TextInput::Insert(
        "abcdefghijklmnopqrstuvwxyz".to_owned(),
    )));
    app.resize(20, 8);
    let grid = drawn(&app, 20, 8);

    assert_eq!(grid.row_text(5), " Find: opqrstuvwxyz ");
    assert_eq!(style_at(&grid, 19, 5), CellStyle::marked(Mark::Cursor));

    app.execute(in_field(TextInput::Move {
        motion: Motion::LineEdge(Direction::Backward),
        extend: false,
    }));
    let grid = drawn(&app, 20, 8);
    assert_eq!(grid.row_text(5), " Find: abcdefghijklm");
    assert_eq!(style_at(&grid, 7, 5), CellStyle::marked(Mark::Cursor));
}

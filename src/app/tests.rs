//! The application's own tests: what each command does, driven through the
//! methods that implement it. What a key means, and what the screen shows,
//! is `tests/scenarios`.

use super::*;
use crate::editor::occurrences::MAX_CURSORS;
use crate::text::Text;
use crate::text::selection::{Selection, SelectionSet};

fn app(content: &str, offset: usize) -> App {
    let mut app = App::new(Buffer::from_text(Text::from_str(content)));
    app.resize(80, 25);
    select(&mut app, SelectionSet::single(offset));
    app
}

/// Starting a test from a known place is a command like any other.
fn select(app: &mut App, selections: impl Into<SelectionSet>) {
    app.execute(EditorCommand::SetSelections(selections.into()));
}

fn select_range(app: &mut App, anchor: usize, head: usize) {
    select(
        app,
        Selection {
            anchor,
            head,
            goal_column: None,
        },
    );
}

#[test]
fn selections_from_outside_are_snapped_into_the_text() {
    let mut app = app("aф", 0);
    select_range(&mut app, 2, 99);
    assert_eq!(ranges(&app), [1..3]);
}

fn ranges(app: &App) -> Vec<std::ops::Range<usize>> {
    app.editor
        .selections()
        .iter()
        .map(Selection::range)
        .collect()
}

/// Types into the field of the open panel, a character at a time, as the
/// keyboard does.
fn type_into_field(app: &mut App, typed: &str) {
    for character in typed.chars() {
        let input = TextInput::Insert(character.to_string());
        app.execute(PanelCommand::Input(input));
    }
}

/// A list has everything in it from the moment it opens: nothing arrives
/// later, so the first frame shows it whole.
#[test]
fn a_picker_opens_with_all_its_candidates() {
    let mut app = app("", 0);
    app.execute(ProgramCommand::PickLanguage);
    let Some(Panel::Picker(picker)) = &app.panel else {
        panic!("a picker is open");
    };
    // Every language, and plain text.
    assert_eq!(picker.total(), language::LANGUAGES.len() + 1);
    assert_eq!(picker.matched(), picker.total());
}

/// A prompt opened over a picker — reachable through a command, if not a
/// key — takes its place.
#[test]
fn a_prompt_replaces_whatever_panel_was_open() {
    let mut app = app("", 0);
    app.execute(ProgramCommand::PickLanguage);
    assert!(matches!(app.panel(), Some(Panel::Picker(_))));

    app.execute(EditorCommand::GoToLine);
    assert!(matches!(app.panel(), Some(Panel::Fields(_))));
}

fn scratch_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("nj-{}-{name}", std::process::id()))
}

/// A reload ends a replacement that was asking about the old text. Both
/// are said: that the file was read again, and how far the replacement
/// got.
#[test]
fn a_reload_says_what_the_editor_said_about_it_too() {
    let path = scratch_path("reload-says");
    std::fs::write(&path, "one one\n").unwrap();

    let mut app = app("", 0);
    app.execute(ProgramCommand::File(File::Open(path.clone())));
    app.execute(EditorCommand::Replace);
    type_into_field(&mut app, "one");
    app.execute(PanelCommand::NextField);
    type_into_field(&mut app, "two");
    app.execute(PanelCommand::Submit { alternate: false });
    assert!(matches!(app.panel(), Some(Panel::Question(_))));

    std::fs::write(&path, "one one and more\n").unwrap();
    app.execute(ProgramCommand::File(File::Reload));

    assert!(app.panel().is_none());
    assert_eq!(
        app.message.as_deref(),
        Some("Reloaded from disk · Replaced 0")
    );

    let _ = std::fs::remove_file(&path);
}

/// What the frame cannot show: the file is watched from the moment it is
/// opened, and opening another lets the watcher go.
#[test]
fn opening_another_file_lets_the_watcher_go() {
    let path = scratch_path("open");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    let other = scratch_path("open-other");
    std::fs::write(&other, "other\n").unwrap();

    let mut app = app("", 0);
    app.execute(ProgramCommand::File(File::Open(path.clone())));
    let watcher = app.watcher.unwrap();
    assert!(app.jobs.is_live(watcher));

    app.execute(ProgramCommand::File(File::Open(other.clone())));
    assert!(!app.jobs.is_live(watcher));

    // What the watcher had already sent is about a buffer that is gone,
    // and is dropped.
    std::fs::write(&path, "one\ntwo\nand more\n").unwrap();
    app.receive(Report::FileChanged);
    assert!(app.panel().is_none());

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&other);
}

/// A signal is the one exit that does not ask: there is nobody to ask. It
/// ends as a quit, so what was last saved is what stands.
#[test]
fn a_termination_quits_without_asking_whatever_is_unsaved() {
    let mut dirty = app("text", 0);
    dirty.execute(EditorCommand::Type("!".to_owned()));
    dirty.terminate();

    assert_eq!(dirty.exit(), Some(Exit::Quit));
    assert!(dirty.panel.is_none());
}

/// P10: a cursor on each of a hundred thousand hits is not a selection
/// anyone can edit with, so neither command makes one.
#[test]
fn too_many_hits_are_refused_rather_than_partly_selected() {
    let mut over = app(&"x ".repeat(MAX_CURSORS + 1), 0);

    over.execute(EditorCommand::NextOccurrence);
    assert_eq!(ranges(&over), [0..1]);
    over.execute(EditorCommand::AllOccurrences);
    assert_eq!(ranges(&over), [0..1]);
    assert!(over.message.as_deref().unwrap().starts_with("More than"));

    over.execute(EditorCommand::Find);
    type_into_field(&mut over, "x");
    over.execute(PanelCommand::Submit { alternate: false });
    assert_eq!(over.message.as_deref(), None);
    over.execute(EditorCommand::AllOccurrences);
    assert_eq!(over.editor.selections().len(), 1);
    assert!(over.message.as_deref().unwrap().starts_with("More than"));
    // Refused, so the search was not used up.
    assert!(over.editor_context().contains(EditorContext::SEARCHING));

    // One fewer and the command goes through.
    let mut under = app(&"x ".repeat(MAX_CURSORS), 0);
    under.execute(EditorCommand::NextOccurrence);
    under.execute(EditorCommand::AllOccurrences);
    assert_eq!(under.editor.selections().len(), MAX_CURSORS);
}

/// The editor says after every command which form it needs. While that is
/// the form on screen, what has been typed into it stays.
#[test]
fn what_is_typed_stays_while_the_editor_needs_the_same_form() {
    let mut app = app("one\ntwo\nthree", 0);
    app.execute(EditorCommand::GoToLine);
    type_into_field(&mut app, "3");

    app.execute(EditorCommand::Scroll(1));
    let Some(Panel::Fields(fields)) = app.panel() else {
        panic!("the line number field is open");
    };
    assert_eq!(fields.values(), ["3"]);
}

/// The editor's word is the one record of whether a form of its is open.
/// When a question of the application's takes the form's place the editor
/// is told, and no later reply of its brings the form back.
#[test]
fn a_question_over_the_editors_form_ends_its_conversation() {
    let mut app = app("text", 0);
    app.execute(EditorCommand::Type("!".to_owned()));
    app.execute(EditorCommand::GoToLine);
    assert!(matches!(app.panel(), Some(Panel::Fields(_))));

    app.execute(ProgramCommand::Quit);
    assert_eq!(app.asker(), Some(Asker::App));
    app.execute(EditorCommand::Scroll(1));
    assert_eq!(app.asker(), Some(Asker::App));
}

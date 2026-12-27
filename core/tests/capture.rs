//! Quick capture: a todo onto `todo.md` or a note into the Inbox of the
//! default Space, as `docs/space-format/tasks.md`'s "Quick capture" says. Never
//! writes over a Page.

mod support;

use jiff::civil::Date;
use slate_core::capture::Capture;
use slate_core::pages::Author;
use support::{TempSpace, block, page_of};

const TODAY: &str = "2026-12-24";

fn today() -> Date {
    TODAY.parse().unwrap()
}

#[test]
fn capture_note() {
    let id = "capture-note";
    let env = TempSpace::new();
    let spaces = env.spaces();

    let note = Capture::Note("Plan a CSV import for the budget app".into());
    assert_eq!(
        spaces.capture_target(&note).unwrap(),
        ("notes".to_string(), page_of(id))
    );
    let written = spaces.capture(&note, Author::User, today()).unwrap();

    assert_eq!(written.space(), "notes");
    assert_eq!(written.path(), page_of(id));
    assert_eq!(env.contents(&page_of(id)), block(id, "After"));
}

#[test]
fn capture_note_name_taken() {
    let id = "capture-note-name-taken";
    let env = TempSpace::new();
    env.put("Inbox/book-dentist.md", "# Mine\n");
    let spaces = env.spaces();

    let note = Capture::Note("Book dentist!".into());
    assert_eq!(spaces.capture_target(&note).unwrap().1, page_of(id));
    spaces.capture(&note, Author::User, today()).unwrap();
    // Twice: the next free name.
    let again = spaces.capture(&note, Author::User, today()).unwrap();

    assert_eq!(env.contents("Inbox/book-dentist.md"), "# Mine\n");
    assert_eq!(env.contents(&page_of(id)), block(id, "After"));
    assert_eq!(again.path(), "Inbox/book-dentist-3.md");
}

#[test]
fn a_long_note_is_named_by_its_first_words_and_one_with_no_letters_is_a_note() {
    let env = TempSpace::new();
    let spaces = env.spaces();
    let long = Capture::Note(
        "Look into why the watcher misses renames made by git checkout on big repos".into(),
    );
    assert_eq!(
        spaces.capture_target(&long).unwrap().1,
        "inbox/look-into-why-the-watcher-misses-renames-made-by.md"
    );
    assert_eq!(
        spaces
            .capture_target(&Capture::Note("!!!".into()))
            .unwrap()
            .1,
        "inbox/note.md"
    );
}

#[test]
fn a_captured_todo_is_added_to_the_default_spaces_todo_md() {
    let env = TempSpace::with(&["work", "home"]);
    env.put("todo.md", &block("todo-add", "Before"));
    let spaces = env.spaces();

    let todo = Capture::Todo("  Call the bank ".into());
    assert_eq!(
        spaces.capture_target(&todo).unwrap(),
        ("work".to_string(), "todo.md".to_string())
    );
    let written = spaces.capture(&todo, Author::User, today()).unwrap();

    assert_eq!(written.path(), "todo.md");
    assert_eq!(env.contents("todo.md"), block("todo-add", "After"));
    assert!(!env.dir_of("home").join("todo.md").exists());
}

#[test]
fn empty_or_multi_line_text_is_refused_and_nothing_is_written() {
    let env = TempSpace::new();
    let spaces = env.spaces();

    for capture in [
        Capture::Todo("  ".into()),
        Capture::Note("".into()),
        Capture::Note("two\nlines".into()),
    ] {
        assert!(spaces.capture(&capture, Author::User, today()).is_err());
        assert!(spaces.capture_target(&capture).is_err());
    }
    assert_eq!(std::fs::read_dir(env.dir()).unwrap().count(), 0);
}

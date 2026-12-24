//! Ticking and unticking a task line by its line number (what the app's
//! preview does), through the core API on temp dirs. A Card gets its Done
//! date; a plain task only has its box changed. Only that line changes.

mod support;

use jiff::civil::Date;
use slate_core::cards::{CardError, ToggledTask};
use slate_core::pages::Author;
use support::{TempSpace, block};

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

fn toggle(env: &TempSpace, line: usize, text: &str, today: &str) -> Result<ToggledTask, CardError> {
    env.spaces()
        .get(None)
        .unwrap()
        .toggle_task("page.md", line, text, Author::User, day(today))
}

/// Puts `before` as `page.md`, toggles line `line` and checks the file (and
/// the returned text) is then exactly `after`.
fn assert_toggle(before: &str, line: usize, today: &str, after: &str, done: bool) {
    let env = TempSpace::new();
    env.put("page.md", before);
    let text = before.lines().nth(line - 1).unwrap();

    let toggled = toggle(&env, line, text, today).unwrap();

    assert_eq!(env.contents("page.md"), after);
    assert_eq!(toggled.text, after);
    assert_eq!(toggled.done, done);
    assert_eq!(toggled.written.path(), "page.md");
    assert_eq!(toggled.written.by(), &Author::User);
}

#[test]
fn ticking_a_card_adds_its_done_date() {
    let id = "done-tick-adds-date";
    assert_toggle(
        &block(id, "Before"),
        1,
        "2026-01-16",
        &block(id, "After"),
        true,
    );
}

#[test]
fn unticking_a_card_removes_its_done_date() {
    let id = "done-untick-removes-date";
    assert_toggle(
        &block(id, "Before"),
        1,
        "2026-01-16",
        &block(id, "After"),
        false,
    );
}

#[test]
fn a_plain_task_only_has_its_box_changed() {
    let before = "# List\n\n- [ ] milk\n- [ ] eggs [note: free range]\n  * [X] bread\n";
    assert_toggle(
        before,
        4,
        "2026-01-16",
        "# List\n\n- [ ] milk\n- [x] eggs [note: free range]\n  * [X] bread\n",
        true,
    );
    assert_toggle(
        before,
        5,
        "2026-01-16",
        "# List\n\n- [ ] milk\n- [ ] eggs [note: free range]\n  * [ ] bread\n",
        false,
    );
}

#[test]
fn line_numbers_count_the_frontmatter_and_crlf_endings_are_kept() {
    let before =
        "---\r\nuid: k3f9x2qa\r\n---\r\n* [ ] Ship [status: in-progress]\r\n+ [ ] plain\r\n";
    assert_toggle(
        before,
        4,
        "2026-12-24",
        "---\r\nuid: k3f9x2qa\r\n---\r\n* [x] Ship [status: in-progress] [done: 2026-12-24]\r\n+ [ ] plain\r\n",
        true,
    );
    assert_toggle(
        before,
        5,
        "2026-12-24",
        "---\r\nuid: k3f9x2qa\r\n---\r\n* [ ] Ship [status: in-progress]\r\n+ [x] plain\r\n",
        true,
    );
}

#[test]
fn a_line_that_has_changed_since_it_was_read_is_refused() {
    let env = TempSpace::new();
    let before = "- [ ] milk\n- [ ] eggs\n";
    env.put("page.md", before);

    let err = toggle(&env, 2, "- [ ] milk", "2026-01-16").unwrap_err();

    assert!(matches!(err, CardError::Changed { line: 2, .. }), "{err}");
    assert_eq!(env.contents("page.md"), before);
}

#[test]
fn a_line_that_isnt_a_task_is_refused() {
    let env = TempSpace::new();
    let before = "# List\n\n```\n- [ ] in code\n```\n";
    env.put("page.md", before);

    for (line, text) in [(1, "# List"), (4, "- [ ] in code"), (9, "")] {
        let err = toggle(&env, line, text, "2026-01-16").unwrap_err();
        assert!(
            matches!(err, CardError::NotATask { .. }),
            "line {line}: {err}"
        );
        assert!(err.to_string().contains("isn't a task"), "{err}");
    }
    assert_eq!(env.contents("page.md"), before);
}

#[test]
fn a_grill_rounds_questions_are_answered_not_ticked() {
    let env = TempSpace::new();
    let round = block("grill-round", "Input");
    env.put("grill/round-01.md", &round);
    let (line, text) = round
        .lines()
        .enumerate()
        .find(|(_, l)| l.starts_with("* [ ]"))
        .map(|(i, l)| (i + 1, l.to_string()))
        .unwrap();

    let err = env
        .spaces()
        .get(None)
        .unwrap()
        .toggle_task(
            "grill/round-01.md",
            line,
            &text,
            Author::User,
            day("2026-01-16"),
        )
        .unwrap_err();

    assert!(matches!(err, CardError::GrillRound { .. }), "{err}");
    assert_eq!(env.contents("grill/round-01.md"), round);
}

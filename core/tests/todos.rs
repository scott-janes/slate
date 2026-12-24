//! Personal todos: `todo.md` task lines as Cards, `status: todo`, due
//! dates, today's list, adding a todo and making a plan from one, read and
//! written as `docs/space-format.md`'s examples say. The clock is the
//! `today` argument.

mod support;

use jiff::civil::Date;
use slate_core::cards::{Card, CardFilter, parse};
use support::{block, page_of};

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

/// (title, status, group, personal) of each Card.
fn summary(cards: &[Card]) -> Vec<(&str, &str, Option<&str>, bool)> {
    cards
        .iter()
        .map(|c| {
            (
                c.title.as_str(),
                c.status.as_str(),
                c.group.as_deref(),
                c.personal(),
            )
        })
        .collect()
}

#[test]
fn todo_list() {
    let id = "todo-list";
    let cards = parse("notes", &page_of(id), &block(id, "Input"));

    assert_eq!(
        summary(&cards),
        [
            ("Book dentist", "todo", Some("Todo"), true),
            ("Fix the gate", "todo", Some("Home"), true),
            ("Buy milk", "todo", Some("Home"), true),
            ("Paint the shed", "in-progress", Some("Home"), true),
            ("Draft slate modes plan", "todo", Some("Work"), true),
        ]
    );
    assert_eq!(cards[1].priority, Some(1));
    assert!(cards[2].done);
    assert_eq!(cards[2].done_date, Some(day("2026-01-15")));
    assert_eq!(cards[4].project.as_deref(), Some("slate"));
    assert_eq!(cards[0].agent, "claude");
    assert_eq!(cards[0].kind, None);
}

#[test]
fn todo_status_elsewhere() {
    let id = "todo-status-elsewhere";
    let text = format!("---\ntype: plan\n---\n{}", block(id, "Input"));
    let cards = parse("notes", &page_of(id), &text);

    assert_eq!(
        summary(&cards),
        [
            ("Ask Sam about the jump host", "todo", None, true),
            ("Grill the auth flow", "awaiting-you", None, false),
        ]
    );
    let today = day("2026-01-16");
    let personal = |p| CardFilter {
        personal: Some(p),
        ..Default::default()
    };
    assert!(personal(true).matches(&cards[0], today));
    assert!(!personal(true).matches(&cards[1], today));
    assert!(personal(false).matches(&cards[1], today));
}

#[test]
fn todo_list_only_at_root() {
    let id = "todo-list-only-at-root";
    assert!(parse("notes", &page_of(id), &block(id, "Input")).is_empty());
}

#[test]
fn todo_list_tasks_in_code_are_not_cards_and_a_heading_in_code_is_no_group() {
    let text = "* [ ] Before\n```\n# Not a group\n* [ ] In code\n```\n* [ ] After\n";

    let cards = parse("notes", "todo.md", text);

    assert_eq!(
        summary(&cards),
        [
            ("Before", "todo", None, true),
            ("After", "todo", None, true)
        ]
    );
}

#[test]
fn a_due_date_is_read_and_anything_else_is_none() {
    let cards = parse(
        "notes",
        "todo.md",
        "* [ ] A [due: 2026-01-17]\n* [ ] B [due: soon]\n",
    );

    assert_eq!(cards[0].due, Some(day("2026-01-17")));
    assert_eq!(cards[1].due, None);
}

#[test]
fn a_todo_serialises_as_personal_with_its_group_and_due_date() {
    let cards = parse("notes", "todo.md", "## Home\n* [ ] A [due: 2026-01-17]\n");

    let json = serde_json::to_value(&cards[0]).unwrap();

    assert_eq!(json["personal"], true);
    assert_eq!(json["group"], "Home");
    assert_eq!(json["due"], "2026-01-17");
    assert_eq!(json["status"], "todo");
}

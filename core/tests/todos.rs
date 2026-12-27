//! Personal todos: `todo.md` task lines as Cards, `status: todo`, due
//! dates, today's list, adding a todo and making a plan from one, read and
//! written as `docs/space-format/tasks.md`'s examples say. The clock is the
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

// --- On a Space: today's list, edits, adding and making a plan -------------

use slate_core::cards::CardEdit;
use slate_core::pages::Author;
use support::TempSpace;

const TODAY: &str = "2026-01-16";

fn notes(env: &TempSpace) -> slate_core::spaces::Space {
    env.spaces().get(None).unwrap().clone()
}

fn titles(cards: &[Card]) -> Vec<&str> {
    cards.iter().map(|c| c.title.as_str()).collect()
}

/// The first Card on `path` of the default Space.
fn first_card(env: &TempSpace, path: &str) -> Card {
    parse("notes", path, &env.contents(path)).remove(0)
}

#[test]
fn todo_today() {
    let env = TempSpace::new();
    env.put("todo.md", &block("todo-today", "Input"));
    env.put(
        "projects/aeris/plan.md",
        "* [ ] Ask Sam [status: todo]\n* [ ] Agent thing [status: awaiting-you]\n",
    );

    let todos = notes(&env).todos(day(TODAY)).unwrap();

    assert_eq!(todos.space, "notes");
    assert_eq!(todos.path, "todo.md");
    assert_eq!(
        titles(&todos.today),
        ["Book dentist", "Renew passport", "Call the bank", "Ask Sam"],
        "todo.md first, then other personal Cards"
    );
    assert_eq!(
        titles(&todos.upcoming),
        ["Water the plants", "Plan the trip"]
    );
    assert_eq!(titles(&todos.done_today), ["Buy milk"]);
}

#[test]
fn every_spaces_todos_in_config_order_skipping_missing_folders() {
    let env = TempSpace::with(&["notes", "work", "gone"]);
    std::fs::remove_dir(env.dir_of("gone")).unwrap();
    env.put_in("work", "todo.md", "* [ ] Work todo\n");

    let lists = env.spaces().todos(day(TODAY)).unwrap();

    let got: Vec<(&str, Vec<&str>)> = lists
        .iter()
        .map(|l| (l.space.as_str(), titles(&l.today)))
        .collect();
    assert_eq!(got, [("notes", vec![]), ("work", vec!["Work todo"])]);
}

fn push(before: &str, after: &str) {
    let env = TempSpace::new();
    env.put("todo.md", &format!("# Todo\n\n{before}* [ ] Other\n"));
    let card = parse("notes", "todo.md", &env.contents("todo.md")).remove(0);

    let pushed = notes(&env)
        .push_to_tomorrow(&card.id(), Author::User, day(TODAY))
        .unwrap();

    assert_eq!(
        env.contents("todo.md"),
        format!("# Todo\n\n{after}* [ ] Other\n")
    );
    assert_eq!(pushed.card.due, Some(day("2026-01-17")));
}

#[test]
fn due_push_adds() {
    push(
        &block("due-push-adds", "Before"),
        &block("due-push-adds", "After"),
    );
}

#[test]
fn due_push_replaces() {
    push(
        &block("due-push-replaces", "Before"),
        &block("due-push-replaces", "After"),
    );
}

#[test]
fn ticking_a_todo_without_a_status_adds_its_done_date_and_keeps_it_a_todo() {
    let env = TempSpace::new();
    env.put("todo.md", "* [ ] Book dentist\n* [ ] Other\n");
    let card = first_card(&env, "todo.md");

    let edited = notes(&env)
        .set_card(
            &card.id(),
            &CardEdit {
                done: Some(true),
                ..Default::default()
            },
            Author::User,
            day(TODAY),
        )
        .unwrap();
    let toggled = notes(&env)
        .toggle_task("todo.md", 2, "* [ ] Other", Author::User, day(TODAY))
        .unwrap();

    assert_eq!(
        env.contents("todo.md"),
        "* [x] Book dentist [done: 2026-01-16]\n* [x] Other [done: 2026-01-16]\n"
    );
    assert_eq!(edited.card.status, "todo");
    assert!(toggled.done);
}

#[test]
fn a_card_can_be_set_to_todo_and_a_todo_to_in_progress() {
    let env = TempSpace::new();
    env.put("todo.md", "* [ ] Book dentist\n");
    env.put("plan.md", "* [ ] Agent thing [status: awaiting-you]\n");
    let set = |path: &str, status: &str| {
        let card = first_card(&env, path);
        notes(&env)
            .set_card(
                &card.id(),
                &CardEdit {
                    status: Some(status.parse().unwrap()),
                    ..Default::default()
                },
                Author::User,
                day(TODAY),
            )
            .unwrap()
    };

    assert!(set("plan.md", "todo").card.personal());
    set("todo.md", "in-progress");

    assert_eq!(
        env.contents("plan.md"),
        "* [ ] Agent thing [status: todo]\n"
    );
    assert_eq!(
        env.contents("todo.md"),
        "* [ ] Book dentist [status: in-progress]\n"
    );
}

#[test]
fn todo_add() {
    let env = TempSpace::new();
    env.put("todo.md", &block("todo-add", "Before"));

    let written = notes(&env)
        .add_todo("  Call the bank ", Author::User)
        .unwrap();

    assert_eq!(written.path(), "todo.md");
    assert_eq!(env.contents("todo.md"), block("todo-add", "After"));
}

#[test]
fn adding_a_todo_makes_todo_md_if_missing_and_refuses_a_bad_title() {
    let env = TempSpace::new();
    let space = notes(&env);

    space.add_todo("Book dentist", Author::User).unwrap();
    assert!(space.add_todo("  ", Author::User).is_err());
    assert!(space.add_todo("two\nlines", Author::User).is_err());

    assert_eq!(env.contents("todo.md"), "* [ ] Book dentist\n");
}

#[test]
fn todo_make_plan() {
    let env = TempSpace::new();
    env.put("todo.md", &block("todo-make-plan", "Before"));
    let card = first_card(&env, "todo.md");

    let made = notes(&env)
        .make_plan(&card.id(), Author::User, day(TODAY))
        .unwrap();

    assert_eq!(env.contents("todo.md"), block("todo-make-plan", "After"));
    assert_eq!(made.plan, "inbox/Draft slate modes plan.md");
    assert!(made.card.done);
    assert_eq!(made.card.title, "[[inbox/Draft slate modes plan]]");
    let plan = env.contents("inbox/Draft slate modes plan.md");
    assert!(plan.contains("type: plan\n"), "{plan}");
    assert!(plan.contains("# Draft slate modes plan\n"), "{plan}");
    assert!(plan.contains("project: slate\n"), "{plan}");
}

#[test]
fn make_plan_changes_nothing_if_the_line_changed_or_the_plan_exists() {
    let env = TempSpace::new();
    env.put("todo.md", "* [ ] Draft it\n* [ ] Exists\n");
    env.put("inbox/Exists.md", "# Mine\n");
    let cards = parse("notes", "todo.md", &env.contents("todo.md"));
    let space = notes(&env);

    let exists = space.make_plan(&cards[1].id(), Author::User, day(TODAY));
    env.put("todo.md", "* [ ] Draft it, changed\n* [ ] Exists\n");
    let stale = space.make_plan(&cards[0].id(), Author::User, day(TODAY));

    assert!(exists.unwrap_err().to_string().contains("already exists"));
    assert!(stale.unwrap_err().to_string().contains("has changed"));
    assert_eq!(
        env.contents("todo.md"),
        "* [ ] Draft it, changed\n* [ ] Exists\n"
    );
    assert_eq!(env.contents("inbox/Exists.md"), "# Mine\n");
    assert!(!env.dir().join("inbox/Draft it.md").exists());
}

#[test]
fn make_plan_keeps_an_edit_made_to_another_line_since_the_todo_was_read() {
    let env = TempSpace::new();
    env.put("todo.md", "* [ ] Draft it\n* [ ] Book dentist\n");
    let card = first_card(&env, "todo.md");
    env.put("todo.md", "* [ ] Draft it\n* [ ] Book dentist, Friday\n");

    notes(&env)
        .make_plan(&card.id(), Author::User, day(TODAY))
        .unwrap();

    assert_eq!(
        env.contents("todo.md"),
        "* [x] [[inbox/Draft it]] [done: 2026-01-16]\n* [ ] Book dentist, Friday\n"
    );
}

#[cfg(unix)]
#[test]
fn make_plan_takes_the_plan_back_when_the_todo_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let env = TempSpace::new();
    env.put("todo.md", "* [ ] Draft it\n");
    std::fs::create_dir(env.dir().join("inbox")).unwrap();
    let card = first_card(&env, "todo.md");
    let mode = |m| std::fs::Permissions::from_mode(m);
    // The Space's root can't take todo.md's new text; its inbox/ can take the plan.
    std::fs::set_permissions(env.dir(), mode(0o555)).unwrap();

    let made = notes(&env).make_plan(&card.id(), Author::User, day(TODAY));

    std::fs::set_permissions(env.dir(), mode(0o755)).unwrap();
    assert!(made.is_err());
    assert_eq!(env.contents("todo.md"), "* [ ] Draft it\n");
    assert!(!env.dir().join("inbox/Draft it.md").exists());
}

#[test]
fn todo_delete() {
    let env = TempSpace::new();
    env.put("todo.md", &block("todo-delete", "Before"));
    let card = first_card(&env, "todo.md");

    notes(&env).delete_todo(&card.id(), Author::User).unwrap();

    assert_eq!(env.contents("todo.md"), block("todo-delete", "After"));
}

#[test]
fn deleting_a_todo_keeps_crlf_and_refuses_a_changed_line_or_an_agent_card() {
    let env = TempSpace::new();
    env.put("todo.md", "* [ ] A\r\n* [ ] B\r\n");
    env.put("plan.md", "* [ ] Agent thing [status: awaiting-you]\n");
    let a = first_card(&env, "todo.md");
    let agent = first_card(&env, "plan.md");
    let space = notes(&env);

    let refused = space.delete_todo(&agent.id(), Author::User).unwrap_err();
    space.delete_todo(&a.id(), Author::User).unwrap();
    let stale = space.delete_todo(&a.id(), Author::User).unwrap_err();

    assert_eq!(env.contents("todo.md"), "* [ ] B\r\n");
    assert!(refused.to_string().contains("isn't a todo"), "{refused}");
    assert!(stale.to_string().contains("has changed"), "{stale}");
    assert_eq!(
        env.contents("plan.md"),
        "* [ ] Agent thing [status: awaiting-you]\n"
    );
}

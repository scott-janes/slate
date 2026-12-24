//! Single-line Card edits through the core API on temp dirs: set status,
//! set priority, tick and untick. Each must change only its own line.

mod support;

use jiff::civil::Date;
use slate_core::cards::{Card, CardEdit, CardFilter, CardStatus};
use slate_core::pages::Author;
use support::{TempSpace, block};

fn cards(env: &TempSpace) -> Vec<Card> {
    let spaces = env.spaces();
    let mut cards = spaces
        .get(None)
        .unwrap()
        .cards(&CardFilter::default(), day("2026-01-16"))
        .unwrap();
    cards.sort_by_key(|c| c.line);
    cards
}

fn set(env: &TempSpace, card: &Card, edit: CardEdit, today: &str) -> Result<(), String> {
    let spaces = env.spaces();
    spaces
        .get(None)
        .unwrap()
        .set_card(&card.id(), &edit, Author::Agent("tests".into()), day(today))
        .map(|edited| {
            assert_eq!(edited.written.path(), card.path);
            assert_eq!(edited.written.by(), &Author::Agent("tests".into()));
            assert_eq!(edited.card.line, card.line);
            assert_eq!(
                cards(env).into_iter().find(|c| c.line == card.line),
                Some(edited.card)
            );
        })
        .map_err(|e| e.to_string())
}

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

const TODAY: &str = "2026-01-16";

fn status(s: &str) -> CardEdit {
    CardEdit {
        status: Some(s.parse().unwrap()),
        ..Default::default()
    }
}

fn done(d: bool) -> CardEdit {
    CardEdit {
        done: Some(d),
        ..Default::default()
    }
}

/// Puts `before` as `page.md`, applies `edit` to its first Card and checks
/// the file is then exactly `after`.
fn assert_edit(before: &str, edit: CardEdit, today: &str, after: &str) {
    let env = TempSpace::new();
    env.put("page.md", before);
    let card = cards(&env).into_iter().next().expect("a Card");
    set(&env, &card, edit, today).unwrap();
    assert_eq!(env.contents("page.md"), after);
}

#[test]
fn card_edit_status() {
    let id = "card-edit-status";
    assert_edit(
        &block(id, "Before"),
        status("blocked"),
        TODAY,
        &block(id, "After"),
    );
}

#[test]
fn card_edit_priority_added() {
    let id = "card-edit-priority-added";
    let edit = CardEdit {
        priority: Some(1),
        ..Default::default()
    };
    assert_edit(&block(id, "Before"), edit, TODAY, &block(id, "After"));
}

#[test]
fn priority_that_exists_is_replaced_in_place() {
    assert_edit(
        "* [ ] Fix [priority: 3] the loop [status: awaiting-you]\n",
        CardEdit {
            priority: Some(2),
            ..Default::default()
        },
        TODAY,
        "* [ ] Fix [priority: 2] the loop [status: awaiting-you]\n",
    );
}

#[test]
fn done_tick_adds_date() {
    let id = "done-tick-adds-date";
    assert_edit(
        &block(id, "Before"),
        done(true),
        "2026-01-16",
        &block(id, "After"),
    );
}

#[test]
fn done_untick_removes_date() {
    let id = "done-untick-removes-date";
    assert_edit(
        &block(id, "Before"),
        done(false),
        TODAY,
        &block(id, "After"),
    );
}

#[test]
fn compat_full_attribute_tick() {
    let id = "compat-full-attribute-tick";
    assert_edit(
        &block(id, "Before"),
        done(true),
        "2026-12-24",
        &block(id, "After"),
    );
}

#[test]
fn one_edit_can_set_status_priority_and_done_together() {
    assert_edit(
        "* [ ] Ship it [status: in-progress]\n",
        CardEdit {
            status: Some(CardStatus::AwaitingYou),
            priority: Some(1),
            done: Some(true),
            ..Default::default()
        },
        "2026-01-16",
        "* [x] Ship it [status: awaiting-you] [priority: 1] [done: 2026-01-16]\n",
    );
}

#[test]
fn only_the_cards_line_changes_byte_for_byte() {
    let env = TempSpace::new();
    let before = "---\r\ntype: plan\r\n---\r\n# Plan\r\n\r\n\
                  * [ ] First [status: awaiting-you]  \r\n\
                  - [ ] Second  card [status: blocked] [id: X-1]\r\n\
                  \ttrailing text with [weird: stuff]\r\n\
                  * [ ] Third [status: in-progress]";
    env.put("page.md", before);
    let second = cards(&env).into_iter().find(|c| c.line == 7).unwrap();

    set(&env, &second, done(true), "2026-01-16").unwrap();

    assert_eq!(
        env.contents("page.md"),
        before.replace(
            "- [ ] Second  card [status: blocked] [id: X-1]",
            "- [x] Second  card [status: blocked] [id: X-1] [done: 2026-01-16]"
        )
    );

    let third = cards(&env).into_iter().find(|c| c.line == 9).unwrap();
    set(&env, &third, status("blocked"), TODAY).unwrap();
    assert!(
        env.contents("page.md")
            .ends_with("* [ ] Third [status: blocked]")
    );
}

#[test]
fn an_edit_fails_and_changes_nothing_if_the_line_changed_since_it_was_read() {
    let env = TempSpace::new();
    env.put("page.md", "* [ ] Fix it [status: awaiting-you]\n");
    let card = cards(&env).remove(0);
    let changed = "* [ ] Fix it now [status: awaiting-you]\n";
    env.put("page.md", changed);

    let err = set(&env, &card, done(true), TODAY).unwrap_err();

    assert!(err.contains("line 1 of `page.md` has changed"), "{err}");
    assert_eq!(env.contents("page.md"), changed);
}

#[test]
fn an_edit_fails_if_the_line_is_gone() {
    let env = TempSpace::new();
    env.put("page.md", "# Notes\n* [ ] Fix it [status: awaiting-you]\n");
    let card = cards(&env).remove(0);
    env.put("page.md", "# Notes\n");

    let err = set(&env, &card, done(true), TODAY).unwrap_err();

    assert!(err.contains("line 2 of `page.md` has changed"), "{err}");
}

#[test]
fn ticking_a_ticked_card_keeps_its_done_date() {
    let text = "* [x] Done [status: blocked] [done: 2026-01-02]\n";
    assert_edit(text, done(true), TODAY, text);
}

#[test]
fn bad_values_are_errors_naming_the_valid_options() {
    let env = TempSpace::new();
    env.put("page.md", "* [ ] Fix it [status: awaiting-you]\n");
    let card = cards(&env).remove(0);

    let bad_status = "doing".parse::<CardStatus>().unwrap_err().to_string();
    let bad_priority = set(
        &env,
        &card,
        CardEdit {
            priority: Some(4),
            ..Default::default()
        },
        TODAY,
    )
    .unwrap_err();
    let nothing = set(&env, &card, CardEdit::default(), TODAY).unwrap_err();

    assert_eq!(
        bad_status,
        "`doing` isn't a Card status; use awaiting-you, in-progress, blocked or todo"
    );
    assert_eq!(
        bad_priority,
        "`4` isn't a priority; use 1 (top), 2 or 3 (low)"
    );
    assert_eq!(
        nothing,
        "nothing to change: give a status, a priority or done"
    );
    assert_eq!(
        env.contents("page.md"),
        "* [ ] Fix it [status: awaiting-you]\n"
    );
}

#[test]
fn a_bad_card_id_says_what_an_id_looks_like() {
    let env = TempSpace::new();
    let spaces = env.spaces();

    let err = spaces
        .get(None)
        .unwrap()
        .set_card("nope", &done(true), Author::User, day(TODAY))
        .unwrap_err();

    assert!(err.to_string().contains("isn't a Card id"), "{err}");
}

#[test]
fn a_grill_rounds_card_is_changed_by_answering_it() {
    let env = TempSpace::new();
    env.put("grill/round-01.md", &block("grill-round", "Input"));
    let card = cards(&env).remove(0);

    let err = set(&env, &card, done(true), TODAY).unwrap_err();

    assert!(err.contains("answer_grill"), "{err}");
    assert_eq!(
        env.contents("grill/round-01.md"),
        block("grill-round", "Input")
    );
}

#[test]
fn a_card_from_another_space_is_an_error_naming_where_it_is() {
    let env = TempSpace::with(&["notes", "work"]);
    env.put_in("work", "todo.md", "* [ ] Work thing [status: blocked]\n");
    env.put_in("notes", "todo.md", "* [ ] Notes thing [status: blocked]\n");
    env.put_in(
        "work",
        "only-work.md",
        "* [ ] Elsewhere [status: blocked]\n",
    );
    let spaces = env.spaces();
    let work_cards = spaces
        .get(Some("work"))
        .unwrap()
        .cards(&CardFilter::default(), day(TODAY))
        .unwrap();
    let [only_work, todo] = [&work_cards[0], &work_cards[1]];

    let same_path = spaces
        .set_card(
            None,
            &todo.id(),
            &status("in-progress"),
            Author::User,
            day(TODAY),
        )
        .unwrap_err();
    let other_path = spaces
        .set_card(
            None,
            &only_work.id(),
            &status("in-progress"),
            Author::User,
            day(TODAY),
        )
        .unwrap_err();

    assert_eq!(
        same_path.to_string(),
        format!(
            "Card `{}` isn't in Space `notes`; it is in Space `work`: give `space: \"work\"`",
            todo.id()
        )
    );
    assert_eq!(
        other_path.to_string(),
        format!(
            "Card `{}` isn't in Space `notes`; it is in Space `work`: give `space: \"work\"`",
            only_work.id()
        )
    );
    assert_eq!(
        env.contents_in("notes", "todo.md"),
        "* [ ] Notes thing [status: blocked]\n"
    );
    assert_eq!(
        env.contents_in("work", "todo.md"),
        "* [ ] Work thing [status: blocked]\n"
    );
}

#[test]
fn a_card_set_through_the_spaces_with_its_space_is_edited() {
    let env = TempSpace::with(&["notes", "work"]);
    env.put_in("work", "todo.md", "* [ ] Work thing [status: blocked]\n");
    let spaces = env.spaces();
    let card = spaces
        .get(Some("work"))
        .unwrap()
        .cards(&CardFilter::default(), day(TODAY))
        .unwrap()
        .remove(0);

    spaces
        .set_card(
            Some("work"),
            &card.id(),
            &status("in-progress"),
            Author::User,
            day(TODAY),
        )
        .unwrap();

    assert_eq!(
        env.contents_in("work", "todo.md"),
        "* [ ] Work thing [status: in-progress]\n"
    );
}

#[test]
fn a_card_status_reads_and_writes_as_the_format_doc_spells_it() {
    let all: Vec<&str> = CardStatus::ALL.iter().map(|s| s.as_str()).collect();
    let json = serde_json::to_string(&CardStatus::InProgress).unwrap();
    let edit: CardEdit =
        serde_json::from_str(r#"{ "status": "awaiting-you", "done": true }"#).unwrap();
    let bad = serde_json::from_str::<CardEdit>(r#"{ "status": "doing" }"#);

    assert_eq!(all, ["awaiting-you", "in-progress", "blocked", "todo"]);
    assert_eq!(json, r#""in-progress""#);
    assert_eq!(
        "blocked".parse::<CardStatus>().unwrap(),
        CardStatus::Blocked
    );
    assert_eq!(edit.status, Some(CardStatus::AwaitingYou));
    assert_eq!(edit.done, Some(true));
    assert_eq!(edit.priority, None);
    assert!(bad.is_err());
}

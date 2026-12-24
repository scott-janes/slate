//! Single-line Card edits through the core API on temp dirs: set status,
//! set priority, tick and untick. Each must change only its own line.

mod support;

use jiff::civil::Date;
use slate_core::cards::{Card, CardEdit, CardFilter};
use slate_core::pages::Author;
use slate_core::spaces::{Spaces, SpacesConfig};
use support::block;
use tempfile::TempDir;

struct Env {
    root: TempDir,
}

impl Env {
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        let config_dir = root.path().join("config");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(
            config_dir.join("config.toml"),
            format!(
                "[[space]]\nname = \"notes\"\npath = \"{}\"\n",
                root.path().join("notes").display()
            ),
        )
        .unwrap();
        std::fs::create_dir_all(root.path().join("notes")).unwrap();
        Self { root }
    }

    fn spaces(&self) -> Spaces {
        SpacesConfig::new(
            self.root.path().join("config"),
            self.root.path().join("home"),
        )
        .load()
        .unwrap()
    }

    fn put(&self, path: &str, text: &str) {
        let file = self.root.path().join("notes").join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn contents(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.path().join("notes").join(path)).unwrap()
    }

    fn cards(&self) -> Vec<Card> {
        let spaces = self.spaces();
        let mut cards = spaces
            .get(None)
            .unwrap()
            .cards(&CardFilter::default(), day("2026-01-16"))
            .unwrap();
        cards.sort_by_key(|c| c.line);
        cards
    }

    fn set(&self, card: &Card, edit: CardEdit, today: &str) -> Result<(), String> {
        let spaces = self.spaces();
        spaces
            .get(None)
            .unwrap()
            .set_card(&card.id(), &edit, Author::Agent("tests".into()), day(today))
            .map(|written| {
                assert_eq!(written.path(), card.path);
                assert_eq!(written.by(), &Author::Agent("tests".into()));
            })
            .map_err(|e| e.to_string())
    }
}

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

const TODAY: &str = "2026-01-16";

fn status(s: &str) -> CardEdit {
    CardEdit {
        status: Some(s.into()),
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
    let env = Env::new();
    env.put("page.md", before);
    let card = env.cards().into_iter().next().expect("a Card");
    env.set(&card, edit, today).unwrap();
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
            status: Some("awaiting-you".into()),
            priority: Some(1),
            done: Some(true),
        },
        "2026-01-16",
        "* [x] Ship it [status: awaiting-you] [priority: 1] [done: 2026-01-16]\n",
    );
}

#[test]
fn only_the_cards_line_changes_byte_for_byte() {
    let env = Env::new();
    let before = "---\r\ntype: plan\r\n---\r\n# Plan\r\n\r\n\
                  * [ ] First [status: awaiting-you]  \r\n\
                  - [ ] Second  card [status: blocked] [id: X-1]\r\n\
                  \ttrailing text with [weird: stuff]\r\n\
                  * [ ] Third [status: in-progress]";
    env.put("page.md", before);
    let second = env.cards().into_iter().find(|c| c.line == 7).unwrap();

    env.set(&second, done(true), "2026-01-16").unwrap();

    assert_eq!(
        env.contents("page.md"),
        before.replace(
            "- [ ] Second  card [status: blocked] [id: X-1]",
            "- [x] Second  card [status: blocked] [id: X-1] [done: 2026-01-16]"
        )
    );

    let third = env.cards().into_iter().find(|c| c.line == 9).unwrap();
    env.set(&third, status("blocked"), TODAY).unwrap();
    assert!(
        env.contents("page.md")
            .ends_with("* [ ] Third [status: blocked]")
    );
}

#[test]
fn an_edit_fails_and_changes_nothing_if_the_line_changed_since_it_was_read() {
    let env = Env::new();
    env.put("page.md", "* [ ] Fix it [status: awaiting-you]\n");
    let card = env.cards().remove(0);
    let changed = "* [ ] Fix it now [status: awaiting-you]\n";
    env.put("page.md", changed);

    let err = env.set(&card, done(true), TODAY).unwrap_err();

    assert!(err.contains("line 1 of `page.md` has changed"), "{err}");
    assert_eq!(env.contents("page.md"), changed);
}

#[test]
fn an_edit_fails_if_the_line_is_gone() {
    let env = Env::new();
    env.put("page.md", "# Notes\n* [ ] Fix it [status: awaiting-you]\n");
    let card = env.cards().remove(0);
    env.put("page.md", "# Notes\n");

    let err = env.set(&card, done(true), TODAY).unwrap_err();

    assert!(err.contains("line 2 of `page.md` has changed"), "{err}");
}

#[test]
fn ticking_a_ticked_card_keeps_its_done_date() {
    let text = "* [x] Done [status: blocked] [done: 2026-01-02]\n";
    assert_edit(text, done(true), TODAY, text);
}

#[test]
fn bad_values_are_errors_naming_the_valid_options() {
    let env = Env::new();
    env.put("page.md", "* [ ] Fix it [status: awaiting-you]\n");
    let card = env.cards().remove(0);

    let bad_status = env.set(&card, status("doing"), TODAY).unwrap_err();
    let bad_priority = env
        .set(
            &card,
            CardEdit {
                priority: Some(4),
                ..Default::default()
            },
            TODAY,
        )
        .unwrap_err();
    let nothing = env.set(&card, CardEdit::default(), TODAY).unwrap_err();

    assert_eq!(
        bad_status,
        "`doing` isn't a Card status; use awaiting-you, in-progress or blocked"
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
    let env = Env::new();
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
    let env = Env::new();
    env.put("grill/round-01.md", &block("grill-round", "Input"));
    let card = env.cards().remove(0);

    let err = env.set(&card, done(true), TODAY).unwrap_err();

    assert!(err.contains("answer_grill"), "{err}");
    assert_eq!(
        env.contents("grill/round-01.md"),
        block("grill-round", "Input")
    );
}

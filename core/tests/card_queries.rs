//! Card queries over a Space and over every Space, on temp dirs. The clock
//! is the `today` argument.

mod support;

use jiff::civil::Date;
use slate_core::cards::{CardFilter, DoneRange};
use slate_core::spaces::{Spaces, SpacesConfig};
use support::block;
use tempfile::TempDir;

struct Env {
    root: TempDir,
}

impl Env {
    /// Spaces `notes` (default) and `work`, plus `gone` whose folder doesn't exist.
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        let config_dir = root.path().join("config");
        std::fs::create_dir_all(&config_dir).unwrap();
        let mut toml = String::new();
        for (name, default) in [("notes", true), ("work", false), ("gone", false)] {
            toml.push_str(&format!(
                "[[space]]\nname = \"{name}\"\npath = \"{}\"\ndefault = {default}\n\n",
                root.path().join(name).display()
            ));
        }
        std::fs::write(config_dir.join("config.toml"), toml).unwrap();
        std::fs::create_dir_all(root.path().join("notes")).unwrap();
        std::fs::create_dir_all(root.path().join("work")).unwrap();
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

    fn put(&self, space: &str, path: &str, text: &str) {
        let file = self.root.path().join(space).join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
}

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

/// A small Space: a plan, a ticket in another project (from frontmatter:
/// macOS folders ignore case, so `Projects/` and `projects/` can't both be
/// here), a grill round, the
/// Done-dates example, a hidden folder and a non-markdown file.
fn fixture(env: &Env) {
    env.put(
        "notes",
        "projects/aeris/plans/p/plan.md",
        &format!("---\ntype: plan\n---\n{}", block("card-priority", "Input")),
    );
    env.put(
        "notes",
        "Inbox/TICK-001.md",
        "---\ntype: ticket\nproject: slate\n---\n* [ ] Build TICK-001 [status: in-progress] [agent: scott]\n",
    );
    env.put(
        "notes",
        "projects/aeris/plans/p/grill/round-01.md",
        &block("grill-round", "Input"),
    );
    env.put("notes", "done.md", &block("done-undated", "Input"));
    env.put(
        "notes",
        ".trash/old.md",
        "* [ ] Hidden [status: awaiting-you]\n",
    );
    env.put(
        "notes",
        "notes.txt",
        "* [ ] Not markdown [status: awaiting-you]\n",
    );
    env.put(
        "work",
        "inbox/todo.md",
        "* [ ] Work thing [status: blocked] [priority: 2]\n",
    );
}

fn titles(cards: &[slate_core::cards::Card]) -> Vec<&str> {
    cards.iter().map(|c| c.title.as_str()).collect()
}

const TODAY: &str = "2026-01-16";

#[test]
fn a_space_lists_every_card_with_priorities_first() {
    let env = Env::new();
    fixture(&env);
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let cards = notes.cards(&CardFilter::default(), day(TODAY)).unwrap();

    assert_eq!(
        titles(&cards),
        [
            "Fix the login loop",
            "Rename the env vars",
            "Build TICK-001",
            "Old card",
            "Done this week",
            "Done last week",
            "Grill — round 1 (auth flow): 1 of 3 open",
            "Write the changelog",
            "Tidy the README",
        ]
    );
    assert!(cards.iter().all(|c| c.space == "notes"));
}

#[test]
fn every_space_skips_missing_folders() {
    let env = Env::new();
    fixture(&env);

    let cards = env
        .spaces()
        .cards(&CardFilter::default(), day(TODAY))
        .unwrap();

    assert_eq!(cards.len(), 10);
    assert_eq!(cards[1].title, "Work thing");
    assert_eq!(cards[1].space, "work");
}

#[test]
fn filters_by_status_project_agent_kind_and_priority() {
    let env = Env::new();
    fixture(&env);
    let spaces = env.spaces();
    let notes = spaces.get(None).unwrap();
    let query = |filter: CardFilter| -> Vec<String> {
        titles(&notes.cards(&filter, day(TODAY)).unwrap())
            .into_iter()
            .map(String::from)
            .collect()
    };

    assert_eq!(
        query(CardFilter {
            status: Some("in-progress".into()),
            ..Default::default()
        }),
        ["Build TICK-001", "Done this week", "Done last week"]
    );
    assert_eq!(
        query(CardFilter {
            project: Some("slate".into()),
            ..Default::default()
        }),
        ["Build TICK-001"]
    );
    assert_eq!(
        query(CardFilter {
            agent: Some("scott".into()),
            ..Default::default()
        }),
        ["Build TICK-001"]
    );
    assert_eq!(
        query(CardFilter {
            kind: Some("grill".into()),
            ..Default::default()
        }),
        ["Grill — round 1 (auth flow): 1 of 3 open"]
    );
    assert_eq!(
        query(CardFilter {
            priority: Some(3),
            ..Default::default()
        }),
        ["Rename the env vars"]
    );
    assert_eq!(
        query(CardFilter {
            project: Some("aeris".into()),
            status: Some("awaiting-you".into()),
            priority: Some(1),
            ..Default::default()
        }),
        ["Fix the login loop"]
    );
}

#[test]
fn done_filters_this_week_means_since_monday() {
    let env = Env::new();
    env.put("notes", "done.md", &block("done-undated", "Input"));
    env.put("notes", "open.md", "* [ ] Still open [status: blocked]\n");
    let spaces = env.spaces();
    let notes = spaces.get(None).unwrap();
    let query = |done: DoneRange| -> Vec<String> {
        let filter = CardFilter {
            done: Some(done),
            ..Default::default()
        };
        titles(&notes.cards(&filter, day(TODAY)).unwrap())
            .into_iter()
            .map(String::from)
            .collect()
    };

    assert_eq!(query(DoneRange::ThisWeek), ["Done this week"]);
    assert_eq!(query(DoneRange::LastWeek), ["Done last week"]);
    assert_eq!(
        query(DoneRange::All),
        ["Old card", "Done this week", "Done last week"]
    );
    assert_eq!(query(DoneRange::Open), ["Still open"]);
}

#[test]
fn this_week_on_a_monday_starts_that_day() {
    let env = Env::new();
    env.put("notes", "done.md", &block("done-undated", "Input"));
    let spaces = env.spaces();
    let filter = CardFilter {
        done: Some(DoneRange::ThisWeek),
        ..Default::default()
    };

    let monday = spaces
        .get(None)
        .unwrap()
        .cards(&filter, day("2026-01-12"))
        .unwrap();
    let sunday = spaces
        .get(None)
        .unwrap()
        .cards(&filter, day("2026-01-11"))
        .unwrap();

    assert_eq!(titles(&monday), ["Done this week"]);
    assert_eq!(titles(&sunday), ["Done this week", "Done last week"]);
}

#[test]
fn a_named_space_whose_folder_is_missing_is_an_error() {
    let env = Env::new();
    let spaces = env.spaces();

    let err = spaces
        .get(Some("gone"))
        .unwrap()
        .cards(&CardFilter::default(), day(TODAY))
        .unwrap_err();

    assert!(err.to_string().contains("Space `gone`"), "{err}");
}

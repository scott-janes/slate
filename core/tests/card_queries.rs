//! Card queries over a Space and over every Space, on temp dirs. The clock
//! is the `today` argument.

mod support;

use jiff::civil::Date;
use slate_core::cards::{CardFilter, DoneRange};
use support::{TempSpace, block};

/// Spaces `notes` (default) and `work`, plus `gone` whose folder doesn't exist.
fn env() -> TempSpace {
    let env = TempSpace::with(&["notes", "work", "gone"]);
    std::fs::remove_dir(env.dir_of("gone")).unwrap();
    env
}

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

/// A small Space: a plan, a ticket in another project (from frontmatter:
/// macOS folders ignore case, so `Projects/` and `projects/` can't both be
/// here), a grill round, the
/// Done-dates example, a hidden folder and a non-markdown file.
fn fixture(env: &TempSpace) {
    env.put_in(
        "notes",
        "projects/aeris/plans/p/plan.md",
        &format!("---\ntype: plan\n---\n{}", block("card-priority", "Input")),
    );
    env.put_in(
        "notes",
        "Inbox/TICK-001.md",
        "---\ntype: ticket\nproject: slate\n---\n* [ ] Build TICK-001 [status: in-progress] [agent: scott]\n",
    );
    env.put_in(
        "notes",
        "projects/aeris/plans/p/grill/round-01.md",
        &block("grill-round", "Input"),
    );
    env.put_in("notes", "done.md", &block("done-undated", "Input"));
    env.put_in(
        "notes",
        ".trash/old.md",
        "* [ ] Hidden [status: awaiting-you]\n",
    );
    env.put_in(
        "notes",
        "notes.txt",
        "* [ ] Not markdown [status: awaiting-you]\n",
    );
    env.put_in(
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
    let env = env();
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
    let env = env();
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
    let env = env();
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
    let env = env();
    env.put_in("notes", "done.md", &block("done-undated", "Input"));
    env.put_in("notes", "open.md", "* [ ] Still open [status: blocked]\n");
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
    let env = env();
    env.put_in("notes", "done.md", &block("done-undated", "Input"));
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
    let env = env();
    let spaces = env.spaces();

    let err = spaces
        .get(Some("gone"))
        .unwrap()
        .cards(&CardFilter::default(), day(TODAY))
        .unwrap_err();

    assert!(err.to_string().contains("Space `gone`"), "{err}");
}

#[test]
fn cards_in_files_symlinked_from_outside_the_space_are_not_listed() {
    let env = env();
    env.put_in("notes", "mine.md", "* [ ] Mine [status: awaiting-you]\n");
    let outside = env.root().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(
        outside.join("theirs.md"),
        "* [ ] Theirs [status: awaiting-you]\n",
    )
    .unwrap();
    std::os::unix::fs::symlink(
        outside.join("theirs.md"),
        env.dir_of("notes").join("theirs.md"),
    )
    .unwrap();
    std::os::unix::fs::symlink(&outside, env.dir_of("notes").join("ext")).unwrap();

    let cards = env
        .spaces()
        .get(Some("notes"))
        .unwrap()
        .cards(&CardFilter::default(), day("2026-01-16"))
        .unwrap();

    let titles: Vec<&str> = cards.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["Mine"]);
}

#[test]
fn a_dangling_symlink_is_skipped_not_an_error() {
    let env = env();
    env.put_in("notes", "mine.md", "* [ ] Mine [status: awaiting-you]\n");
    std::os::unix::fs::symlink(
        env.root().join("nowhere.md"),
        env.dir_of("notes").join("broken.md"),
    )
    .unwrap();

    let one = env
        .spaces()
        .get(Some("notes"))
        .unwrap()
        .cards(&CardFilter::default(), day("2026-01-16"))
        .unwrap();
    let every = env
        .spaces()
        .cards(&CardFilter::default(), day("2026-01-16"))
        .unwrap();

    assert_eq!(one.len(), 1);
    assert_eq!(every.len(), 1);
}

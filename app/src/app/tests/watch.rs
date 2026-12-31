//! The watchers: own writes marked, batches routed, links graphs and
//! search indexes following them.

use super::*;

#[test]
fn the_spaces_watcher_marks_the_apps_own_saves_and_ticks_and_sends_outside_changes_too() {
    use slate_core::watcher::ChangeKind;
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let (watcher, timing, rx) = watched(&config);
    let today: Date = "2026-12-24".parse().unwrap();

    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    notes
        .save_page("b.md", "# B\n", "# B\n- [ ] milk\n")
        .unwrap();
    notes.toggle_task("b.md", 2, "- [ ] milk", today).unwrap();
    std::fs::write(root.path().join("notes/plans/a.md"), "# A, by Claude\n").unwrap();
    let batch = next_batch(&watcher, &timing, &rx, &["b.md", "plans/a.md"]);

    assert_eq!(
        batch,
        PageChanges {
            space: "notes".to_string(),
            changes: vec![
                change("b.md", ChangeKind::Changed, Origin::Own),
                change("plans/a.md", ChangeKind::Changed, Origin::Outside),
            ],
        }
    );
    assert!(
        root.path().join("cache/notes").is_dir(),
        "the Space's cache folder"
    );
}

#[test]
fn backlinks_follow_the_watchers_batches_including_the_apps_own_writes() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let (watcher, timing, rx) = watched(&config);
    let links = SpaceLinks::default();
    assert_eq!(links.backlinks(&config, "notes", "b.md").unwrap(), vec![]);

    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    notes
        .save_page(
            "plans/a.md",
            "---\nuid: k3f9x2qa\n---\n# A\n",
            "# A\n\nSee [[b]].\n",
        )
        .unwrap();
    let batch = next_batch(&watcher, &timing, &rx, &["plans/a.md"]);
    links.follow(&config, &batch);

    assert_eq!(
        links.backlinks(&config, "notes", "b.md").unwrap(),
        vec![Backlink {
            path: "plans/a.md".to_string(),
            title: "A".to_string(),
            // After the uid the save kept.
            line: 6,
            text: "See [[b]].".to_string(),
        }]
    );
}

#[test]
fn search_follows_the_watchers_batches_including_the_apps_own_writes() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let (watcher, timing, rx) = watched(&config);
    let search = SpaceSearch::default();
    let paths = |query: &str| -> Vec<String> {
        search
            .search(&config, "notes", query, 10)
            .unwrap()
            .hits
            .into_iter()
            .map(|h| h.path)
            .collect()
    };
    assert_eq!(paths("heron"), Vec::<String>::new());

    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    notes
        .save_page("b.md", "# B\n", "# B\n\nA heron.\n")
        .unwrap();
    let batch = next_batch(&watcher, &timing, &rx, &["b.md"]);
    search.follow(&config, &batch);
    assert_eq!(paths("heron"), ["b.md"]);

    notes.move_page("b.md", "plans/c.md").unwrap();
    let batch = next_batch(&watcher, &timing, &rx, &["b.md", "plans/c.md"]);
    search.follow(&config, &batch);
    assert_eq!(paths("heron"), ["plans/c.md"]);
    assert!(root.path().join("cache/notes/search").is_dir());
}

#[test]
fn a_search_index_is_indexing_until_it_is_open() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let search = SpaceSearch::default();
    assert!(search.indexing("notes"), "the next search builds it");

    search.warm(&config, "notes").unwrap();
    assert!(!search.indexing("notes"));

    search.search(&config, "notes", "heron", 10).unwrap();
    assert!(
        !search.indexing("notes"),
        "a search of an open index isn't indexing"
    );

    search.forget("notes");
    assert!(
        search.indexing("notes"),
        "forgotten: the next search catches it up"
    );
    search.search(&config, "notes", "heron", 10).unwrap();
    assert!(!search.indexing("notes"));
}

#[test]
fn a_forgotten_search_index_catches_up_when_opened_again() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let search = SpaceSearch::default();
    search.warm(&config, "notes").unwrap();

    // Changed while nothing watched.
    std::fs::write(root.path().join("notes/d.md"), "A heron.\n").unwrap();
    search.forget("notes");

    let found = search.search(&config, "notes", "heron", 10).unwrap();
    assert_eq!(found.total, 1);
    assert_eq!(found.hits[0].path, "d.md");
    assert!(search.search(&config, "nowhere", "heron", 10).is_err());
}

#[test]
fn backlinks_follow_a_rename_of_the_linking_page() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::write(root.path().join("notes/c.md"), "# C\n\nSee [[b]].\n").unwrap();
    let (watcher, timing, rx) = watched(&config);
    let links = SpaceLinks::default();
    let from_c = |path: &str| Backlink {
        path: path.to_string(),
        title: "C".to_string(),
        line: 3,
        text: "See [[b]].".to_string(),
    };
    assert_eq!(
        links.backlinks(&config, "notes", "b.md").unwrap(),
        vec![from_c("c.md")]
    );

    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    notes.move_page("c.md", "plans/d.md").unwrap();
    let batch = next_batch(&watcher, &timing, &rx, &["c.md", "plans/d.md"]);
    links.follow(&config, &batch);
    assert_eq!(
        links.backlinks(&config, "notes", "b.md").unwrap(),
        vec![from_c("plans/d.md")]
    );

    notes.move_page("b.md", "e.md").unwrap();
    let batch = next_batch(&watcher, &timing, &rx, &["b.md", "e.md"]);
    links.follow(&config, &batch);
    // `[[b]]` names the old Page, so the renamed one has no backlinks.
    assert_eq!(links.backlinks(&config, "notes", "e.md").unwrap(), vec![]);
}

#[test]
fn a_spaces_links_graph_is_rebuilt_once_its_watcher_is_started_again() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let links = SpaceLinks::default();
    let mut watchers = SpaceWatchers::default();
    let mut start = |name: &str| {
        let timing = Arc::new(slate_core::watcher::ManualTiming::new());
        watch(&config, name, timing, |_| {})
    };
    let mut sync = |watchers: &mut SpaceWatchers| {
        watchers.sync(&config.load().unwrap(), &mut start, &links);
    };
    sync(&mut watchers);
    assert_eq!(links.backlinks(&config, "notes", "b.md").unwrap(), vec![]);

    // Unwatched while the folder is away: changes then go unseen.
    let away = root.path().join("away");
    std::fs::rename(root.path().join("notes"), &away).unwrap();
    sync(&mut watchers);
    std::fs::write(away.join("c.md"), "See [[b]].\n").unwrap();
    std::fs::rename(&away, root.path().join("notes")).unwrap();
    sync(&mut watchers);

    assert_eq!(
        links.backlinks(&config, "notes", "b.md").unwrap(),
        vec![Backlink {
            path: "c.md".to_string(),
            title: "c".to_string(),
            line: 1,
            text: "See [[b]].".to_string(),
        }]
    );
}

#[test]
fn a_batch_goes_to_every_window_and_its_outside_changes_to_the_window_showing_the_space() {
    use slate_core::watcher::ChangeKind;
    let mut windows = Windows::default();
    windows.open("main", "notes", None);
    windows.open("space-2", "work", None);
    let batch = |space: &str| PageChanges {
        space: space.to_string(),
        changes: vec![
            change("a.md", ChangeKind::Changed, Origin::Own),
            change("b.md", ChangeKind::Added, Origin::Outside),
        ],
    };

    let notes = route(&windows, batch("notes"));
    let shown_nowhere = route(&windows, batch("home"));

    assert_eq!(notes.everyone, batch("notes"));
    assert_eq!(
        notes.showing,
        Some((
            "main".to_string(),
            PageChanges {
                space: "notes".to_string(),
                changes: vec![change("b.md", ChangeKind::Added, Origin::Outside)],
            }
        ))
    );
    assert_eq!(shown_nowhere.everyone, batch("home"));
    assert_eq!(shown_nowhere.showing, None);
}

#[test]
fn there_is_one_watcher_per_existing_space_dropped_once_the_space_is_gone() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::create_dir_all(root.path().join("work")).unwrap();
    let spaces = config.add_space("work", &root.path().join("work")).unwrap();
    let mut watchers = SpaceWatchers::default();
    let mut started = Vec::new();
    let mut start = |name: &str| {
        started.push(name.to_string());
        let timing = Arc::new(slate_core::watcher::ManualTiming::new());
        watch(&config, name, timing, |_| {})
    };

    let links = SpaceLinks::default();
    watchers.sync(&spaces, &mut start, &links);
    watchers.sync(&spaces, &mut start, &links);
    std::fs::remove_dir_all(root.path().join("work")).unwrap();
    watchers.sync(&config.load().unwrap(), &mut start, &links);

    assert_eq!(started, ["notes", "work"], "each Space is watched once");
    assert_eq!(watchers.watched(), ["notes"]);
    assert!(watchers.get("notes").is_some() && watchers.get("work").is_none());
}

#[test]
fn the_boards_writes_are_the_apps_own_and_not_sent_back_as_outside_changes() {
    use slate_core::watcher::ManualTiming;
    use std::time::{Duration, Instant};

    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::write(
        root.path().join("notes/b.md"),
        "* [ ] Ship [status: awaiting-you]\n",
    )
    .unwrap();
    std::fs::create_dir(root.path().join("notes/inbox")).unwrap();
    let timing = Arc::new(ManualTiming::new());
    let (tx, rx) = std::sync::mpsc::channel();
    let watcher = watch(&config, "notes", timing.clone(), move |c| {
        let _ = tx.send(c);
    })
    .unwrap();
    let today: Date = "2026-12-24".parse().unwrap();
    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    let ship = line_board(&notes, &BoardFilter::default(), today).awaiting[0].id();

    notes
        .set_card(
            &ship,
            &CardEdit {
                status: Some(CardStatus::InProgress),
                ..Default::default()
            },
            today,
        )
        .unwrap();
    notes.add_card("Another").unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    // macOS also tells of the folder itself, made just before the watch.
    let written = |p: &str| watcher.pending().iter().any(|q| q == p);
    while !(written("b.md") && written("inbox/cards.md")) {
        assert!(Instant::now() < until, "pending: {:?}", watcher.pending());
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(150));
    timing.advance(slate_core::watcher::DEBOUNCE);

    let batch = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(
        batch.changes.iter().all(|c| c.origin == Origin::Own),
        "{batch:?}"
    );
    let mut windows = Windows::default();
    windows.open("main", "notes", None);
    assert_eq!(route(&windows, batch).showing, None);
}

#[test]
fn link_it_writes_through_the_window_and_the_mention_becomes_a_backlink() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let notes = root.path().join("notes");
    std::fs::write(notes.join("auth.md"), "# Login flow\n").unwrap();
    std::fs::write(notes.join("a.md"), "# A\n\nThe login flow.\n").unwrap();
    let (watcher, timing, rx) = watched(&config);
    let search = SpaceSearch::default();
    let links = SpaceLinks::default();

    let found = search
        .unlinked_mentions(&config, "notes", "auth.md")
        .unwrap()
        .mentions;
    assert_eq!(
        found
            .iter()
            .map(|m| (m.path.as_str(), m.line))
            .collect::<Vec<_>>(),
        [("a.md", 3)]
    );
    WindowSpace::new(&config, "notes", Some(&watcher))
        .link_mention(&found[0], "auth.md")
        .unwrap();

    assert_eq!(
        std::fs::read_to_string(notes.join("a.md")).unwrap(),
        "# A\n\nThe [[auth|login flow]].\n"
    );
    let batch = next_batch(&watcher, &timing, &rx, &["a.md"]);
    assert!(batch.changes.iter().all(|c| c.origin == Origin::Own));
    search.follow(&config, &batch);
    links.follow(&config, &batch);
    let after = search
        .unlinked_mentions(&config, "notes", "auth.md")
        .unwrap();
    assert_eq!(after.title.as_deref(), Some("Login flow"));
    assert_eq!(after.mentions, []);
    assert_eq!(
        links.backlinks(&config, "notes", "auth.md").unwrap()[0].line,
        3
    );
}

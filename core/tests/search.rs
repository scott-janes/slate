//! Full-text search: a tantivy index per Space in its cache folder, built
//! on temp-dir Spaces, kept current from real watcher batches (only the
//! watcher's timing is faked) and caught up with the disk on open.

mod support;

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use slate_core::search::{SearchHit, SearchIndex};
use slate_core::spaces::{Space, SpacesConfig};
use slate_core::watcher::{ManualTiming, Watcher};
use support::TempSpace;

fn config(env: &TempSpace) -> SpacesConfig {
    env.config().with_cache_root(env.root().join("cache"))
}

fn space(env: &TempSpace) -> Space {
    env.spaces().default_space().clone()
}

fn open(env: &TempSpace) -> SearchIndex {
    SearchIndex::open(&config(env), &space(env)).unwrap()
}

/// The paths of the hits for `query`, best first.
fn paths(index: &SearchIndex, query: &str) -> Vec<String> {
    index
        .search(query, 20)
        .unwrap()
        .hits
        .into_iter()
        .map(|h| h.path)
        .collect()
}

fn hit(index: &SearchIndex, query: &str) -> SearchHit {
    let mut hits = index.search(query, 20).unwrap().hits;
    assert_eq!(hits.len(), 1, "{query}: {hits:?}");
    hits.remove(0)
}

/// The highlighted parts of a hit's snippet.
fn marked(hit: &SearchHit) -> Vec<String> {
    let chars: Vec<char> = hit.snippet.chars().collect();
    hit.ranges
        .iter()
        .map(|[from, to]| chars[*from..*to].iter().collect())
        .collect()
}

fn notes() -> TempSpace {
    let env = TempSpace::new();
    env.put(
        "plans/v1/plan.md",
        "---\ntype: plan\n---\n# Search plan\n\nUse tantivy for full-text search.\n",
    );
    env.put(
        "Inbox/ideas.md",
        "# Ideas\n\nA garden for the cat.\nMaybe tantivy later.\n",
    );
    env.put("todo.md", "# Todo\n\n- [ ] water the garden\n");
    env
}

#[test]
fn finds_pages_by_the_words_in_them() {
    let env = notes();
    let index = open(&env);

    let mut found = paths(&index, "tantivy");
    found.sort();
    assert_eq!(found, ["Inbox/ideas.md", "plans/v1/plan.md"]);
    assert_eq!(paths(&index, "garden cat"), ["Inbox/ideas.md"]);
    assert_eq!(paths(&index, "nothing-here"), Vec::<String>::new());
}

#[test]
fn a_hit_has_the_pages_title_line_and_snippet() {
    let env = notes();
    let index = open(&env);

    let hit = hit(&index, "cat");
    assert_eq!(hit.path, "Inbox/ideas.md");
    assert_eq!(hit.title, "Ideas");
    assert_eq!(hit.line, 3);
    assert_eq!(hit.snippet, "A garden for the cat.");
    assert_eq!(hit.ranges, [[17, 20]]);
}

#[test]
fn a_page_without_a_heading_is_titled_by_its_file_name() {
    let env = TempSpace::new();
    env.put("notes/daily log.md", "walked the dog\n");
    let index = open(&env);

    assert_eq!(hit(&index, "dog").title, "daily log");
}

#[test]
fn the_index_lives_in_the_spaces_cache_folder() {
    let env = notes();
    let _index = open(&env);

    assert!(env.root().join("cache/notes/search").is_dir());
    assert!(!env.dir().join("search").exists());
}

#[test]
fn a_deleted_cache_is_rebuilt_from_the_pages() {
    let env = notes();
    drop(open(&env));
    std::fs::remove_dir_all(env.root().join("cache")).unwrap();

    let index = open(&env);
    assert_eq!(paths(&index, "cat"), ["Inbox/ideas.md"]);
}

#[test]
fn an_unreadable_index_is_rebuilt() {
    let env = notes();
    drop(open(&env));
    let dir = env.root().join("cache/notes/search");
    for entry in std::fs::read_dir(&dir).unwrap() {
        std::fs::write(entry.unwrap().path(), "not an index").unwrap();
    }

    let index = open(&env);
    assert_eq!(paths(&index, "cat"), ["Inbox/ideas.md"]);
}

/// The app and `slate mcp` opening a missing index at once: each builds
/// it, and neither wipes the other's.
#[test]
fn opening_a_missing_index_from_several_places_at_once_builds_it_once() {
    for _ in 0..10 {
        let env = notes();
        let (config, space) = (config(&env), space(&env));
        let opened: Vec<_> = std::thread::scope(|s| {
            let openers: Vec<_> = (0..6)
                .map(|_| s.spawn(|| SearchIndex::open(&config, &space)))
                .collect();
            openers.into_iter().map(|o| o.join().unwrap()).collect()
        });

        for index in opened {
            let index = index.unwrap();
            assert_eq!(paths(&index, "cat"), ["Inbox/ideas.md"]);
        }
    }
}

#[test]
fn opening_catches_up_with_changes_made_while_closed() {
    let env = notes();
    drop(open(&env));
    env.put("Inbox/new.md", "# New\n\nA heron by the pond.\n");
    env.put("Inbox/ideas.md", "# Ideas\n\nA dog now.\n");
    std::fs::remove_file(env.dir().join("plans/v1/plan.md")).unwrap();

    let index = open(&env);
    assert_eq!(paths(&index, "heron"), ["Inbox/new.md"]);
    assert_eq!(paths(&index, "cat"), Vec::<String>::new());
    assert_eq!(paths(&index, "dog"), ["Inbox/ideas.md"]);
    assert_eq!(paths(&index, "tantivy"), Vec::<String>::new());
}

#[test]
fn the_index_follows_the_watchers_batches() {
    let env = notes();
    let space = space(&env);
    let mut index = open(&env);
    let timing = Arc::new(ManualTiming::new());
    let (tx, batches) = channel();
    let watcher = Watcher::start(
        &space,
        Duration::from_millis(200),
        timing.clone(),
        move |b| {
            let _ = tx.send(b);
        },
    )
    .unwrap();

    // Claude adds a Page, rewrites one and deletes another.
    env.put("notes/new.md", "# New\n\nA heron by the pond.\n");
    env.put("Inbox/ideas.md", "# Ideas\n\nA dog now.\n");
    std::fs::remove_file(env.dir().join("plans/v1/plan.md")).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while watcher.pending().len() < 3 {
        assert!(Instant::now() < until, "pending: {:?}", watcher.pending());
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(150));
    timing.advance(Duration::from_millis(200));
    let batch = batches.recv_timeout(Duration::from_secs(5)).unwrap();
    index.update(&space, &batch).unwrap();

    assert_eq!(paths(&index, "heron"), ["notes/new.md"]);
    assert_eq!(paths(&index, "cat"), Vec::<String>::new());
    assert_eq!(paths(&index, "dog"), ["Inbox/ideas.md"]);
    assert_eq!(paths(&index, "tantivy"), Vec::<String>::new());
}

#[test]
fn every_word_must_match_in_any_case() {
    let env = notes();
    let index = open(&env);

    assert_eq!(paths(&index, "GARDEN Cat"), ["Inbox/ideas.md"]);
    assert_eq!(paths(&index, "garden heron"), Vec::<String>::new());
}

#[test]
fn the_last_word_matches_as_a_prefix_while_typing() {
    let env = notes();
    let index = open(&env);

    assert_eq!(paths(&index, "garden ca"), ["Inbox/ideas.md"]);
    // Only the last word: an earlier one must be whole.
    assert_eq!(paths(&index, "ca garden"), Vec::<String>::new());
    // A space after it means the word is done.
    assert_eq!(paths(&index, "garden ca "), Vec::<String>::new());
    assert_eq!(marked(&hit(&index, "garden ca")), ["garden", "cat"]);
}

#[test]
fn quotes_make_a_phrase() {
    let env = notes();
    let index = open(&env);

    assert_eq!(paths(&index, "\"for the cat\""), ["Inbox/ideas.md"]);
    assert_eq!(paths(&index, "\"the for cat\""), Vec::<String>::new());
    // An unclosed quote runs to the end.
    assert_eq!(paths(&index, "\"for the cat"), ["Inbox/ideas.md"]);
}

#[test]
fn a_word_of_several_parts_is_a_phrase() {
    let env = TempSpace::new();
    env.put("a.md", "Blocked by TICK-013 today.\n");
    env.put("b.md", "tick 7 and 013 apart.\n");
    let index = open(&env);

    assert_eq!(paths(&index, "TICK-013"), ["a.md"]);
    assert_eq!(marked(&hit(&index, "TICK-013")), ["TICK", "013"]);
}

#[test]
fn a_minus_leaves_pages_out() {
    let env = notes();
    let index = open(&env);

    assert_eq!(paths(&index, "tantivy -garden"), ["plans/v1/plan.md"]);
    assert_eq!(
        paths(&index, "tantivy -\"full-text search\""),
        ["Inbox/ideas.md"]
    );
}

#[test]
fn title_and_path_narrow_to_those() {
    let env = notes();
    let index = open(&env);

    assert_eq!(paths(&index, "title:ideas"), ["Inbox/ideas.md"]);
    assert_eq!(paths(&index, "title:garden"), Vec::<String>::new());
    assert_eq!(paths(&index, "path:plans tantivy"), ["plans/v1/plan.md"]);
    assert_eq!(paths(&index, "garden path:inbox"), ["Inbox/ideas.md"]);
}

#[test]
fn an_empty_query_or_only_exclusions_find_nothing() {
    let env = notes();
    let index = open(&env);

    assert_eq!(index.search("", 20).unwrap().total, 0);
    assert_eq!(index.search("   ", 20).unwrap().total, 0);
    assert_eq!(index.search("-garden", 20).unwrap().total, 0);
    assert_eq!(index.search("\"", 20).unwrap().total, 0);
    assert_eq!(index.search("title:", 20).unwrap().total, 0);
}

#[test]
fn a_match_in_the_title_ranks_first() {
    let env = TempSpace::new();
    env.put("a.md", "# Notes\n\nSomething about gardens and a garden.\n");
    env.put("b.md", "# Garden\n\nPlants.\n");
    let index = open(&env);

    assert_eq!(paths(&index, "garden"), ["b.md", "a.md"]);
}

#[test]
fn a_page_saying_it_more_ranks_higher() {
    let env = TempSpace::new();
    env.put(
        "once.md",
        "otter. and other words to make it the same length here\n",
    );
    env.put("thrice.md", "otter otter otter. and other words here\n");
    let index = open(&env);

    assert_eq!(paths(&index, "otter"), ["thrice.md", "once.md"]);
}

#[test]
fn the_limit_caps_the_hits_but_not_the_total() {
    let env = TempSpace::new();
    for n in 0..5 {
        env.put(&format!("p{n}.md"), "shared word\n");
    }
    let index = open(&env);

    let results = index.search("shared", 2).unwrap();
    assert_eq!(results.hits.len(), 2);
    assert_eq!(results.total, 5);
}

#[test]
fn the_snippet_is_the_line_with_the_most_words() {
    let env = TempSpace::new();
    env.put(
        "a.md",
        "# Heron\n\nThe pond.\nA heron stood in the pond.\nHeron again.\n",
    );
    let index = open(&env);

    let hit = hit(&index, "heron pond");
    assert_eq!(hit.line, 4);
    assert_eq!(hit.snippet, "A heron stood in the pond.");
    assert_eq!(marked(&hit), ["heron", "pond"]);
}

#[test]
fn a_long_line_is_cut_around_the_match() {
    let env = TempSpace::new();
    let long = format!("{} needle {}\n", "word ".repeat(60), "more ".repeat(60));
    env.put("a.md", &long);
    let index = open(&env);

    let hit = hit(&index, "needle");
    assert!(hit.snippet.starts_with('…'), "{}", hit.snippet);
    assert!(hit.snippet.ends_with('…'), "{}", hit.snippet);
    assert!(hit.snippet.chars().count() <= 162, "{}", hit.snippet);
    assert_eq!(marked(&hit), ["needle"]);
}

#[test]
fn snippet_ranges_count_characters_not_bytes() {
    let env = TempSpace::new();
    env.put("a.md", "  Café — crème brûlée recipe\n");
    let index = open(&env);

    let hit = hit(&index, "brûlée");
    assert_eq!(hit.snippet, "Café — crème brûlée recipe");
    assert_eq!(marked(&hit), ["brûlée"]);
}

#[test]
fn a_match_only_in_the_path_shows_the_first_line_of_text() {
    let env = TempSpace::new();
    env.put(
        "projects/heron.md",
        "---\ntype: plan\n---\n\nFirst words.\n",
    );
    let index = open(&env);

    let hit = hit(&index, "path:heron");
    assert_eq!(hit.line, 5);
    assert_eq!(hit.snippet, "First words.");
    assert!(hit.ranges.is_empty());
}

#[test]
fn spaces_have_their_own_indexes() {
    let env = TempSpace::with(&["work", "home"]);
    env.put_in("work", "a.md", "quarterly report\n");
    env.put_in("home", "b.md", "garden report\n");
    let config = config(&env);
    let spaces = env.spaces();
    let work = SearchIndex::open(&config, spaces.get(Some("work")).unwrap()).unwrap();
    let home = SearchIndex::open(&config, spaces.get(Some("home")).unwrap()).unwrap();

    assert_eq!(paths(&work, "report"), ["a.md"]);
    assert_eq!(paths(&home, "report"), ["b.md"]);
    assert!(env.root().join("cache/work/search").is_dir());
    assert!(env.root().join("cache/home/search").is_dir());
}

#[test]
fn hidden_folders_and_other_files_are_not_indexed() {
    let env = TempSpace::new();
    env.put(".git/x.md", "secret word\n");
    env.put("notes.txt", "secret word\n");
    env.put("a.md", "plain\n");
    let index = open(&env);

    assert_eq!(paths(&index, "secret"), Vec::<String>::new());
}

#[test]
fn two_indexes_over_one_cache_folder_see_each_others_writes() {
    // The app and `slate mcp` both open the Space's index.
    let env = notes();
    let space = space(&env);
    let mut app = open(&env);
    env.put("Inbox/new.md", "A heron.\n");
    app.update(
        &space,
        &[slate_core::watcher::Change {
            path: "Inbox/new.md".to_string(),
            kind: slate_core::watcher::ChangeKind::Added,
            origin: slate_core::watcher::Origin::Outside,
        }],
    )
    .unwrap();

    let mcp = open(&env);
    assert_eq!(paths(&mcp, "heron"), ["Inbox/new.md"]);
}

#[test]
fn an_open_index_sees_what_another_process_indexed_since() {
    // The app opened the index first; `slate mcp` (another process) then
    // caught up with a Page written meanwhile and recorded it as indexed, so
    // the app's own catch-up finds nothing left to do. The app still finds it.
    let env = notes();
    let app = open(&env);
    env.put(
        "projects/slate/plans/2026-12-28-x/plan.md",
        "---\ntype: plan\n---\n# Slate improvements\n\nWhich slate ticket runs first.\n",
    );
    env.put(
        "projects/slate/plans/2026-12-28-x/tickets/TICK-001-search.md",
        "# TICK-001: search\n\nSearch finds every slate ticket.\n",
    );
    drop(open(&env));

    let mut found = paths(&app, "slate ticket");
    found.sort();
    assert_eq!(
        found,
        [
            "projects/slate/plans/2026-12-28-x/plan.md",
            "projects/slate/plans/2026-12-28-x/tickets/TICK-001-search.md"
        ]
    );
}

#[test]
fn frontmatter_matches_only_with_fm() {
    let env = TempSpace::new();
    env.put(
        "plans/a/plan.md",
        "---\ntype: plan\nstatus: blocked\n---\n# Auth\n\nLogin flow.\n",
    );
    env.put("notes/b.md", "# Why\n\nThe build was blocked on review.\n");
    let index = open(&env);

    assert_eq!(paths(&index, "blocked"), ["notes/b.md"]);
    assert_eq!(paths(&index, "fm:blocked"), ["plans/a/plan.md"]);
    let found = hit(&index, "fm:blocked");
    assert_eq!((found.line, found.snippet.as_str()), (3, "status: blocked"));
    assert_eq!(paths(&index, "plan"), ["plans/a/plan.md"]);
    assert_eq!(paths(&index, "fm:plan login"), ["plans/a/plan.md"]);
}

#[test]
fn a_title_match_outranks_a_body_saying_it_often() {
    let env = TempSpace::new();
    env.put(
        "a.md",
        "# Weekly notes\n\nRelease the release. Release notes for the release, release day.\n",
    );
    env.put("b.md", "# Release\n\nShip it.\n");
    let index = open(&env);

    assert_eq!(paths(&index, "release"), ["b.md", "a.md"]);
}

#[test]
fn an_index_of_the_old_schema_rebuilds_itself() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n\nheron\n");
    drop(open(&env));
    // Changed with its size and modified time kept: catching up can't see it, only a rebuild.
    let file = env.root().join("notes/a.md");
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    std::fs::write(&file, "# A\n\negret\n").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let manifest = env.root().join("cache/notes/search/pages.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest).unwrap()).unwrap();
    json["version"] = serde_json::json!(1);
    std::fs::write(&manifest, json.to_string()).unwrap();

    let index = open(&env);
    assert_eq!(paths(&index, "egret"), ["a.md"]);
    assert!(paths(&index, "heron").is_empty());
}

#[test]
fn the_snippet_follows_the_querys_scope() {
    let env = TempSpace::new();
    env.put(
        "plans/a/plan.md",
        "---\ntype: plan\nstatus: blocked\n---\n# Auth\n\nLogin was blocked twice.\n",
    );
    let index = open(&env);

    // Matched by its path only: the first line of text, never the frontmatter.
    let by_path = hit(&index, "plan");
    assert_eq!((by_path.line, by_path.snippet.as_str()), (5, "# Auth"));
    // fm: shows the frontmatter line, though the body says it too.
    let by_fm = hit(&index, "fm:blocked");
    assert_eq!((by_fm.line, by_fm.snippet.as_str()), (3, "status: blocked"));
    let plain = hit(&index, "blocked");
    assert_eq!(plain.line, 7);
}

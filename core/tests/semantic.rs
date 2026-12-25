//! Semantic search: each Page chunked per paragraph and embedded, the
//! vectors kept in the Space's cache folder, ranked by cosine. Built on
//! temp-dir Spaces with the fake embedder (never the real model), kept
//! current from real watcher batches (only the watcher's timing is faked)
//! and caught up with the disk on open.

mod support;

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use slate_core::semantic::{Chunk, Embedder, FakeEmbedder, SemanticIndex, chunks};
use slate_core::spaces::{Space, SpacesConfig};
use slate_core::watcher::{ManualTiming, Watcher};
use support::TempSpace;

fn config(env: &TempSpace) -> SpacesConfig {
    env.config().with_cache_root(env.root().join("cache"))
}

fn space(env: &TempSpace) -> Space {
    env.spaces().default_space().clone()
}

fn open_with(env: &TempSpace, embedder: &Arc<FakeEmbedder>) -> SemanticIndex {
    let embedder: Arc<dyn Embedder> = embedder.clone();
    SemanticIndex::open(&config(env), &space(env), embedder).unwrap()
}

fn open(env: &TempSpace) -> SemanticIndex {
    open_with(env, &Arc::new(FakeEmbedder::default()))
}

fn paths(index: &SemanticIndex, query: &str) -> Vec<String> {
    index
        .search(query, 20)
        .unwrap()
        .hits
        .into_iter()
        .map(|h| h.path)
        .collect()
}

fn notes() -> TempSpace {
    let env = TempSpace::new();
    env.put(
        "plans/v1/plan.md",
        "---\ntype: plan\n---\n# Search plan\n\nUse tantivy for full-text search.\n\nThe heron fishes by the pond.\n",
    );
    env.put(
        "Inbox/pets.md",
        "# Pets\n\nA garden for the cat.\nThe cat sleeps in the garden.\n",
    );
    env.put("todo.md", "# Todo\n\n- [ ] water the garden\n");
    env
}

fn chunk(line: usize, text: &str) -> Chunk {
    Chunk {
        line,
        text: text.to_string(),
    }
}

#[test]
fn a_page_is_chunked_per_paragraph_with_each_ones_first_line() {
    let text = "---\ntype: plan\n---\nFirst paragraph\nstill first.\n\n\nSecond one.\n";

    assert_eq!(
        chunks(text),
        [
            chunk(4, "First paragraph\nstill first."),
            chunk(8, "Second one."),
        ]
    );
}

#[test]
fn a_heading_goes_with_the_paragraph_under_it() {
    let text = "# Title\n\nIntro.\n## Empty\n## Next\nBody.\n# Last\n";

    assert_eq!(
        chunks(text),
        [
            chunk(1, "# Title\nIntro."),
            chunk(4, "## Empty"),
            chunk(5, "## Next\nBody."),
            chunk(7, "# Last"),
        ]
    );
}

#[test]
fn a_code_block_stays_whole_and_lines_without_words_are_skipped() {
    let text = "```rust\nfn a() {}\n\nfn b() {}\n```\n\n---\n\n- [ ] a task\n";

    assert_eq!(
        chunks(text),
        [
            chunk(1, "```rust\nfn a() {}\n\nfn b() {}\n```"),
            chunk(9, "- [ ] a task"),
        ]
    );
}

#[test]
fn a_long_paragraph_is_cut_at_line_ends() {
    let line = "word ".repeat(90);
    let text = format!("{line}\n{line}\n{line}\n{line}\n");

    let found = chunks(&text);

    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].line, 1);
    assert_eq!(found[1].line, 3);
}

#[test]
fn finds_pages_by_meaning_best_first_with_the_closest_paragraph() {
    let env = notes();
    let index = open(&env);

    let found = index.search("cat garden", 20).unwrap();

    let order: Vec<&str> = found.hits.iter().map(|h| h.path.as_str()).collect();
    assert_eq!(order, ["Inbox/pets.md", "todo.md"]);
    assert_eq!(found.total, 2);
    let hit = &found.hits[0];
    assert_eq!(hit.title, "Pets");
    assert_eq!(hit.line, 3);
    assert_eq!(hit.snippet, "A garden for the cat.");
    assert!(hit.ranges.is_empty());
    assert!(hit.score > found.hits[1].score);
    // The plan's second paragraph, not its first.
    let heron = index.search("heron pond", 20).unwrap();
    assert_eq!(heron.hits[0].path, "plans/v1/plan.md");
    assert_eq!(heron.hits[0].line, 8);
}

#[test]
fn an_empty_query_or_a_limit_of_nothing_finds_nothing() {
    let env = notes();
    let index = open(&env);

    assert_eq!(index.search("  ", 20).unwrap().total, 0);
    assert!(index.search("cat", 0).unwrap().hits.is_empty());
    assert_eq!(paths(&index, "zebra"), Vec::<String>::new());
}

#[test]
fn the_vectors_live_in_the_spaces_cache_folder() {
    let env = notes();
    let _index = open(&env);

    assert!(env.root().join("cache/notes/semantic").is_dir());
    assert!(!env.dir().join("semantic").exists());
}

#[test]
fn opening_again_embeds_only_pages_changed_while_closed() {
    let env = notes();
    let embedder = Arc::new(FakeEmbedder::default());
    drop(open_with(&env, &embedder));
    let first = embedder.embedded();
    assert_eq!(first, 4, "a chunk per paragraph");

    drop(open_with(&env, &embedder));
    assert_eq!(embedder.embedded(), first, "nothing changed");

    env.put("Inbox/pets.md", "# Pets\n\nA dog now.\n");
    std::fs::remove_file(env.dir().join("todo.md")).unwrap();
    let index = open_with(&env, &embedder);

    assert_eq!(embedder.embedded(), first + 1);
    assert_eq!(paths(&index, "dog"), ["Inbox/pets.md"]);
    assert_eq!(paths(&index, "garden"), Vec::<String>::new());
}

#[test]
fn another_model_embeds_every_page_again() {
    let env = notes();
    drop(open(&env));

    let other = Arc::new(FakeEmbedder::named("fake-2"));
    let index = open_with(&env, &other);

    assert_eq!(other.embedded(), 4);
    assert_eq!(paths(&index, "heron")[0], "plans/v1/plan.md");
}

#[test]
fn an_unreadable_cache_is_rebuilt() {
    let env = notes();
    drop(open(&env));
    let dir = env.root().join("cache/notes/semantic");
    for entry in std::fs::read_dir(&dir).unwrap() {
        std::fs::write(entry.unwrap().path(), "not vectors").unwrap();
    }

    let index = open(&env);
    assert_eq!(paths(&index, "heron"), ["plans/v1/plan.md"]);
}

#[test]
fn the_index_follows_the_watchers_batches() {
    let env = notes();
    let space = space(&env);
    let embedder = Arc::new(FakeEmbedder::default());
    let mut index = open_with(&env, &embedder);
    let before = embedder.embedded();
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

    env.put("notes/new.md", "# New\n\nAn otter in the river.\n");
    env.put("Inbox/pets.md", "# Pets\n\nA dog now.\n");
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

    assert_eq!(embedder.embedded(), before + 2);
    assert_eq!(paths(&index, "otter river"), ["notes/new.md"]);
    assert_eq!(paths(&index, "dog"), ["Inbox/pets.md"]);
    assert_eq!(paths(&index, "heron"), Vec::<String>::new());
    // What the batch left is what the next open finds: nothing to embed.
    drop(index);
    let after = embedder.embedded();
    drop(open_with(&env, &embedder));
    assert_eq!(embedder.embedded(), after);
}

#[test]
fn similar_pages_are_the_others_closest_to_a_page() {
    let env = TempSpace::new();
    env.put("cats.md", "# Cats\n\nThe cat sleeps in the garden.\n");
    env.put("garden.md", "# Garden\n\nThe garden has a cat.\n");
    env.put("rivers.md", "# Rivers\n\nAn otter swims.\n");
    let index = open(&env);

    let similar = index.similar("cats.md", 10).unwrap();

    let order: Vec<&str> = similar.hits.iter().map(|h| h.path.as_str()).collect();
    assert_eq!(order, ["garden.md"]);
    assert_eq!(similar.hits[0].title, "Garden");
    assert_eq!(similar.hits[0].line, 3);
    assert!(index.similar("nowhere.md", 10).unwrap().hits.is_empty());
}

#[test]
fn the_fake_embedder_is_deterministic_and_unit_length() {
    let fake = FakeEmbedder::default();
    let a = fake.embed(&["The Cat sat"]).unwrap();
    let b = fake.embed(&["the cat SAT"]).unwrap();

    assert_eq!(a, b);
    let length: f32 = a[0].iter().map(|x| x * x).sum::<f32>().sqrt();
    assert!((length - 1.0).abs() < 1e-5);
    assert_eq!(fake.model(), "fake");
}

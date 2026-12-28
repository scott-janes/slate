//! Wiki links and backlinks: the parser on the format doc's examples, and
//! the links graph on temp-dir Spaces, kept current from real watcher
//! batches (only the watcher's timing is faked).

mod support;

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use slate_core::watcher::{ManualTiming, Watcher};
use slate_core::wiki::{Backlink, LinksGraph, WikiLink, wiki_links};
use support::{TempSpace, block};

fn link(target: &str, text: Option<&str>) -> WikiLink {
    WikiLink {
        target: target.to_string(),
        heading: None,
        text: text.map(str::to_string),
    }
}

fn backlink(path: &str, title: &str, line: usize, text: &str) -> Backlink {
    Backlink {
        path: path.to_string(),
        title: title.to_string(),
        line,
        text: text.to_string(),
    }
}

#[test]
fn parses_plain_and_labelled_wiki_links() {
    // Reads as: { target: Projects/slate/GLOSSARY, text: null },
    // { target: projects/aeris/plans/2026-01-14-auth/plan, text: the auth plan }
    assert_eq!(
        wiki_links(&block("wiki-links", "Input")),
        [
            link("Projects/slate/GLOSSARY", None),
            link(
                "projects/aeris/plans/2026-01-14-auth/plan",
                Some("the auth plan")
            ),
        ]
    );
}

#[test]
fn a_heading_is_kept_apart_and_links_in_code_are_not_links() {
    // Reads as: { target: Inbox/ideas, text: null }
    let links = wiki_links(&block("wiki-links-in-code", "Input"));
    assert_eq!(
        links,
        [WikiLink {
            heading: Some("Later".to_string()),
            ..link("Inbox/ideas", None)
        }]
    );
}

#[test]
fn a_root_page_a_folder_page_and_a_trailing_md() {
    assert_eq!(
        wiki_links("[[Page]] [[folder/Page|x]] [[notes/idea.md]] [[]]"),
        [
            link("Page", None),
            link("folder/Page", Some("x")),
            link("notes/idea", None),
        ]
    );
}

fn example_space() -> TempSpace {
    let env = TempSpace::new();
    for page in [
        "plans/v1/plan.md",
        "plans/v1/tickets/TICK-001.md",
        "Inbox/ideas.md",
    ] {
        env.put(page, &block("backlinks", &format!("Input (`{page}`)")));
    }
    env
}

#[test]
fn backlinks_come_from_wiki_links_and_relative_markdown_links() {
    let env = example_space();
    let graph = LinksGraph::build(env.spaces().default_space()).unwrap();

    assert_eq!(
        graph.backlinks("plans/v1/plan.md"),
        [
            backlink(
                "Inbox/ideas.md",
                "ideas",
                1,
                "See [[plans/v1/plan|the v1 plan]]."
            ),
            backlink(
                "Inbox/ideas.md",
                "ideas",
                2,
                "Also [[plans/v1/plan]] again."
            ),
            backlink(
                "plans/v1/tickets/TICK-001.md",
                "TICK-001",
                3,
                "Part of [the plan](../plan.md)."
            ),
        ]
    );
    assert_eq!(
        graph.backlinks("plans/v1/plan"),
        graph.backlinks("plans/v1/plan.md")
    );
    assert_eq!(graph.backlinks("Inbox/ideas.md"), []);
}

#[test]
fn urls_absolute_paths_links_leaving_the_space_and_self_links_are_not_backlinks() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n");
    env.put(
        "b/c.md",
        "[x](https://e.com/a.md) [y](/a.md) [z](../../a.md) [s](slate://notes/open/a.md)\n",
    );
    env.put("a2.md", "[[a2]] [me](a2.md)\n");
    let graph = LinksGraph::build(env.spaces().default_space()).unwrap();

    assert_eq!(graph.backlinks("a.md"), []);
    assert_eq!(graph.backlinks("a2.md"), []);
}

#[test]
fn a_relative_link_with_spaces_and_an_anchor_finds_its_page() {
    let env = TempSpace::new();
    env.put("Inbox/auth flow.md", "# Auth\n");
    env.put(
        "Inbox/x.md",
        "[a](auth%20flow.md#top) [b](<./auth flow.md>)\n",
    );
    let graph = LinksGraph::build(env.spaces().default_space()).unwrap();

    assert_eq!(graph.backlinks("Inbox/auth flow.md").len(), 2);
}

#[test]
fn the_graph_follows_the_watchers_batches() {
    let env = example_space();
    let space = env.spaces().default_space().clone();
    let mut graph = LinksGraph::build(&space).unwrap();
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

    // Claude adds a link, drops one and deletes a Page.
    env.put("notes/new.md", "Linking [[plans/v1/plan]].\n");
    env.put("Inbox/ideas.md", "No links now.\n");
    std::fs::remove_file(env.dir().join("plans/v1/tickets/TICK-001.md")).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while watcher.pending().len() < 3 {
        assert!(Instant::now() < until, "pending: {:?}", watcher.pending());
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(150));
    timing.advance(Duration::from_millis(200));
    let batch = batches.recv_timeout(Duration::from_secs(5)).unwrap();
    graph.update(&space, &batch);

    assert_eq!(
        graph.backlinks("plans/v1/plan.md"),
        [backlink(
            "notes/new.md",
            "new",
            1,
            "Linking [[plans/v1/plan]]."
        )]
    );
}

#[test]
fn each_link_names_the_page_the_format_doc_example_says() {
    for line in support::block("link-targets", "Input").lines() {
        let parts: Vec<&str> = line.split(" → ").collect();
        let [from, link, want] = parts[..] else {
            panic!("{line}")
        };
        let want: Vec<String> = if want == "none" {
            vec![]
        } else {
            vec![want.to_string()]
        };

        assert_eq!(slate_core::wiki::link_targets(from, link), want, "{line}");
    }
}

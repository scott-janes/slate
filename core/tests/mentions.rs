//! Unlinked mentions (see "Unlinked mentions" in
//! `docs/space-format/links.md`) found through a real search index on
//! temp-dir Spaces, "link it" rewriting one, and backlinks carrying titles.

mod support;

use support::block;

use slate_core::mentions::{Mention, MentionError};
use slate_core::pages::Author;
use slate_core::search::SearchIndex;
use slate_core::spaces::{Space, SpacesConfig};
use slate_core::wiki::LinksGraph;
use support::TempSpace;

const TARGET: &str = "# Login flow\n\nHow we sign in.\n";

fn config(env: &TempSpace) -> SpacesConfig {
    env.config().with_cache_root(env.root().join("cache"))
}

fn space(env: &TempSpace) -> Space {
    env.spaces().default_space().clone()
}

/// The unlinked mentions of `plans/auth.md` as (path, line, text as written).
fn mentions(env: &TempSpace) -> Vec<(String, usize, String)> {
    found(env)
        .into_iter()
        .map(|m| (m.path, m.line, m.found))
        .collect()
}

fn found(env: &TempSpace) -> Vec<Mention> {
    let index = SearchIndex::open(&config(env), &space(env)).unwrap();
    let found = space(env)
        .unlinked_mentions(&index, "plans/auth.md")
        .unwrap();
    assert_eq!(found.title.as_deref(), Some("Login flow"));
    found.mentions
}

/// One other Page, `a.md`, saying `text`: its mentions' lines.
fn lines_in(text: &str) -> Vec<usize> {
    let env = TempSpace::new();
    env.put("plans/auth.md", TARGET);
    env.put("a.md", text);
    mentions(&env)
        .into_iter()
        .map(|(_, line, _)| line)
        .collect()
}

#[test]
fn a_mention_is_the_title_in_any_case_with_the_page_title_and_line() {
    let env = TempSpace::new();
    env.put("plans/auth.md", TARGET);
    env.put(
        "notes/day.md",
        "# Monday\n\nWe changed the LOGIN Flow today.\n",
    );
    let all = found(&env);
    assert_eq!(all.len(), 1);
    let m = &all[0];
    assert_eq!(
        (
            m.path.as_str(),
            m.title.as_str(),
            m.line,
            m.text.as_str(),
            m.found.as_str()
        ),
        (
            "notes/day.md",
            "Monday",
            3,
            "We changed the LOGIN Flow today.",
            "LOGIN Flow"
        )
    );
}

#[test]
fn only_on_word_boundaries() {
    assert_eq!(
        lines_in("# A\n\nthe login flowchart\nrelogin flow\nlogin flow.\n"),
        [5]
    );
}

#[test]
fn not_inside_a_wiki_or_markdown_link() {
    assert_eq!(
        lines_in(
            "# A\n\n[[plans/auth|login flow]]\n[the login flow](plans/auth.md)\n[[login flow]]\n"
        ),
        Vec::<usize>::new()
    );
}

#[test]
fn not_in_inline_or_fenced_code() {
    assert_eq!(
        lines_in("# A\n\nrun `login flow` now\n\n```\nlogin flow\n```\n"),
        Vec::<usize>::new()
    );
}

#[test]
fn not_in_the_frontmatter() {
    assert_eq!(
        lines_in("---\ntopic: login flow\n---\n# A\n\nSee the login flow.\n"),
        [6]
    );
}

#[test]
fn every_occurrence_counts_and_the_page_itself_does_not() {
    let env = TempSpace::new();
    env.put("plans/auth.md", "# Login flow\n\nThe login flow, again.\n");
    env.put("a.md", "# A\n\nlogin flow and login flow\n");
    assert_eq!(
        mentions(&env),
        [
            ("a.md".to_string(), 3, "login flow".to_string()),
            ("a.md".to_string(), 3, "login flow".to_string())
        ]
    );
}

#[test]
fn a_page_with_no_title_has_no_mentions() {
    let env = TempSpace::new();
    env.put("plans/auth.md", "How we sign in.\n");
    env.put("a.md", "# A\n\nThe auth page, and auth.\n");
    let index = SearchIndex::open(&config(&env), &space(&env)).unwrap();
    let found = space(&env)
        .unlinked_mentions(&index, "plans/auth.md")
        .unwrap();
    assert_eq!((found.title, found.mentions), (None, vec![]));
}

#[test]
fn link_it_rewrites_that_occurrence_and_it_becomes_a_backlink() {
    let env = TempSpace::new();
    env.put("plans/auth.md", TARGET);
    env.put("a.md", "# A\n\nThe Login flow and the login flow.\n");
    let second = found(&env).remove(1);

    let written = space(&env)
        .link_mention(&second, "plans/auth.md", Author::User)
        .unwrap();

    assert_eq!(
        written.text(),
        "# A\n\nThe Login flow and the [[plans/auth|login flow]].\n"
    );
    assert_eq!(
        mentions(&env),
        [("a.md".to_string(), 3, "Login flow".to_string())]
    );
    let graph = LinksGraph::build(&space(&env)).unwrap();
    let back = graph.backlinks("plans/auth.md");
    assert_eq!(
        back.iter()
            .map(|b| (b.path.as_str(), b.title.as_str(), b.line))
            .collect::<Vec<_>>(),
        [("a.md", "A", 3)]
    );
}

#[test]
fn link_it_refuses_a_mention_the_page_has_moved_on_from() {
    let env = TempSpace::new();
    env.put("plans/auth.md", TARGET);
    env.put("a.md", "# A\n\nThe login flow.\n");
    let mention = found(&env).remove(0);
    env.put("a.md", "# A\n\nRewritten.\n");

    let err = space(&env)
        .link_mention(&mention, "plans/auth.md", Author::User)
        .unwrap_err();

    assert!(matches!(err, MentionError::Moved { .. }));
    assert_eq!(
        err.to_string(),
        "`a.md` changed: line 3 no longer says \"login flow\" there"
    );
}

#[test]
fn reads_the_format_docs_example() {
    let env = TempSpace::new();
    env.put("plans/auth.md", TARGET);
    env.put("a.md", &block("unlinked-mentions", "Input"));
    let got: Vec<String> = mentions(&env)
        .into_iter()
        .map(|(_, line, found)| format!("{line}: {found}"))
        .collect();
    let want: Vec<String> = block("unlinked-mentions", "Reads as")
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(got, want);
}

#[test]
fn not_in_a_bare_url() {
    let env = TempSpace::new();
    env.put("heron.md", "# Heron\n");
    env.put("a.md", "# A\n\nhttps://birds.example/heron and a heron.\n");
    let index = SearchIndex::open(&config(&env), &space(&env)).unwrap();
    let found = space(&env).unlinked_mentions(&index, "heron.md").unwrap();
    assert_eq!(
        found.mentions.iter().map(|m| m.column).collect::<Vec<_>>(),
        [34]
    );
}

#[test]
fn link_it_after_text_that_is_not_ascii() {
    let env = TempSpace::new();
    env.put("plans/auth.md", TARGET);
    env.put("a.md", "# A\n\nCafé — login flow.\n");
    let mention = found(&env).remove(0);
    space(&env)
        .link_mention(&mention, "plans/auth.md", Author::User)
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(env.root().join("notes/a.md")).unwrap(),
        "# A\n\nCafé — [[plans/auth|login flow]].\n"
    );
}

#[test]
fn link_it_refuses_a_line_or_column_that_is_not_there() {
    let env = TempSpace::new();
    env.put("plans/auth.md", TARGET);
    env.put("a.md", "# A\n\nlogin flow\nlogin flow\n");
    let mention = found(&env).remove(0);
    for (line, column) in [(0, 0), (9, 0), (3, 11), (3, usize::MAX)] {
        let odd = Mention {
            line,
            column,
            ..mention.clone()
        };
        let err = space(&env)
            .link_mention(&odd, "plans/auth.md", Author::User)
            .unwrap_err();
        assert!(matches!(err, MentionError::Moved { .. }), "{line}:{column}");
    }
}

#[test]
fn every_title_beyond_the_first_thousand_candidates_still_counts() {
    let env = TempSpace::new();
    env.put("plans/auth.md", TARGET);
    for i in 0..1005 {
        env.put(&format!("p/{i:04}.md"), "# P\n\nlogin flow\n");
    }
    assert_eq!(mentions(&env).len(), 1005);
}

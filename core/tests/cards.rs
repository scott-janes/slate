//! Cards: task lines with `[status: …]`, read as `docs/space-format/tasks.md`'s
//! examples say.

mod support;

use slate_core::cards::{Card, parse};
use support::{block, page_of};

/// The example's `Input:` lines as a Page with the given frontmatter.
fn page(frontmatter: &str, id: &str) -> String {
    let input = block(id, "Input");
    if frontmatter.is_empty() {
        input
    } else {
        format!("---\n{frontmatter}\n---\n{input}")
    }
}

fn cards_of(path: &str, frontmatter: &str, id: &str) -> Vec<Card> {
    parse("notes", path, &page(frontmatter, id))
}

fn only(cards: Vec<Card>) -> Card {
    assert_eq!(cards.len(), 1, "{cards:#?}");
    cards.into_iter().next().unwrap()
}

fn date(s: &str) -> Option<jiff::civil::Date> {
    Some(s.parse().unwrap())
}

#[test]
fn card_minimal() {
    let id = "card-minimal";
    let card = only(cards_of(&page_of(id), "type: spec", id));

    assert_eq!(card.title, "Review spec");
    assert!(!card.done);
    assert_eq!(card.status, "awaiting-you");
    assert_eq!(card.project.as_deref(), Some("aeris"));
    assert_eq!(card.kind.as_deref(), Some("spec"));
    assert_eq!(card.agent, "claude");
    assert_eq!(card.priority, None);
    assert_eq!(card.done_date, None);
    assert_eq!(card.space, "notes");
    assert_eq!(card.path, page_of(id));
}

#[test]
fn card_not_a_card() {
    assert!(cards_of("x.md", "", "card-not-a-card").is_empty());
}

#[test]
fn card_title_and_links() {
    let id = "card-title-and-links";
    let card = only(cards_of(&page_of(id), "type: plan", id));

    assert_eq!(
        card.title,
        "Approve [[projects/aeris/plans/2026-01-14-auth/plan]] before Friday"
    );
    assert_eq!(card.status, "awaiting-you");
    assert_eq!(card.project.as_deref(), Some("aeris"));
    assert_eq!(card.kind.as_deref(), Some("plan"));
    assert_eq!(card.agent, "claude");
}

#[test]
fn card_indented_and_in_code() {
    let id = "card-indented-and-in-code";
    let card = only(cards_of(&page_of(id), "", id));

    assert_eq!(card.title, "Renew the cert");
    assert_eq!(card.status, "blocked");
    assert_eq!(card.project.as_deref(), Some("aeris"));
    assert_eq!(card.kind, None);
    assert_eq!(card.agent, "claude");
    assert_eq!(card.line, 2);
}

#[test]
fn card_status_values() {
    let id = "card-status-values";
    let cards = cards_of(&page_of(id), "type: ticket", id);

    let got: Vec<_> = cards
        .iter()
        .map(|c| (c.title.as_str(), c.status.as_str(), c.done, c.done_date))
        .collect();
    assert_eq!(
        got,
        [
            ("Answer the open question", "awaiting-you", false, None),
            ("Build TICK-001", "in-progress", false, None),
            ("Wait for the API key", "blocked", false, None),
            ("Review TICK-001", "awaiting-you", true, date("2026-01-16")),
        ]
    );
}

#[test]
fn card_project_inference() {
    for (id, frontmatter, project) in [
        (
            "card-project-from-lowercase-path",
            "type: plan",
            Some("aeris"),
        ),
        (
            "card-project-from-capitalised-path",
            "type: plan",
            Some("slate"),
        ),
        (
            "card-project-from-frontmatter",
            "type: note\nproject: slate",
            Some("slate"),
        ),
        ("card-project-none", "", None),
    ] {
        let card = only(cards_of(&page_of(id), frontmatter, id));
        assert_eq!(card.project.as_deref(), project, "{id}");
    }
}

#[test]
fn card_kind_from_type() {
    let id = "card-kind-from-type";
    let card = only(cards_of(&page_of(id), "type: review", id));
    assert_eq!(card.kind.as_deref(), Some("review"));
}

#[test]
fn card_agent_default() {
    let id = "card-agent-default";
    let cards = cards_of(&page_of(id), "type: plan", id);
    let got: Vec<_> = cards
        .iter()
        .map(|c| (c.title.as_str(), c.agent.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("Draft the spec", "claude"),
            ("Pair on the migration", "scott")
        ]
    );
}

#[test]
fn card_explicit_wins() {
    let id = "card-explicit-wins";
    let card = only(cards_of(&page_of(id), "type: plan", id));
    assert_eq!(card.project.as_deref(), Some("infra"));
    assert_eq!(card.kind.as_deref(), Some("jira"));
    assert_eq!(card.agent, "scott");
}

#[test]
fn card_priority() {
    let id = "card-priority";
    let cards = cards_of(&page_of(id), "type: plan", id);
    let got: Vec<_> = cards
        .iter()
        .map(|c| (c.title.as_str(), c.priority))
        .collect();
    assert_eq!(
        got,
        [
            ("Fix the login loop", Some(1)),
            ("Rename the env vars", Some(3)),
            ("Write the changelog", None),
            ("Tidy the README", None),
        ]
    );
}

#[test]
fn compat_full_attribute_card() {
    let id = "compat-full-attribute-card";
    let card = only(cards_of(&page_of(id), "type: spec", id));

    assert_eq!(
        card.title,
        "Review spec [[Projects/slate/plans/2026-12-24-v1/spec/SPEC-001-slate-v1]]"
    );
    assert!(card.done);
    assert_eq!(card.status, "awaiting-you");
    assert_eq!(card.project.as_deref(), Some("slate"));
    assert_eq!(card.agent, "claude");
    assert_eq!(card.kind.as_deref(), Some("spec"));
    assert_eq!(card.priority, None);
    assert_eq!(card.done_date, None);
    let attributes: Vec<_> = card
        .attributes
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        attributes,
        [
            ("status", "awaiting-you"),
            ("project", "slate"),
            ("agent", "claude"),
            ("kind", "spec"),
            ("id", "SPEC-001"),
        ]
    );
}

#[test]
fn crlf_pages_parse_the_same() {
    let id = "card-status-values";
    let text = page("type: ticket", id).replace('\n', "\r\n");
    let cards = parse("notes", &page_of(id), &text);
    assert_eq!(cards.len(), 4);
    assert_eq!(cards[3].title, "Review TICK-001");
    assert_eq!(cards[3].done_date, date("2026-01-16"));
}

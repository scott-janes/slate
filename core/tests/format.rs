//! The Space format's frontmatter rules, tested with `docs/space-format/pages.md`'s
//! own examples.

mod support;

use slate_core::format::Document;
use support::{block, reads_as_frontmatter};

fn frontmatter_of(text: &str) -> Vec<(String, String)> {
    Document::parse(text)
        .frontmatter()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn reads_frontmatter_as_the_format_doc_examples_say() {
    for id in [
        "frontmatter-basic",
        "frontmatter-none",
        "frontmatter-not-at-top",
        "frontmatter-ticket",
    ] {
        let input = block(id, "Input");
        assert_eq!(frontmatter_of(&input), reads_as_frontmatter(id), "{id}");
        assert_eq!(
            Document::parse(input.clone()).as_str(),
            input,
            "{id} round-trips"
        );
    }
}

#[test]
fn setting_keys_rewrites_only_that_line_and_adds_new_keys_last() {
    let mut doc = Document::parse(block("frontmatter-set-key", "Before"));

    doc.set("status", "answered");
    doc.set("done", "2026-01-15");

    assert_eq!(doc.as_str(), block("frontmatter-set-key", "After"));
}

#[test]
fn setting_a_key_on_a_page_without_frontmatter_adds_a_frontmatter_block() {
    // The uid examples' After blocks fix the uid; adding uids is TICK-004's job,
    // this only checks the frontmatter writing they rely on.
    for (id, uid) in [
        ("uid-added-to-frontmatter", "k3f9x2qa"),
        ("uid-added-without-frontmatter", "7m2p0zcd"),
    ] {
        let mut doc = Document::parse(block(id, "Before"));

        doc.set("uid", uid);

        assert_eq!(doc.as_str(), block(id, "After"), "{id}");
    }
}

#[test]
fn a_crlf_page_keeps_crlf_when_a_key_is_set() {
    let mut doc = Document::parse("---\r\ntype: note\r\n---\r\n# Note\r\n");

    doc.set("state", "draft");
    doc.set("type", "spec");

    assert_eq!(
        doc.as_str(),
        "---\r\ntype: spec\r\nstate: draft\r\n---\r\n# Note\r\n"
    );
}

#[test]
fn a_value_drops_surrounding_spaces_and_quotes_and_empty_is_none() {
    let doc =
        Document::parse("---\nproject: \"aeris\"\nplan: 'v1' \nempty: \"\"\nblank:\n---\n# Page\n");

    assert_eq!(doc.value("project"), Some("aeris"));
    assert_eq!(doc.value("plan"), Some("v1"));
    assert_eq!(doc.value("empty"), None);
    assert_eq!(doc.value("blank"), None);
    assert_eq!(doc.value("missing"), None);
}

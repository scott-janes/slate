//! The Space format document itself (`docs/space-format/`): one index plus a
//! file per section. Tests read examples by id from every file, so an id
//! defined twice would shadow one silently, and a file the index doesn't list
//! is one nobody reading the format finds.

mod support;

use std::collections::BTreeMap;

#[test]
fn every_example_id_is_defined_once_across_the_format_files() {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut twice = Vec::new();
    for (file, text) in support::format_files() {
        for id in support::example_ids(&text) {
            if let Some(first) = seen.insert(id.to_string(), file.clone()) {
                twice.push(format!("`{id}` in {first} and {file}"));
            }
        }
    }
    // 94 when the document was split; examples are only ever added.
    assert!(seen.len() >= 94, "found only {} examples", seen.len());
    assert_eq!(twice, Vec::<String>::new());
}

#[test]
fn every_format_file_is_listed_in_the_index() {
    let files = support::format_files();
    let index = &files
        .iter()
        .find(|(name, _)| name == "index.md")
        .expect("docs/space-format/index.md")
        .1;
    let unlisted: Vec<&str> = files
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| *name != "index.md" && !index.contains(&format!("]({name})")))
        .collect();
    assert_eq!(unlisted, Vec::<&str>::new());
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "cards.md",
            "code-reviews.md",
            "compatibility.md",
            "grill-rounds.md",
            "index.md",
            "links.md",
            "pages.md",
            "pipeline.md",
            "plans.md",
            "reviewed.md",
            "tasks.md",
            "templates.md",
        ]
    );
}

#[test]
fn an_example_is_found_in_whichever_file_holds_it() {
    // `link-targets` lives in the links file, `template-page` in templates.
    assert!(support::block("link-targets", "").contains(" → "));
    assert!(support::block("template-page", "").contains("{{title}}"));
}

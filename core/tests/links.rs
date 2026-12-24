//! `slate://` links: parsing and building, on the format doc's examples.

mod support;

use slate_core::links::Link;
use support::block;

fn input(id: &str) -> String {
    block(id, "Input").trim_end().to_string()
}

#[test]
fn parses_a_space_page_link() {
    // Reads as: link: { space: chalk, uid: k3f9x2qa }
    assert_eq!(
        Link::parse(&input("link-space-page")).unwrap(),
        Link::Page {
            space: Some("chalk".to_string()),
            uid: "k3f9x2qa".to_string(),
        }
    );
}

#[test]
fn parses_a_page_link_without_a_space() {
    // Reads as: link: { space: null, uid: k3f9x2qa }
    assert_eq!(
        Link::parse(&input("link-page-any-space")).unwrap(),
        Link::Page {
            space: None,
            uid: "k3f9x2qa".to_string(),
        }
    );
}

#[test]
fn parses_an_open_link_decoding_the_path() {
    // Reads as: link: { space: work, path: Inbox/auth flow }
    assert_eq!(
        Link::parse(&input("link-open-path")).unwrap(),
        Link::Open {
            space: "work".to_string(),
            path: "Inbox/auth flow".to_string(),
        }
    );
}

#[test]
fn an_open_link_accepts_a_trailing_md() {
    assert_eq!(
        Link::parse("slate://work/open/notes/idea.md").unwrap(),
        Link::Open {
            space: "work".to_string(),
            path: "notes/idea".to_string(),
        }
    );
}

#[test]
fn builds_each_form_back_to_the_doc_examples() {
    for id in ["link-space-page", "link-page-any-space", "link-open-path"] {
        let text = input(id);
        assert_eq!(Link::parse(&text).unwrap().to_string(), text, "{id}");
    }
}

#[test]
fn an_open_link_built_from_a_page_path_drops_md_and_encodes_segments() {
    let link = Link::open("work", "Inbox/auth flow.md");
    assert_eq!(link.to_string(), "slate://work/open/Inbox/auth%20flow");
}

#[test]
fn a_page_link_is_built_from_a_space_and_uid() {
    assert_eq!(
        Link::page("chalk", "k3f9x2qa").to_string(),
        "slate://chalk/page/k3f9x2qa"
    );
}

#[test]
fn bad_links_are_errors_that_name_the_valid_forms() {
    for bad in [
        "https://chalk/page/k3f9x2qa",
        "slate://chalk/k3f9x2qa",
        "slate://chalk/page/",
        "slate://chalk/open/",
        "slate://Chalk/page/k3f9x2qa",
        "slate://chalk/open/a/%zz",
        "slate://chalk/page/k3f/9x",
    ] {
        let error = Link::parse(bad).unwrap_err().to_string();
        assert!(error.contains(bad), "{bad}: {error}");
        assert!(
            error.contains("slate://<space>/page/<uid>")
                && error.contains("slate://page/<uid>")
                && error.contains("slate://<space>/open/<path>"),
            "{bad}: {error}"
        );
    }
}

#[test]
fn a_link_names_its_space_unless_it_searches_every_space() {
    let space = |link: &str| Link::parse(link).unwrap().space().map(str::to_string);

    assert_eq!(
        space("slate://chalk/page/k3f9x2qa").as_deref(),
        Some("chalk")
    );
    assert_eq!(
        space("slate://chalk/open/plans/v1/plan").as_deref(),
        Some("chalk")
    );
    assert_eq!(space("slate://page/k3f9x2qa"), None);
}

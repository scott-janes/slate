//! `slate://` links, a second launch's hand-off and external links.

use super::*;

#[test]
fn a_link_routes_to_the_window_showing_its_space_or_a_new_one() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let mut showing_notes = Windows::default();
    showing_notes.open("main", "work", None);
    showing_notes.open("space-2", "notes", None);
    let mut showing_work = Windows::default();
    showing_work.open("main", "work", None);

    for link in ["slate://notes/page/k3f9x2qa", "slate://page/k3f9x2qa"] {
        assert_eq!(
            route_link(&config, &showing_notes, link).unwrap(),
            LinkTarget {
                space: "notes".to_string(),
                path: "plans/a.md".to_string(),
                window: Some("space-2".to_string()),
            },
            "{link}"
        );
    }
    assert_eq!(
        route_link(&config, &showing_work, "slate://notes/open/b").unwrap(),
        LinkTarget {
            space: "notes".to_string(),
            path: "b.md".to_string(),
            window: None,
        }
    );
}

#[test]
fn a_link_to_a_space_that_isnt_configured_or_a_missing_page_says_so() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let windows = Windows::default();
    let route = |link: &str| route_link(&config, &windows, link).unwrap_err();

    assert_eq!(
        route("slate://elsewhere/page/k3f9x2qa"),
        "`slate://elsewhere/page/k3f9x2qa` is a link to Space `elsewhere`, which isn't \
         one of your Spaces (notes); add it in Settings to open it"
    );
    assert_eq!(
        route("slate://notes/open/nope"),
        "no Page `nope.md` in Space `notes`"
    );
    assert!(
        route("slate://notes/nope").contains("slate://<space>/page/<uid>"),
        "{}",
        route("slate://notes/nope")
    );
}

#[test]
fn a_link_with_an_encoded_path_out_of_its_space_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    std::fs::write(root.path().join("secret.md"), "secret\n").unwrap();
    let windows = Windows::default();

    for (link, err) in [
        (
            "slate://notes/open/..%2Fsecret",
            "`../secret.md` isn't a Page path: paths can't contain `..`",
        ),
        (
            "slate://notes/open/%2E%2E/secret",
            "`../secret.md` isn't a Page path: paths can't contain `..`",
        ),
        (
            "slate://notes/open/plans/..%2F..%2Fsecret",
            "`plans/../../secret.md` isn't a Page path: paths can't contain `..`",
        ),
        (
            "slate://notes/open/%2Fetc%2Fhosts",
            "`/etc/hosts.md` isn't a Page path: Space-relative paths don't start with `/`",
        ),
    ] {
        assert_eq!(
            route_link(&config, &windows, link).unwrap_err(),
            err,
            "{link}"
        );
    }
}

#[test]
fn a_second_launch_with_links_hands_every_link_over_on_macos() {
    let argv = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();

    // macOS: the deep-link plugin forwards nothing from argv, so the
    // single-instance callback opens the links itself.
    assert_eq!(
        handoff(&argv(&["slate", "slate://notes/open/b"]), false),
        Handoff::Open(argv(&["slate://notes/open/b"]))
    );
    assert_eq!(
        handoff(
            &argv(&[
                "/Applications/slate.app/Contents/MacOS/slate",
                "slate://page/k3f9x2qa",
                "slate://notes/open/b"
            ]),
            false
        ),
        Handoff::Open(argv(&["slate://page/k3f9x2qa", "slate://notes/open/b"]))
    );
    assert_eq!(handoff(&argv(&["slate"]), false), Handoff::Focus);
    // The binary's own path is never taken for a link.
    assert_eq!(handoff(&argv(&["slate://x"]), false), Handoff::Focus);
}

#[test]
fn where_the_deep_link_plugin_forwards_a_lone_link_it_isnt_opened_twice() {
    let argv = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();

    assert_eq!(
        handoff(&argv(&["slate", "slate://notes/open/b"]), true),
        Handoff::Forwarded
    );
    // It forwards only a single argument, so more than one are ours.
    assert_eq!(
        handoff(
            &argv(&["slate", "slate://notes/open/b", "slate://page/k3f9x2qa"]),
            true
        ),
        Handoff::Open(argv(&["slate://notes/open/b", "slate://page/k3f9x2qa"]))
    );
    assert_eq!(handoff(&argv(&["slate"]), true), Handoff::Focus);
}

#[test]
fn only_web_and_mail_links_open_in_the_default_browser() {
    for url in [
        "https://example.com/a?b=c",
        "http://localhost:3000",
        "mailto:me@example.com",
    ] {
        assert_eq!(external_url(url), Ok(url), "{url}");
    }
    for url in [
        "slate://notes/page/k3f9x2qa",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "/Applications/Calculator.app",
        "HTTPS://example.com",
    ] {
        assert!(external_url(url).is_err(), "{url}");
    }
}

#[test]
fn a_second_launch_as_slate_capture_opens_quick_capture() {
    let argv = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    for forwarded in [true, false] {
        assert_eq!(
            handoff(&argv(&["slate", "capture"]), forwarded),
            Handoff::Capture
        );
    }
}

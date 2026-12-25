//! The Tauri config the app ships with: CSP and the link scheme.

use super::*;

#[test]
fn the_webview_runs_under_a_strict_content_security_policy() {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../../../tauri.conf.json")).unwrap();
    for key in ["csp", "devCsp"] {
        let csp = conf["app"]["security"][key].as_str().unwrap_or_default();
        assert!(csp.contains("default-src 'self'"), "{key}: {csp}");
        assert!(csp.contains("script-src 'self';"), "{key}: {csp}");
        assert!(csp.contains("connect-src 'self' ipc:"), "{key}: {csp}");
        assert!(!csp.contains("unsafe-eval"), "{key}: {csp}");
    }
}

#[test]
fn the_scheme_the_app_registers_is_the_one_the_cores_links_use() {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../../../tauri.conf.json")).unwrap();
    let schemes = conf["plugins"]["deep-link"]["desktop"]["schemes"]
        .as_array()
        .unwrap();
    assert_eq!(schemes.len(), 1);
    let scheme = schemes[0].as_str().unwrap();

    // Copy link's links, and what route_link parses, are in that scheme.
    for link in [
        Link::page("notes", "k3f9x2qa"),
        Link::open("notes", "plans/a.md"),
    ] {
        let text = link.to_string();
        assert!(text.starts_with(&format!("{scheme}://")), "{text}");
        assert_eq!(Link::parse(&text).unwrap(), link);
    }
    // The single-instance handoff takes links in that scheme.
    let argv = vec!["slate".to_string(), format!("{scheme}://notes/open/b")];
    assert_eq!(handoff(&argv, false), Handoff::Open(argv[1..].to_vec()));
}

//! The language servers of a window's code review: what opening one says, and
//! Settings' list. Talking to a server is tested in slate-core, against a
//! fake one; none runs here.

use slate_core::lsp::Servers;

use super::agents::agent_env;
use super::code_review::{TICKET, built, git};
use super::*;

fn open(root: &std::path::Path, config: &SpacesConfig) -> serde_json::Value {
    let servers = Arc::new(Servers::default());
    let turn = servers.turn("main");
    let opened = notes(config).open_code_servers(
        ("main", turn),
        TICKET,
        false,
        &servers,
        &agent_env(root),
        &slate_core::runner::SystemRunner::default(),
    );
    serde_json::to_value(opened.unwrap()).unwrap()
}

#[test]
fn opening_a_code_review_says_which_servers_it_lacks() {
    let root = tempfile::tempdir().unwrap();
    let (config, _, _) = built(root.path());

    assert_eq!(
        open(root.path(), &config),
        serde_json::json!({
            "paths": [],
            "missing": [{ "name": "rust-analyzer", "program": "rust-analyzer", "extensions": ["rs"] }],
            "no_checkout": null,
            "no_checkout_why": null,
        })
    );

    let mut settings = config.load_settings().unwrap();
    let off = slate_core::lsp::ServerSettings {
        off: true,
        ..Default::default()
    };
    let servers = &mut settings.code_review.servers;
    servers.insert("rust-analyzer".to_string(), off);
    config.save_settings(&settings).unwrap();
    assert_eq!(open(root.path(), &config)["missing"], serde_json::json!([]));
}

/// The review of [`built`] with its repository back at the commit before, so
/// no checkout is at its last one; that one's SHA.
fn away(root: &std::path::Path) -> (SpacesConfig, String) {
    let (config, base, head) = built(root);
    let repo = root.join("repo");
    git(&repo, &["checkout", "--quiet", "--detach", &base]);
    (config, head)
}

#[test]
fn opening_one_whose_commit_isnt_checked_out_makes_a_worktree_if_a_server_is_here() {
    let root = tempfile::tempdir().unwrap();
    let (config, head) = away(root.path());
    let worktree = root.path().join("repo/.worktrees");

    // Nothing would run in it.
    let opened = open(root.path(), &config);
    assert_eq!(opened["missing"][0]["name"], "rust-analyzer");
    assert_eq!(opened["no_checkout"], serde_json::Value::Null);
    assert!(!worktree.exists());

    crate::agent::fake::cli_stub(&root.path().join("bin"), "rust-analyzer");
    let opened = open(root.path(), &config);
    assert_eq!(opened["paths"], serde_json::json!(["a.rs"]));
    assert_eq!(opened["no_checkout"], serde_json::Value::Null);
    let made = worktree.join(format!("review-{}", &head[..7]));
    assert_eq!(git(&made, &["rev-parse", "HEAD"]), head);
}

#[test]
fn a_review_with_no_worktree_to_be_had_opens_and_says_why() {
    let root = tempfile::tempdir().unwrap();
    let (config, head) = away(root.path());
    crate::agent::fake::cli_stub(&root.path().join("bin"), "rust-analyzer");
    let name = format!("review-{}", &head[..7]);
    std::fs::create_dir_all(root.path().join("repo/.worktrees").join(&name)).unwrap();

    assert_eq!(
        open(root.path(), &config),
        serde_json::json!({
            "paths": [], "missing": [], "no_checkout": head[..7],
            "no_checkout_why": format!(".worktrees/{name} isn't used: it is no worktree of this repo"),
        })
    );
}

#[test]
fn approving_lets_the_reviews_worktree_go_unless_it_was_changed() {
    let root = tempfile::tempdir().unwrap();
    let (config, head) = away(root.path());
    crate::agent::fake::cli_stub(&root.path().join("bin"), "rust-analyzer");
    open(root.path(), &config);
    let worktrees = root.path().join("repo/.worktrees");
    let made = worktrees.join(format!("review-{}", &head[..7]));
    std::fs::write(made.join("notes"), "mine").unwrap();
    let notes = notes(&config);
    let runner = slate_core::runner::SystemRunner::default();
    let review = notes.code_review(TICKET, false, &runner).unwrap();
    let seen = Seen {
        range: review.entry.range,
        comments: Vec::new(),
    };
    let today = "2026-12-24".parse().unwrap();
    notes.approve_code_review(TICKET, &seen, today).unwrap();
    let remove = || {
        let servers = Servers::default();
        notes.remove_review_worktrees(TICKET, &servers, &runner)
    };

    assert_eq!(remove().unwrap().dirty, std::slice::from_ref(&made));
    std::fs::remove_file(made.join("notes")).unwrap();
    assert_eq!(remove().unwrap().removed, std::slice::from_ref(&made));
    assert!(!made.exists());
}

#[test]
fn settings_lists_the_language_servers() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());

    let listed = language_servers(&config, &agent_env(root.path())).unwrap();

    assert_eq!(
        serde_json::to_value(&listed[0]).unwrap(),
        serde_json::json!({
            "name": "rust-analyzer", "extensions": ["rs"],
            "command": "rust-analyzer", "found": null,
        })
    );
    assert_eq!(listed.len(), 5);
}

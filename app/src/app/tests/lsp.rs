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

#[test]
fn opening_one_whose_commit_isnt_checked_out_says_that() {
    let root = tempfile::tempdir().unwrap();
    let (config, base, head) = built(root.path());
    git(
        &root.path().join("repo"),
        &["checkout", "--quiet", "--detach", &base],
    );
    assert_eq!(open(root.path(), &config)["no_checkout"], head[..7]);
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

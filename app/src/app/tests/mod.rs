//! The app module's tests, one file per area; shared helpers here.

use super::*;
use slate_core::cards::CardStatus;

mod agent_apps;
mod agents;
mod board;
mod capture;
mod claims;
mod code_review;
mod history;
mod integrity;
mod links;
mod lsp;
mod own_server;
mod pages;
mod review_run;
mod settings;
mod setup;
mod spaces;
mod ticket_runs;
#[cfg(unix)]
mod tours;
mod watch;
mod worktrees;
mod writes;

fn config_with_space(root: &std::path::Path) -> SpacesConfig {
    let space = root.join("notes");
    std::fs::create_dir_all(space.join("plans")).unwrap();
    std::fs::write(space.join("plans/a.md"), "---\nuid: k3f9x2qa\n---\n# A\n").unwrap();
    std::fs::write(space.join("b.md"), "# B\n").unwrap();
    std::fs::create_dir_all(root.join("config")).unwrap();
    std::fs::write(
        root.join("config/config.toml"),
        format!(
            "[[space]]\nname = \"notes\"\npath = '{}'\n",
            space.display()
        ),
    )
    .unwrap();
    SpacesConfig::new(root.join("config"), root.join("home"))
        .with_cache_root(root.join("cache"))
        .with_data_root(root.join("data"))
}

fn notes(config: &SpacesConfig) -> WindowSpace<'_> {
    WindowSpace::new(config, "notes", None)
}

/// The Space's line Cards in Board columns (slate-core's `board`).
fn line_board(
    notes: &WindowSpace<'_>,
    filter: &BoardFilter,
    today: Date,
) -> slate_core::board::Board {
    notes
        .with(|s| s.board(filter, today).map_err(message))
        .unwrap()
}

/// The Space `notes`' watcher on a manual clock, with its batches on a channel.
fn watched(
    config: &SpacesConfig,
) -> (
    Watcher,
    Arc<slate_core::watcher::ManualTiming>,
    std::sync::mpsc::Receiver<PageChanges>,
) {
    let timing = Arc::new(slate_core::watcher::ManualTiming::new());
    let (tx, rx) = std::sync::mpsc::channel();
    let watcher = watch(config, "notes", timing.clone(), move |c| {
        let _ = tx.send(c);
    })
    .unwrap();
    (watcher, timing, rx)
}

/// Waits for the watcher to see events on `paths`, then for its batch.
fn next_batch(
    watcher: &Watcher,
    timing: &slate_core::watcher::ManualTiming,
    rx: &std::sync::mpsc::Receiver<PageChanges>,
    paths: &[&str],
) -> PageChanges {
    use std::time::{Duration, Instant};
    let until = Instant::now() + Duration::from_secs(10);
    while !paths
        .iter()
        .all(|p| watcher.pending().iter().any(|q| q == p))
    {
        assert!(Instant::now() < until, "pending: {:?}", watcher.pending());
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(150));
    timing.advance(slate_core::watcher::DEBOUNCE);
    rx.recv_timeout(Duration::from_secs(5)).unwrap()
}

fn change(path: &str, kind: slate_core::watcher::ChangeKind, origin: Origin) -> Change {
    Change {
        path: path.to_string(),
        kind,
        origin,
    }
}

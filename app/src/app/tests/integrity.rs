//! Integrity, the app's side: opening a Space as a window does (its view,
//! every Page read, Board, Today, plans, templates, search, backlinks, git
//! state) with its watcher running and every batch it sends noted for
//! auto-commit and flushed, as the app's thread does, changes no byte of a
//! copied fixture Space (`app/tests/fixtures/space`), adds or removes no
//! file or folder, and commits nothing. The window's page session is
//! `ui/src/integrity.test.ts`; MCP reads are `tests/mcp_stdio/integrity.rs`.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use super::*;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/space");

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Every file (with its bytes) and folder (`None`) under `dir`, relative;
/// `.git` (which git itself touches on reading) left out.
fn snapshot(dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Option<Vec<u8>>>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .display()
                .to_string()
                .replace('\\', "/");
            if rel == ".git" {
                continue;
            }
            if path.is_dir() {
                out.insert(format!("{rel}/"), None);
                walk(root, &path, out);
            } else {
                out.insert(rel, Some(std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=Tester", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn opening_a_space_as_the_app_does_changes_no_byte_adds_no_folder_and_commits_nothing() {
    let root = tempfile::tempdir().unwrap();
    let space_dir = root.path().join("notes");
    copy_dir(Path::new(FIXTURE), &space_dir);
    git(&space_dir, &["init", "-q"]);
    git(&space_dir, &["add", "-A"]);
    git(&space_dir, &["commit", "-qm", "fixture"]);
    std::fs::create_dir_all(root.path().join("config")).unwrap();
    std::fs::write(
        root.path().join("config/config.toml"),
        format!(
            "[[space]]\nname = \"notes\"\npath = '{}'\n",
            space_dir.display()
        ),
    )
    .unwrap();
    let config = SpacesConfig::new(root.path().join("config"), root.path().join("home"))
        .with_cache_root(root.path().join("cache"))
        .with_data_root(root.path().join("data"));
    let before = snapshot(&space_dir);
    let head = git(&space_dir, &["rev-parse", "HEAD"]);
    assert!(
        before.keys().any(|p| p.ends_with('/')),
        "{:?}",
        before.keys()
    );
    let today: Date = "2026-12-24".parse().unwrap();

    let (watcher, timing, rx) = watched(&config);
    let view = crate::app::space(&config, "notes", None, AppMode::default()).unwrap();
    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    assert!(view.pages.len() >= 8, "{:?}", view.pages);
    for page in &view.pages {
        notes.read_page(page).unwrap();
    }
    let board = notes.board(&BoardFilter::default(), today).unwrap();
    assert!(!board.awaiting.is_empty() && !board.in_progress.is_empty());
    crate::app::today(&config, today).unwrap();
    notes.plans_on_board(DoneWindow::ThisWeek, today).unwrap();
    notes.templates().unwrap();
    notes.recent_pages(10).unwrap();
    notes.pins().unwrap();
    notes.git_state().unwrap();
    let search = SpaceSearch::default();
    search.warm(&config, "notes").unwrap();
    assert!(
        !search
            .search(&config, "notes", "heron", 10)
            .unwrap()
            .hits
            .is_empty()
    );
    SpaceLinks::default()
        .backlinks(&config, "notes", "notes/heron.md")
        .unwrap();

    // Whatever the watcher saw goes to auto-commit, as `note_changes`
    // sends it, and is committed at once.
    std::thread::sleep(Duration::from_millis(300));
    timing.advance(slate_core::watcher::DEBOUNCE);
    std::thread::sleep(Duration::from_millis(100));
    let spaces = config.load().unwrap();
    let space = spaces.get(Some("notes")).unwrap();
    let mut history = AutoCommit::new(Duration::ZERO);
    let mut seen = Vec::new();
    while let Ok(batch) = rx.try_recv() {
        for change in batch.changes {
            let by = match change.origin {
                Origin::Own => By::You,
                Origin::Outside => By::Outside,
            };
            history.note(space, &change.path, by, slate_core::history::now());
            seen.push(change.path);
        }
    }
    history.flush();
    drop(watcher);

    assert_eq!(seen, Vec::<String>::new(), "the watcher saw changes");
    let after = snapshot(&space_dir);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>(),
        "files or folders added or removed"
    );
    for (path, bytes) in &before {
        assert!(after[path] == *bytes, "{path} changed");
    }
    assert_eq!(git(&space_dir, &["rev-parse", "HEAD"]), head, "a commit");
}

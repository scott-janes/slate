//! REVIEW's code reviews through a window's Space: what is listed and what
//! one opens, on a real git repository in a temp dir.

use std::process::Command;

use slate_core::watcher::ChangeKind;

use super::*;

pub(super) const TICKET: &str = "projects/p/plans/v1/tickets/TICK-001.md";

pub(super) fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The Space `notes` with the ticket [`TICKET`] built in a repository of its
/// own (`root`/repo), and its range.
pub(super) fn built(root: &std::path::Path) -> (SpacesConfig, String, String) {
    let config = config_with_space(root);
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet"]);
    std::fs::write(repo.join("a.rs"), "one\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "--quiet", "-m", "Start"]);
    let base = git(&repo, &["rev-parse", "HEAD"]);
    std::fs::write(repo.join("a.rs"), "one\ntwo\n").unwrap();
    git(&repo, &["commit", "--quiet", "-am", "TICK-001: two"]);
    let head = git(&repo, &["rev-parse", "HEAD"]);
    let space = root.join("notes");
    std::fs::write(
        space.join("_config.md"),
        format!(
            "| Repo path | Slug | Code review |\n|---|---|---|\n| {} | p | on |\n",
            repo.display()
        ),
    )
    .unwrap();
    std::fs::create_dir_all(space.join("projects/p/plans/v1/tickets")).unwrap();
    std::fs::write(
        space.join(TICKET),
        format!("---\ntype: ticket\nstatus: awaiting-you\nreview_base: {base}\nreview_head: {head}\n---\n# TICK-001: Two\n"),
    )
    .unwrap();
    (config, base, head)
}

#[test]
fn a_window_lists_its_code_reviews_and_opens_one() {
    let root = tempfile::tempdir().unwrap();
    let (config, base, head) = built(root.path());
    let notes = notes(&config);

    let listed = notes.code_reviews().unwrap();
    assert_eq!(
        listed.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(),
        [TICKET]
    );

    let runner = slate_core::runner::SystemRunner::default();
    let review = notes.code_review(TICKET, false, &runner).unwrap();
    let json = serde_json::to_value(&review).unwrap();
    assert_eq!(json["entry"]["range"]["head"], head.as_str());
    assert_eq!(
        json["diff"]["files"][0],
        serde_json::json!({
            "path": "a.rs", "old_path": null, "status": "modified",
            "added": 1, "removed": 0, "base": "one\n", "head": "one\ntwo\n",
            "hunks": [{ "old_start": 1, "old": [], "new_start": 1, "new": ["two"] }],
            "no_text": null,
        })
    );
    assert_eq!(
        notes.code_review("b.md", false, &runner).unwrap_err(),
        "`b.md` isn't waiting for a code review"
    );
    assert_eq!(
        json["page"],
        serde_json::json!({ "path": null, "comments": [], "viewed": [] })
    );
    assert_eq!(
        (&json["round"], &json["anchors"], &json["viewed"]),
        (
            &serde_json::json!({ "since": null, "only_new": false, "lost": null }),
            &serde_json::json!([]),
            &serde_json::json!([])
        )
    );

    let held =
        serde_json::json!({ "location": { "path": "a.rs", "line": 2, "old": false }, "at": head });
    let held = serde_json::from_value(held).unwrap();
    let commits = notes.code_review_commits(TICKET, false, Some(&held), &runner);
    let json = serde_json::to_value(commits.unwrap()).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "commits": [{
                "sha": head, "parent": base, "merge": false,
                "subject": "TICK-001: two", "time": json["commits"][0]["time"],
            }],
            "more": 0,
            "homes": {},
            "held": { "commit": head, "location": { "path": "a.rs", "line": 2, "old": false } },
        })
    );
    let diff = notes.code_review_commit(TICKET, false, &head, &runner);
    assert_eq!(diff.unwrap(), review.diff);
    assert_eq!(
        notes.code_review_commit(TICKET, false, &base, &runner),
        Err(format!(
            "commit {} isn't one of this code review's",
            &base[..12]
        ))
    );
}

#[test]
fn what_is_said_in_a_code_review_is_the_apps_own_write() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let space = root.path().join("notes");
    std::fs::write(
        space.join("_config.md"),
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/app | p | on |\n",
    )
    .unwrap();
    std::fs::create_dir_all(space.join("projects/p/plans/v1/tickets")).unwrap();
    std::fs::write(
        space.join(TICKET),
        "---\ntype: ticket\nstatus: awaiting-you\nreview_head: a1b2c3d\n---\n# TICK-001: Two\n",
    )
    .unwrap();
    // Its folder is there before the watcher: see the weekly review's test.
    std::fs::create_dir_all(space.join("projects/p/plans/v1/reviews")).unwrap();
    let (watcher, timing, rx) = watched(&config);
    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    let edit = |edit: serde_json::Value| {
        let edit = serde_json::from_value(edit).unwrap();
        let page = notes.edit_code_review(TICKET, &edit, "2026-12-24".parse().unwrap());
        serde_json::to_value(page.unwrap()).unwrap()
    };

    let page = edit(serde_json::json!({
        "kind": "comment", "location": { "path": "a.rs", "line": 2, "old": false },
        "quote": "two", "at": "a1b2c3d", "text": "Why?",
    }));

    let path = "projects/p/plans/v1/reviews/2026-12-24-tick-001-code.md";
    assert_eq!(page["path"], path);
    let id = page["comments"][0]["id"].as_str().unwrap();
    assert_eq!(
        page["comments"][0],
        serde_json::json!({
            "id": id, "location": { "path": "a.rs", "line": 2, "old": false },
            "text": "Why?", "check": null, "nit": false, "blocking": true, "for_agent": true, "quote": "two", "at": "a1b2c3d",
            "resolved": false, "replies": [],
        })
    );
    let batch = next_batch(&watcher, &timing, &rx, &[path]);
    assert_eq!(
        batch.changes,
        [change(path, ChangeKind::Added, Origin::Own)]
    );

    // No finding of check's: there is nothing to decide.
    for kind in ["keep", "dismiss"] {
        let same = edit(serde_json::json!({ "kind": kind, "id": id }));
        assert_eq!(same["comments"], page["comments"]);
    }
    edit(serde_json::json!({ "kind": "reply", "id": id, "text": "Never mind" }));
    edit(serde_json::json!({ "kind": "resolve", "id": id, "resolved": true }));
    let page = edit(
        serde_json::json!({ "kind": "viewed", "path": "a.rs", "viewed": true, "at": "a1b2c3d" }),
    );
    assert_eq!(page["comments"][0]["resolved"], true);
    assert_eq!(
        page["comments"][0]["replies"],
        serde_json::json!([{ "by": "you", "text": "Never mind" }])
    );
    assert_eq!(
        page["viewed"],
        serde_json::json!([{ "path": "a.rs", "at": "a1b2c3d" }])
    );
    assert_eq!(
        serde_json::to_value(notes.code_review_page(TICKET).unwrap()).unwrap(),
        page
    );
}

#[test]
fn approving_moves_the_ticket_to_done_as_the_boards_own_move() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let space = root.path().join("notes");
    std::fs::write(
        space.join("_config.md"),
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/app | p | on |\n",
    )
    .unwrap();
    std::fs::create_dir_all(space.join("projects/p/plans/v1/tickets")).unwrap();
    let ticket =
        |front: &str| format!("---\ntype: ticket\nstatus: {front}\n---\n# TICK-001: Two\n");
    std::fs::write(
        space.join(TICKET),
        ticket("awaiting-you\nreview_head: a1b2c3d"),
    )
    .unwrap();
    let (watcher, timing, rx) = watched(&config);
    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    let approve = |head: &str| {
        let seen = serde_json::json!({ "range": { "base": null, "head": head }, "comments": [] });
        notes.approve_code_review(
            TICKET,
            &serde_json::from_value(seen).unwrap(),
            "2026-12-24".parse().unwrap(),
        )
    };

    assert!(approve("b2c3d4e").unwrap_err().starts_with("not approved"));
    let card = approve("a1b2c3d").unwrap();

    assert_eq!(card.column, slate_core::page_cards::Column::Done);
    assert_eq!(
        std::fs::read_to_string(space.join(TICKET)).unwrap(),
        ticket("done\nreview_head: a1b2c3d\ndone: 2026-12-24\nsince: 2026-12-24")
    );
    // The watcher's batch is what the Board, runs and worktrees go by.
    let batch = next_batch(&watcher, &timing, &rx, &[TICKET]);
    assert_eq!(
        batch.changes,
        [change(TICKET, ChangeKind::Changed, Origin::Own)]
    );
    assert!(notes.code_reviews().unwrap().is_empty());
}

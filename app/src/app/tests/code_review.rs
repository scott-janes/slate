//! REVIEW's code reviews through a window's Space: what is listed and what
//! one opens, on a real git repository in a temp dir.

use std::process::Command;

use super::*;

const TICKET: &str = "projects/p/plans/v1/tickets/TICK-001.md";

fn git(dir: &std::path::Path, args: &[&str]) -> String {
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

#[test]
fn a_window_lists_its_code_reviews_and_opens_one() {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    let repo = root.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet"]);
    std::fs::write(repo.join("a.rs"), "one\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "--quiet", "-m", "Start"]);
    let base = git(&repo, &["rev-parse", "HEAD"]);
    std::fs::write(repo.join("a.rs"), "one\ntwo\n").unwrap();
    git(&repo, &["commit", "--quiet", "-am", "TICK-001: two"]);
    let head = git(&repo, &["rev-parse", "HEAD"]);
    let space = root.path().join("notes");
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
    let notes = notes(&config);

    let listed = notes.code_reviews().unwrap();
    assert_eq!(
        listed.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(),
        [TICKET]
    );

    let runner = slate_core::runner::SystemRunner::default();
    let review = notes.code_review(TICKET, &runner).unwrap();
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
        notes.code_review("b.md", &runner).unwrap_err(),
        "`b.md` isn't waiting for a code review"
    );
}

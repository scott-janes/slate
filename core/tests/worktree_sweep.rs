//! Removing merged worktrees (`Space::sweep_worktrees`): a slate worktree
//! whose branch is merged into the base and whose ticket is Done (or gone)
//! is removed with its branch, unless it has uncommitted changes (kept,
//! reported); an unmerged branch or an open ticket keeps it. Real git in
//! temp repositories.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

use slate_core::runner::SystemRunner;
use slate_core::worktrees::WorktreeSweep;
use support::TempSpace;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn commit(dir: &Path, file: &str, subject: &str) {
    std::fs::write(dir.join(file), subject).unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "--quiet", "-m", subject]);
}

const PLANS: &str = "projects/app/plans/2026-12-28-csv-import";

fn ticket(env: &TempSpace, n: u32, status: &str) -> String {
    let path = format!("{PLANS}/tickets/TICK-00{n}-t{n}.md");
    env.put(
        &path,
        &format!("---\ntype: ticket\nid: TICK-00{n}\nstatus: {status}\nbranch: feat/t{n}\n---\n# TICK-00{n}: T\n"),
    );
    path
}

/// A Space mapping project `app` (trunk, base `main`) to a fresh repo, and
/// TICK-001..4 each with its worktree on `feat/tN`.
fn setup() -> (TempSpace, PathBuf, Vec<PathBuf>) {
    let env = TempSpace::new();
    let repo = env.home().join("git/app");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    commit(&repo, "readme", "Start");
    env.put(
        "_config.md",
        "# Project map\n\n| Repo path | Slug | Base branch | Flow |\n|---|---|---|---|\n| ~/git/app | app | main | trunk |\n",
    );
    env.put(
        &format!("{PLANS}/plan.md"),
        "---\ntype: plan\nproject: app\n---\n# CSV import\n",
    );
    let space = env.spaces().default_space().clone();
    let dirs = (1..=4)
        .map(|n| {
            let t = ticket(&env, n, "todo");
            space
                .ticket_worktree(&t, &env.home(), &SystemRunner::default())
                .unwrap()
                .path
        })
        .collect();
    (env, repo, dirs)
}

fn branches(repo: &Path) -> Vec<String> {
    git(repo, &["branch", "--format=%(refname:short)"])
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn a_merged_done_ticket_loses_its_worktree_and_branch_the_rest_stay() {
    let (env, repo, dirs) = setup();
    // TICK-001: built, merged (fast-forward), Done → removed.
    commit(&dirs[0], "one", "TICK-001: one");
    git(&repo, &["merge", "--quiet", "--ff-only", "feat/t1"]);
    ticket(&env, 1, "done");
    // TICK-002: merged and Done, but with uncommitted work → kept, reported.
    commit(&dirs[1], "two", "TICK-002: two");
    git(&repo, &["merge", "--quiet", "--no-edit", "feat/t2"]);
    std::fs::write(dirs[1].join("scratch"), "not committed").unwrap();
    ticket(&env, 2, "done");
    // TICK-003: Done but its branch isn't merged → kept.
    commit(&dirs[2], "three", "TICK-003: three");
    ticket(&env, 3, "done");
    // TICK-004: still To do; its fresh branch sits on main ("merged") → kept.
    let space = env.spaces().default_space().clone();

    let swept = space
        .sweep_worktrees(&env.home(), &SystemRunner::default())
        .unwrap();

    assert_eq!(
        swept,
        WorktreeSweep {
            removed: vec![dirs[0].clone()],
            dirty: vec![dirs[1].clone()],
        }
    );
    assert!(!dirs[0].exists());
    assert!(dirs[1].exists() && dirs[2].exists() && dirs[3].exists());
    assert_eq!(
        branches(&repo),
        vec!["feat/t2", "feat/t3", "feat/t4", "main"]
    );
    assert!(!git(&repo, &["worktree", "list"]).contains("TICK-001"));
}

#[test]
fn a_worktree_whose_ticket_is_gone_goes_once_merged_and_a_second_sweep_does_nothing() {
    let (env, repo, dirs) = setup();
    let space = env.spaces().default_space().clone();
    std::fs::remove_file(space.path().join(format!("{PLANS}/tickets/TICK-004-t4.md"))).unwrap();
    let runner = SystemRunner::default();

    let swept = space.sweep_worktrees(&env.home(), &runner).unwrap();
    assert_eq!(swept.removed, vec![dirs[3].clone()]);
    assert!(!branches(&repo).contains(&"feat/t4".to_string()));

    let again = space.sweep_worktrees(&env.home(), &runner).unwrap();
    assert_eq!(again, WorktreeSweep::default());
}

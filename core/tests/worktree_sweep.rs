//! Removing merged worktrees (`Space::sweep_worktrees`): a slate worktree
//! whose branch is merged into the base and whose ticket is Done is removed
//! with its branch, unless it has uncommitted changes (kept, reported); an
//! unmerged branch, an open ticket or one slate can't find keeps it; a
//! failure is reported and the sweep goes on. Real git in temp repositories.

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
    ticket_in(env, PLANS, n, status)
}

fn ticket_in(env: &TempSpace, plans: &str, n: u32, status: &str) -> String {
    let path = format!("{plans}/tickets/TICK-00{n}-t{n}.md");
    env.put(
        &path,
        &format!("---\ntype: ticket\nid: TICK-00{n}\nstatus: {status}\nbranch: feat/t{n}\n---\n# TICK-00{n}: T\n"),
    );
    path
}

/// A Space mapping project `app` (trunk, base `main`) to a fresh repo, and
/// TICK-001..4 each with its worktree on `feat/tN`.
fn setup() -> (TempSpace, PathBuf, Vec<PathBuf>) {
    setup_in(PLANS)
}

fn setup_in(plans: &str) -> (TempSpace, PathBuf, Vec<PathBuf>) {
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
        &format!("{plans}/plan.md"),
        "---\ntype: plan\nproject: app\n---\n# CSV import\n",
    );
    let space = env.spaces().default_space().clone();
    let dirs = (1..=4)
        .map(|n| {
            let t = ticket_in(&env, plans, n, "todo");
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
            errors: vec![],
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

/// Merged back before its code review: the worktree goes once it is Done.
#[test]
fn a_ticket_waiting_for_its_code_review_keeps_its_worktree() {
    let (env, repo, dirs) = setup();
    env.put(
        "_config.md",
        "| Repo path | Slug | Base branch | Flow | Code review |\n|---|---|---|---|---|\n| ~/git/app | app | main | trunk | on |\n",
    );
    let base = git(&repo, &["rev-parse", "HEAD"]);
    commit(&dirs[0], "one", "TICK-001: one");
    git(&repo, &["merge", "--quiet", "--ff-only", "feat/t1"]);
    let head = git(&repo, &["rev-parse", "HEAD"]);
    let range = format!("review_base: {base}review_head: {}", head.trim());
    let sweep = |status: &str| {
        ticket(&env, 1, &format!("{status}\n{range}"));
        let space = env.spaces().default_space().clone();
        let waiting = space.code_reviews().unwrap().len();
        let swept = space.sweep_worktrees(&env.home(), &SystemRunner::default());
        (waiting, swept.unwrap().removed)
    };

    assert_eq!(sweep("awaiting-you"), (1, vec![]));
    assert!(dirs[0].exists());
    assert_eq!(sweep("done"), (0, vec![dirs[0].clone()]));
}

/// They go when their review is approved (`code_review_worktree.rs`).
#[test]
fn a_code_reviews_worktree_is_left_alone_and_a_plan_named_review_is_not() {
    let (env, repo, dirs) = setup_in("plans/review-tools");
    assert!(dirs[0].ends_with(".worktrees/review-tools-TICK-001"));
    commit(&dirs[0], "one", "TICK-001: one");
    git(&repo, &["merge", "--quiet", "--ff-only", "feat/t1"]);
    ticket_in(&env, "plans/review-tools", 1, "done");
    let head = git(&repo, &["rev-parse", "HEAD"]);
    let review = repo.join(format!(".worktrees/review-{}", &head[..7]));
    let at = review.to_str().unwrap();
    git(&repo, &["worktree", "add", "--quiet", "--detach", at]);
    // Work of the user's own in one, merged.
    let own = repo.join(".worktrees/review-a1b2c3d");
    let at = own.to_str().unwrap();
    git(&repo, &["worktree", "add", "--quiet", "-b", "own", at]);
    let space = env.spaces().default_space().clone();

    let swept = space
        .sweep_worktrees(&env.home(), &SystemRunner::default())
        .unwrap();

    assert_eq!(
        swept,
        WorktreeSweep {
            removed: vec![dirs[0].clone()],
            ..WorktreeSweep::default()
        }
    );
    assert!(review.join("readme").is_file() && own.join("readme").is_file());
    // Nor does such a plan's ticket lose its own.
    let again = space.ticket_worktree(
        "plans/review-tools/tickets/TICK-002-t2.md",
        &env.home(),
        &SystemRunner::default(),
    );
    assert!(!again.unwrap().created);
}

#[test]
fn a_worktree_whose_ticket_slate_cant_find_is_kept() {
    let (env, repo, dirs) = setup();
    let space = env.spaces().default_space().clone();
    std::fs::remove_file(space.path().join(format!("{PLANS}/tickets/TICK-004-t4.md"))).unwrap();

    let swept = space
        .sweep_worktrees(&env.home(), &SystemRunner::default())
        .unwrap();

    assert_eq!(swept, WorktreeSweep::default());
    assert!(dirs[3].exists());
    assert!(branches(&repo).contains(&"feat/t4".to_string()));
}

#[test]
fn a_plan_outside_projects_counts_and_a_failure_is_reported_while_the_sweep_goes_on() {
    let (env, repo, dirs) = setup_in("plans/2026-12-28-csv-import");
    for (n, dir) in [(1, &dirs[0]), (2, &dirs[1])] {
        commit(dir, &format!("f{n}"), &format!("TICK-00{n}: work"));
        git(
            &repo,
            &["merge", "--quiet", "--no-edit", &format!("feat/t{n}")],
        );
        ticket_in(&env, "plans/2026-12-28-csv-import", n, "done");
    }
    // A locked worktree can't be removed: reported, and TICK-002 still goes.
    git(&repo, &["worktree", "lock", &dirs[0].display().to_string()]);
    let space = env.spaces().default_space().clone();

    let swept = space
        .sweep_worktrees(&env.home(), &SystemRunner::default())
        .unwrap();

    assert_eq!(swept.removed, vec![dirs[1].clone()]);
    assert_eq!(swept.errors.len(), 1, "{:?}", swept.errors);
    assert!(
        swept.errors[0].starts_with("2026-12-28-csv-import-TICK-001 not removed: "),
        "{:?}",
        swept.errors
    );
    assert!(dirs[0].exists());
    assert_eq!(
        branches(&repo),
        vec!["feat/t1", "feat/t3", "feat/t4", "main"]
    );
}

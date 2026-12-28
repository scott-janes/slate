//! A ticket's worktree (`slate_core::worktrees`): `<repo>/.worktrees/<plan
//! slug>-TICK-NNN` on the ticket's branch (its `branch:`, else the
//! convention), off the base on trunk or its blocker's branch on stacked,
//! made once and reused, for a ready ticket only; `.worktrees/` hidden through `.git/info/exclude`,
//! written once. Real git in temp repositories.

mod support;

use std::path::Path;
use std::process::Command;

use slate_core::runner::SystemRunner;
use slate_core::worktrees::{self, Worktree};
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

const PLAN: &str = "projects/app/plans/2026-12-28-csv-import/plan.md";

fn ticket_path(n: u32, slug: &str) -> String {
    format!("projects/app/plans/2026-12-28-csv-import/tickets/TICK-00{n}-{slug}.md")
}

/// A Space mapping project `app` to a fresh repo on `main` with `flow`.
fn setup(flow: &str) -> (TempSpace, std::path::PathBuf) {
    let env = TempSpace::new();
    let repo = env.home().join("git/app");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    commit(&repo, "readme", "Start");
    env.put(
        "_config.md",
        &format!("# Project map\n\n| Repo path | Slug | Base branch | Flow |\n|---|---|---|---|\n| ~/git/app | app | main | {flow} |\n"),
    );
    env.put(PLAN, "---\ntype: plan\nproject: app\n---\n# CSV import\n");
    (env, repo)
}

fn ticket(env: &TempSpace, n: u32, slug: &str, front: &str) -> String {
    let path = ticket_path(n, slug);
    env.put(
        &path,
        &format!("---\ntype: ticket\nid: TICK-00{n}\n{front}---\n# TICK-00{n}: T\n"),
    );
    path
}

fn exclude(repo: &Path) -> String {
    std::fs::read_to_string(repo.join(".git/info/exclude")).unwrap_or_default()
}

#[test]
fn a_trunk_ticket_gets_its_worktree_on_its_branch_off_the_base_hidden_by_exclude() {
    let (env, repo) = setup("trunk");
    let t = ticket(&env, 2, "parse", "status: todo\n");
    let space = env.spaces().default_space().clone();

    let wt = space
        .ticket_worktree(&t, &env.home(), &SystemRunner::default())
        .unwrap();
    let dir = repo.join(".worktrees/2026-12-28-csv-import-TICK-002");
    assert_eq!(
        wt,
        Worktree {
            path: dir.clone(),
            branch: "feat/csv-import-02-parse".into(),
            created: true
        }
    );
    assert_eq!(
        git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]).trim(),
        "feat/csv-import-02-parse"
    );
    assert_eq!(
        git(&dir, &["rev-parse", "HEAD"]),
        git(&repo, &["rev-parse", "main"])
    );
    assert!(exclude(&repo).lines().any(|l| l == ".worktrees/"));
    assert_eq!(
        git(&repo, &["status", "--porcelain"]),
        "",
        "the worktree folder is hidden"
    );
}

#[test]
fn a_worktree_is_reused_and_the_exclude_line_written_once() {
    let (env, repo) = setup("trunk");
    let t = ticket(&env, 2, "parse", "branch: feat/mine\n");
    let space = env.spaces().default_space().clone();
    let runner = SystemRunner::default();

    let first = space.ticket_worktree(&t, &env.home(), &runner).unwrap();
    commit(&first.path, "work", "TICK-002: work");
    let again = space.ticket_worktree(&t, &env.home(), &runner).unwrap();

    assert_eq!(
        again,
        Worktree {
            created: false,
            ..first.clone()
        }
    );
    assert_eq!(
        again.branch, "feat/mine",
        "its own branch: wins over the convention"
    );
    assert_eq!(exclude(&repo).matches(".worktrees/").count(), 1);
    assert_eq!(
        worktrees::list(&runner, &repo).unwrap(),
        [Worktree {
            created: false,
            ..first
        }],
        "slate's worktrees, not the main checkout"
    );
}

#[test]
fn a_stacked_ticket_branches_off_its_done_blockers_unmerged_branch() {
    let (env, repo) = setup("stacked");
    ticket(
        &env,
        1,
        "schema",
        "status: done\nbranch: feat/csv-import-01-schema\n",
    );
    let t = ticket(&env, 2, "parse", "status: todo\nblocked_by: [TICK-001]\n");
    git(&repo, &["branch", "feat/csv-import-01-schema"]);
    git(&repo, &["switch", "--quiet", "feat/csv-import-01-schema"]);
    commit(&repo, "schema", "TICK-001: schema");
    git(&repo, &["switch", "--quiet", "main"]);
    let space = env.spaces().default_space().clone();

    let wt = space
        .ticket_worktree(&t, &env.home(), &SystemRunner::default())
        .unwrap();
    assert_eq!(
        git(&wt.path, &["rev-parse", "HEAD"]),
        git(&repo, &["rev-parse", "feat/csv-import-01-schema"])
    );
}

#[test]
fn a_page_that_isnt_a_ticket_with_a_repo_has_no_worktree() {
    let (env, _) = setup("trunk");
    let space = env.spaces().default_space().clone();
    let err = space
        .ticket_worktree(PLAN, &env.home(), &SystemRunner::default())
        .unwrap_err();
    assert_eq!(
        err,
        format!("`{PLAN}` isn't a ticket: only a ticket builds in a worktree")
    );
}

#[test]
fn the_branch_convention_names_the_plan_topic_the_ticket_number_and_its_topic() {
    assert_eq!(
        worktrees::branch_for("2026-12-28-csv-import", "TICK-012", "TICK-012-export-rows"),
        "feat/csv-import-12-export-rows"
    );
    assert_eq!(
        worktrees::branch_for("ENG-142-export", "TICK-003", "TICK-003"),
        "feat/ENG-142-export-03"
    );
}

#[test]
fn only_a_ready_ticket_builds_in_a_worktree() {
    let (env, repo) = setup("trunk");
    ticket(&env, 1, "schema", "status: todo\n");
    let t = ticket(&env, 2, "parse", "status: todo\nblocked_by: [TICK-001]\n");
    let space = env.spaces().default_space().clone();

    let err = space
        .ticket_worktree(&t, &env.home(), &SystemRunner::default())
        .unwrap_err();
    assert_eq!(
        err,
        "TICK-002 waits for TICK-001: only a ready ticket builds in a worktree"
    );
    assert!(!repo.join(".worktrees").exists());
}

#[test]
fn the_branch_a_worktree_made_is_written_on_a_ticket_without_one_once() {
    let (env, _) = setup("trunk");
    let t = ticket(&env, 2, "parse", "status: todo\n");
    let space = env.spaces().default_space().clone();
    let wt = space
        .ticket_worktree(&t, &env.home(), &SystemRunner::default())
        .unwrap();

    let written = space
        .record_branch(&t, &wt.branch, slate_core::pages::Author::Slate)
        .unwrap();
    assert!(written.is_some());
    let text = space.read(&t).unwrap().text().to_string();
    assert!(
        text.contains("branch: feat/csv-import-02-parse\n"),
        "{text}"
    );
    let again = space
        .record_branch(&t, "feat/other", slate_core::pages::Author::Slate)
        .unwrap();
    assert!(again.is_none(), "a ticket's own branch: is never replaced");
}

#[test]
fn a_worktree_deleted_by_hand_is_made_again_not_reused() {
    let (env, _) = setup("trunk");
    let t = ticket(&env, 2, "parse", "status: todo\n");
    let space = env.spaces().default_space().clone();
    let runner = SystemRunner::default();
    let first = space.ticket_worktree(&t, &env.home(), &runner).unwrap();
    std::fs::remove_dir_all(&first.path).unwrap();

    let again = space.ticket_worktree(&t, &env.home(), &runner).unwrap();
    assert!(
        again.created && again.path.join("readme").is_file(),
        "{again:?}"
    );
}

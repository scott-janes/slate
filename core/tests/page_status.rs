//! What the status bar shows about a Space and its open Page: the Space's
//! git branch and uncommitted Pages (real `git` on temp dirs), and the open
//! Cards and grill questions on a Page (the format doc's examples).

mod support;

use std::path::Path;

use slate_core::cards::{self, OpenCounts};
use slate_core::git::{GitPage, GitState, GitStatus};
use support::{TempSpace, block};

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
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
}

fn page(path: &str, status: GitStatus) -> GitPage {
    GitPage {
        path: path.to_string(),
        status,
    }
}

#[test]
fn a_space_that_is_not_a_git_repo_has_no_git_state() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n");

    assert_eq!(env.spaces().get(None).unwrap().git_state(), None);
}

#[test]
fn git_state_is_the_branch_and_the_count_of_pages_changed_or_new() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n");
    env.put("plans/b.md", "# B\n");
    env.put("notes.txt", "x\n");
    git(&env.dir(), &["init", "--quiet", "--initial-branch=main"]);
    git(&env.dir(), &["add", "."]);
    git(&env.dir(), &["commit", "--quiet", "-m", "start"]);

    env.put("a.md", "# A changed\n");
    env.put("plans/new/c.md", "# C\n");
    env.put("notes.txt", "not a Page\n");
    std::fs::remove_file(env.dir().join("plans/b.md")).unwrap();

    assert_eq!(
        env.spaces().get(None).unwrap().git_state(),
        Some(GitState {
            branch: "main".to_string(),
            uncommitted: 3,
            pages: vec![
                page("a.md", GitStatus::Modified),
                page("plans/b.md", GitStatus::Deleted),
                page("plans/new/c.md", GitStatus::New),
            ],
        })
    );
}

#[test]
fn a_clean_repo_on_a_branch_with_no_commits_yet_has_its_branch() {
    let env = TempSpace::new();
    git(&env.dir(), &["init", "--quiet", "--initial-branch=notes"]);

    assert_eq!(
        env.spaces().get(None).unwrap().git_state(),
        Some(GitState {
            branch: "notes".to_string(),
            uncommitted: 0,
            pages: vec![],
        })
    );
}

#[test]
fn a_space_inside_a_bigger_repo_counts_only_its_own_pages() {
    let env = TempSpace::new();
    // The repo is the temp root; the Space is its `notes` folder.
    git(env.root(), &["init", "--quiet", "--initial-branch=main"]);
    env.put("a.md", "# A\n");
    std::fs::write(env.root().join("outside.md"), "# not in the Space\n").unwrap();

    assert_eq!(
        env.spaces().get(None).unwrap().git_state(),
        Some(GitState {
            branch: "main".to_string(),
            uncommitted: 1,
            pages: vec![page("a.md", GitStatus::New)],
        })
    );
}

#[test]
fn open_cards_on_a_page_are_those_with_unticked_boxes() {
    let text = block("card-status-values", "Input");

    assert_eq!(
        cards::open_counts("plans/TICK-001.md", &text),
        OpenCounts {
            cards: 3,
            questions: 0,
        }
    );
}

#[test]
fn a_grill_round_counts_its_open_questions_not_its_round_card() {
    let text = block("grill-round", "Input");

    assert_eq!(
        cards::open_counts("grill/round-01.md", &text),
        OpenCounts {
            cards: 0,
            questions: 1,
        }
    );
}

#[test]
fn a_renamed_page_counts_once() {
    let env = TempSpace::new();
    env.put("old.md", "# Old\n");
    env.put("b.md", "# B\n");
    git(&env.dir(), &["init", "--quiet", "--initial-branch=main"]);
    git(&env.dir(), &["add", "."]);
    git(&env.dir(), &["commit", "--quiet", "-m", "start"]);

    git(&env.dir(), &["mv", "old.md", "new.md"]);
    env.put("b.md", "# B changed\n");

    assert_eq!(
        env.spaces().get(None).unwrap().git_state(),
        Some(GitState {
            branch: "main".to_string(),
            uncommitted: 2,
            pages: vec![
                page("b.md", GitStatus::Modified),
                page("new.md", GitStatus::Renamed),
            ],
        })
    );
}

#[test]
fn a_branch_tracking_a_remote_is_named_without_the_remote() {
    let env = TempSpace::new();
    let upstream = env.root().join("upstream");
    std::fs::create_dir_all(&upstream).unwrap();
    git(&upstream, &["init", "--quiet", "--initial-branch=main"]);
    std::fs::write(upstream.join("a.md"), "# A\n").unwrap();
    git(&upstream, &["add", "."]);
    git(&upstream, &["commit", "--quiet", "-m", "start"]);
    std::fs::remove_dir_all(env.dir()).unwrap();
    git(
        env.root(),
        &[
            "clone",
            "--quiet",
            "upstream",
            &env.dir().display().to_string(),
        ],
    );
    env.put("b.md", "# B\n");
    git(&env.dir(), &["add", "."]);
    git(&env.dir(), &["commit", "--quiet", "-m", "ahead"]);

    assert_eq!(
        env.spaces().get(None).unwrap().git_state(),
        Some(GitState {
            branch: "main".to_string(),
            uncommitted: 0,
            pages: vec![],
        })
    );
}

#[test]
fn a_detached_head_is_named_head() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n");
    git(&env.dir(), &["init", "--quiet", "--initial-branch=main"]);
    git(&env.dir(), &["add", "."]);
    git(&env.dir(), &["commit", "--quiet", "-m", "start"]);
    git(&env.dir(), &["checkout", "--quiet", "--detach"]);

    assert_eq!(
        env.spaces().get(None).unwrap().git_state(),
        Some(GitState {
            branch: "HEAD".to_string(),
            uncommitted: 0,
            pages: vec![],
        })
    );
}

#[cfg(unix)]
#[test]
fn reading_the_git_state_never_runs_the_repos_fsmonitor_hook() {
    use std::os::unix::fs::PermissionsExt;
    let env = TempSpace::new();
    env.put("a.md", "# A\n");
    git(&env.dir(), &["init", "--quiet", "--initial-branch=main"]);
    let ran = env.root().join("fsmonitor-ran");
    let hook = env.root().join("hook.sh");
    std::fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", ran.display())).unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    git(
        &env.dir(),
        &["config", "core.fsmonitor", &hook.display().to_string()],
    );

    let state = env.spaces().get(None).unwrap().git_state();

    assert_eq!(state.map(|s| s.uncommitted), Some(1));
    assert!(!ran.exists(), "the repo's core.fsmonitor hook ran");
}

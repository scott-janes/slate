//! A Space changed on two computers since they last synced: what is in
//! different places is put together, by itself.

mod support;

use std::path::Path;
use std::time::Duration;

use slate_core::history::{By, HistoryError};
use slate_core::spaces::Space;
use support::TempSpace;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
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

const PAGE: &str = "# Plan\n\nstatus: todo\n\none\n\ntwo\n\nthree\n";

/// `laptop` and `server`, synced through `remote.git`, with `plan.md`.
fn computers() -> (TempSpace, Space, Space) {
    let env = TempSpace::with(&["laptop", "server"]);
    let url = env.root().join("remote.git").display().to_string();
    git(
        env.root(),
        &["init", "--quiet", "--bare", "-b", "main", &url],
    );
    env.put("plan.md", PAGE);
    git(&env.dir(), &["init", "--quiet", "-b", "main"]);
    git(&env.dir(), &["remote", "add", "origin", &url]);
    let space = |name: &str| env.spaces().get(Some(name)).unwrap().clone();
    let laptop = space("laptop");
    commit(&laptop, "plan.md");
    laptop.sync().unwrap();
    std::fs::remove_dir(env.dir_of("server")).unwrap();
    git(
        env.root(),
        &[
            "-c",
            "core.autocrlf=false",
            "clone",
            "--quiet",
            &url,
            "server",
        ],
    );
    let server = space("server");
    (env, laptop, server)
}

fn commit(space: &Space, path: &str) {
    space
        .commit_pages(&[path.to_string()], By::You)
        .unwrap()
        .unwrap();
}

#[test]
fn changes_to_different_pages_and_lines_are_put_together() {
    let (env, laptop, server) = computers();
    env.put_in("server", "plan.md", &PAGE.replace("todo", "done"));
    commit(&server, "plan.md");
    server.sync().unwrap();
    env.put("plan.md", &PAGE.replace("three", "3"));
    env.put("new.md", "# New\n");
    commit(&laptop, "plan.md");
    commit(&laptop, "new.md");

    let done = laptop.sync().unwrap();
    server.sync().unwrap();

    assert!(done.pulled && done.pushed);
    let both = "# Plan\n\nstatus: done\n\none\n\ntwo\n\n3\n";
    assert_eq!(env.contents("plan.md"), both);
    assert_eq!(env.contents_in("server", "plan.md"), both);
    assert_eq!(env.contents_in("server", "new.md"), "# New\n");
    assert_eq!(laptop.ahead_behind().unwrap(), (0, 0));
    assert_eq!(
        git(&env.dir(), &["log", "-1", "--format=%s"]).trim(),
        "slate: merge changes from another computer"
    );
}

#[test]
fn an_edit_not_committed_yet_is_waited_for_not_lost() {
    let (env, laptop, server) = computers();
    env.put_in("server", "plan.md", &PAGE.replace("todo", "done"));
    commit(&server, "plan.md");
    server.sync().unwrap();
    env.put("a.md", "# A\n");
    commit(&laptop, "a.md");
    let typing = PAGE.replace("three", "thr");
    env.put("plan.md", &typing);

    let err = laptop.sync().unwrap_err();

    assert!(err.is_passing(), "{err}");
    assert_eq!(env.contents("plan.md"), typing);
    commit(&laptop, "plan.md");
    laptop.sync().unwrap();
    assert_eq!(
        env.contents("plan.md"),
        PAGE.replace("three", "thr").replace("todo", "done")
    );
}

#[test]
fn a_merge_the_user_has_begun_is_left_alone() {
    let (env, laptop, server) = computers();
    env.put_in("server", "plan.md", &PAGE.replace("todo", "done"));
    commit(&server, "plan.md");
    server.sync().unwrap();
    env.put("a.md", "# A\n");
    commit(&laptop, "a.md");
    laptop.fetch().unwrap();
    git(&env.dir(), &["merge", "--no-commit", "@{upstream}"]);

    let err = laptop.sync().unwrap_err();

    assert!(matches!(err, HistoryError::Diverged { .. }), "{err}");
    assert!(env.dir().join(".git/MERGE_HEAD").exists());
}

#[test]
fn a_space_in_a_bigger_repository_is_never_merged() {
    let env = TempSpace::with(&["one", "two"]);
    let url = env.root().join("remote.git").display().to_string();
    git(
        env.root(),
        &["init", "--quiet", "--bare", "-b", "main", &url],
    );
    // Each Space is `notes/` in a clone of one repository.
    for (repo, name) in [("one", "in-one"), ("two", "in-two")] {
        std::fs::remove_dir(env.dir_of(repo)).unwrap();
        git(env.root(), &["clone", "--quiet", &url, repo]);
        let notes = env.dir_of(repo).join("notes");
        std::fs::create_dir(&notes).unwrap();
        env.config().add_space(name, &notes).unwrap();
    }
    let space = |name: &str| env.spaces().get(Some(name)).unwrap().clone();
    let write = |name: &str, page: &str| {
        std::fs::write(space(name).path().join(page), "# P\n").unwrap();
        commit(&space(name), page);
    };
    write("in-one", "a.md");
    space("in-one").sync().unwrap();
    git(&env.dir_of("two"), &["pull", "--quiet", "origin", "main"]);
    write("in-one", "b.md");
    space("in-one").sync().unwrap();
    write("in-two", "c.md");

    let err = space("in-two").sync().unwrap_err();

    assert!(matches!(err, HistoryError::Diverged { .. }), "{err}");
}

#[test]
fn pages_nothing_has_committed_are_once_they_have_been_left_alone() {
    let (env, laptop, _) = computers();
    env.put("a.md", "# A\n");
    std::fs::remove_file(env.dir().join("plan.md")).unwrap();

    assert!(
        laptop
            .commit_left(Duration::from_secs(60))
            .unwrap()
            .is_none()
    );
    let made = laptop.commit_left(Duration::ZERO).unwrap().unwrap();

    assert_eq!(made.subject, "slate (outside): 2 pages");
    assert_eq!(laptop.git_state().unwrap().uncommitted, 0);
}

#[test]
fn everything_waiting_is_committed_by_who_changed_it_images_too() {
    let (env, laptop, server) = computers();
    env.put("mine.md", "# Mine\n");
    env.put("agent.md", "# Agent\n");
    env.put("plans/assets/plan-1.png", "png");
    env.put("code.rs", "fn main() {}\n");
    std::fs::rename(env.dir().join("plan.md"), env.dir().join("moved.md")).unwrap();

    let by = |page: &str| match page {
        "agent.md" => By::Claude,
        "mine.md" => By::You,
        _ => By::Outside,
    };
    assert_eq!(laptop.commit_everything(by).unwrap(), 5);
    assert_eq!(laptop.commit_everything(by).unwrap(), 0);

    assert_eq!(
        git(&env.dir(), &["log", "-4", "--format=%s"]),
        "slate: 1 image\nslate (outside): 2 pages\nslate (claude): 1 page\nslate: 1 page\n"
    );
    assert_eq!(
        git(&env.dir(), &["status", "--porcelain"]),
        "?? code.rs\n",
        "any other file is left alone"
    );
    laptop.sync().unwrap();
    server.sync().unwrap();
    assert!(server.path().join("plans/assets/plan-1.png").is_file());
    assert!(server.path().join("moved.md").is_file() && !server.path().join("plan.md").exists());
}

#[test]
fn nothing_is_committed_into_a_merge_the_user_has_begun() {
    let (env, laptop, server) = computers();
    env.put_in("server", "plan.md", &PAGE.replace("todo", "done"));
    commit(&server, "plan.md");
    server.sync().unwrap();
    env.put("a.md", "# A\n");
    commit(&laptop, "a.md");
    laptop.fetch().unwrap();
    git(&env.dir(), &["merge", "--no-commit", "@{upstream}"]);
    env.put("b.md", "# B\n");

    assert!(laptop.is_merging());
    assert_eq!(laptop.commit_everything(|_| By::You).unwrap(), 0);
}

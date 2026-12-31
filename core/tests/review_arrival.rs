//! REVIEW in a Space brought to this computer: what was in it when it came
//! counts as reviewed, what changes after that doesn't. Real git, the
//! remote a bare repository.

mod support;

use std::path::Path;

use slate_core::history::By;
use slate_core::review::{Review, ReviewState};
use slate_core::server::{Address, Ask, ServerFiles, Shell, upload};
use slate_core::spaces::Space;
use support::TempSpace;

fn git(dir: &Path, args: &[&str]) {
    git_at(dir, now(), args);
}

/// Runs git in `dir`, its commits dated `time`.
fn git_at(dir: &Path, time: i64, args: &[&str]) {
    let date = format!("@{time} +0000");
    let out = std::process::Command::new("git")
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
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
}

fn now() -> i64 {
    slate_core::history::now().as_secs() as i64
}

const HOUR: i64 = 60 * 60;
const URL: &str = "ssh://git@nas.local:2222/slate/pc.git";

/// The Space `mac`, synced with `remote.git`: an hour ago Claude wrote
/// `plan.md` and somebody else `notes.md`. `pc`, configured too, has no
/// folder yet.
fn a_mac_with_a_remote() -> (TempSpace, String) {
    let env = TempSpace::with(&["mac", "pc"]);
    std::fs::remove_dir(env.dir_of("pc")).unwrap();
    let url = env.root().join("remote.git").display().to_string();
    git(
        env.root(),
        &["init", "--quiet", "--bare", "-b", "main", &url],
    );
    git(&env.dir(), &["init", "--quiet", "-b", "main"]);
    git(&env.dir(), &["remote", "add", "origin", &url]);
    let old = now() - HOUR;
    for (page, text, subject) in [
        ("plan.md", "# Plan\n", "slate (claude): 1 page"),
        ("notes.md", "# Notes\n", "Notes"),
    ] {
        env.put(page, text);
        git(&env.dir(), &["add", "-A"]);
        git_at(&env.dir(), old, &["commit", "--quiet", "-m", subject]);
    }
    space(&env, "mac").sync().unwrap();
    (env, url)
}

fn space(env: &TempSpace, name: &str) -> Space {
    env.spaces().get(Some(name)).unwrap().clone()
}

/// REVIEW's list in the Space `name`: each Page, its state and its counts.
fn listed(env: &TempSpace, name: &str) -> Vec<(String, ReviewState, usize, usize)> {
    let space = space(env, name);
    let review = Review::of(&env.config(), &space).unwrap();
    review
        .list(now() + 5, &[])
        .into_iter()
        .map(|e| (e.path, e.state, e.added, e.removed))
        .collect()
}

fn pending(path: &str, added: usize, removed: usize) -> (String, ReviewState, usize, usize) {
    (path.to_string(), ReviewState::Pending, added, removed)
}

/// Claude writes `text` to `page` in the Space `name`, through slate.
fn claude_writes(env: &TempSpace, name: &str, page: &str, text: &str) {
    env.put_in(name, page, text);
    space(env, name)
        .commit_pages(&[page.to_string()], By::Claude)
        .unwrap()
        .unwrap();
}

/// A server that is ready, its `pc` at [`URL`].
struct Ready;

impl Shell for Ready {
    fn run(&self, _: &str, line: &mut dyn FnMut(&str)) -> Result<slate_core::runner::Ran, String> {
        let stdout = "slate-host-key: ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIHostKeyOfTheServer\nslate-ready: 2222\n";
        stdout.lines().for_each(line);
        Ok(slate_core::runner::Ran {
            stdout: stdout.to_string(),
            ..Default::default()
        })
    }
}

/// "My server…" for `space`, against that server.
fn my_server(env: &TempSpace, space: &Space) {
    let ask = Ask {
        at: &Address::parse("nas.local").unwrap(),
        shell: &Ready,
        files: &ServerFiles::new(env.root().join("server")),
        public_key: "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMyKeyMyKeyMyKey1",
        computer: "pc",
    };
    upload(space, &ask, false, &mut |_| ()).unwrap();
}

#[test]
fn a_space_cloned_here_has_nothing_to_review() {
    let (env, url) = a_mac_with_a_remote();
    assert_eq!(listed(&env, "mac").len(), 2, "on the Mac they wait");

    Space::clone_into(&env.dir_of("pc"), &url).unwrap();

    assert_eq!(env.contents_in("pc", "plan.md"), "# Plan\n");
    assert_eq!(listed(&env, "pc"), []);
}

#[test]
fn an_empty_space_filled_from_the_server_has_nothing_to_review() {
    let (env, url) = a_mac_with_a_remote();
    // The branch git gives a new repository here may be another.
    for branch in ["main", "master"] {
        let pc = env.dir_of("pc");
        std::fs::create_dir(&pc).unwrap();
        git(&pc, &["init", "--quiet", "-b", branch]);
        git(&pc, &["config", &format!("url.{url}.insteadOf"), URL]);
        let space = space(&env, "pc");

        my_server(&env, &space);

        assert_eq!(env.contents_in("pc", "plan.md"), "# Plan\n");
        assert_eq!(listed(&env, "pc"), [], "from {branch}");
        claude_writes(&env, "pc", "plan.md", "# Plan\n\nMore.\n");
        assert_eq!(listed(&env, "pc"), [pending("plan.md", 2, 0)]);
        std::fs::remove_dir_all(&pc).unwrap();
    }
}

#[test]
fn a_change_made_here_after_it_came_is_reviewed_against_what_came() {
    let (env, url) = a_mac_with_a_remote();
    Space::clone_into(&env.dir_of("pc"), &url).unwrap();

    claude_writes(&env, "pc", "plan.md", "# Plan\n\nMore.\n");

    assert_eq!(listed(&env, "pc"), [pending("plan.md", 2, 0)]);
    let pc = space(&env, "pc");
    let review = Review::of(&env.config(), &pc).unwrap();
    let diff = review.diff("plan.md", now() + 5, &[]).unwrap();
    assert_eq!(diff.base, "# Plan\n");
}

#[test]
fn a_change_a_later_sync_brings_is_reviewed_even_if_older_than_the_clone() {
    let (env, url) = a_mac_with_a_remote();
    // Committed on the Mac before the clone, synced after it.
    env.put("plan.md", "# Plan\n\nMore.\n");
    git(&env.dir(), &["add", "-A"]);
    let subject = "slate (claude): 1 page";
    git_at(
        &env.dir(),
        now() - HOUR / 2,
        &["commit", "--quiet", "-m", subject],
    );
    Space::clone_into(&env.dir_of("pc"), &url).unwrap();
    assert_eq!(listed(&env, "pc"), []);

    space(&env, "mac").sync().unwrap();
    space(&env, "pc").sync().unwrap();

    assert_eq!(listed(&env, "pc"), [pending("plan.md", 2, 0)]);
}

#[test]
fn a_space_brought_again_starts_over_whatever_was_reviewed_before() {
    let (env, url) = a_mac_with_a_remote();
    let folder = env.dir_of("pc");
    // Another tool's clone of before, reviewed an hour ago.
    git(env.root(), &["init", "--quiet", "-b", "main", "pc"]);
    git(&folder, &["pull", "--quiet", &url, "main"]);
    let pc = space(&env, "pc");
    let review = Review::of(&env.config(), &pc).unwrap();
    review.accept_file("plan.md", now() - HOUR, &[]).unwrap();
    env.put("plan.md", "# Plan\n\nFrom the Mac.\n");
    space(&env, "mac")
        .commit_pages(&["plan.md".to_string()], By::Claude)
        .unwrap();
    space(&env, "mac").sync().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();

    Space::clone_into(&folder, &url).unwrap();
    assert_eq!(listed(&env, "pc"), []);

    claude_writes(&env, "pc", "plan.md", "# Plan\n\nFrom the Mac.\nHere.\n");
    assert_eq!(listed(&env, "pc"), [pending("plan.md", 1, 0)]);
}

#[test]
fn what_was_reviewed_since_it_came_is_kept() {
    let (env, url) = a_mac_with_a_remote();
    Space::clone_into(&env.dir_of("pc"), &url).unwrap();
    claude_writes(&env, "pc", "plan.md", "# Plan\n\nMore.\n");
    let pc = space(&env, "pc");
    let review = Review::of(&env.config(), &pc).unwrap();

    review.accept_file("plan.md", now() + 5, &[]).unwrap();

    assert_eq!(
        listed(&env, "pc"),
        [("plan.md".to_string(), ReviewState::Accepted, 2, 0)]
    );
}

#[test]
fn a_private_projects_reviews_outlive_the_space_being_filled() {
    let (env, url) = a_mac_with_a_remote();
    let pc = env.dir_of("pc");
    git(env.root(), &["init", "--quiet", "-b", "main", "pc"]);
    git(&pc, &["config", &format!("url.{url}.insteadOf"), URL]);
    let page = "projects/diary/today.md";
    env.put_in("pc", page, "One.\n");
    let space = space(&env, "pc");
    space.make_private("diary").unwrap();
    env.put_in("pc", page, "One.\nTwo.\n");
    let diary = pc.join("projects/diary");
    git(&diary, &["add", "-A"]);
    let theirs = ["commit", "--quiet", "-m", "slate (claude): 1 page"];
    git_at(&diary, now() - HOUR, &theirs);
    let review = Review::of(&env.config(), &space).unwrap();
    review.accept_file(page, now() - HOUR, &[]).unwrap();
    let accepted = [(page.to_string(), ReviewState::Accepted, 1, 0)];
    assert_eq!(listed(&env, "pc"), accepted);

    my_server(&env, &space);

    assert_eq!(env.contents_in("pc", "plan.md"), "# Plan\n");
    assert_eq!(listed(&env, "pc"), accepted);
}

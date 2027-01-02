//! `slate pull` and `slate push` run as a server's user would, with the
//! config, home, cache and data in temp dirs, against another clone.
#![cfg(not(feature = "desktop"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// A server with the Space `notes` in `notes/`, and `laptop/`, a clone of
/// the same remote.
struct Server(tempfile::TempDir);

impl Server {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::create_dir_all(root.join("config")).unwrap();
        git(root, &["init", "--quiet", "--bare", "-b", "main", "remote"]);
        git(root, &["clone", "--quiet", "remote", "laptop"]);
        let here = Self(dir);
        here.laptop_sends("a.md", "# A\n");
        git(here.0.path(), &["clone", "--quiet", "remote", "notes"]);
        std::fs::write(
            here.path("config/config.toml"),
            format!(
                "[[space]]\nname = \"notes\"\npath = '{}'\n",
                here.path("notes").display()
            ),
        )
        .unwrap();
        here
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn laptop_sends(&self, page: &str, text: &str) {
        let laptop = self.path("laptop");
        git(&laptop, &["checkout", "--quiet", "-B", "main"]);
        std::fs::write(laptop.join(page), text).unwrap();
        git(&laptop, &["add", "-A"]);
        git(&laptop, &["commit", "--quiet", "-m", "From the laptop"]);
        git(&laptop, &["push", "--quiet", "origin", "main"]);
    }

    fn slate(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_slate"))
            .args(args)
            .env("SLATE_CONFIG_DIR", self.path("config"))
            .env("SLATE_CACHE_DIR", self.path("cache"))
            .env("SLATE_DATA_DIR", self.path("data"))
            .env("HOME", self.path("home"))
            .output()
            .unwrap()
    }

    /// What `slate <args>` prints, having worked.
    fn says(&self, args: &[&str]) -> String {
        let out = self.slate(args);
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
}

#[test]
fn push_commits_everything_and_sends_it_with_what_others_sent_taken_in() {
    let server = Server::new();
    std::fs::write(server.path("notes/b.md"), "# B\n").unwrap();
    server.laptop_sends("c.md", "# C\n");

    assert_eq!(
        server.says(&["push", "notes"]),
        "notes: committed 1 file, took in 1 commit, pushed\n"
    );
    assert_eq!(server.says(&["push"]), "notes is up to date\n");

    let sent = git(&server.path("remote"), &["ls-tree", "--name-only", "main"]);
    assert_eq!(sent, "a.md\nb.md\nc.md\n");
}

#[test]
fn pull_takes_in_what_others_sent_and_sends_nothing() {
    let server = Server::new();
    std::fs::write(server.path("notes/b.md"), "# B\n").unwrap();
    server.laptop_sends("c.md", "# C\n");

    assert_eq!(server.says(&["pull"]), "notes: took in 1 commit\n");
    assert_eq!(server.says(&["pull"]), "notes is up to date\n");

    assert!(server.path("notes/c.md").is_file());
    assert_eq!(
        git(&server.path("notes"), &["status", "--porcelain"]),
        "?? b.md\n"
    );
}

#[test]
fn pull_never_writes_over_an_edit_here_and_says_how_to_go_on() {
    let server = Server::new();
    std::fs::write(server.path("notes/a.md"), "# A\n\nHere\n").unwrap();
    server.laptop_sends("a.md", "# A, elsewhere\n");

    let out = server.slate(&["pull"]);

    assert!(!out.status.success());
    let said = String::from_utf8(out.stderr).unwrap();
    assert!(said.contains("`slate push notes`"), "{said}");
    assert_eq!(
        std::fs::read_to_string(server.path("notes/a.md")).unwrap(),
        "# A\n\nHere\n"
    );
}

#[test]
fn a_space_it_cant_sync_is_an_error() {
    let server = Server::new();
    assert!(!server.slate(&["push", "nope"]).status.success());
    assert_eq!(server.slate(&["pull", "--all"]).status.code(), Some(2));

    git(&server.path("notes"), &["remote", "remove", "origin"]);
    std::fs::write(server.path("notes/b.md"), "# B\n").unwrap();
    for way in ["push", "pull"] {
        let out = server.slate(&[way]);
        assert!(!out.status.success());
        let said = String::from_utf8(out.stderr).unwrap();
        assert!(said.contains("no remote"), "{said}");
    }
    let left = git(&server.path("notes"), &["status", "--porcelain"]);
    assert_eq!(left, "?? b.md\n", "nothing committed");
}

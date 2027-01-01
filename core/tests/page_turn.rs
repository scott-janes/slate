//! A save made while git changes the files checked out: git sees that a file
//! is as it knows it, and replaces it a moment later. A filter in the
//! repository holds git between the two, so what these tests are about
//! happens each time, not by luck.
#![cfg(unix)]

mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use slate_core::pages::{Author, PageError};
use slate_core::spaces::Space;
use support::TempSpace;

/// Checked out first, and slowly.
const SLOW: &str = "a.md";
const PAGE: &str = "b.md";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "git {args:?}: {said}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn change(dir: &Path, page: &str, from: &str, to: &str) {
    let file = dir.join(page);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(from));
    std::fs::write(file, text.replace(from, to)).unwrap();
    git(dir, &["commit", "--quiet", "-a", "-m", to]);
}

struct Slow {
    env: TempSpace,
    there: PathBuf,
}

impl Slow {
    /// A Space, and its clone on another computer.
    fn new() -> Self {
        let env = TempSpace::new();
        let (root, here) = (env.root().to_path_buf(), env.dir());
        let text = |t: &str| format!("# {t}\n\none\n\ntwo\n\nthree\n\nfour\n\nfive\n");
        git(
            &root,
            &["init", "--quiet", "--bare", "-b", "main", "remote"],
        );
        let url = root.join("remote").display().to_string();
        git(&here, &["init", "--quiet", "-b", "main"]);
        std::fs::write(here.join(SLOW), text("A")).unwrap();
        std::fs::write(here.join(PAGE), text("B")).unwrap();
        git(&here, &["add", "-A"]);
        git(&here, &["commit", "--quiet", "-m", "start"]);
        git(&here, &["remote", "add", "origin", &url]);
        git(&here, &["push", "--quiet", "-u", "origin", "main"]);
        git(&root, &["clone", "--quiet", "remote", "there"]);
        let there = root.join("there");
        Self { env, there }
    }

    fn space(&self) -> Space {
        self.env.spaces().default_space().clone()
    }

    fn held(&self) -> PathBuf {
        self.env.root().join("held")
    }

    /// From now on git stops for a second once it is replacing files here.
    fn slow(&self) {
        let here = self.env.dir();
        let held = self.held().display().to_string();
        let smudge = format!("touch '{held}'; sleep 1; cat");
        git(&here, &["config", "filter.slow.smudge", &smudge]);
        git(&here, &["config", "filter.slow.clean", "cat"]);
        std::fs::write(
            here.join(".git/info/attributes"),
            format!("{SLOW} filter=slow\n"),
        )
        .unwrap();
    }

    /// Runs `change` with `line` put at the end of the Page in the middle of
    /// it, again on what is there when that is refused, as an editor does.
    fn typing_in_the_middle(&self, line: &str, change: impl FnOnce(&Space)) {
        let space = self.space();
        std::thread::scope(|s| {
            s.spawn(|| {
                let start = Instant::now();
                // The text on screen is from before git began.
                let mut text = space.read(PAGE).unwrap().text().to_string();
                while !self.held().exists() {
                    assert!(start.elapsed() < Duration::from_secs(20), "git never began");
                    std::thread::sleep(Duration::from_millis(5));
                }
                loop {
                    let more = format!("{text}{line}\n");
                    match space.write_over(PAGE, &text, &more, Author::User) {
                        Ok(_) => break,
                        Err(PageError::ChangedOnDisk { disk, .. }) => text = disk,
                        Err(e) => panic!("{e}"),
                    }
                }
            });
            change(&space);
        });
    }

    fn assert_both(&self, theirs: &str) {
        let text = std::fs::read_to_string(self.env.dir().join(PAGE)).unwrap();
        assert!(text.contains(theirs), "{text}");
        assert!(text.ends_with("Typed.\n"), "{text}");
        assert!(!text.contains("<<<<<<<"), "{text}");
    }
}

#[test]
fn a_save_while_a_sync_brings_changes_in_is_kept() {
    let it = Slow::new();
    change(&it.there, SLOW, "one", "ONE");
    change(&it.there, PAGE, "one", "ONE");
    git(&it.there, &["push", "--quiet"]);
    it.slow();

    it.typing_in_the_middle("Typed.", |space| {
        space.sync().unwrap();
    });

    it.assert_both("ONE");
}

#[test]
fn a_save_while_a_sync_merges_is_kept() {
    let it = Slow::new();
    change(&it.there, SLOW, "one", "ONE");
    change(&it.there, PAGE, "one", "ONE");
    git(&it.there, &["push", "--quiet"]);
    change(&it.env.dir(), PAGE, "three", "THREE");
    it.slow();

    it.typing_in_the_middle("Typed.", |space| {
        space.sync().unwrap();
    });

    it.assert_both("ONE");
    it.assert_both("THREE");
}

/// Both moved the ticket, one by claiming it: slate settles that merge.
#[test]
fn a_save_while_a_claim_is_settled_is_kept() {
    let it = Slow::new();
    let here = it.env.dir();
    let ticket = "---\ntype: ticket\nid: TICK-001\nstatus: todo\n---\n# One\n\none\n";
    std::fs::write(here.join("b.md"), ticket).unwrap();
    git(&here, &["commit", "--quiet", "-a", "-m", "ticket"]);
    git(&here, &["push", "--quiet"]);
    git(&it.there, &["pull", "--quiet"]);
    change(&it.there, SLOW, "one", "ONE");
    let claimed = "status: doing\nbuilding: Desk k3f9x2qa";
    change(&it.there, PAGE, "status: todo", claimed);
    git(&it.there, &["push", "--quiet"]);
    change(&here, PAGE, "status: todo", "status: doing");
    it.slow();

    it.typing_in_the_middle("Typed.", |space| {
        space.sync().unwrap();
    });

    it.assert_both(claimed);
}

/// A save under way has the files: the sync fetches, and waits with the rest.
#[test]
fn a_sync_waits_for_a_save_under_way() {
    let it = Slow::new();
    change(&it.there, PAGE, "one", "ONE");
    git(&it.there, &["push", "--quiet"]);
    let folder = std::fs::File::open(it.env.dir()).unwrap();
    folder.lock().unwrap();
    let space = it.space();
    std::thread::scope(|s| {
        let syncing = s.spawn(|| space.sync().unwrap());
        std::thread::sleep(Duration::from_millis(700));
        assert!(!syncing.is_finished());
        // The fetch is over: only the files wait.
        assert_eq!(space.ahead_behind().unwrap(), (0, 1));
        drop(folder);
        assert!(syncing.join().unwrap().pulled);
    });
    assert!(
        std::fs::read_to_string(it.env.dir().join(PAGE))
            .unwrap()
            .contains("ONE")
    );
}

/// A commit made here while a merge goes on stages its Page, and keeps the
/// merge from being finished: what it staged is not the merge's to drop.
#[test]
fn a_page_staged_while_a_merge_fails_is_kept() {
    let it = Slow::new();
    let here = it.env.dir();
    change(&it.there, SLOW, "one", "ONE");
    git(&it.there, &["push", "--quiet"]);
    change(&here, PAGE, "three", "THREE");
    let page = std::fs::read_to_string(here.join(PAGE)).unwrap();
    std::fs::write(here.join(PAGE), format!("{page}Typed.\n")).unwrap();
    // Once the files are changed, just before the branch is moved.
    let hook = here.join(".git/hooks/reference-transaction");
    let script = format!(
        "#!/bin/sh\n[ \"$1\" = prepared ] || exit 0\ngrep -q refs/heads/main || exit 0\n\
         git add {PAGE}\ntouch '{}'\nexit 1\n",
        it.held().display()
    );
    std::fs::write(&hook, script).unwrap();
    std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

    let failed = it.space().sync();

    assert!(it.held().exists() && failed.is_err(), "{failed:?}");
    let text = std::fs::read_to_string(here.join(PAGE)).unwrap();
    assert!(text.ends_with("Typed.\n"), "{text}");
    assert!(!here.join(".git/MERGE_HEAD").exists());

    std::fs::remove_file(hook).unwrap();
    let pages = [SLOW.to_string(), PAGE.to_string()];
    let _ = it
        .space()
        .commit_pages(&pages, slate_core::history::By::You);
    it.space().sync().unwrap();
    it.assert_both("THREE");
    let slow = std::fs::read_to_string(here.join(SLOW)).unwrap();
    assert!(slow.contains("ONE"), "{slow}");
}

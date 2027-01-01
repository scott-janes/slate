//! What a range of commits changed in a project's repository
//! (`slate_core::code_diff`), with real git in temp repositories.

use std::path::Path;
use std::process::Command;

use slate_core::code_diff::{CodeDiff, CodeDiffError, CodeFile, FileStatus, NoText, Sha, changes};
use slate_core::runner::SystemRunner;
use tempfile::TempDir;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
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
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn put(dir: &Path, path: &str, text: &str) {
    let file = dir.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// Commits everything in `dir`; its SHA.
fn commit(dir: &Path, subject: &str) -> Sha {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "--quiet", "--allow-empty", "-m", subject]);
    Sha::parse(&git(dir, &["rev-parse", "HEAD"])).unwrap()
}

fn repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    git(dir.path(), &["init", "--quiet", "--initial-branch=main"]);
    dir
}

fn read(dir: &Path, base: &Sha, head: &Sha) -> CodeDiff {
    changes(&SystemRunner::default(), dir, base, head).unwrap()
}

fn file<'a>(diff: &'a CodeDiff, path: &str) -> &'a CodeFile {
    diff.files.iter().find(|f| f.path == path).unwrap()
}

#[test]
fn a_change_lists_its_files_and_their_hunks_and_no_untracked_file() {
    let dir = repo();
    let dir = dir.path();
    put(dir, "src/lib.rs", "one\ntwo\nthree\n");
    put(dir, "src/old name.rs", "a\nb\nc\nd\ne\nf\n");
    put(dir, "gone.txt", "x\ny\n");
    put(dir, "same.txt", "same\n");
    let base = commit(dir, "Start");
    put(dir, "src/lib.rs", "one\n2\nthree\nfour\n");
    git(dir, &["mv", "src/old name.rs", "src/née.rs"]);
    put(dir, "src/née.rs", "a\nb\nc\nd\ne\nF\n");
    std::fs::remove_file(dir.join("gone.txt")).unwrap();
    put(dir, "added.md", "# New\n");
    let head = commit(dir, "TICK-001: change");
    put(dir, "untracked.txt", "not part of it\n");
    put(dir, "same.txt", "edited since\n");

    let diff = read(dir, &base, &head);

    assert_eq!(
        (diff.base.as_str(), diff.head.as_str()),
        (base.as_str(), head.as_str())
    );
    let listed: Vec<_> = diff
        .files
        .iter()
        .map(|f| {
            let old = f.old_path.as_deref();
            (f.path.as_str(), old, f.status, f.added, f.removed)
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("added.md", None, FileStatus::Added, 1, 0),
            ("gone.txt", None, FileStatus::Deleted, 0, 2),
            ("src/lib.rs", None, FileStatus::Modified, 2, 1),
            (
                "src/née.rs",
                Some("src/old name.rs"),
                FileStatus::Renamed,
                1,
                1
            ),
        ]
    );
    let lib = file(&diff, "src/lib.rs");
    assert_eq!(lib.base, "one\ntwo\nthree\n");
    assert_eq!(lib.head, "one\n2\nthree\nfour\n");
    let hunks: Vec<_> = lib
        .hunks
        .iter()
        .map(|h| (h.old_start, h.old.join(""), h.new_start, h.new.join("")))
        .collect();
    assert_eq!(
        hunks,
        [
            (1, "two\n".to_string(), 1, "2\n".to_string()),
            (3, String::new(), 3, "four\n".to_string()),
        ]
    );
    assert_eq!(file(&diff, "gone.txt").head, "");
    assert_eq!(file(&diff, "added.md").base, "");
}

#[test]
fn the_range_is_from_one_commit_to_the_other_whatever_its_branch_did_since() {
    let dir = repo();
    let dir = dir.path();
    put(dir, "a", "1\n");
    let first = commit(dir, "First");
    put(dir, "a", "2\n");
    let second = commit(dir, "Second");
    put(dir, "b", "later\n");
    commit(dir, "Third");

    let diff = read(dir, &Sha::parse(&first.as_str()[..8]).unwrap(), &second);
    assert_eq!(diff.base, first.as_str());
    assert_eq!(diff.files.len(), 1);

    assert!(read(dir, &second, &second).files.is_empty());
}

#[test]
fn a_file_with_no_text_to_show_is_listed_with_why() {
    let dir = repo();
    let dir = dir.path();
    put(dir, "image.png", "\0one");
    put(dir, "empty", "");
    let base = commit(dir, "Start");
    put(dir, "image.png", "\0two");
    put(dir, "big.json", &"0123456789abcde\n".repeat(40_000));
    put(dir, "small.txt", "ok\n");
    git(dir, &["add", "-A"]);
    // A submodule and a symlink, put in the index as any system can.
    let sub = format!("160000,{},vendor", base.as_str());
    git(dir, &["update-index", "--add", "--cacheinfo", &sub]);
    let outside = git(dir, &["hash-object", "-w", "small.txt"]);
    let link = format!("120000,{outside},link");
    git(dir, &["update-index", "--add", "--cacheinfo", &link]);
    git(dir, &["commit", "--quiet", "-m", "Change"]);
    let head = Sha::parse(&git(dir, &["rev-parse", "HEAD"])).unwrap();

    let diff = read(dir, &base, &head);

    let why: Vec<_> = diff
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.no_text))
        .collect();
    assert_eq!(
        why,
        [
            ("big.json", Some(NoText::TooBig)),
            ("image.png", Some(NoText::Binary)),
            ("link", Some(NoText::Symlink)),
            ("small.txt", None),
            ("vendor", Some(NoText::Submodule)),
        ]
    );
    let big = file(&diff, "big.json");
    assert_eq!((big.added, big.removed), (40_000, 0));
    for f in diff.files.iter().filter(|f| f.no_text.is_some()) {
        assert_eq!((f.base.as_str(), f.head.as_str()), ("", ""), "{}", f.path);
        assert!(f.hunks.is_empty());
    }
}

#[test]
fn a_commit_that_isnt_here_is_named_with_what_to_do() {
    let dir = repo();
    let head = commit(dir.path(), "Start");
    let missing = Sha::parse("0123456789abcdef0123456789abcdef01234567").unwrap();

    let err = changes(&SystemRunner::default(), dir.path(), &missing, &head).unwrap_err();

    assert!(matches!(&err, CodeDiffError::NoCommit { sha, .. } if *sha == missing));
    assert_eq!(
        err.to_string(),
        format!(
            "commit 0123456 isn't in {} on this computer: fetch it there (git fetch), then try again",
            dir.path().display()
        )
    );

    // A blob is no commit, and a folder that is no repository says so.
    put(dir.path(), "a", "text\n");
    let blob = Sha::parse(&git(dir.path(), &["hash-object", "-w", "a"])).unwrap();
    assert!(matches!(
        changes(&SystemRunner::default(), dir.path(), &blob, &head),
        Err(CodeDiffError::NoCommit { .. })
    ));
    let plain = TempDir::new().unwrap();
    assert!(matches!(
        changes(&SystemRunner::default(), plain.path(), &head, &head),
        Err(CodeDiffError::Repo(_))
    ));
}

#[test]
fn nothing_a_repository_configures_is_run() {
    let dir = repo();
    let dir = dir.path();
    put(dir, ".gitattributes", "*.txt diff=evil\n");
    put(dir, "a.txt", "1\n");
    let base = commit(dir, "Start");
    put(dir, "a.txt", "2\n");
    let head = commit(dir, "Change");
    for key in [
        "diff.external",
        "diff.evil.command",
        "diff.evil.textconv",
        "core.fsmonitor",
    ] {
        git(dir, &["config", key, "touch ran; true"]);
    }

    let diff = read(dir, &base, &head);

    assert_eq!(file(&diff, "a.txt").head, "2\n");
    assert!(!dir.join("ran").exists());
}

#[test]
fn a_sha_is_7_to_64_hex_digits_and_nothing_else() {
    assert_eq!(Sha::parse("ABCDEF1").unwrap().as_str(), "abcdef1");
    assert_eq!(Sha::parse(&"a".repeat(64)).unwrap().short(), "aaaaaaa");
    for bad in [
        "",
        "abcdef",
        "main",
        "HEAD~1",
        "--output=x",
        "abcdef1 ",
        "abcdef1\n",
        "abcdef1^{tree}",
        "../abcdef1",
        "ａbcdef12",
    ] {
        assert_eq!(Sha::parse(bad), None, "{bad:?}");
    }
    assert_eq!(Sha::parse(&"a".repeat(65)), None);
}

//! What a range of commits changed in a project's repository
//! (`slate_core::code_diff`), with real git in temp repositories.

use std::path::Path;
use std::process::Command;

use slate_core::code_diff::{
    CodeDiff, CodeDiffError, CodeFile, FileStatus, NoText, Sha, changes, commit_changes, commits,
    text_at,
};
use slate_core::runner::{CommandRunner, Ran, SystemRunner};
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
    // Nor does what it says of `git log` change the list.
    for (key, value) in [
        ("log.showSignature", "true"),
        ("log.decorate", "full"),
        ("color.ui", "always"),
        ("format.pretty", "fuller"),
    ] {
        git(dir, &["config", key, value]);
    }
    let found = by_commit(dir, &base, &head);
    assert_eq!(found, [("Change".into(), vec!["a.txt +1 -1".into()])]);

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

/// The commits of `base..head`: each subject, and its files.
fn by_commit(dir: &Path, base: &Sha, head: &Sha) -> Vec<(String, Vec<String>)> {
    let runner = SystemRunner::default();
    let list = commits(&runner, dir, base, head).unwrap();
    list.commits
        .iter()
        .map(|c| {
            let diff = commit_changes(&runner, dir, c).unwrap();
            let files = diff.files.iter();
            (
                c.subject.clone(),
                files
                    .map(|f| format!("{} +{} -{}", f.path, f.added, f.removed))
                    .collect(),
            )
        })
        .collect()
}

#[test]
fn a_ranges_commits_are_listed_oldest_first_each_with_its_own_files_and_hunks() {
    let dir = repo();
    let dir = dir.path();
    put(dir, "a.rs", "one\ntwo\n");
    let base = commit(dir, "Start");
    put(dir, "a.rs", "one\n2\n");
    put(dir, "b.rs", "new\n");
    let first = commit(dir, "TICK-001: \"two\" is\u{1f} 2 -- né");
    git(dir, &["mv", "b.rs", "c.rs"]);
    let second = commit(dir, "TICK-001: b is c");
    let empty = commit(dir, "TICK-001: nothing");
    put(dir, "a.rs", "1\n2\n");
    let head = commit(dir, "TICK-001: one is 1");
    commit(dir, "After it");

    let list = commits(&SystemRunner::default(), dir, &base, &head).unwrap();

    assert_eq!(list.more, 0);
    let shas: Vec<_> = list
        .commits
        .iter()
        .map(|c| (c.sha.as_str(), c.parent.as_deref(), c.merge))
        .collect();
    assert_eq!(
        shas,
        [
            (first.as_str(), Some(base.as_str()), false),
            (second.as_str(), Some(first.as_str()), false),
            (empty.as_str(), Some(second.as_str()), false),
            (head.as_str(), Some(empty.as_str()), false),
        ]
    );
    let time = git(dir, &["log", "-1", "--format=%at", first.as_str()]);
    assert_eq!(list.commits[0].time.to_string(), time);
    let found = by_commit(dir, &base, &head);
    let found: Vec<_> = found
        .iter()
        .map(|(subject, files)| (subject.as_str(), files.join(", ")))
        .collect();
    assert_eq!(
        found,
        [
            (
                "TICK-001: \"two\" is\u{1f} 2 -- né",
                "a.rs +1 -1, b.rs +1 -0".to_string()
            ),
            ("TICK-001: b is c", "c.rs +0 -0".to_string()),
            ("TICK-001: nothing", String::new()),
            ("TICK-001: one is 1", "a.rs +1 -1".to_string()),
        ]
    );
    let diff = commit_changes(&SystemRunner::default(), dir, &list.commits[3]).unwrap();
    assert_eq!(
        (diff.base.as_str(), diff.head.as_str()),
        (empty.as_str(), head.as_str())
    );
    let hunk = &file(&diff, "a.rs").hunks[0];
    assert_eq!(
        (hunk.old_start, hunk.old.join(""), hunk.new.join("")),
        (0, "one\n".to_string(), "1\n".to_string())
    );
    assert!(
        commits(&SystemRunner::default(), dir, &head, &head)
            .unwrap()
            .commits
            .is_empty()
    );
}

#[test]
fn a_root_commit_is_all_new_and_a_merge_has_no_files_of_its_own() {
    let dir = repo();
    let dir = dir.path();
    put(dir, "old.rs", "x\n");
    let base = commit(dir, "Another history");
    git(dir, &["checkout", "--quiet", "--orphan", "new"]);
    std::fs::remove_file(dir.join("old.rs")).unwrap();
    put(dir, "a.rs", "one\ntwo\n");
    commit(dir, "Root");
    git(dir, &["checkout", "--quiet", "-b", "side"]);
    put(dir, "side.rs", "s\n");
    commit(dir, "On the side");
    git(dir, &["checkout", "--quiet", "new"]);
    put(dir, "b.rs", "b\n");
    commit(dir, "On the branch");
    git(
        dir,
        &["merge", "--quiet", "--no-ff", "-m", "Merge side", "side"],
    );
    let head = Sha::parse(&git(dir, &["rev-parse", "HEAD"])).unwrap();

    let list = commits(&SystemRunner::default(), dir, &base, &head).unwrap();
    assert_eq!(list.commits[0].parent, None);
    assert!(list.commits[3].merge);
    let mut found = by_commit(dir, &base, &head);
    assert_eq!(found[0], ("Root".into(), vec!["a.rs +2 -0".into()]));
    assert_eq!(found[3], ("Merge side".into(), vec![]));
    found[1..3].sort();
    assert_eq!(
        found[1..3],
        [
            ("On the branch".into(), vec!["b.rs +1 -0".into()]),
            ("On the side".into(), vec!["side.rs +1 -0".into()]),
        ]
    );
}

#[test]
fn past_200_commits_only_the_oldest_are_listed_with_how_many_more_there_are() {
    let dir = repo();
    let dir = dir.path();
    let base = commit(dir, "Start");
    let mut import = String::new();
    for n in 1..=203 {
        let message = format!("Commit {n}");
        import += &format!(
            "commit refs/heads/many\ncommitter T <t@example.com> {n} +0000\ndata {}\n{message}\n",
            message.len()
        );
        if n == 1 {
            import += &format!("from {}\n", base.as_str());
        }
    }
    put(dir, "import", &import);
    let out = Command::new("git")
        .args(["fast-import", "--quiet"])
        .stdin(std::fs::File::open(dir.join("import")).unwrap())
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(out.success());
    let head = Sha::parse(&git(dir, &["rev-parse", "many"])).unwrap();

    let list = commits(&SystemRunner::default(), dir, &base, &head).unwrap();

    assert_eq!((list.commits.len(), list.more), (200, 3));
    assert_eq!(list.commits[0].subject, "Commit 1");
    assert_eq!(list.commits[199].subject, "Commit 200");
}

#[test]
fn a_file_is_read_as_it_is_at_a_commit() {
    let dir = repo();
    let dir = dir.path();
    put(dir, "src/a [b].rs", "fn é() {}\r\n");
    put(dir, "src/a b.rs", "another\n");
    // Windows has no such names.
    #[cfg(unix)]
    put(dir, ":(top)x", "odd\n");
    put(dir, "gone.rs", "gone\n");
    let head = commit(dir, "Start");
    // Neither the disk nor a later commit is looked at.
    std::fs::remove_file(dir.join("gone.rs")).unwrap();
    put(dir, "src/a [b].rs", "changed\n");
    put(dir, "new.rs", "new\n");
    let later = commit(dir, "Later");
    put(dir, "untracked.rs", "untracked\n");
    let at = |sha: &Sha, path: &str| text_at(&SystemRunner::default(), dir, sha, path);

    let short = Sha::parse(head.short()).unwrap();
    assert_eq!(at(&short, "src/a [b].rs").unwrap(), "fn é() {}\r\n");
    assert_eq!(at(&later, "src/a [b].rs").unwrap(), "changed\n");
    assert_eq!(at(&head, "gone.rs").unwrap(), "gone\n");
    #[cfg(unix)]
    assert_eq!(at(&head, ":(top)x").unwrap(), "odd\n");
    // From the root, wherever in the repository it is asked.
    let sub = dir.join("src");
    let from_sub = text_at(&SystemRunner::default(), &sub, &head, "src/a b.rs");
    assert_eq!(from_sub.unwrap(), "another\n");

    for path in ["new.rs", "src", "src/*", "src/nothing.rs"] {
        let err = at(&head, path).unwrap_err();
        let why = format!("`{path}` isn't a file in commit {}", head.short());
        assert_eq!(err.to_string(), why);
    }
    assert!(at(&later, "untracked.rs").is_err());
}

#[test]
fn a_path_that_could_leave_the_repository_never_reaches_git() {
    struct Only;
    impl CommandRunner for Only {
        fn run(&self, program: &str, args: &[&str], cwd: &Path) -> Result<Ran, String> {
            assert!(!args.contains(&"ls-tree"), "{args:?}");
            SystemRunner::default().run(program, args, cwd)
        }
    }
    let dir = repo();
    put(dir.path(), "a.rs", "a\n");
    let head = commit(dir.path(), "Start");
    for path in [
        "",
        "/etc/passwd",
        "../a.rs",
        "src/../a.rs",
        "./a.rs",
        "src//a.rs",
        "a.rs/",
        "a\0.rs",
        "a\n.rs",
    ] {
        assert!(
            matches!(
                text_at(&Only, dir.path(), &head, path),
                Err(CodeDiffError::NoFile { .. })
            ),
            "{path:?}"
        );
    }
}

#[test]
fn a_file_with_no_text_to_show_isnt_read() {
    let dir = repo();
    let dir = dir.path();
    put(dir, "image.png", "\0one");
    put(dir, "big.json", &"0123456789abcde\n".repeat(40_000));
    put(dir, "empty", "");
    let base = commit(dir, "Start");
    let sub = format!("160000,{},vendor", base.as_str());
    git(dir, &["update-index", "--add", "--cacheinfo", &sub]);
    let outside = git(dir, &["hash-object", "-w", "empty"]);
    let link = format!("120000,{outside},link");
    git(dir, &["update-index", "--add", "--cacheinfo", &link]);
    git(dir, &["commit", "--quiet", "-m", "Change"]);
    let head = Sha::parse(&git(dir, &["rev-parse", "HEAD"])).unwrap();
    let at = |path: &str| text_at(&SystemRunner::default(), dir, &head, path);

    for (path, why) in [
        ("image.png", "a binary file"),
        ("big.json", "too big"),
        ("vendor", "a submodule"),
        ("link", "a symlink"),
    ] {
        let said = format!("slate doesn't show `{path}`: it is {why}");
        assert_eq!(at(path).unwrap_err().to_string(), said);
    }
    assert_eq!(at("empty").unwrap(), "");
}

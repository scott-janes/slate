//! The commits of a range one by one, for a code review read by commit:
//! [`commits`] lists them oldest first, [`commit_changes`] is what one of
//! them changed, and [`renames`] the files they renamed. A commit is compared
//! with its first parent, or with nothing when it has none. A merge is listed
//! as one, with no files: next to its first parent it would show again all
//! that the commits it brought in, which are in the list, already do.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;

use super::{CodeDiff, CodeDiffError, Listed, Sha, ends, read_between};
use crate::repo_status::Git;
use crate::runner::CommandRunner;

/// The most commits listed: the oldest ones.
const MOST: usize = 200;
/// The tree with nothing in it, as git names it by the length of its SHAs.
const EMPTY_SHA1: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const EMPTY_SHA256: &str = "6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321";

/// One commit of a range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Commit {
    /// In full.
    pub sha: String,
    /// What it is compared with: its first parent, in full.
    pub parent: Option<String>,
    /// It has more than one parent, so no files are shown.
    pub merge: bool,
    pub subject: String,
    /// When it was written, in seconds since 1970.
    pub time: i64,
}

/// The commits of a range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitList {
    /// Oldest first.
    pub commits: Vec<Commit>,
    /// How many newer ones are left out, past the most listed.
    pub more: usize,
}

/// The commits of `base..head` (those of `head` that `base` hasn't got).
pub fn commits(
    runner: &dyn CommandRunner,
    repo: &Path,
    base: &Sha,
    head: &Sha,
) -> Result<CommitList, CodeDiffError> {
    let git = Git { runner, repo };
    let range = range(&git, base, head)?;
    let count = git.ok(&["rev-list", "--count", &range, "--"])?;
    let more = count
        .trim()
        .parse::<usize>()
        .unwrap_or_default()
        .saturating_sub(MOST);
    // `--skip` counts from the newest.
    let skip = format!("--skip={more}");
    let out = log(
        &git,
        &["--reverse", &skip, "--format=%H%x1f%P%x1f%at%x1f%s", &range],
    )?;
    Ok(CommitList {
        commits: out.split('\0').filter_map(read_commit).collect(),
        more,
    })
}

/// What `commit`, one of [`commits`], changed.
pub fn commit_changes(
    runner: &dyn CommandRunner,
    repo: &Path,
    commit: &Commit,
) -> Result<CodeDiff, CodeDiffError> {
    changes_of(runner, repo, commit, |_| true)
}

/// Those of [`commit_changes`] that are, or were, at one of `paths`.
pub(crate) fn commit_changes_in(
    runner: &dyn CommandRunner,
    repo: &Path,
    commit: &Commit,
    paths: &BTreeSet<String>,
) -> Result<CodeDiff, CodeDiffError> {
    changes_of(runner, repo, commit, |f| {
        f.names().any(|p| paths.contains(p))
    })
}

fn changes_of(
    runner: &dyn CommandRunner,
    repo: &Path,
    commit: &Commit,
    wanted: impl Fn(&Listed) -> bool,
) -> Result<CodeDiff, CodeDiffError> {
    let empty = match commit.sha.len() {
        64 => EMPTY_SHA256,
        _ => EMPTY_SHA1,
    };
    let base = commit.parent.as_deref().unwrap_or(empty);
    if commit.merge {
        return Ok(CodeDiff {
            base: base.to_string(),
            head: commit.sha.clone(),
            files: Vec::new(),
        });
    }
    read_between(&Git { runner, repo }, base, &commit.sha, wanted)
}

/// The old and the new name of each file a commit of `base..head` renamed.
pub(crate) fn renames(
    runner: &dyn CommandRunner,
    repo: &Path,
    base: &Sha,
    head: &Sha,
) -> Result<Vec<(String, String)>, CodeDiffError> {
    let git = Git { runner, repo };
    let range = range(&git, base, head)?;
    let out = log(
        &git,
        &[
            "--format=",
            "--name-status",
            "--diff-filter=R",
            "-M",
            "--no-ext-diff",
            "--no-textconv",
            "--no-relative",
            &range,
        ],
    )?;
    let parts: Vec<&str> = out.split('\0').filter(|p| !p.is_empty()).collect();
    Ok(parts
        .as_chunks::<3>()
        .0
        .iter()
        .map(|[_, old, new]| (old.to_string(), new.to_string()))
        .collect())
}

fn range(git: &Git, base: &Sha, head: &Sha) -> Result<String, CodeDiffError> {
    let (base, head) = ends(git, base, head)?;
    Ok(format!("{}..{}", base.as_str(), head.as_str()))
}

/// `git log`, whatever the user's or the repository's config says of it.
fn log(git: &Git, args: &[&str]) -> Result<String, CodeDiffError> {
    let mut all = vec![
        "log",
        "-z",
        "--topo-order",
        "--no-show-signature",
        "--no-color",
        "--no-notes",
        "--encoding=UTF-8",
    ];
    all.extend_from_slice(args);
    all.push("--");
    Ok(git.ok(&all)?)
}

/// `<sha> <parents> <time> <subject>`, \x1f between them.
fn read_commit(line: &str) -> Option<Commit> {
    let mut fields = line.trim_start_matches('\n').splitn(4, '\x1f');
    let sha = fields.next().filter(|s| !s.is_empty())?.to_string();
    let parents: Vec<&str> = fields.next()?.split_whitespace().collect();
    Some(Commit {
        sha,
        parent: parents.first().map(|p| p.to_string()),
        merge: parents.len() > 1,
        time: fields.next()?.parse().ok()?,
        subject: fields.next()?.to_string(),
    })
}

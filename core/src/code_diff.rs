//! What a range of commits changed in a project's repository, for a code
//! review: [`changes`] lists the files between two commits (two dots:
//! `base..head`), each with its text at both ends and the hunks between
//! (`diff.rs`, the one line diff), [`changes_in`] only some of them, and
//! [`changed_paths`] only their names. Real `git` through a [`CommandRunner`],
//! run so that nothing the repository configures is started. Only commits
//! are read: never the working tree, so neither untracked files nor what a
//! symlink points at. A file with no text to show (binary, a symlink, a
//! submodule, very big) is listed with why. SHAs come from Pages, so they
//! are a [`Sha`] before git sees one; the files' texts are asked for by the
//! blob ids git gave, so no path reaches git. The range's commits one by one
//! are `code_diff/commits.rs`, and one file at a commit `code_diff/file.rs`.

mod commits;
mod file;

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;

use crate::diff::{self, Hunk};
use crate::repo_status::{Git, RepoError};
use crate::runner::CommandRunner;

pub use commits::{Commit, CommitList, commit_changes, commits};
pub(crate) use commits::{commit_changes_in, renames};
pub(crate) use file::is_repo_path;
pub use file::text_at;

/// The biggest text shown, in bytes (either end of a file).
const MAX_FILE: u64 = 512 * 1024;
/// The most text shown in one change; the files after it are only listed.
const MAX_CHANGE: u64 = 8 * 1024 * 1024;
/// The most files shown; the ones after it are only listed.
const MAX_FILES: usize = 400;
/// How many gits read files at once.
const READERS: usize = 8;

/// A commit's SHA as written on a Page: 7 to 64 hex digits, so it can't be
/// an option, a path or another revision.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Sha(String);

impl Sha {
    pub fn parse(text: &str) -> Option<Sha> {
        let hex = text.bytes().all(|b| b.is_ascii_hexdigit());
        (hex && (7..=64).contains(&text.len())).then(|| Sha(text.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Its first seven digits, as messages name it.
    pub fn short(&self) -> &str {
        &self.0[..7]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
}

/// Why a file's text isn't shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoText {
    Binary,
    Symlink,
    Submodule,
    /// It is over the limit, or so is the change before it.
    TooBig,
}

impl NoText {
    pub(crate) fn why(self) -> &'static str {
        match self {
            Self::Binary => "it is a binary file",
            Self::Symlink => "it is a symlink",
            Self::Submodule => "it is a submodule",
            Self::TooBig => "it is too big",
        }
    }
}

/// One changed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodeFile {
    /// From the repository's root, at `head` (at `base` when deleted).
    pub path: String,
    /// Where a renamed file was.
    pub old_path: Option<String>,
    pub status: FileStatus,
    pub added: usize,
    pub removed: usize,
    /// Its text at each end (`""` where it didn't exist, or with `no_text`).
    pub base: String,
    pub head: String,
    pub hunks: Vec<Hunk>,
    pub no_text: Option<NoText>,
}

/// What changed between two commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodeDiff {
    /// The commits compared, in full.
    pub base: String,
    pub head: String,
    /// By path, as git lists them.
    pub files: Vec<CodeFile>,
}

#[derive(Debug, thiserror::Error)]
pub enum CodeDiffError {
    #[error(transparent)]
    Repo(#[from] RepoError),
    #[error(
        "commit {} isn't in {repo} on this computer: fetch it there (git fetch), then try again",
        sha.short()
    )]
    NoCommit { sha: Sha, repo: String },
    #[error("`{path}` isn't a file in commit {}", sha.short())]
    NoFile { path: String, sha: Sha },
    #[error("slate doesn't show `{path}`: {}", why.why())]
    NoText { path: String, why: NoText },
}

/// The files changed from `base` to `head` in the repository at `repo`.
/// Neither needs to come from the other (a rebase).
pub fn changes(
    runner: &dyn CommandRunner,
    repo: &Path,
    base: &Sha,
    head: &Sha,
) -> Result<CodeDiff, CodeDiffError> {
    read(&Git { runner, repo }, base, head, |_| true)
}

/// Those of [`changes`] that are, or were, at one of `paths`; no other file
/// is read.
pub fn changes_in(
    runner: &dyn CommandRunner,
    repo: &Path,
    base: &Sha,
    head: &Sha,
    paths: &BTreeSet<String>,
) -> Result<CodeDiff, CodeDiffError> {
    read(&Git { runner, repo }, base, head, |f| {
        f.names().any(|p| paths.contains(p))
    })
}

/// The paths of [`changes`], a renamed file's old one too. Reads no file.
pub fn changed_paths(
    runner: &dyn CommandRunner,
    repo: &Path,
    base: &Sha,
    head: &Sha,
) -> Result<BTreeSet<String>, CodeDiffError> {
    let git = Git { runner, repo };
    let (base, head) = ends(&git, base, head)?;
    Ok(list_between(&git, base.as_str(), head.as_str())?
        .iter()
        .flat_map(|f| f.names().map(str::to_string))
        .collect())
}

/// The commit `sha` names, in full.
pub fn commit(runner: &dyn CommandRunner, repo: &Path, sha: &Sha) -> Result<Sha, CodeDiffError> {
    let git = Git { runner, repo };
    // First, so a folder that is no repository says that.
    git.ok(&["rev-parse", "--git-dir"])?;
    full(&git, sha)
}

fn full(git: &Git, sha: &Sha) -> Result<Sha, CodeDiffError> {
    git.ok(&["rev-parse", "--verify", &format!("{}^{{commit}}", sha.0)])
        .ok()
        .and_then(|out| Sha::parse(out.trim()))
        .ok_or_else(|| CodeDiffError::NoCommit {
            sha: sha.clone(),
            repo: git.repo.display().to_string(),
        })
}

/// Two commits in full, in a folder that is a repository.
fn ends(git: &Git, base: &Sha, head: &Sha) -> Result<(Sha, Sha), CodeDiffError> {
    // First, so a folder that is no repository says that.
    git.ok(&["rev-parse", "--git-dir"])?;
    Ok((full(git, base)?, full(git, head)?))
}

/// What `git` lists between two trees, named in full.
fn list_between(git: &Git, base: &str, head: &str) -> Result<Vec<Listed>, CodeDiffError> {
    Ok(listed(&git.ok(&[
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-relative",
        "--ignore-submodules=none",
        "--raw",
        "--numstat",
        "-z",
        "-M",
        "--no-abbrev",
        base,
        head,
        "--",
    ])?))
}

/// The files between two commits that are `wanted`, with their texts.
fn read(
    git: &Git,
    base: &Sha,
    head: &Sha,
    wanted: impl Fn(&Listed) -> bool,
) -> Result<CodeDiff, CodeDiffError> {
    let (base, head) = ends(git, base, head)?;
    read_between(git, base.as_str(), head.as_str(), wanted)
}

/// [`read`] of two trees, named in full.
fn read_between(
    git: &Git,
    base: &str,
    head: &str,
    wanted: impl Fn(&Listed) -> bool,
) -> Result<CodeDiff, CodeDiffError> {
    let mut listed = list_between(git, base, head)?;
    listed.retain(wanted);
    let sizes = each(&listed, |f| {
        f.no_text().map_or_else(|| f.size(git), |_| Ok(0))
    });
    let mut total = 0;
    let mut shown = Vec::with_capacity(listed.len());
    for (at, (file, size)) in listed.into_iter().zip(sizes).enumerate() {
        let size = size?;
        total += size;
        let too_big = at >= MAX_FILES || size > MAX_FILE || total > MAX_CHANGE;
        if size > MAX_FILE {
            total -= size;
        }
        let no_text = file.no_text().or(too_big.then_some(NoText::TooBig));
        shown.push((file, no_text));
    }
    let files = each(&shown, |(file, no_text)| file.read(git, *no_text))
        .into_iter()
        .collect::<Result<_, _>>()?;
    Ok(CodeDiff {
        base: base.to_string(),
        head: head.to_string(),
        files,
    })
}

/// `f` of each of `items`, in order, [`READERS`] at a time.
pub(crate) fn each<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let f = &f;
    std::thread::scope(|scope| {
        let readers: Vec<_> = items
            .chunks(items.len().div_ceil(READERS).max(1))
            .map(|some| scope.spawn(move || some.iter().map(f).collect::<Vec<R>>()))
            .collect();
        readers
            .into_iter()
            .flat_map(|r| r.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

/// A file as `git diff --raw --numstat` lists it: its mode and blob at
/// each end (`None` where it doesn't exist).
#[derive(Debug, Default)]
struct Listed {
    path: String,
    old_path: Option<String>,
    status: char,
    old: Option<(String, String)>,
    new: Option<(String, String)>,
    /// Lines added and removed as git counts them; `None` is binary.
    lines: Option<(usize, usize)>,
}

impl Listed {
    /// Its path, and the one it had.
    fn names(&self) -> impl Iterator<Item = &str> {
        [Some(self.path.as_str()), self.old_path.as_deref()]
            .into_iter()
            .flatten()
    }

    fn no_text(&self) -> Option<NoText> {
        let is = |mode: &str| {
            [&self.old, &self.new]
                .into_iter()
                .flatten()
                .any(|e| e.0 == mode)
        };
        if is("160000") {
            Some(NoText::Submodule)
        } else if is("120000") {
            Some(NoText::Symlink)
        } else if self.lines.is_none() {
            Some(NoText::Binary)
        } else {
            None
        }
    }

    /// The bytes of its bigger end.
    fn size(&self, git: &Git) -> Result<u64, RepoError> {
        let mut biggest = 0;
        for (_, blob) in [&self.old, &self.new].into_iter().flatten() {
            let size = git.ok(&["cat-file", "-s", blob])?;
            biggest = biggest.max(size.trim().parse().unwrap_or(u64::MAX));
        }
        Ok(biggest)
    }

    fn read(&self, git: &Git, no_text: Option<NoText>) -> Result<CodeFile, RepoError> {
        let text = |end: &Option<(String, String)>| match end {
            Some((_, blob)) if no_text.is_none() => git.ok(&["cat-file", "blob", blob]),
            _ => Ok(String::new()),
        };
        let (base, head) = (text(&self.old)?, text(&self.new)?);
        let hunks = diff::diff(&base, &head);
        let (added, removed) = match no_text {
            Some(_) => self.lines.unwrap_or_default(),
            None => hunks
                .iter()
                .fold((0, 0), |(a, r), h| (a + h.added(), r + h.removed())),
        };
        Ok(CodeFile {
            path: self.path.clone(),
            old_path: self.old_path.clone(),
            status: match self.status {
                'A' => FileStatus::Added,
                'D' => FileStatus::Deleted,
                'R' => FileStatus::Renamed,
                _ => FileStatus::Modified,
            },
            added,
            removed,
            base,
            head,
            hunks,
            no_text,
        })
    }
}

/// Reads `git diff --raw --numstat -z -M`: a `:<modes> <blobs> <status>`,
/// its path (a rename: the old, then the new) for every file, then
/// `<added>\t<removed>\t<path>` (a rename: no path, then the old and the
/// new) for every file in the same order.
fn listed(out: &str) -> Vec<Listed> {
    let mut parts = out.split('\0').peekable();
    let mut files = Vec::new();
    while let Some(raw) = parts.next_if(|p| p.starts_with(':')) {
        let fields: Vec<&str> = raw[1..].split(' ').collect();
        let &[old_mode, new_mode, old_blob, new_blob, status] = fields.as_slice() else {
            break;
        };
        let end = |mode: &str, blob: &str| {
            (mode != "000000").then(|| (mode.to_string(), blob.to_string()))
        };
        let status = status.chars().next().unwrap_or('M');
        let first = parts.next().unwrap_or_default().to_string();
        let (old_path, path) = match status {
            'R' => (Some(first), parts.next().unwrap_or_default().to_string()),
            _ => (None, first),
        };
        files.push(Listed {
            path,
            old_path,
            status,
            old: end(old_mode, old_blob),
            new: end(new_mode, new_blob),
            lines: None,
        });
    }
    for file in &mut files {
        let Some(counts) = parts.next() else { break };
        let mut counts = counts.splitn(3, '\t');
        let mut count = || counts.next().and_then(|n| n.parse().ok());
        file.lines = count().zip(count());
        if file.old_path.is_some() {
            parts.next();
            parts.next();
        }
    }
    files
}

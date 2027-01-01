//! One file as it is at a commit, for a code review's file view: its text
//! from git's objects, never from the working tree, or why there is none to
//! show. The path may come from a program's answer: it is only ever looked up
//! by name in the commit's tree, after git can't take it for an option or a
//! pattern, and the text is read by the blob id found there.

use std::path::Path;

use super::{CodeDiffError, MAX_FILE, NoText, Sha, full};
use crate::repo_status::Git;
use crate::runner::CommandRunner;

/// How much of a file git looks at for a NUL, which makes it a binary one.
const LOOKED_AT: usize = 8000;

/// The text of the file at `path` (from the repository's root, `/` between
/// folders) at the commit `sha`. A symlink isn't followed, and it, a
/// submodule, a binary file and one over the size limit are refused.
pub fn text_at(
    runner: &dyn CommandRunner,
    repo: &Path,
    sha: &Sha,
    path: &str,
) -> Result<String, CodeDiffError> {
    let git = Git { runner, repo };
    let sha = full(&git, sha)?;
    let not_there = || CodeDiffError::NoFile {
        path: path.to_string(),
        sha: sha.clone(),
    };
    let none = |why| CodeDiffError::NoText {
        path: path.to_string(),
        why,
    };
    if !is_repo_path(path) {
        return Err(not_there());
    }
    let out = git.ok(&[
        "--literal-pathspecs",
        "ls-tree",
        "-z",
        "--long",
        "--full-tree",
        sha.as_str(),
        "--",
        path,
    ])?;
    // `<mode> <type> <id> <size>\t<path>`, the size padded.
    let entry = out
        .split('\0')
        .filter_map(|e| e.split_once('\t'))
        .find(|(_, at)| *at == path)
        .map(|(entry, _)| entry.split_whitespace().collect::<Vec<_>>());
    let Some(&[mode, kind, blob, size]) = entry.as_deref() else {
        return Err(not_there());
    };
    match (mode, kind) {
        ("160000", _) => return Err(none(NoText::Submodule)),
        ("120000", _) => return Err(none(NoText::Symlink)),
        (_, "blob") => {}
        _ => return Err(not_there()),
    }
    if size.parse::<u64>().map_or(true, |size| size > MAX_FILE) {
        return Err(none(NoText::TooBig));
    }
    let text = git.ok(&["cat-file", "blob", blob])?;
    if text.bytes().take(LOOKED_AT).any(|b| b == 0) {
        return Err(none(NoText::Binary));
    }
    Ok(text)
}

/// A path as git names a file of a repository: relative, inside it, with no
/// control character.
pub(crate) fn is_repo_path(path: &str) -> bool {
    path.split('/').all(|part| !matches!(part, "" | "." | ".."))
        && !path.chars().any(char::is_control)
}

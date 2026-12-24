//! A Space's git state for the status bar: its branch and how many Pages
//! are uncommitted, from `git status` run in the Space's folder.

use std::process::Command;

use crate::spaces::Space;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct GitState {
    /// The checked-out branch (`HEAD` when detached).
    pub branch: String,
    /// Pages (`.md` files) in the Space that are changed, new, deleted or
    /// renamed since the last commit.
    pub uncommitted: usize,
}

impl Space {
    /// The Space's git state, or `None` when its folder isn't in a git
    /// repository (or git can't be run).
    pub fn git_state(&self) -> Option<GitState> {
        let out = Command::new("git")
            .args([
                "status",
                "--porcelain=v1",
                "-z",
                "--branch",
                "--untracked-files=all",
                "--",
                ".",
            ])
            .current_dir(self.path())
            // Don't take the index lock from under the user's own git.
            .env("GIT_OPTIONAL_LOCKS", "0")
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        Some(parse_status(&String::from_utf8_lossy(&out.stdout)))
    }
}

/// Reads `git status --porcelain=v1 -z --branch`.
fn parse_status(out: &str) -> GitState {
    let mut entries = out.split('\0').filter(|e| !e.is_empty());
    let header = entries.next().unwrap_or_default();
    let branch = header
        .strip_prefix("## ")
        .map(|h| h.strip_prefix("No commits yet on ").unwrap_or(h))
        .map(|h| h.split("...").next().unwrap_or(h))
        .map(|h| h.split(' ').next().unwrap_or(h))
        .unwrap_or("HEAD")
        .to_string();
    let mut uncommitted = 0;
    while let Some(entry) = entries.next() {
        let (status, path) = entry.split_at(entry.len().min(3));
        // A rename or copy is followed by the path it came from.
        if status.starts_with('R') || status.starts_with('C') {
            entries.next();
        }
        if path.to_lowercase().ends_with(".md") {
            uncommitted += 1;
        }
    }
    GitState {
        branch,
        uncommitted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_branch_from_each_header_form() {
        for (header, branch) in [
            ("## main", "main"),
            ("## main...origin/main [ahead 1]", "main"),
            ("## No commits yet on notes", "notes"),
            ("## HEAD (no branch)", "HEAD"),
        ] {
            assert_eq!(parse_status(&format!("{header}\0")).branch, branch);
        }
    }

    #[test]
    fn a_rename_counts_once() {
        let state = parse_status("## main\0R  new.md\0old.md\0 M a.md\0");

        assert_eq!(state.uncommitted, 2);
    }
}

//! A Space's git state for the status bar and the sidebar's Git source: its
//! branch and its uncommitted Pages, from `git status` run in the Space's
//! folder.

use crate::spaces::Space;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct GitState {
    /// The checked-out branch (`HEAD` when detached).
    pub branch: String,
    /// Pages (`.md` files) in the Space that are changed, new, deleted or
    /// renamed since the last commit.
    pub uncommitted: usize,
    /// Those Pages, Space-relative and sorted by path.
    pub pages: Vec<GitPage>,
}

/// An uncommitted Page.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct GitPage {
    /// Space-relative, e.g. `plans/TICK-002.md` (a renamed Page's new path).
    pub path: String,
    pub status: GitStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GitStatus {
    Modified,
    /// Untracked or newly added.
    New,
    Deleted,
    Renamed,
}

impl Space {
    /// The Space's git state, or `None` when its folder isn't in a git
    /// repository (or git can't be run).
    pub fn git_state(&self) -> Option<GitState> {
        let mut state = self.own_git_state()?;
        for repo in self.private_repos() {
            let inside = repo.space.own_git_state();
            for page in inside.into_iter().flat_map(|s| s.pages) {
                state.pages.push(GitPage {
                    path: format!("{}{}", repo.prefix, page.path),
                    ..page
                });
            }
        }
        state.pages.sort_by(|a, b| a.path.cmp(&b.path));
        state.uncommitted = state.pages.len();
        Some(state)
    }

    /// [`Self::git_state`] of this repository, without its private projects.
    fn own_git_state(&self) -> Option<GitState> {
        let out = crate::platform::command("git")
            .args([
                // A repo's own config could run a program on `status`.
                "-c",
                "core.fsmonitor=false",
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
        // Porcelain paths are from the repo's root; the Space may be a folder in it.
        let prefix = crate::platform::command("git")
            .args(["rev-parse", "--show-prefix"])
            .current_dir(self.path())
            .env("GIT_OPTIONAL_LOCKS", "0")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string())
            .unwrap_or_default();
        Some(parse_status(&String::from_utf8_lossy(&out.stdout), &prefix))
    }
}

/// Reads `git status --porcelain=v1 -z --branch`, whose paths start with
/// `prefix` (the Space's folder in the repo, e.g. `notes/`).
fn parse_status(out: &str, prefix: &str) -> GitState {
    let mut entries = out.split('\0').filter(|e| !e.is_empty());
    let header = entries.next().unwrap_or_default();
    let branch = header
        .strip_prefix("## ")
        .map(|h| h.strip_prefix("No commits yet on ").unwrap_or(h))
        .map(|h| h.split("...").next().unwrap_or(h))
        .map(|h| h.split(' ').next().unwrap_or(h))
        .unwrap_or("HEAD")
        .to_string();
    let mut pages = Vec::new();
    while let Some(entry) = entries.next() {
        let (status, path) = entry.split_at(entry.len().min(3));
        // A rename or copy is followed by the path it came from.
        if status.starts_with('R') || status.starts_with('C') {
            entries.next();
        }
        if path.to_lowercase().ends_with(".md") {
            let path = path.strip_prefix(prefix).unwrap_or(path).to_string();
            pages.push(GitPage {
                path,
                status: status_of(status.trim_end()),
            });
        }
    }
    pages.sort_by(|a, b| a.path.cmp(&b.path));
    GitState {
        branch,
        uncommitted: pages.len(),
        pages,
    }
}

/// A porcelain `XY` status code as a Page's status.
fn status_of(xy: &str) -> GitStatus {
    if xy == "??" || xy.starts_with('A') {
        GitStatus::New
    } else if xy.contains('D') {
        GitStatus::Deleted
    } else if xy.starts_with('R') || xy.starts_with('C') {
        GitStatus::Renamed
    } else {
        GitStatus::Modified
    }
}

//! Committing the lists of reviewed Pages (`crate::review`'s, a hidden file
//! for each computer): your change, in commits of their own that no history
//! of Pages shows.

use std::collections::HashSet;

use super::{By, Commit, HistoryError};
use crate::spaces::Space;

/// The folder of the lists, in a project's folder or at the Space's root.
pub(crate) const LISTS: &str = ".slate/reviewed/";
/// How the subjects of their commits begin, for `git log` to leave them out.
pub(super) const GREP: &str = "--grep=^slate: reviewed ";
const NONE_YET: &str = "slate: reviewed pages are listed from here on";

/// Whether the file at `path` (Space-relative) is one of the lists.
pub(super) fn is_list(path: &str) -> bool {
    path.starts_with(LISTS) || path.contains(&format!("/{LISTS}"))
}

impl Space {
    /// Commits the lists at `paths` that changed, each in the repository it
    /// is in: `slate: reviewed 3 pages`. `None` when none of them changed.
    pub(super) fn commit_lists(&self, paths: &[String]) -> Result<Option<Commit>, HistoryError> {
        let (own, private) = self.by_repo(paths);
        let mut made = None;
        for (repo, paths) in private {
            made = repo.space.commit_own_lists(&paths)?.or(made);
        }
        Ok(self.commit_own_lists(&own)?.or(made))
    }

    /// [`Self::commit_lists`] of this repository alone.
    fn commit_own_lists(&self, paths: &[String]) -> Result<Option<Commit>, HistoryError> {
        if paths.is_empty() {
            return Ok(None);
        }
        let changed = self.uncommitted(paths)?;
        if changed.is_empty() {
            return Ok(None);
        }
        let mut reviewed = 0;
        for path in &changed {
            let before = self.list_at_head(path)?;
            let before: HashSet<&str> = before.lines().collect();
            let now = std::fs::read_to_string(self.path().join(path)).unwrap_or_default();
            // After its first line, which names the format.
            let lines = now.lines().skip(1);
            reviewed += lines.filter(|l| !before.contains(l)).count();
        }
        let subject = match reviewed {
            0 => NONE_YET.to_string(),
            n => format!("slate: reviewed {}", super::pages(n)),
        };
        self.commit_as(&changed, By::You, &subject)
    }

    fn list_at_head(&self, path: &str) -> Result<String, HistoryError> {
        let out = super::git(self.path(), &["show", &format!("HEAD:./{path}")])?;
        Ok(match out.status.success() {
            true => String::from_utf8_lossy(&out.stdout).into_owned(),
            // Not committed before.
            false => String::new(),
        })
    }
}

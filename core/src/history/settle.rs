//! A merge stopped only by a claim (`crate::claim`): two computers changed
//! a ticket's status lines, one of them by claiming it. Those lines are
//! slate's own, so slate chooses, and a claim never leaves a Space in
//! conflict. A conflict in anything else is still the user's to solve.

use super::{HistoryError, git_cmd, git_ok, said};
use crate::spaces::Space;

impl Space {
    /// The merge of the upstream into the branch, as a commit no branch has
    /// yet, when `pages` (the ones in conflict in `tree`, git's try at it)
    /// can all be settled; None when one can't.
    pub(super) fn settle(
        &self,
        tree: &str,
        pages: &[&str],
        message: &str,
    ) -> Result<Option<String>, HistoryError> {
        let base = git_ok(self.path(), &["merge-base", "HEAD", "@{upstream}"])?;
        let sides = [base.trim(), "HEAD", "@{upstream}"];
        let mut settled = Vec::new();
        for path in pages.iter().filter(|p| !p.is_empty()) {
            if !path.ends_with(".md") {
                return Ok(None);
            }
            let wanted = sides.map(|rev| (path.to_string(), rev.to_string()));
            let texts = self.pages_at(&wanted)?;
            let [Some(base), Some(ours), Some(theirs)] = &texts[..] else {
                return Ok(None);
            };
            let Some(sides) = crate::claim::settled(path, base, ours, theirs) else {
                return Ok(None);
            };
            let Some(text) = merged(self, &sides)? else {
                return Ok(None);
            };
            settled.push((path.to_string(), text));
        }
        if settled.is_empty() {
            return Ok(None);
        }
        self.commit_beside(tree, &["HEAD", "@{upstream}"], &settled, message)
            .map(Some)
    }
}

/// `[base, ours, theirs]` merged line by line; None on a conflict.
fn merged(space: &Space, sides: &[String; 3]) -> Result<Option<String>, HistoryError> {
    let failed = |e: std::io::Error| HistoryError::Git {
        args: "merge-file".to_string(),
        problem: e.to_string(),
    };
    let dir = tempfile::TempDir::new().map_err(failed)?;
    let [base, ours, theirs] = ["base", "ours", "theirs"].map(|name| dir.path().join(name));
    for (file, text) in [&base, &ours, &theirs].into_iter().zip(sides) {
        std::fs::write(file, text).map_err(failed)?;
    }
    let out = git_cmd(space.path())
        .args(["merge-file", "-p", "--quiet"])
        .args([&ours, &base, &theirs])
        .output()
        .map_err(failed)?;
    match out.status.code() {
        Some(0) => said(&["merge-file"], out).map(Some),
        _ => Ok(None),
    }
}

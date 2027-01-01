//! What a language server needs of a code review (`crate::lsp`): the files
//! of the change as they are at its last commit, and a checkout of the
//! project's repository at that commit. That is the ticket's own worktree
//! when it is at it, else the repository's folder, else one made for it
//! (`code_review/worktree.rs`). Uncommitted changes don't
//! rule a checkout out: the server is given the change's files from git, and
//! only what it reads besides them is as it is on disk.

use std::path::{Path, PathBuf};

use super::CodeReviewError;
use crate::code_diff::{self, FileStatus};
use crate::repo_status::Git;
use crate::runner::CommandRunner;
use crate::spaces::Space;

/// The change a code review shows, at its last commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewHead {
    /// That commit, in full.
    pub head: String,
    /// Each changed file there with a text to show: its path from the
    /// checkout's root, and that text.
    pub files: Vec<(String, String)>,
    /// Its project's repository, as `_config.md` has it.
    pub repo: PathBuf,
    /// The root of a checkout at that commit: the ticket's worktree or `repo`.
    pub checkout: Option<PathBuf>,
}

impl Space {
    /// What [`Space::code_review`] shows of the Page at `path`, for the
    /// language servers.
    pub fn code_review_head(
        &self,
        path: &str,
        whole: bool,
        home: &Path,
        runner: &dyn CommandRunner,
    ) -> Result<ReviewHead, CodeReviewError> {
        let range = self.review_range(path, whole, home, runner)?;
        let diff = code_diff::changes(runner, &range.repo, range.from(), &range.head)?;
        let checkout = [
            self.worktree_folder(path, &range.repo)
                .filter(|folder| folder.is_dir()),
            Some(range.repo.clone()),
        ]
        .into_iter()
        .flatten()
        .find_map(|folder| root_at(runner, &folder, &diff.head));
        let shown = diff
            .files
            .into_iter()
            .filter(|f| f.status != FileStatus::Deleted && f.no_text.is_none());
        Ok(ReviewHead {
            files: shown.map(|f| (f.path, f.head)).collect(),
            head: diff.head,
            repo: range.repo,
            checkout,
        })
    }
}

/// The root of the checkout `folder` is in, when that is at the commit `head`.
pub(super) fn root_at(runner: &dyn CommandRunner, folder: &Path, head: &str) -> Option<PathBuf> {
    let git = Git {
        runner,
        repo: folder,
    };
    let out = git.ok(&["rev-parse", "--show-toplevel", "HEAD"]).ok()?;
    let (root, at) = out.trim_end().rsplit_once('\n')?;
    (at == head).then(|| PathBuf::from(root.trim_end_matches('\r')))
}

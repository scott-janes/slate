//! A code review's own worktree, for when no checkout is at its last commit:
//! `<repo>/.worktrees/review-<sha>` (seven digits), on no branch, made when a
//! language server is going to read it ([`Space::review_worktree`]) and
//! removed when the review is approved ([`Space::remove_review_worktrees`]).
//! Only one that git lists there, on no branch and at that commit, is slate's:
//! anything else of that name is never used, written over or removed. The
//! repository's hooks don't run for it. The filters the user's own git
//! settings name (git-lfs) do, as in any checkout of theirs.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{CodeReviewError, ReviewHead, checkout};
use crate::code_diff::Sha;
use crate::repo_status::{Git, RepoError};
use crate::runner::CommandRunner;
use crate::spaces::Space;
use crate::sync::Locked;
use crate::worktrees::{self, FOLDER, WorktreeSweep};

/// Held while one is made or removed: two windows opening the same review
/// make one, and it isn't made again just as Approve removes it.
static BUSY: Mutex<()> = Mutex::new(());

/// What is at a review worktree's place.
enum Place {
    Free,
    /// Git lists one there, by this path, but its folder is gone.
    Gone(PathBuf),
    Made,
    /// Something else: why it isn't used.
    Other(&'static str),
}

/// What the worktree of a review at `sha` is called.
fn name_of(sha: &Sha) -> String {
    format!("review-{}", sha.short())
}

/// What is at `name` in `repo`'s `.worktrees/`, for a review at the commit
/// `sha` (which may be shortened).
fn place(runner: &dyn CommandRunner, repo: &Path, name: &str, sha: &Sha) -> Result<Place, String> {
    let at = repo.join(FOLDER).join(name);
    let there = match at.symlink_metadata() {
        Ok(meta) => Some(meta),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.to_string()),
    };
    let listed = worktrees::entries(runner, repo)?
        .into_iter()
        .find(|e| e.name == OsStr::new(name));
    Ok(match (there, listed) {
        (None, None) => Place::Free,
        (_, Some(e)) if e.locked => Place::Other("it is locked, or was never finished"),
        (None, Some(e)) => Place::Gone(e.path),
        (Some(meta), Some(e)) if meta.is_dir() && !e.gone => match e.branch {
            Some(_) => Place::Other("it is on a branch"),
            None if !e.head.starts_with(sha.as_str()) => Place::Other("it is at another commit"),
            None => Place::Made,
        },
        (Some(_), _) => Place::Other("it is no worktree of this repo"),
    })
}

/// What git said, without the command.
fn problem(e: RepoError) -> String {
    let RepoError::Git { problem, .. } = e;
    problem
}

/// Makes the worktree `name` at the commit `head`.
fn make(runner: &dyn CommandRunner, repo: &Path, name: &str, head: &str) -> Result<(), String> {
    let at = repo.join(FOLDER).join(name).display().to_string();
    // A hook (post-checkout) is the repository's code.
    let hooks_off = ["-c", "core.hooksPath=/dev/null"];
    let add = ["worktree", "add", "--quiet", "--detach", &at, head];
    Git { runner, repo }
        .ok(&[&hooks_off[..], &add[..]].concat())
        .map_err(problem)?;
    Ok(())
}

impl Space {
    /// The worktree for the code review of the Page at `path`, made or reused:
    /// its root. `None` when the Page doesn't wait for its review any more;
    /// the error says why there can't be one.
    pub fn review_worktree(
        &self,
        path: &str,
        of: &ReviewHead,
        runner: &dyn CommandRunner,
    ) -> Result<Option<PathBuf>, String> {
        let sha = Sha::parse(&of.head).ok_or("its commit isn't a SHA")?;
        let name = name_of(&sha);
        let _busy = BUSY.locked();
        if !self.awaits_code_review(path) {
            return Ok(None);
        }
        let folder = of.repo.join(FOLDER);
        // A link could put it anywhere.
        if folder.symlink_metadata().is_ok_and(|m| !m.is_dir()) {
            return Err(format!("{FOLDER} in the repo isn't a folder"));
        }
        worktrees::exclude(runner, &of.repo)?;
        match place(runner, &of.repo, &name, &sha)? {
            Place::Made => {}
            Place::Other(why) => return Err(format!("{FOLDER}/{name} isn't used: {why}")),
            Place::Free => make(runner, &of.repo, &name, &of.head)?,
            Place::Gone(at) => {
                let at = at.display().to_string();
                let git = Git {
                    runner,
                    repo: &of.repo,
                };
                git.ok(&["worktree", "remove", &at]).map_err(problem)?;
                make(runner, &of.repo, &name, &of.head)?;
            }
        }
        checkout::root_at(runner, &folder.join(&name), &of.head)
            .map(Some)
            .ok_or_else(|| format!("{FOLDER}/{name} isn't at that commit"))
    }

    /// Removes the worktrees made for the code review of the Page at `path`,
    /// now approved: at its last commit and at those of earlier rounds that
    /// its own Page names. One with uncommitted changes is kept, and so is,
    /// without a word, one at the last commit of a review still waiting.
    /// `stop` ends what runs in one first; whether it did.
    pub fn remove_review_worktrees(
        &self,
        path: &str,
        home: &Path,
        runner: &dyn CommandRunner,
        stop: impl Fn(&Path) -> bool,
    ) -> Result<WorktreeSweep, CodeReviewError> {
        let mut swept = WorktreeSweep::default();
        let of = self.read(path)?;
        let repo = self.review_repo(of.path(), of.document().value("project"), home)?;
        let folder = repo.join(FOLDER);
        if !folder.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Ok(swept);
        }
        let _busy = BUSY.locked();
        if self.awaits_code_review(path) {
            return Ok(swept);
        }
        let waiting = self.code_reviews()?;
        let waiting: Vec<Sha> = waiting
            .iter()
            .filter_map(|e| Sha::parse(&e.range.head))
            .collect();
        let page = self.code_review_page(of.path())?;
        let rounds: BTreeMap<String, Sha> = of
            .document()
            .value("review_head")
            .into_iter()
            .chain(page.head.as_deref())
            .chain(page.comments.iter().filter_map(|c| c.at.as_deref()))
            .chain(page.viewed.iter().filter_map(|v| v.at.as_deref()))
            .filter_map(Sha::parse)
            .filter(|sha| !waiting.iter().any(|w| w.short() == sha.short()))
            .map(|sha| (name_of(&sha), sha))
            .collect();
        for (name, sha) in rounds {
            let at = folder.join(&name);
            match place(runner, &repo, &name, &sha) {
                Ok(Place::Made) if !stop(&at) => swept.errors.push(format!(
                    "{name} not removed: a language server still runs in it"
                )),
                Ok(Place::Made) => {
                    worktrees::remove(runner, &repo, &at, &mut swept);
                }
                Ok(Place::Other(why)) => swept.errors.push(format!("{name} not removed: {why}")),
                Ok(Place::Free | Place::Gone(_)) => {}
                Err(e) => swept.errors.push(format!("{name} not removed: {e}")),
            }
        }
        Ok(swept)
    }
}

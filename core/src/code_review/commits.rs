//! A code review read by commit: the commits of the change shown, oldest
//! first, with the one each comment belongs to ([`Space::code_review_commits`]),
//! and what one of them changed ([`Space::code_review_commit`]), read only
//! once it is looked at. A comment belongs to the commit whose own change has
//! its line: the line is followed from the comment's commit to each as
//! `anchor.rs` follows it to the last one. So it is in one place, or in none.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::anchor::{self, AnchorState};
use super::page::{Comment, Location};
use super::{CodeReviewError, Range};
use crate::code_diff::{self, CodeDiff, CodeDiffError, CodeFile, Commit, CommitList, Sha};
use crate::runner::CommandRunner;
use crate::spaces::Space;

/// The commits of a code review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewCommits {
    #[serde(flatten)]
    pub list: CommitList,
    /// Where each comment on a file is, by [`Comment::id`]: in the commit
    /// whose own change has its line, else in the one it was made on (also
    /// one on a whole file); none when no commit listed has it.
    pub homes: Homes,
    /// Where the line asked for is.
    pub held: Option<CommitPlace>,
}

type Homes = BTreeMap<String, Option<CommitPlace>>;

/// A line (or a whole file) in one commit's change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitPlace {
    pub commit: String,
    /// As that commit counts it: a removed line in the commit before.
    pub location: Location,
}

/// A line of the change, and the commit it is counted in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Held {
    pub location: Location,
    pub at: String,
}

impl Space {
    /// The commits of the code review of the Page at `path`, in the range
    /// [`Space::code_review`] shows (the `whole` change, or what is new);
    /// `held` is a line to find among them too.
    pub fn code_review_commits(
        &self,
        path: &str,
        whole: bool,
        held: Option<&Held>,
        home: &Path,
        runner: &dyn CommandRunner,
    ) -> Result<ReviewCommits, CodeReviewError> {
        let range = self.review_range(path, whole, home, runner)?;
        let (from, head) = (range.from(), &range.head);
        let list = code_diff::commits(runner, &range.repo, from, head)?;
        let mut said = range.page.comments.clone();
        // Like a comment, for where it is.
        said.extend(held.map(|held| Comment {
            id: HELD.to_string(),
            location: Some(held.location.clone()),
            at: Some(held.at.clone()),
            ..Comment::default()
        }));
        let mut homes = homes(&said, &list.commits, &range, runner)?;
        Ok(ReviewCommits {
            held: homes.remove(HELD).flatten(),
            homes,
            list,
        })
    }

    /// What the commit `sha` changed: one of [`Space::code_review_commits`],
    /// so nothing else of the repository can be read.
    pub fn code_review_commit(
        &self,
        path: &str,
        whole: bool,
        sha: &str,
        home: &Path,
        runner: &dyn CommandRunner,
    ) -> Result<CodeDiff, CodeReviewError> {
        let range = self.review_range(path, whole, home, runner)?;
        let list = code_diff::commits(runner, &range.repo, range.from(), &range.head)?;
        let commit = Sha::parse(sha)
            .and_then(|sha| list.commits.iter().find(|c| c.sha == sha.as_str()))
            .ok_or_else(|| CodeReviewError::NotInRange {
                commit: sha.chars().take(12).collect(),
            })?;
        Ok(code_diff::commit_changes(runner, &range.repo, commit)?)
    }
}

/// No comment's id: those start with a line's number.
const HELD: &str = "held";

/// The commit each of `comments` belongs to: the last one that adds (or
/// removes) its line, else the one it was made on.
fn homes(
    comments: &[Comment],
    commits: &[Commit],
    range: &Range,
    runner: &dyn CommandRunner,
) -> Result<Homes, CodeDiffError> {
    let on: Vec<&Comment> = comments.iter().filter(|c| c.location.is_some()).collect();
    if on.is_empty() {
        return Ok(BTreeMap::new());
    }
    let renames = code_diff::renames(runner, &range.repo, range.from(), &range.head)?;
    let paths = on.iter().filter_map(|c| c.location.as_ref());
    let names = named(paths.map(|l| l.path.as_str()), &renames);
    let found = code_diff::each(commits, |commit| {
        let diff = code_diff::commit_changes_in(runner, &range.repo, commit, &names)?;
        in_commit(&on, diff, &renames, range, runner)
    });
    let mut homes: Homes = on.iter().map(|c| (c.id.clone(), None)).collect();
    let mut own = BTreeSet::new();
    for place in found.into_iter().collect::<Result<Vec<_>, _>>()? {
        for (id, place, changes_it) in place {
            if changes_it {
                own.insert(id.clone());
            } else if own.contains(&id) {
                continue;
            }
            homes.insert(id, Some(place));
        }
    }
    Ok(homes)
}

/// Which of `comments` are in the change `diff` of one commit: where, and
/// whether it changes their line (else they were made on it).
fn in_commit(
    comments: &[&Comment],
    diff: CodeDiff,
    renames: &[(String, String)],
    range: &Range,
    runner: &dyn CommandRunner,
) -> Result<Vec<(String, CommitPlace, bool)>, CodeDiffError> {
    let Some(parent) = Sha::parse(&diff.base).filter(|_| !diff.files.is_empty()) else {
        return Ok(Vec::new());
    };
    let comments: Vec<Comment> = comments
        .iter()
        .map(|c| renamed((*c).clone(), &diff, renames))
        .collect();
    let commits = anchor::Commits {
        runner,
        repo: &range.repo,
        base: &parent,
        since: None,
        shown: &diff,
    };
    let anchors = anchor::anchors(&comments, &commits)?;
    Ok(anchors
        .into_iter()
        .filter(|a| a.state == AnchorState::Here)
        .filter_map(|a| {
            let file = diff.files.iter().find(|f| f.path == a.location.path)?;
            let changes_it = changes(file, &a.location);
            let at = comments.iter().find(|c| c.id == a.id)?.at.as_deref();
            let made_here = at.is_some_and(|at| anchor::same(at, &diff.head));
            (changes_it || made_here).then(|| {
                let commit = diff.head.clone();
                let location = a.location;
                (a.id, CommitPlace { commit, location }, changes_it)
            })
        })
        .collect())
}

/// Whether a line is one of those changed in `file`.
fn changes(file: &CodeFile, on: &Location) -> bool {
    on.line.is_some_and(|n| {
        file.hunks.iter().any(|h| {
            let (start, lines) = match on.old {
                true => (h.old_start, h.old.len()),
                false => (h.new_start, h.new.len()),
            };
            (start + 1..=start + lines).contains(&n)
        })
    })
}

/// `comment`, its removed line in a file as `diff` names that. (A line that
/// is there is followed from its commit, its file's name too.)
fn renamed(mut comment: Comment, diff: &CodeDiff, renames: &[(String, String)]) -> Comment {
    if let Some(on) = comment.location.as_mut().filter(|l| l.old) {
        let names = named([on.path.as_str()], renames);
        if let Some(file) = diff.files.iter().find(|f| names.contains(&f.path)) {
            on.path = file.path.clone();
        }
    }
    comment
}

/// `paths`, with every other name their files had in the range.
fn named<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    renames: &[(String, String)],
) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = paths.into_iter().map(str::to_string).collect();
    loop {
        let before = names.len();
        for (old, new) in renames {
            if names.contains(old) || names.contains(new) {
                names.extend([old.clone(), new.clone()]);
            }
        }
        if names.len() == before {
            return names;
        }
    }
}

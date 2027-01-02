//! Where what was said in earlier rounds of a code review is now. Each
//! comment's line is counted in the commit it was made at (`at:`), so it is
//! followed through what changed from there to the commits shown
//! ([`anchors`]): it has a new number, or it is outdated when it was changed
//! or removed. A file ticked as viewed stays so while it is as it was then
//! ([`still_viewed`]). Nothing here writes: the review's Page keeps the line
//! and commit each comment was made with. Each pair of commits is read once,
//! only the files commented on, and no more than [`MOST`] pairs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use super::page::{Comment, Location, ReviewPage, Viewed, quoted};
use crate::code_diff::{self, CodeDiff, CodeDiffError, CodeFile, FileStatus, Sha};
use crate::diff;
use crate::runner::CommandRunner;

/// The most commits compared for the comments, and for the viewed files;
/// beyond it a commit counts as one that isn't there.
const MOST: usize = 40;

/// Where a comment on a file, or on a line of one, is in the change shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Anchor {
    /// The comment's ([`Comment::id`]).
    pub id: String,
    /// Its file as it is named now, and its line: as it was made when it is
    /// outdated, or elsewhere.
    pub location: Location,
    pub state: AnchorState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnchorState {
    /// At `location`.
    Here,
    /// A removed line that the other of the two ranges shows (the whole
    /// change, or what is new since the last review).
    Elsewhere,
    /// Its line was changed or removed since; a removed one is back, or was
    /// never in the change as it is now.
    Outdated,
}

/// The commits of a code review that is open.
pub(super) struct Commits<'a> {
    pub runner: &'a dyn CommandRunner,
    pub repo: &'a Path,
    /// `review_base:`, and the one before what is new since the last review.
    pub base: &'a Sha,
    pub since: Option<&'a Sha>,
    /// What is shown, from one of those to `review_head:`.
    pub shown: &'a CodeDiff,
}

/// Where each comment of `comments` that is on a file is now.
pub(super) fn anchors(
    comments: &[Comment],
    commits: &Commits,
) -> Result<Vec<Anchor>, CodeDiffError> {
    let on: Vec<(&Comment, &Location)> = comments
        .iter()
        .filter_map(|c| Some((c, c.location.as_ref()?)))
        .collect();
    if on.is_empty() {
        return Ok(Vec::new());
    }
    let mut read = Read::new(commits, on.iter().map(|(_, l)| l.path.clone()).collect());
    let head = commits.shown.head.as_str();
    // What is new first: a file it renamed has its older name in the other.
    let bases = read.bases();
    for base in bases.iter().rev() {
        read.add(base, head)?;
        read.name_renamed(base);
    }
    for (comment, location) in &on {
        let Some(at) = &comment.at else { continue };
        if location.old {
            for base in &bases {
                read.add(at, base)?;
            }
        } else {
            read.add(at, head)?;
        }
    }
    Ok(on.iter().map(|(c, l)| read.anchor(c, l)).collect())
}

/// What was read between commits, by the two.
pub(super) struct Read<'a> {
    commits: &'a Commits<'a>,
    /// The files asked about, by every name they had.
    paths: BTreeSet<String>,
    /// None: one of the commits isn't there.
    diffs: BTreeMap<(String, String), Option<CodeDiff>>,
}

impl<'a> Read<'a> {
    pub fn new(commits: &'a Commits<'a>, paths: BTreeSet<String>) -> Self {
        Read {
            commits,
            paths,
            diffs: BTreeMap::new(),
        }
    }

    /// The commits removed lines may be counted in, the one shown first.
    fn bases(&self) -> Vec<String> {
        let shown = &self.commits.shown.base;
        let mut all = vec![shown.clone()];
        for base in [Some(self.commits.base), self.commits.since] {
            all.extend(
                base.map(|b| b.as_str().to_string())
                    .filter(|b| !same(b, shown)),
            );
        }
        all
    }

    pub fn add(&mut self, from: &str, to: &str) -> Result<(), CodeDiffError> {
        let key = (from.to_string(), to.to_string());
        if same(from, to) || self.get(from, to).is_some() || self.diffs.contains_key(&key) {
            return Ok(());
        }
        let Commits { runner, repo, .. } = *self.commits;
        let diff = match (Sha::parse(from), Sha::parse(to)) {
            (Some(from), Some(to)) if self.diffs.len() < MOST => {
                known(code_diff::changes_in(runner, repo, &from, &to, &self.paths))?
            }
            _ => None,
        };
        self.diffs.insert(key, diff);
        Ok(())
    }

    /// The files between two commits [`Read::add`] was asked for.
    pub fn get(&self, from: &str, to: &str) -> Option<&CodeDiff> {
        let shown = self.commits.shown;
        if from == shown.base && to == shown.head {
            return Some(shown);
        }
        self.diffs
            .get(&(from.to_string(), to.to_string()))?
            .as_ref()
    }

    /// Adds the other name of each of the files renamed since `base`.
    pub fn name_renamed(&mut self, base: &str) {
        let Some(diff) = self.get(base, &self.commits.shown.head) else {
            return;
        };
        let names: Vec<String> = diff
            .files
            .iter()
            .filter_map(|f| Some([f.path.clone(), f.old_path.clone()?]))
            .filter(|names| names.iter().any(|n| self.paths.contains(n)))
            .flatten()
            .collect();
        self.paths.extend(names);
    }

    fn anchor(&self, comment: &Comment, location: &Location) -> Anchor {
        let (state, location) = match location.line {
            Some(line) if location.old => self.removed(comment, &location.path, line),
            Some(line) => self.line(comment, &location.path, line),
            None => (AnchorState::Here, whole(self.named(comment, location))),
        };
        Anchor {
            id: comment.id.clone(),
            location,
            state,
        }
    }

    /// The name now of the file a comment is on.
    fn named(&self, comment: &Comment, location: &Location) -> String {
        let at = comment.at.as_deref().unwrap_or_default();
        let head = &self.commits.shown.head;
        match self.get(at, head).and_then(|d| was_at(d, &location.path)) {
            Some(file) => file.path.clone(),
            None if same(at, head) => location.path.clone(),
            None => self.renamed(&location.path),
        }
    }

    /// Line `n` of `path` at the comment's commit, in the change's last one.
    fn line(&self, comment: &Comment, path: &str, n: usize) -> (AnchorState, Location) {
        let head = self.commits.shown.head.as_str();
        let here = |path: &str, n| (AnchorState::Here, on(path, n, false));
        let outdated = |path: &str| (AnchorState::Outdated, on(path, n, false));
        let at = comment.at.as_deref().unwrap_or_default();
        if same(at, head) {
            return here(path, n);
        }
        if let Some(diff) = self.get(at, head) {
            return match was_at(diff, path) {
                None => here(path, n),
                Some(file) => match followed(file, n) {
                    Some(n) => here(&file.path, n),
                    None => outdated(&file.path),
                },
            };
        }
        // Its commit isn't there: it is the same line if it reads the same.
        let path = self.renamed(path);
        let text = self
            .bases()
            .iter()
            .filter_map(|base| is_at(self.get(base, head)?, &path))
            .find(|f| f.no_text.is_none())
            .map(|f| f.head.as_str());
        match reads(comment, text.unwrap_or_default(), n) {
            true => here(&path, n),
            false => outdated(&path),
        }
    }

    /// The removed line `n`: where the change shown removes it, or whether
    /// the other range does.
    fn removed(&self, comment: &Comment, path: &str, n: usize) -> (AnchorState, Location) {
        let path = self.renamed(path);
        let mut state = AnchorState::Outdated;
        for base in self.bases() {
            let Some(file) = self
                .get(&base, &self.commits.shown.head)
                .and_then(|d| is_at(d, &path))
            else {
                continue;
            };
            if file.no_text.is_some() {
                // Too big to show here: nothing says it is outdated.
                state = AnchorState::Elsewhere;
                continue;
            }
            let Some(line) = self.line_in(comment, &base, file, n) else {
                continue;
            };
            if diff::moved(&file.hunks, line).is_some() {
                continue;
            }
            if base == self.commits.shown.base {
                return (AnchorState::Here, on(&path, line, true));
            }
            state = AnchorState::Elsewhere;
        }
        (state, on(&path, n, true))
    }

    /// Line `n` of `file` at the comment's commit, in `base`.
    fn line_in(&self, comment: &Comment, base: &str, file: &CodeFile, n: usize) -> Option<usize> {
        let at = comment.at.as_deref().unwrap_or_default();
        if same(at, base) {
            return Some(n);
        }
        match self.get(at, base) {
            Some(diff) => match is_at(diff, file.old_path.as_ref().unwrap_or(&file.path)) {
                Some(between) => followed(between, n),
                None => Some(n),
            },
            None => reads(comment, &file.base, n).then_some(n),
        }
    }

    /// The name now of a file called `path` when a comment was made.
    fn renamed(&self, path: &str) -> String {
        self.bases()
            .iter()
            .rev()
            .filter_map(|base| was_at(self.get(base, &self.commits.shown.head)?, path))
            .find(|f| f.old_path.is_some())
            .map_or_else(|| path.to_string(), |f| f.path.clone())
    }
}

/// The ticks of `page` that still hold: their file is the same in the last
/// commit of the change as in the one it was viewed at.
pub(super) fn still_viewed(
    page: &ReviewPage,
    commits: &Commits,
) -> Result<Vec<Viewed>, CodeDiffError> {
    let Commits { runner, repo, .. } = *commits;
    let head = Sha::parse(&commits.shown.head);
    let mut changed: BTreeMap<&str, Option<BTreeSet<String>>> = BTreeMap::new();
    let mut still = Vec::new();
    for tick in &page.viewed {
        let at = tick.at.as_deref().or(page.head.as_deref());
        let holds = match (at, &head) {
            // Nobody has finished a round: it is of this one.
            (None, _) => true,
            (Some(at), _) if same(at, &commits.shown.head) => true,
            (Some(at), Some(head)) => {
                if !changed.contains_key(at) {
                    let paths = match Sha::parse(at) {
                        Some(sha) if changed.len() < MOST => {
                            known(code_diff::changed_paths(runner, repo, &sha, head))?
                        }
                        _ => None,
                    };
                    changed.insert(at, paths);
                }
                changed[at]
                    .as_ref()
                    .is_some_and(|c| !c.contains(&tick.path))
            }
            (Some(_), None) => false,
        };
        if holds {
            still.push(tick.clone());
        }
    }
    Ok(still)
}

/// None when one of the commits isn't there.
fn known<T>(read: Result<T, CodeDiffError>) -> Result<Option<T>, CodeDiffError> {
    match read {
        Ok(read) => Ok(Some(read)),
        Err(CodeDiffError::NoCommit { .. }) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Whether `at`, as a Page says it, is the commit `full`.
pub(super) fn same(at: &str, full: &str) -> bool {
    Sha::parse(at).is_some_and(|at| full.starts_with(at.as_str()))
}

/// The file called `path` before the change.
pub(super) fn was_at<'a>(diff: &'a CodeDiff, path: &str) -> Option<&'a CodeFile> {
    diff.files
        .iter()
        .find(|f| f.status != FileStatus::Added && f.old_path.as_deref().unwrap_or(&f.path) == path)
}

/// The file called `path` after the change, or the one removed there.
pub(super) fn is_at<'a>(diff: &'a CodeDiff, path: &str) -> Option<&'a CodeFile> {
    diff.files.iter().find(|f| f.path == path)
}

/// Where line `n` of a changed file went.
fn followed(file: &CodeFile, n: usize) -> Option<usize> {
    match file.no_text {
        Some(_) => None,
        None => diff::moved(&file.hunks, n),
    }
}

/// Whether line `n` of `text` reads as the comment quotes it. One with
/// neither a quote nor a commit (written by hand) means the line as it is.
fn reads(comment: &Comment, text: &str, n: usize) -> bool {
    match &comment.quote {
        Some(quote) => n
            .checked_sub(1)
            .and_then(|at| text.lines().nth(at))
            .is_some_and(|line| quoted(line).trim() == quote.trim()),
        None => comment.at.is_none(),
    }
}

fn on(path: &str, line: usize, old: bool) -> Location {
    Location {
        line: Some(line),
        old,
        ..whole(path.to_string())
    }
}

fn whole(path: String) -> Location {
    Location {
        path,
        line: None,
        old: false,
    }
}

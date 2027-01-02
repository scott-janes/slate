//! A tour that another model writes, from what it is given to what goes on
//! the Page. [`Space::tour_due`] says when slate starts one by itself,
//! [`Space::tour_job`] what is asked for: the whole tour, or in a later round
//! only the steps whose hunks changed since and the hunks that are new. The
//! model never sees the Page nor writes to it: [`Space::write_tour`] puts
//! its answer, as far as it is a tour (`answer.rs`), in the newest text of
//! the review's Page, where it replaces the tour and nothing else. The steps
//! that weren't asked for stay byte for byte.

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;

use jiff::civil::Date;

use super::prompt::{Again, Given, prompt, ref_of};
use super::{
    Now, RefState, SECTION, Tour, TourHunk, TourStep, Written as Section, answer, covered, read,
    touches,
};
use crate::code_diff::{self, CodeDiff, CodeDiffError, CodeFile, Sha};
use crate::code_review::anchor::{Commits, Read, is_at, same};
use crate::code_review::{CodeReviewError, ReviewPage, ReviewRange, page};
use crate::format::Document;
use crate::links::UidSource;
use crate::pages::{Author, PageError, Written};
use crate::runner::CommandRunner;
use crate::runs::{RunLog, RunRecord};
use crate::spaces::Space;

/// The biggest prompt, in bytes: what the smaller models can read.
const MOST: usize = 300_000;
/// The hunks that no step has, each with whether it changed since every step
/// was written.
type Rest = Vec<(TourHunk, bool)>;

/// How often a Page that changes at that very moment is read again.
const TRIES: usize = 5;

/// What another model is asked for.
#[derive(Debug, Clone)]
pub struct TourJob {
    /// The ticket, or the plan.
    pub path: String,
    /// Its `review_head:`, as written.
    pub head: String,
    pub prompt: String,
    diff: CodeDiff,
    /// The tour there is, when only some of it is asked for.
    had: Option<Had>,
}

/// The tour of earlier rounds.
#[derive(Debug, Clone)]
struct Had {
    tour: Tour,
    fates: Vec<Fate>,
}

/// What became of a step since it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Same,
    /// A hunk it is about changed.
    Changed,
    /// It is about nothing that is still there.
    Gone,
}

/// Why there is no tour from another model.
#[derive(Debug, thiserror::Error)]
pub enum TourFailure {
    #[error(transparent)]
    Review(#[from] CodeReviewError),
    #[error("the change is too big for it: {kb} KB with its ticket, and it is given at most 300")]
    TooBig { kb: usize },
    #[error("what it wrote is no tour: {0}")]
    NotATour(String),
    #[error("the review's Page can't take a tour: a code fence on it may not be closed")]
    Unreadable,
    /// Nobody is waiting for this one any more.
    #[error("the review has moved on since")]
    Stale,
}

impl From<PageError> for TourFailure {
    fn from(e: PageError) -> Self {
        Self::Review(e.into())
    }
}

impl From<CodeDiffError> for TourFailure {
    fn from(e: CodeDiffError) -> Self {
        Self::Review(e.into())
    }
}

impl Space {
    /// The `review_head:` slate has a tour written for by itself: the Page at
    /// `path` waits for its code review, this computer built it (its run is in
    /// `log`), and nobody was told so for that commit before. Asking claims
    /// it: one commit of a Page is due once, whoever asks.
    pub fn tour_due(&self, path: &str, log: &RunLog) -> std::io::Result<Option<String>> {
        if !self.awaits_code_review(path) {
            return Ok(None);
        }
        let uid = |page: String| self.read(&page).ok()?.uid();
        let head = self.read(path).ok().and_then(|page| {
            Some(ReviewRange::of(page.document())?.head).filter(|h| Sha::parse(h).is_some())
        });
        let (Some(head), Some(uid)) = (head, self.session_page(path).and_then(uid)) else {
            return Ok(None);
        };
        let built = log.runs(&uid).iter().any(|run| is_build_of(run, path));
        Ok((built && log.claim_tour(&uid, path, &head)?).then_some(head))
    }

    /// What to ask another model for the tour of the code review of the Page
    /// at `path`; none when its tour still tells all of the change. `uids`
    /// draws the mark around what others wrote.
    pub fn tour_job(
        &self,
        path: &str,
        home: &Path,
        runner: &dyn CommandRunner,
        uids: &mut dyn UidSource,
    ) -> Result<Option<TourJob>, TourFailure> {
        let range = self.review_range(path, true, home, runner)?;
        let diff = code_diff::changes(runner, &range.repo, &range.base, &range.head)?;
        let commits = Commits {
            runner,
            repo: &range.repo,
            base: &range.base,
            since: None,
            shown: &diff,
        };
        let (mut again, mut had) = (None, None);
        if let Some(tour) = &range.page.tour {
            let (fates, rest) = since(tour, &commits)?;
            let rewrite = places(&fates, Fate::Changed);
            if rewrite.is_empty() && rest.iter().all(|(_, new)| !new) {
                return Ok(None);
            }
            again = Some(Again {
                tour: numbered(&self.review_text(path)?),
                steps: tour.steps.len(),
                rewrite,
                rest: rest.iter().filter_map(|(h, _)| name(&diff, h)).collect(),
            });
            let tour = tour.clone();
            had = Some(Had { tour, fates });
        }
        let ticket = self.read(path)?;
        let given = Given {
            ticket: &ticket.text()[ticket.document().body_start()..],
            notes: range.page.notes.as_deref(),
            diff: &diff,
            again: again.as_ref(),
        };
        let prompt = prompt(&given, uids);
        if prompt.len() > MOST {
            let kb = prompt.len() / 1000;
            return Err(TourFailure::TooBig { kb });
        }
        Ok(Some(TourJob {
            path: path.to_string(),
            head: range.entry.range.head,
            prompt,
            diff,
            had,
        }))
    }

    /// Writes the tour that `answer` is for `job` on the review's Page, as
    /// that is now. Refused when it isn't one, and when it is no longer
    /// wanted: another `review_head:`, a review that is over, another tour.
    pub fn write_tour(
        &self,
        job: &TourJob,
        answer: &str,
        today: Date,
    ) -> Result<Option<Written>, TourFailure> {
        let head = Sha::parse(&job.diff.head).ok_or(TourFailure::Stale)?;
        let steps = answer::steps(answer, &job.diff, &head).map_err(TourFailure::NotATour)?;
        let parts = job.parts(steps)?;
        for _ in 0..TRIES {
            let of = self.read(&job.path)?;
            let Ok(card) = self.waiting(&of) else {
                return Err(TourFailure::Stale);
            };
            if ReviewRange::of(of.document()).is_none_or(|r| r.head != job.head) {
                return Err(TourFailure::Stale);
            }
            let draft = self.draft_review(&card, of.document(), today)?;
            let before = page::read(&draft.text);
            if before.tour.as_ref() != job.had.as_ref().map(|h| &h.tour) {
                return Err(TourFailure::Stale);
            }
            let text = placed(&draft.text, &parts);
            if !took(&before, &page::read(&text), &parts, &before.tour) {
                return Err(TourFailure::Unreadable);
            }
            match self.write_review(&draft, &text, Author::Slate) {
                // Somebody wrote to it just now: that stays.
                Err(CodeReviewError::Page(PageError::ChangedOnDisk { .. })) => {}
                written => return Ok(written?),
            }
        }
        Err(TourFailure::Stale)
    }

    /// The text of the review's Page of the Page at `path`.
    fn review_text(&self, path: &str) -> Result<String, CodeReviewError> {
        let at = self.code_review_page(path)?.path.unwrap_or_default();
        Ok(self.read(&at)?.text().to_string())
    }
}

/// Whether `run` built the Page at `path`, or went on with it after Request
/// changes. A plan's run that only says which plan isn't a ticket's.
fn is_build_of(run: &RunRecord, path: &str) -> bool {
    let on = run.page == path || run.ticket.as_deref() == Some(path) || {
        let touched = |p: &String| p == path;
        run.pages.iter().any(touched)
    };
    let prompt = run.prompt.replace('\\', "/");
    on && (prompt.starts_with("/sw:build ") || prompt.contains("/build/SKILL.md "))
}

/// A part of the new tour.
enum Part {
    /// This step of the one there is, as it is.
    Kept(usize),
    /// A step under its number.
    New(usize, TourStep),
}

impl TourJob {
    /// The tour's parts in order, from the `steps` a model wrote.
    fn parts(&self, steps: Vec<(usize, TourStep)>) -> Result<Vec<Part>, TourFailure> {
        let Some(had) = &self.had else {
            let steps = steps.into_iter().enumerate();
            return Ok(steps.map(|(at, (_, s))| Part::New(at + 1, s)).collect());
        };
        let mut parts = Vec::new();
        for (at, fate) in had.fates.iter().enumerate() {
            let number = at + 1;
            parts.push(match fate {
                Fate::Same => Part::Kept(at),
                Fate::Gone => continue,
                Fate::Changed => match steps.iter().find(|(n, _)| *n == number) {
                    Some((_, step)) => Part::New(number, step.clone()),
                    None => {
                        return Err(TourFailure::NotATour(format!("it left out step {number}")));
                    }
                },
            });
        }
        let count = had.fates.len();
        // A number of a step nobody asked for is a new step's, when only new
        // ones were asked for and it has none of theirs.
        let none = !had.fates.contains(&Fate::Changed) && steps.iter().all(|(n, _)| *n <= count);
        let more = steps
            .into_iter()
            .filter(|(n, _)| none || *n > count || *n == 0);
        for (at, (_, step)) in more.enumerate() {
            parts.push(Part::New(count + 1 + at, step));
        }
        Ok(parts)
    }
}

/// `text`, a review's Page, with the tour of `parts` for the one it has: where
/// that was, else above the comments.
fn placed(text: &str, parts: &[Part]) -> String {
    let mut doc = Document::parse(text);
    let eol = doc.line_ending();
    let lines = doc.body_lines();
    let start = |at: usize| lines.get(at).map_or(text.len(), |l| l.line.start);
    let there = Section::find(&doc, &lines);
    let steps: Vec<Range<usize>> = there
        .iter()
        .flat_map(Section::steps)
        .map(|s| start(s.start)..start(s.end))
        .collect();
    let (range, mut new) = match &there {
        // What is above the first step stays too.
        Some(there) => {
            let (all, first) = (&there.all, steps.first().map(|s| s.start));
            let end = start(all.end);
            (first.unwrap_or(end)..end, String::new())
        }
        None => {
            let comments = super::section(&doc, &lines, page::SECTION)
                .map(|s| s.start)
                .or_else(|| super::comments_under_open_fence(&doc, &lines));
            let at = comments.map_or(text.len(), start);
            (at..at, format!("{SECTION}{eol}{eol}"))
        }
    };
    let blank = format!("{eol}{eol}");
    let above = &text[..range.start];
    if !above.is_empty() && !above.ends_with(&blank) {
        let gap = if above.ends_with(eol) { eol } else { &blank };
        new.insert_str(0, gap);
    }
    for part in parts {
        match part {
            Part::Kept(at) => new.push_str(&text[steps[*at].clone()]),
            Part::New(number, step) => {
                if !new.is_empty() && !new.ends_with(&blank) {
                    new.push_str(if new.ends_with(eol) { eol } else { &blank });
                }
                new.push_str(&answer::step(*number, step).replace('\n', eol));
            }
        }
    }
    if range.end == text.len() {
        new.truncate(new.trim_end().len());
        new.push_str(eol);
    }
    doc.replace(range, &new);
    doc.into_string()
}

/// Whether a Page that read as `before` reads, `after` it took `parts`, as the
/// same Page with that tour.
fn took(before: &ReviewPage, after: &ReviewPage, parts: &[Part], had: &Option<Tour>) -> bool {
    let steps = parts.iter().map(|part| match part {
        Part::Kept(at) => had.as_ref().and_then(|t| t.steps.get(*at)).cloned(),
        Part::New(_, step) => Some(step.clone()),
    });
    let steps: Option<Vec<TourStep>> = steps.collect();
    // A comment's id has the line it is on.
    let comments = |page: &ReviewPage| {
        let mut all = page.comments.clone();
        for c in &mut all {
            c.id =
                c.id.split_once(':')
                    .map(|(_, h)| h.to_string())
                    .unwrap_or_default();
        }
        all
    };
    after.tour.as_ref().map(|t| &t.steps) == steps.as_ref()
        && comments(after) == comments(before)
        && (&after.viewed, &after.head, &after.notes)
            == (&before.viewed, &before.head, &before.notes)
}

/// The tour in `text`, a review's Page, each step under its place.
fn numbered(text: &str) -> String {
    let doc = Document::parse(text);
    let lines = doc.body_lines();
    let Some(there) = Section::find(&doc, &lines) else {
        return String::new();
    };
    let steps = read(&doc).map(|t| t.steps).unwrap_or_default();
    let mut out = String::new();
    for (at, (range, step)) in there.steps().zip(&steps).enumerate() {
        out.push_str(&format!("### {}. {}\n", at + 1, step.title));
        for line in &lines[range.start + 1..range.end] {
            out.push_str(doc.line_text(line.line));
            out.push('\n');
        }
    }
    out
}

/// The places, from 1, of the steps whose fate that is.
fn places(fates: &[Fate], fate: Fate) -> Vec<usize> {
    let all = fates.iter().enumerate();
    all.filter(|(_, f)| **f == fate)
        .map(|(at, _)| at + 1)
        .collect()
}

/// How a step names a hunk; none for a file it can't name.
fn name(diff: &CodeDiff, hunk: &TourHunk) -> Option<String> {
    let file = is_at(diff, &hunk.path).filter(|f| code_diff::is_repo_path(&f.path))?;
    Some(ref_of(file, hunk.hunk.and_then(|at| file.hunks.get(at))))
}

/// What became of each step of `tour`, and the hunks that no step has.
fn since(tour: &Tour, commits: &Commits) -> Result<(Vec<Fate>, Rest), CodeDiffError> {
    let diff = commits.shown;
    let named = tour.steps.iter().flat_map(|s| &s.refs).flat_map(|r| &r.on);
    let mut paths: BTreeSet<String> = named.map(|on| on.path.clone()).collect();
    paths.extend(diff.files.iter().map(|f| f.path.clone()));
    let mut read = Read::new(commits, paths);
    read.name_renamed(&diff.base);
    for at in tour.steps.iter().filter_map(|s| s.at.as_ref()) {
        read.add(at.as_str(), &diff.head)?;
    }
    let read = &read;
    let now = Now { commits, read };
    let mut told = Vec::new();
    let fates = tour.steps.iter().map(|step| {
        let shown = now.step(step);
        let moved = |s: RefState| matches!(s, RefState::Changed | RefState::Gone);
        let moved = shown.refs.iter().any(|r| moved(r.state));
        let at = step.at.as_ref();
        let fate = match shown.hunks.is_empty() {
            true if moved => Fate::Gone,
            true => Fate::Same,
            false if moved || shown.hunks.iter().any(|h| changed(read, diff, at, h)) => {
                Fate::Changed
            }
            false => Fate::Same,
        };
        told.extend(shown.hunks);
        fate
    });
    let fates = fates.collect();
    let all = diff.files.iter().flat_map(|f| covered(Some(f), |_| true));
    let rest = all.filter(|h| !told.contains(h)).map(|h| {
        let new = |s: &TourStep| changed(read, diff, s.at.as_ref(), &h);
        let new = tour.steps.iter().all(new);
        (h, new)
    });
    Ok((fates, rest.collect()))
}

/// Whether `hunk` of `diff` isn't as it was at the commit `at` (none: the
/// last one).
fn changed(read: &Read, diff: &CodeDiff, at: Option<&Sha>, hunk: &TourHunk) -> bool {
    let Some(at) = at.filter(|at| !same(at.as_str(), &diff.head)) else {
        return false;
    };
    let Some(since) = read.get(at.as_str(), &diff.head) else {
        return true;
    };
    let lines = |f: &CodeFile| f.hunks.get(hunk.hunk?).map(|h| (h.new_start, h.new.len()));
    let Some(file) = is_at(since, &hunk.path) else {
        return false;
    };
    match is_at(diff, &hunk.path).and_then(lines) {
        Some((start, len)) if file.no_text.is_none() => {
            let span = (start, start + len);
            let touched = |h: &crate::diff::Hunk| touches(span, h.new_start, h.new.len());
            file.hunks.iter().any(touched)
        }
        _ => true,
    }
}

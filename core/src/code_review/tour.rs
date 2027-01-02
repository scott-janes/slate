//! The tour of a code review: the steps its build wrote under `## Tour` on
//! the review's Page (`docs/space-format/code-reviews.md`), each some prose
//! and the lines it is about. [`read`] takes them from a text alone, kindly:
//! what isn't as the format says is kept as prose, or as a ref slate can't
//! read, and never an error. [`shown`] says which hunks of an open review
//! each step covers: a ref's lines are counted in the commit its step was
//! written at (`at:`), so they are followed from there as a comment's are
//! (`anchor.rs`), one diff for each such commit. Whether a build is asked to
//! write one is decided here too ([`Space::with_tour`]). One that another
//! model writes: what it is for and putting it on the Page are `tour/job.rs`,
//! what the model is given `tour/prompt.rs`, and what of its answer is taken
//! `tour/answer.rs`.

mod answer;
mod job;
mod prompt;

pub use job::{TourFailure, TourJob};

use std::fmt;
use std::ops::Range;

use serde::Serialize;

use super::anchor::{Commits, Read, is_at, same, was_at};
use super::page::{code_span, comments_under_open_fence, is_section, quoted};
use super::settings::CodeReviewSettings;
use crate::agents::AgentsSettings;
use crate::claude::{AskTour, ForClaude, SwCommand};
use crate::code_diff::{CodeDiff, CodeDiffError, CodeFile, FileStatus, Sha, is_repo_path};
use crate::diff::Hunk;
use crate::format::{BodyLine, Document};
use crate::page_cards::PageCard;
use crate::spaces::Space;

const SECTION: &str = "## Tour";

/// A tour as it is written, in the order to read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tour {
    /// At least one.
    pub steps: Vec<TourStep>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TourStep {
    pub title: String,
    /// Its prose: markdown, as written.
    pub text: String,
    /// What its writer wasn't sure of.
    pub unsure: Option<String>,
    pub refs: Vec<TourRef>,
    /// The commit its refs are counted in; none: the change's last one.
    pub at: Option<Sha>,
}

/// One thing in a `hunks:` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TourRef {
    /// As written.
    pub text: String,
    /// What it names; none: slate can't read it.
    pub on: Option<TourLines>,
}

/// Lines of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TourLines {
    /// From the repository's root.
    pub path: String,
    /// The first and the last one, 1-based; none: the whole file.
    pub lines: Option<(usize, usize)>,
    /// They are removed ones, counted in the file as it was.
    pub old: bool,
}

/// A tour over the change that is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownTour {
    pub steps: Vec<ShownStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownStep {
    pub title: String,
    pub text: String,
    pub unsure: Option<String>,
    pub refs: Vec<ShownRef>,
    /// What it covers of the change shown, each once: the files in the order
    /// its refs name them, the hunks of each from the top.
    pub hunks: Vec<TourHunk>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownRef {
    /// With the lines' numbers now; as written when they aren't there.
    pub text: String,
    pub state: RefState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RefState {
    /// The lines are as they were when the step was written.
    Here,
    /// Some were changed since, or slate can't tell.
    Changed,
    /// The lines, or their file, aren't there any more.
    Gone,
    /// slate can't read it.
    Unread,
}

/// A hunk of the change shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TourHunk {
    /// Its file's, as the change names it.
    pub path: String,
    /// Its place in [`CodeFile::hunks`]; none: the file has none to show.
    pub hunk: Option<usize>,
}

/// The tour in `doc`; none when it has no step.
pub(super) fn read(doc: &Document) -> Option<Tour> {
    let lines = doc.body_lines();
    let written = Written::find(doc, &lines)?;
    let steps = written.steps().map(|step| {
        let text = |line: &BodyLine| doc.line_text(line.line).trim_end();
        let title = step_title(text(&lines[step.start])).unwrap_or_default();
        let mut draft = Draft::new(title);
        for line in &lines[step.start + 1..step.end] {
            draft.add(text(line), line.in_code);
        }
        draft.done()
    });
    let steps: Vec<TourStep> = steps.collect();
    (!steps.is_empty()).then_some(Tour { steps })
}

/// Where a tour is among the lines of a Page's body.
struct Written {
    /// From its heading to the one after it.
    all: Range<usize>,
    /// The heading of each step.
    heads: Vec<usize>,
}

impl Written {
    fn find(doc: &Document, lines: &[BodyLine]) -> Option<Self> {
        let all = section(doc, lines, SECTION)?;
        let heads = all
            .clone()
            .filter(|&at| {
                !lines[at].in_code && step_title(doc.line_text(lines[at].line).trim_end()).is_some()
            })
            .collect();
        Some(Written { all, heads })
    }

    /// The lines of each step, its heading first.
    fn steps(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        let ends = self.heads.iter().skip(1).copied().chain([self.all.end]);
        self.heads
            .iter()
            .copied()
            .zip(ends)
            .map(|(at, end)| at..end)
    }
}

/// The lines of the section `heading` of a code review's Page: its heading and
/// what is under it, up to the next section.
pub(super) fn section(doc: &Document, lines: &[BodyLine], heading: &str) -> Option<Range<usize>> {
    let text = |at: usize| doc.line_text(lines[at].line).trim_end();
    let start = (0..lines.len()).find(|&at| !lines[at].in_code && text(at) == heading)?;
    let comments = comments_under_open_fence(doc, lines);
    let end = (start + 1..lines.len())
        .find(|&at| comments == Some(at) || !lines[at].in_code && is_section(text(at)))
        .unwrap_or(lines.len());
    Some(start..end)
}

/// The title in `### 2. Title`.
fn step_title(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("### ")?.trim_start();
    let title = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let title = title
        .strip_prefix('.')
        .filter(|_| title.len() < rest.len())?;
    (title.is_empty() || title.starts_with(' ')).then(|| title.trim())
}

/// A step being read.
struct Draft {
    step: TourStep,
    text: Vec<String>,
    unsure: Vec<String>,
    /// What a line that isn't blank goes on with.
    on: Part,
}

#[derive(PartialEq)]
enum Part {
    Prose,
    Unsure,
    Hunks,
}

impl Draft {
    fn new(title: &str) -> Self {
        Draft {
            step: TourStep {
                title: title.to_string(),
                ..TourStep::default()
            },
            text: Vec::new(),
            unsure: Vec::new(),
            on: Part::Prose,
        }
    }

    fn add(&mut self, line: &str, in_code: bool) {
        if !in_code && self.marked(line) {
            return;
        }
        if in_code || line.is_empty() {
            self.on = Part::Prose;
        }
        if self.on == Part::Unsure {
            self.unsure.push(line.trim().to_string());
        } else if self.on == Part::Prose || !self.hunks(line.trim_start_matches([' ', '-', '*'])) {
            self.on = Part::Prose;
            self.text.push(line.to_string());
        }
    }

    /// Takes a line that starts with one of a step's marks.
    fn marked(&mut self, line: &str) -> bool {
        if let Some(unsure) = after_mark(line, "unsure:") {
            self.on = Part::Unsure;
            self.unsure.push(unsure.to_string());
            return true;
        }
        if let Some(refs) = after_mark(line, "hunks:")
            && (refs.is_empty() || self.hunks(refs))
        {
            self.on = Part::Hunks;
            return true;
        }
        let at = after_mark(line, "at:").and_then(Sha::parse);
        let taken = at.is_some() && self.step.at.is_none();
        if taken {
            self.on = Part::Prose;
            self.step.at = at;
        }
        taken
    }

    /// Takes the refs of a line that starts with one.
    fn hunks(&mut self, mut line: &str) -> bool {
        if !line.starts_with('`') {
            return false;
        }
        let before = self.step.refs.len();
        while let Some(at) = line.find('`') {
            let Some((held, rest)) = code_span(&line[at..]) else {
                break;
            };
            self.step.refs.push(TourRef {
                text: quoted(held),
                on: lines_of(held),
            });
            line = rest;
        }
        self.step.refs.len() > before
    }

    fn done(self) -> TourStep {
        let unsure = self.unsure.join("\n").trim().to_string();
        TourStep {
            text: self.text.join("\n").trim_matches('\n').to_string(),
            unsure: Some(unsure).filter(|u| !u.is_empty()),
            ..self.step
        }
    }
}

/// What comes after `mark` at the start of a line, in any case.
fn after_mark<'a>(line: &'a str, mark: &str) -> Option<&'a str> {
    let (start, rest) = line.split_at_checked(mark.len())?;
    start.eq_ignore_ascii_case(mark).then(|| rest.trim())
}

/// `path:12-40`, `path:12`, `path:-7-9` and `path:-7` (removed lines), or
/// `path`: the whole file, as is `path:0`.
fn lines_of(held: &str) -> Option<TourLines> {
    let numbers = |c: char| c.is_ascii_digit() || c == '-';
    let (path, range) = match held.rsplit_once(':') {
        Some((path, range)) if !range.is_empty() && range.chars().all(numbers) => {
            (path, Some(range))
        }
        _ => (held, None),
    };
    let old = range.is_some_and(|r| r.starts_with('-'));
    let lines = match range.map(|r| r.strip_prefix('-').unwrap_or(r)) {
        None | Some("0") => None,
        Some(range) => {
            let (from, to) = range.split_once('-').unwrap_or((range, range));
            let (from, to) = (from.parse().ok()?, to.parse().ok()?);
            if from == 0 || to < from {
                return None;
            }
            Some((from, to))
        }
    };
    is_repo_path(path).then(|| TourLines {
        path: path.to_string(),
        lines,
        old: old && lines.is_some(),
    })
}

impl fmt::Display for TourLines {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let old = if self.old { "-" } else { "" };
        match self.lines {
            None => write!(f, "{}", self.path),
            Some((from, to)) if from == to => write!(f, "{}:{old}{from}", self.path),
            Some((from, to)) => write!(f, "{}:{old}{from}-{to}", self.path),
        }
    }
}

/// `tour` over what an open review shows.
pub(super) fn shown(tour: &Tour, commits: &Commits) -> Result<ShownTour, CodeDiffError> {
    let named = || {
        tour.steps
            .iter()
            .flat_map(|s| s.refs.iter().filter_map(move |r| Some((s, r.on.as_ref()?))))
    };
    let mut read = Read::new(commits, named().map(|(_, on)| on.path.clone()).collect());
    let (base, head) = (&commits.shown.base, &commits.shown.head);
    read.name_renamed(base);
    for at in named().filter_map(|(step, _)| step.at.as_ref()) {
        read.add(at.as_str(), head)?;
    }
    if named().any(|(_, on)| on.old) {
        read.add(commits.base.as_str(), base)?;
    }
    let now = Now {
        commits,
        read: &read,
    };
    Ok(ShownTour {
        steps: tour.steps.iter().map(|s| now.step(s)).collect(),
    })
}

/// Lines of a file, 0-based: the first, and the one after the last. The same
/// twice is the place between two lines where some were.
type Span = (usize, usize);

/// Where refs are in the change shown.
struct Now<'a> {
    commits: &'a Commits<'a>,
    read: &'a Read<'a>,
}

impl Now<'_> {
    fn step(&self, step: &TourStep) -> ShownStep {
        let mut hunks: Vec<TourHunk> = Vec::new();
        let mut refs = Vec::new();
        for r in &step.refs {
            let (state, text, covered) = match &r.on {
                Some(on) => self.place(on, step.at.as_ref()),
                None => (RefState::Unread, r.text.clone(), Vec::new()),
            };
            refs.push(ShownRef { text, state });
            hunks.extend(covered);
        }
        let mut files: Vec<String> = Vec::new();
        for h in &hunks {
            if !files.contains(&h.path) {
                files.push(h.path.clone());
            }
        }
        hunks.sort_by_key(|h| (files.iter().position(|f| *f == h.path), h.hunk));
        hunks.dedup();
        ShownStep {
            title: step.title.clone(),
            text: step.text.clone(),
            unsure: step.unsure.clone(),
            refs,
            hunks,
        }
    }

    fn place(&self, on: &TourLines, at: Option<&Sha>) -> (RefState, String, Vec<TourHunk>) {
        let head = self.commits.shown.head.as_str();
        // None: of the last commit, or one that isn't there.
        let since = at
            .filter(|at| !same(at.as_str(), head))
            .map(|at| self.read.get(at.as_str(), head));
        let lost = since == Some(None);
        let changed = since.flatten().and_then(|d| was_at(d, &on.path));
        let path = changed.map_or(&on.path, |f| &f.path);
        let file = is_at(self.commits.shown, path);
        let now = |lines| {
            TourLines {
                path: path.clone(),
                lines,
                old: on.old,
            }
            .to_string()
        };
        let Some((from, to)) = on.lines else {
            let state = match changed {
                Some(f) if f.status == FileStatus::Deleted => RefState::Gone,
                Some(f) if f.no_text.is_some() || !f.hunks.is_empty() => RefState::Changed,
                _ if lost => RefState::Changed,
                _ => RefState::Here,
            };
            return (state, now(None), covered(file, |_| true));
        };
        let span = (from - 1, to);
        if on.old {
            let hunks = match self.removed(file, path, span) {
                Some(was) => reached(file, true, was),
                None => Vec::new(),
            };
            let whole = same(self.commits.base.as_str(), &self.commits.shown.base);
            let state = match whole && hunks.is_empty() {
                true => RefState::Gone,
                false => RefState::Here,
            };
            return (state, now(on.lines), hunks);
        }
        let (state, span) = match changed {
            Some(f) if f.no_text.is_some() && f.status != FileStatus::Deleted => {
                (RefState::Changed, span)
            }
            Some(f) => followed(&f.hunks, span),
            None if lost => (RefState::Changed, span),
            None => (RefState::Here, span),
        };
        let text = match state {
            RefState::Gone => on.to_string(),
            _ => now(Some((span.0 + 1, span.1))),
        };
        let hunks = reached(file, false, span);
        (state, text, hunks)
    }

    /// Where lines of `file` at `review_base:` are in the commit what is
    /// shown starts from; none: they were removed before it.
    fn removed(&self, file: Option<&CodeFile>, path: &str, span: Span) -> Option<Span> {
        let (base, from) = (self.commits.base.as_str(), &self.commits.shown.base);
        if same(base, from) {
            return Some(span);
        }
        let between: &CodeDiff = self.read.get(base, from)?;
        let name = file.and_then(|f| f.old_path.as_deref()).unwrap_or(path);
        match is_at(between, name) {
            None => Some(span),
            Some(f) if f.no_text.is_some() => None,
            Some(f) => Some(followed(&f.hunks, span).1).filter(|(from, to)| from < to),
        }
    }
}

/// The hunks of `file` that are `wanted`, or the file itself when it has none
/// to show.
fn covered(file: Option<&CodeFile>, wanted: impl Fn(&Hunk) -> bool) -> Vec<TourHunk> {
    let Some(file) = file else { return Vec::new() };
    let hunk = |hunk| TourHunk {
        path: file.path.clone(),
        hunk,
    };
    if file.no_text.is_some() || file.hunks.is_empty() {
        return vec![hunk(None)];
    }
    let hunks = file.hunks.iter().enumerate();
    hunks
        .filter(|(_, h)| wanted(h))
        .map(|(at, _)| hunk(Some(at)))
        .collect()
}

/// The hunks of `file` that lines of it reach: removed ones (`old`), or as it
/// is now.
fn reached(file: Option<&CodeFile>, old: bool, span: Span) -> Vec<TourHunk> {
    covered(file, |h| match old {
        true => !h.old.is_empty() && touches(span, h.old_start, h.old.len()),
        false => touches(span, h.new_start, h.new.len()),
    })
}

/// Whether `span` holds one of the `len` lines from `start`; with none there
/// (the hunk only takes lines away), whether it reaches the place.
fn touches((from, to): Span, start: usize, len: usize) -> bool {
    match len {
        0 => from <= start && start <= to,
        _ => start < to && from < start + len,
    }
}

/// Where the lines of `span` are after `hunks`, what replaced some of them
/// included.
fn followed(hunks: &[Hunk], (from, to): Span) -> (RefState, Span) {
    let moved = |n: usize, end: bool| {
        let mut by = (0, 0);
        for h in hunks {
            let (start, after) = (h.old_start, h.old_start + h.old.len());
            if (start..after).contains(&n) {
                return h.new_start + if end { h.new.len() } else { 0 };
            }
            if after <= n {
                by = (after, h.new_start + h.new.len());
            }
        }
        by.1 + (n - by.0) + usize::from(end)
    };
    let changed = hunks.iter().any(|h| match h.old.len() {
        0 => from < h.old_start && h.old_start < to,
        n => touches((from, to), h.old_start, n),
    });
    let now = (moved(from, false), moved(to - 1, true));
    match (changed, now.0 < now.1) {
        (true, true) => (RefState::Changed, now),
        (true, false) => (RefState::Gone, (now.0, now.0)),
        (false, _) => (RefState::Here, now),
    }
}

impl Space {
    /// `next`, asking for a tour when it is a build that ends in a code
    /// review and the user wants one (`[code_review]`, `tour`); only for
    /// notes when another model writes it ([`AgentsSettings::tour_writer`]).
    pub fn with_tour(
        &self,
        next: ForClaude,
        settings: &CodeReviewSettings,
        agents: &AgentsSettings,
    ) -> ForClaude {
        let asked = settings.tour && next.command == SwCommand::Build && self.is_reviewed(&next);
        let tour = match agents.tour_writer() {
            _ if !asked => AskTour::Nothing,
            Some(_) => AskTour::Notes,
            None => AskTour::Tour,
        };
        ForClaude { tour, ..next }
    }

    /// Whether the project of the Page that `next` builds has Code review on.
    fn is_reviewed(&self, next: &ForClaude) -> bool {
        let card = next.file.strip_prefix(self.path()).ok().and_then(|path| {
            let page = self.read(path.to_str()?).ok()?;
            PageCard::read(self.name(), page.path(), page.text())
        });
        card.is_some_and(|card| self.code_review_on(&self.project_map(), &card))
    }
}

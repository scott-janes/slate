//! Code reviews: the change a build made, waiting for the user. A ticket
//! (or a plan built with none) is one while it is in Awaiting you with a
//! `review_head:`, in a project whose `_config.md` row says `Code review:
//! on` (see `docs/space-format/code-reviews.md`). Here are which
//! Pages wait for one ([`Space::code_reviews`]), the action that gives
//! their cards ([`Space::mark_code_reviews`]), and opening one
//! ([`Space::code_review`]: what changed from `review_base:` to
//! `review_head:`, or only since the user's last round, from `code_diff.rs`).
//! Where the comments of earlier rounds are now, and which viewed files still
//! are, is `code_review/anchor.rs`. The user's comments and the files
//! they have viewed are on a Page of its own: its text is `code_review/page.rs`,
//! finding, making and changing it `code_review/edits.rs`. Approving it is
//! `code_review/approve.rs`, asking for changes `code_review/changes.rs`.
//! The walk through it that the build wrote, or another model from the
//! builder's notes (`code_review/notes.rs`), is `code_review/tour.rs`. What
//! check said of the code is `code_review/report.rs`, and the checkout a
//! language server reads it in `code_review/checkout.rs`, which
//! `code_review/worktree.rs` makes when there is none.
//! Reading it commit by commit is `code_review/commits.rs`, and the user's
//! settings for it `code_review/settings.rs`.

mod anchor;
mod approve;
mod changes;
mod checkout;
mod commits;
mod edits;
mod notes;
mod page;
mod report;
mod settings;
mod tour;
mod worktree;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::code_diff::{self, CodeDiff, CodeDiffError, Sha};
use crate::format::Document;
use crate::page_cards::{Action, ActionKind, PageCard, PageCardError};
use crate::pages::{Page, PageError};
use crate::runner::CommandRunner;
use crate::spaces::Space;

pub use anchor::{Anchor, AnchorState};
pub use approve::Seen;
pub use changes::{Asked, Changes, Requested};
pub use checkout::ReviewHead;
pub use commits::{CommitPlace, Held, ReviewCommits};
pub use edits::EditedReview;
pub use page::{
    Comment, Location, Reply, ReviewEdit, ReviewEditError, ReviewPage, Severity, Viewed,
};
pub use report::CheckReport;
pub use settings::{CodeReviewSettings, CodeView, OpenIn, ReviewStyle};
pub use tour::{
    RefState, ShownRef, ShownStep, ShownTour, Tour, TourFailure, TourHunk, TourJob, TourLines,
    TourRef, TourStep,
};

/// A code review Page's `type:`. Whatever else is on it, it is never a card
/// and its comments are never tasks.
pub(crate) const PAGE_TYPE: &str = "code-review";

/// The commits a build made, as its Page says: from the one before its
/// first to its last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewRange {
    /// `review_base:`, as written.
    pub base: Option<String>,
    /// `review_head:`, as written.
    pub head: String,
}

impl ReviewRange {
    /// A Page's, when it has a `review_head:`.
    pub fn of(doc: &Document) -> Option<ReviewRange> {
        Some(ReviewRange {
            base: doc.value("review_base").map(str::to_string),
            head: doc.value("review_head")?.to_string(),
        })
    }
}

/// A Page waiting for its code review, in REVIEW's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodeEntry {
    /// The ticket, or the `plan.md`.
    pub path: String,
    pub title: String,
    /// `ticket` or `plan`.
    pub kind: String,
    /// The `plan.md` it is listed under (a plan: itself), and its title.
    pub plan: Option<String>,
    pub plan_title: Option<String>,
    pub project: Option<String>,
    pub range: ReviewRange,
}

/// A code review opened: the Page, what changed, and what has been said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodeReview {
    pub entry: CodeEntry,
    /// The whole change, or what is new since the last review (`round`).
    pub diff: CodeDiff,
    pub page: ReviewPage,
    pub round: Round,
    /// Where each comment on a file is in `diff`.
    pub anchors: Vec<Anchor>,
    /// The ticks of `page` whose file hasn't changed since.
    pub viewed: Vec<Viewed>,
    /// The walk through the change that its Page holds, if any.
    pub tour: Option<ShownTour>,
    /// Check's report on the code, when it wrote one.
    pub check: Option<CheckReport>,
}

/// Which round of a code review is open. Approving it or asking for changes
/// is always about the whole change ([`CodeEntry::range`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Round {
    /// The last commit of the user's last round, when the build has made
    /// others since.
    pub since: Option<String>,
    /// What is shown starts at `since`, not at `review_base:`.
    pub only_new: bool,
    /// The Page's `head:`, when the repository has no such commit (any
    /// more), so what is new since can't be shown.
    pub lost: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum CodeReviewError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error(transparent)]
    Diff(#[from] CodeDiffError),
    #[error(transparent)]
    Edit(#[from] ReviewEditError),
    #[error(transparent)]
    Card(#[from] PageCardError),
    #[error("`{page}` isn't waiting for a code review")]
    NotWaiting { page: String },
    #[error(
        "not {not}: the build has made new commits since you opened this review. Here they are"
    )]
    NewCommits { not: &'static str },
    #[error(
        "not approved: an open comment came in that you hadn't seen. Look at it, then approve again"
    )]
    NewComment,
    #[error("nothing to send: say what to change first, in a comment or in the note")]
    NothingToSend,
    #[error("`{page}` has no `{key}:`, so there is nothing to compare")]
    NoSha { page: String, key: &'static str },
    #[error("`{key}: {value}` on `{page}` isn't a commit's SHA (7 to 64 hex digits)")]
    BadSha {
        page: String,
        key: &'static str,
        value: String,
    },
    #[error("the repo of project `{project}` isn't on this computer: set it in Settings → Agents")]
    NoRepo { project: String },
    #[error("commit {commit} isn't one of this code review's")]
    NotInRange { commit: String },
}

/// The commits a code review goes by, and the repository they are in.
struct Range {
    entry: CodeEntry,
    repo: PathBuf,
    page: ReviewPage,
    /// `review_base:` and `review_head:`.
    base: Sha,
    head: Sha,
    round: Round,
    /// `round.since`.
    since: Option<Sha>,
}

impl Range {
    /// The commit that what is shown starts at.
    fn from(&self) -> &Sha {
        match &self.since {
            Some(since) if self.round.only_new => since,
            _ => &self.base,
        }
    }
}

impl Space {
    /// The Pages waiting for a code review, in path order.
    pub fn code_reviews(&self) -> Result<Vec<CodeEntry>, PageError> {
        Ok(self
            .linked_cards()?
            .into_iter()
            .filter_map(|card| {
                let range = *card.code_review?;
                let plan = card.kind.as_deref() == Some("plan");
                Some(CodeEntry {
                    plan: if plan {
                        Some(card.path.clone())
                    } else {
                        card.plan
                    },
                    plan_title: if plan {
                        Some(card.title.clone())
                    } else {
                        card.plan_title.map(String::from)
                    },
                    path: card.path,
                    title: card.title,
                    kind: card.kind.unwrap_or_default(),
                    project: card.project,
                    range,
                })
            })
            .collect())
    }

    /// Opens the code review of the Page at `path` (one of
    /// [`Space::code_reviews`]): what changed in its project's repository,
    /// found as an agent run finds it (`~/` is `home`). After a round that is
    /// what is new since (`head:` on the review's Page to `review_head:`),
    /// unless the `whole` change is asked for.
    pub fn code_review(
        &self,
        path: &str,
        whole: bool,
        home: &Path,
        runner: &dyn CommandRunner,
    ) -> Result<CodeReview, CodeReviewError> {
        let range = self.review_range(path, whole, home, runner)?;
        let diff = code_diff::changes(runner, &range.repo, range.from(), &range.head)?;
        let commits = anchor::Commits {
            runner,
            repo: &range.repo,
            base: &range.base,
            since: range.since.as_ref(),
            shown: &diff,
        };
        Ok(CodeReview {
            anchors: anchor::anchors(&range.page.comments, &commits)?,
            viewed: anchor::still_viewed(&range.page, &commits)?,
            tour: match &range.page.tour {
                Some(tour) => Some(tour::shown(tour, &commits)?),
                None => None,
            },
            check: self.check_report(&range.entry.path),
            round: range.round,
            entry: range.entry,
            page: range.page,
            diff,
        })
    }

    /// Which commits [`Space::code_review`] shows.
    fn review_range(
        &self,
        path: &str,
        whole: bool,
        home: &Path,
        runner: &dyn CommandRunner,
    ) -> Result<Range, CodeReviewError> {
        let entry = self
            .code_reviews()?
            .into_iter()
            .find(|e| e.path == path)
            .ok_or_else(|| CodeReviewError::NotWaiting {
                page: path.to_string(),
            })?;
        let sha = |key: &'static str, value: Option<&str>| {
            let page = entry.path.clone();
            let Some(value) = value else {
                return Err(CodeReviewError::NoSha { page, key });
            };
            Sha::parse(value).ok_or_else(|| CodeReviewError::BadSha {
                page,
                key,
                value: value.to_string(),
            })
        };
        let base = sha("review_base", entry.range.base.as_deref())?;
        let head = sha("review_head", Some(&entry.range.head))?;
        let repo = self.review_repo(&entry.path, entry.project.as_deref(), home)?;
        let page = self.code_review_page(&entry.path)?;
        let (since, lost) = last_round(&page, runner, &repo, &head)?;
        let only_new = since.is_some() && !whole;
        // In full, as the comments say theirs; gone, they are read without it.
        let base = match only_new {
            true => code_diff::commit(runner, &repo, &base).unwrap_or(base),
            false => base,
        };
        Ok(Range {
            round: Round {
                only_new,
                since: since.as_ref().map(|s| s.as_str().to_string()),
                lost,
            },
            entry,
            repo,
            page,
            base,
            head,
            since,
        })
    }

    /// The repository of the Page at `path`, of project `project`.
    fn review_repo(
        &self,
        path: &str,
        project: Option<&str>,
        home: &Path,
    ) -> Result<PathBuf, CodeReviewError> {
        self.project_repo(path, home)
            .map(|(_, repo)| repo)
            .ok_or_else(|| CodeReviewError::NoRepo {
                project: project.unwrap_or_default().to_string(),
            })
    }

    /// Gives each of `cards` that waits for a code review that action
    /// ("Review TICK-011's code"); the others lose their range. Reads
    /// `_config.md`, once, only when a card has a range.
    pub(crate) fn mark_code_reviews(&self, cards: &mut [PageCard]) {
        if cards.iter().all(|c| c.code_review.is_none()) {
            return;
        }
        let map = self.project_map();
        for card in cards.iter_mut().filter(|c| c.code_review.is_some()) {
            if !self.code_review_on(&map, card) {
                card.code_review = None;
                continue;
            }
            card.action = Some(Action {
                kind: ActionKind::CodeReview,
                label: match card.kind.as_deref() {
                    Some("plan") => "Review the code".to_string(),
                    _ => {
                        let name = card.ticket_id.as_deref().unwrap_or(&card.title);
                        format!("Review {name}'s code")
                    }
                },
            });
        }
    }

    /// Whether the Page at `path` with text `text` waits for a code review,
    /// by the project map `map`.
    pub(crate) fn waits_for_code_review(&self, map: &str, path: &str, text: &str) -> bool {
        PageCard::read(self.name(), path, text)
            .is_some_and(|card| card.code_review.is_some() && self.code_review_on(map, &card))
    }

    /// [`Space::waits_for_code_review`] as the Page is on disk.
    pub fn awaits_code_review(&self, path: &str) -> bool {
        self.read(path).is_ok_and(|page| {
            self.waits_for_code_review(&self.project_map(), page.path(), page.text())
        })
    }

    /// The card of `page`, which must be waiting for its code review.
    fn waiting(&self, page: &Page) -> Result<PageCard, CodeReviewError> {
        self.waiting_as(page.path(), page.text())
    }

    /// The card of the Page at `path`, were its text `text`.
    fn waiting_as(&self, path: &str, text: &str) -> Result<PageCard, CodeReviewError> {
        PageCard::read(self.name(), path, text)
            .filter(|c| c.code_review.is_some() && self.code_review_on(&self.project_map(), c))
            .ok_or_else(|| CodeReviewError::NotWaiting {
                page: path.to_string(),
            })
    }

    fn code_review_on(&self, map: &str, card: &PageCard) -> bool {
        card.project
            .as_deref()
            .and_then(|slug| self.project_row(map, slug))
            .is_some_and(|row| row.code_review)
    }
}

/// The commit the user's last round ended at, in full, when it isn't `head`;
/// else the Page's `head:`, when the repository has no such commit.
fn last_round(
    page: &ReviewPage,
    runner: &dyn CommandRunner,
    repo: &Path,
    head: &Sha,
) -> Result<(Option<Sha>, Option<String>), CodeReviewError> {
    let Some(written) = &page.head else {
        return Ok((None, None));
    };
    let lost = Ok((None, Some(written.clone())));
    let Some(last) = Sha::parse(written) else {
        return lost;
    };
    let now = code_diff::commit(runner, repo, head)?;
    match code_diff::commit(runner, repo, &last) {
        Ok(last) => Ok((Some(last).filter(|l| *l != now), None)),
        Err(CodeDiffError::NoCommit { .. }) => lost,
        Err(e) => Err(e.into()),
    }
}

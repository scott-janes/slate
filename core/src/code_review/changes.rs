//! Requesting changes to a build's code: the user's round is over, and its
//! ticket or plan goes back to Doing for the session that built it.
//! [`Space::changes`] says what would be sent, or why nothing can be, and
//! writes nothing; [`Space::request_changes`] writes it. Starting the agent is
//! the app's.

use std::path::{Path, PathBuf};

use jiff::civil::Date;
use serde::Deserialize;

use super::edits::Draft;
use super::{CodeReviewError, ReviewRange, page};
use crate::claim::Made;
use crate::format::Document;
use crate::page_cards::{Column, PageCard, PageEdit};
use crate::pages::{Author, Page, Written};
use crate::spaces::Space;

/// What the user asked for.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Asked {
    /// The commits whose diff was shown.
    pub range: ReviewRange,
    /// What to say about the whole change; may be empty.
    pub note: String,
}

/// What a build needs to go on with the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changes {
    /// The review's own Page, which may not be made yet.
    pub review: String,
    /// The repository of its project.
    pub repo: PathBuf,
}

/// The writes of [`Space::request_changes`].
#[derive(Debug)]
pub struct Requested {
    /// The review's Page; none when it said all of it already.
    pub review: Option<Written>,
    /// The ticket or plan, now in Doing; none when its claim moved it there.
    pub page: Option<Written>,
    /// Where the review's Page is.
    pub at: String,
}

impl Space {
    /// What [`Space::request_changes`] would send for the ticket or plan at
    /// `path`, and refused as it would be. `~/` in `_config.md` is `home`.
    pub fn changes(
        &self,
        path: &str,
        asked: &Asked,
        home: &Path,
        today: Date,
    ) -> Result<Changes, CodeReviewError> {
        let (of, card, draft, _) = self.round(path, asked, today, None)?;
        Ok(Changes {
            repo: self.review_repo(of.path(), card.project.as_deref(), home)?,
            review: draft.at,
        })
    }

    /// Ends the user's round on the ticket or plan at `path`, which must be
    /// waiting for its code review: the note and `head:` on the review's
    /// Page, then the ticket to Doing, each only its own lines. `claim` is the
    /// one made on it for this ([`Space::claim`]), which has moved it already:
    /// all that can refuse this is asked again, of the ticket as it was
    /// before, since other computers' changes may have come with it.
    pub fn request_changes(
        &self,
        path: &str,
        asked: &Asked,
        by: Author,
        today: Date,
        claim: Option<&Made>,
    ) -> Result<Requested, CodeReviewError> {
        let (of, _, draft, text) = self.round(path, asked, today, claim)?;
        let review = self.write_review(&draft, &text, by.clone())?;
        let at = draft.at;
        if claim.is_some_and(|c| c.undone(of.text()).is_some()) {
            let page = None;
            return Ok(Requested { review, page, at });
        }
        let doing = PageEdit {
            column: Some(Column::Doing),
            ..PageEdit::default()
        };
        let page = Some(self.set_read_page(&of, &doing, by, today)?.written);
        Ok(Requested { review, page, at })
    }

    /// The Page at `path`, its card, and its review's Page before and after
    /// the round.
    fn round(
        &self,
        path: &str,
        asked: &Asked,
        today: Date,
        claim: Option<&Made>,
    ) -> Result<(Page, PageCard, Draft, String), CodeReviewError> {
        let of = self.read(path)?;
        let before = claim.and_then(|c| c.undone(of.text()));
        let before = Document::parse(before.as_deref().unwrap_or(of.text()));
        let card = self.waiting_as(path, before.as_str())?;
        if ReviewRange::of(&before).as_ref() != Some(&asked.range) {
            return Err(CodeReviewError::NewCommits { not: "sent" });
        }
        let draft = self.draft_review(&card, &before, today)?;
        let text = page::finish_round(&draft.text, &asked.range.head, &asked.note)?;
        if !page::read(&text).comments.iter().any(|c| c.for_agent) {
            return Err(CodeReviewError::NothingToSend);
        }
        Ok((of, card, draft, text))
    }
}

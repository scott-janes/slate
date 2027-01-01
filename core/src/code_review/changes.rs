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
    /// The ticket or plan, now in Doing.
    pub page: Written,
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
        let (of, card, draft, _) = self.round(path, asked, today)?;
        Ok(Changes {
            repo: self.review_repo(of.path(), card.project.as_deref(), home)?,
            review: draft.at,
        })
    }

    /// Ends the user's round on the ticket or plan at `path`, which must be
    /// waiting for its code review: the note and `head:` on the review's
    /// Page, then the ticket to Doing, each only its own lines.
    pub fn request_changes(
        &self,
        path: &str,
        asked: &Asked,
        by: Author,
        today: Date,
    ) -> Result<Requested, CodeReviewError> {
        let (of, _, draft, text) = self.round(path, asked, today)?;
        let review = self.write_review(&draft, &text, by.clone())?;
        let doing = PageEdit {
            column: Some(Column::Doing),
            ..PageEdit::default()
        };
        let page = self.set_read_page(&of, &doing, by, today)?.written;
        Ok(Requested { review, page })
    }

    /// The Page at `path`, its card, and its review's Page before and after
    /// the round.
    fn round(
        &self,
        path: &str,
        asked: &Asked,
        today: Date,
    ) -> Result<(Page, PageCard, Draft, String), CodeReviewError> {
        let of = self.read(path)?;
        let card = self.waiting(&of)?;
        if ReviewRange::of(of.document()).as_ref() != Some(&asked.range) {
            return Err(CodeReviewError::NewCommits { not: "sent" });
        }
        let draft = self.draft_review(&card, of.document(), today)?;
        let text = page::finish_round(&draft.text, &asked.range.head, &asked.note)?;
        if !page::read(&text).comments.iter().any(|c| c.for_agent) {
            return Err(CodeReviewError::NothingToSend);
        }
        Ok((of, card, draft, text))
    }
}

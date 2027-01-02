//! Approving a code review ([`Space::approve_code_review`]): its ticket or
//! plan goes to Done, as a move on the Board does, and nothing else happens
//! (no git, no merge). Only what the user saw is approved: it is refused
//! when the build has made more commits since, or when a comment holds it up
//! that they weren't shown ([`Seen`]).

use jiff::civil::Date;
use serde::Deserialize;

use super::{CodeReviewError, ReviewRange};
use crate::page_cards::{Column, EditedPage, PageEdit};
use crate::pages::Author;
use crate::spaces::Space;

/// What the user had before them when they approved.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Seen {
    /// The commits whose diff was shown.
    pub range: ReviewRange,
    /// The ids of the blocking comments they approved in spite of.
    pub comments: Vec<String>,
}

impl Space {
    /// Approves the code of the ticket or plan at `path`, which must be
    /// waiting for its code review: `status: done`, with `done:` and
    /// `since:`, those lines only ([`Space::set_page`]).
    pub fn approve_code_review(
        &self,
        path: &str,
        seen: &Seen,
        by: Author,
        today: Date,
    ) -> Result<EditedPage, CodeReviewError> {
        let of = self.read(path)?;
        self.waiting(&of)?;
        if ReviewRange::of(of.document()).as_ref() != Some(&seen.range) {
            return Err(CodeReviewError::NewCommits { not: "approved" });
        }
        let mut shown: Vec<&str> = seen.comments.iter().map(|id| said(id)).collect();
        let page = self.code_review_page(of.path())?;
        for comment in page.comments.iter().filter(|c| c.blocking) {
            match shown.iter().position(|s| *s == said(&comment.id)) {
                Some(at) => shown.swap_remove(at),
                None => return Err(CodeReviewError::NewComment),
            };
        }
        let done = PageEdit {
            column: Some(Column::Done),
            ..PageEdit::default()
        };
        // On the Page as read above: commits noted since then refuse it too.
        Ok(self.set_read_page(&of, &done, by, today)?)
    }
}

/// A comment's id without its line, which other comments move.
fn said(id: &str) -> &str {
    id.split_once(':').map_or(id, |(_, hash)| hash)
}

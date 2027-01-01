//! A code review's own Page in its Space: where it is (the plan folder's
//! `reviews/`, found by what it says it is of, not by its date), made by the
//! first edit when a build didn't, and changed one edit at a time
//! ([`Space::edit_code_review`]), never over what somebody wrote meanwhile.

use jiff::civil::Date;

use super::page::{self, ReviewEdit, ReviewPage};
use super::{CodeReviewError, PAGE_TYPE};
use crate::format::Document;
use crate::page_cards::PageCard;
use crate::pages::{Author, Written};
use crate::plans::slug;
use crate::spaces::Space;

/// A code review's Page after an edit.
#[derive(Debug, Clone)]
pub struct EditedReview {
    pub page: ReviewPage,
    /// None when the edit changed nothing.
    pub written: Option<Written>,
}

/// A review's Page before a change to it.
pub(super) struct Draft {
    /// Where it is, or will be.
    pub at: String,
    pub text: String,
    new: bool,
}

impl Space {
    /// What the code review of the ticket or plan at `path` holds: empty
    /// while it has no Page.
    pub fn code_review_page(&self, path: &str) -> Result<ReviewPage, CodeReviewError> {
        let Some(at) = self.find_review_page(path) else {
            return Ok(ReviewPage::default());
        };
        let page = self.read(&at)?;
        Ok(ReviewPage {
            path: Some(at),
            ..page::read(page.text())
        })
    }

    /// Changes the code review of the ticket or plan at `path`, which must
    /// be waiting for one, touching only the edit's own lines. Without a
    /// Page, one is made, named after `today`.
    pub fn edit_code_review(
        &self,
        path: &str,
        edit: &ReviewEdit,
        by: Author,
        today: Date,
    ) -> Result<EditedReview, CodeReviewError> {
        let of = self.read(path)?;
        let card = self.waiting(&of)?;
        let draft = self.draft_review(&card, of.document(), today)?;
        let text = page::apply(&draft.text, edit)?;
        Ok(EditedReview {
            written: self.write_review(&draft, &text, by)?,
            page: self.code_review_page(of.path())?,
        })
    }

    /// The review's Page of `card`, whose text is `of`, as it is or as it
    /// would be made `today`. Writes nothing.
    pub(super) fn draft_review(
        &self,
        card: &PageCard,
        of: &Document,
        today: Date,
    ) -> Result<Draft, CodeReviewError> {
        Ok(match self.find_review_page(&card.path) {
            Some(at) => Draft {
                text: self.read(&at)?.text().to_string(),
                at,
                new: false,
            },
            None => Draft {
                at: format!("{}/{today}-{}-code.md", self.reviews_of(card), stem(card)),
                text: self.new_review_page(card, of),
                new: true,
            },
        })
    }

    /// Writes `text` over `draft`; nothing when it says the same (a new Page
    /// with nothing to keep: a file that was never viewed, unticked).
    pub(super) fn write_review(
        &self,
        draft: &Draft,
        text: &str,
        by: Author,
    ) -> Result<Option<Written>, CodeReviewError> {
        if text == draft.text {
            return Ok(None);
        }
        Ok(Some(match draft.new {
            true => self.create_page(&draft.at, text, by)?,
            false => self.write_over(&draft.at, &draft.text, text, by)?,
        }))
    }

    /// The code review Page of the ticket or plan at `path`: in its plan's
    /// `reviews/`, the one whose `page:` has its file name (a plan that
    /// moved takes its Pages along, and their `page:` still says the old
    /// folder). A ticket renamed since has the one named after its id, when
    /// the Page that one says it is of is gone. The first by name of several.
    fn find_review_page(&self, path: &str) -> Option<String> {
        let text = self.read(path).ok()?;
        let card = PageCard::read(self.name(), text.path(), text.text())?;
        let folder = self.reviews_of(&card);
        let pages: Vec<(String, String)> = self
            .page_paths(&folder)
            .ok()?
            .into_iter()
            .filter_map(|at| {
                let page = self.read(&at).ok()?;
                let doc = page.document();
                let of = doc.value("page").unwrap_or_default();
                let of = of.trim_start_matches("[[").trim_end_matches("]]");
                (doc.value("type") == Some(PAGE_TYPE)).then(|| (at, file_stem(of).to_string()))
            })
            .collect();
        let named = pages.iter().find(|(_, of)| of == file_stem(&card.path));
        let renamed = || {
            let end = format!("-{}-code.md", stem(&card));
            let beside = card.path.rsplit_once('/').map_or("", |(dir, _)| dir);
            pages.iter().find(|(at, of)| {
                at.ends_with(&end) && !self.path().join(beside).join(format!("{of}.md")).is_file()
            })
        };
        named.or_else(renamed).map(|(at, _)| at.clone())
    }

    /// The folder a code review Page goes in: `reviews/` in the plan's
    /// folder, or beside a plan (or ticket) that has none.
    pub(super) fn reviews_of(&self, card: &PageCard) -> String {
        let plan = self.plan_md_of(&card.path);
        let of = plan
            .filter(|p| card.kind.as_deref() != Some("plan") || *p == card.path)
            .unwrap_or_else(|| card.path.clone());
        let folder = of.rsplit_once('/').map_or("", |(folder, _)| folder);
        let folder = folder.strip_suffix("/tickets").unwrap_or(folder);
        match folder {
            "" => "reviews".to_string(),
            folder => format!("{folder}/reviews"),
        }
    }

    fn new_review_page(&self, card: &PageCard, of: &Document) -> String {
        let folder = self.reviews_of(card);
        let folder = folder.trim_end_matches("reviews").trim_end_matches('/');
        let in_plan = self.path().join(folder).join("plan.md").is_file();
        let mut text = format!("---\ntype: {PAGE_TYPE}\n");
        let mut key = |key: &str, value: Option<&str>| {
            if let Some(value) = value.filter(|v| !v.is_empty()) {
                text.push_str(&format!("{key}: {value}\n"));
            }
        };
        key("project", card.project.as_deref());
        key(
            "plan",
            of.value("plan").or(in_plan.then(|| file_stem(folder))),
        );
        key("page", Some(&card.path));
        key("base", of.value("review_base"));
        text.push_str(&format!(
            "viewed: []\n---\n# Code review: {}\n\n## Comments\n",
            card.title
        ));
        text
    }
}

/// How a code review Page's file names what it is of: `tick-001`, `plan`, or
/// the Page's own name.
fn stem(card: &PageCard) -> String {
    let name = match (card.kind.as_deref(), &card.ticket_id) {
        (Some("ticket"), Some(id)) => slug(id),
        _ => slug(file_stem(&card.path)),
    };
    match name.is_empty() {
        true => "page".to_string(),
        false => name,
    }
}

pub(super) fn file_stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name)
}

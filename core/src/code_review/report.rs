//! Check's report on the code under review (`docs/space-format/code-reviews.md`,
//! "Check's report"): which of the Pages in the plan's `reviews/` it is, and
//! how many findings its frontmatter counts. Its text isn't read.

use serde::Serialize;

use super::edits::file_stem;
use crate::page_cards::PageCard;
use crate::spaces::Space;

/// The plan's fulfilment review ends so: it is no report on code.
const FULFILMENT: &str = "-plan-fulfilment.md";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckReport {
    pub path: String,
    /// None when it doesn't count them.
    pub findings: Option<Findings>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Findings {
    pub hard: usize,
    pub soft: usize,
}

impl Space {
    /// Check's newest report (the last by file name) on the ticket or plan at
    /// `path`.
    pub fn check_report(&self, path: &str) -> Option<CheckReport> {
        let of = self.read(path).ok()?;
        let card = PageCard::read(self.name(), of.path(), of.text())?;
        let mut pages = self.page_paths(&self.reviews_of(&card)).ok()?;
        pages.sort();
        pages.into_iter().rev().find_map(|path| {
            if path.ends_with(FULFILMENT) {
                return None;
            }
            let page = self.read(&path).ok()?;
            let doc = page.document();
            let mine = card.kind.as_deref() == Some("plan")
                || doc.value("ticket").is_some_and(|t| is_of(t, &card));
            if doc.value("type") != Some("review") || !mine {
                return None;
            }
            let count = |key| doc.value(key)?.parse().ok();
            let findings = count("hard")
                .zip(count("soft"))
                .map(|(hard, soft)| Findings { hard, soft });
            Some(CheckReport { path, findings })
        })
    }
}

/// Whether `ticket`, as a report names it (an id, a path or a link), is `card`.
fn is_of(ticket: &str, card: &PageCard) -> bool {
    let name = file_stem(ticket.trim_matches(['[', ']'])).to_ascii_lowercase();
    let id = card.ticket_id.as_deref().unwrap_or(file_stem(&card.path));
    let id = id.to_ascii_lowercase();
    name.strip_prefix(&id)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

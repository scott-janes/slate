//! The claim on a ticket being built: `building: <computer> <claim id>` in
//! its frontmatter (see "Who is building it" in `docs/space-format/cards.md`).
//! It counts only while the ticket is Doing.

use std::fmt;

use crate::format::Document;
use crate::page_cards::Column;

/// The key of the claim in a Page's frontmatter.
pub const KEY: &str = "building";

/// Which computer builds a ticket, and in which run of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// The computer's name, as it calls itself.
    pub computer: String,
    /// One word, new for each run; empty when a hand edit left none.
    pub id: String,
}

impl Claim {
    /// Reads a `building:` value: the last word is the id.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        let (computer, id) = value.rsplit_once(' ').unwrap_or((value, ""));
        let computer = computer.trim();
        (!computer.is_empty()).then(|| Self {
            computer: computer.to_string(),
            id: id.to_string(),
        })
    }

    /// The claim on the Page at `path` with text `doc`, while it is Doing.
    pub fn of(path: &str, doc: &Document) -> Option<Self> {
        let doing = crate::status::read(path, doc).column == Column::Doing;
        doc.value(KEY).filter(|_| doing).and_then(Self::parse)
    }
}

impl fmt::Display for Claim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.computer, self.id)
    }
}

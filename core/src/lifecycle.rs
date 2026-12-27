//! A Page's type and stage as WRITE's header pills set them
//! (`docs/space-format/cards.md`, "Status and stage"): the type pill picks
//! from [`PAGE_TYPES`], the stage pill from the type's lifecycle
//! ([`stages_of`]), and each writes only its own frontmatter line
//! ([`Space::set_type`], [`Space::set_stage`]). Status and priority go
//! through `page_cards` (`set_page`), as the Board's do.

use crate::pages::{Author, Page, PageError, Written};
use crate::spaces::Space;

/// The types the type pill offers, in its order.
pub const PAGE_TYPES: [&str; 4] = ["plan", "spec", "ticket", "note"];

/// A type's lifecycle: the `stage:` words its stage pill offers, in order,
/// the first its default (`draft`). Other types have none.
pub fn stages_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "plan" => &["draft", "grilling", "grilled", "specced"],
        "spec" => &["draft", "ready"],
        _ => &[],
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LifecycleError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error("`{value}` isn't a type the header sets: {}", or_list(&PAGE_TYPES))]
    BadType { value: String },
    #[error("`{stage}` isn't a {kind}'s stage: a {kind}'s are {}", stages_of(kind).join(", "))]
    BadStage { stage: String, kind: String },
    #[error("a {kind} has no stages")]
    NoStages { kind: String },
    #[error("`{page}` says no type: set its type first")]
    NoType { page: String },
}

impl Space {
    /// Sets the Page's `type:` to `kind` (one of [`PAGE_TYPES`]), changing
    /// only that line (a Page without frontmatter gets one).
    pub fn set_type(&self, path: &str, kind: &str, by: Author) -> Result<Written, LifecycleError> {
        if !PAGE_TYPES.contains(&kind) {
            return Err(LifecycleError::BadType {
                value: kind.to_string(),
            });
        }
        let page = self.read(path)?;
        self.set_key(&page, "type", kind, by)
    }

    /// Sets the Page's `stage:` to `stage`, one of its type's lifecycle
    /// ([`stages_of`]), changing only that line.
    pub fn set_stage(
        &self,
        path: &str,
        stage: &str,
        by: Author,
    ) -> Result<Written, LifecycleError> {
        let page = self.read(path)?;
        let kind = crate::status::kind(page.path(), page.document())
            .ok_or_else(|| LifecycleError::NoType {
                page: page.path().to_string(),
            })?
            .to_string();
        let stages = stages_of(&kind);
        if stages.is_empty() {
            return Err(LifecycleError::NoStages { kind });
        }
        if !stages.contains(&stage) {
            return Err(LifecycleError::BadStage {
                stage: stage.to_string(),
                kind,
            });
        }
        self.set_key(&page, "stage", stage, by)
    }

    /// Writes `key: value` over the Page as it was read.
    fn set_key(
        &self,
        page: &Page,
        key: &str,
        value: &str,
        by: Author,
    ) -> Result<Written, LifecycleError> {
        let mut doc = page.document().clone();
        doc.set(key, value);
        Ok(self.write_over(page.path(), page.text(), doc.as_str(), by)?)
    }
}

/// `a, b, c or d`.
fn or_list(words: &[&str]) -> String {
    match words.split_last() {
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

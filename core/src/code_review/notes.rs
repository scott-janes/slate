//! The builder's notes on a code review's Page (`## Notes`,
//! `docs/space-format/code-reviews.md`): why it built the change so and what
//! it wasn't sure of, for the model that writes the tour instead of it. Only
//! it knows, so they are taken as they are. slate never writes them.

use super::tour::section;
use crate::format::Document;

const SECTION: &str = "## Notes";

/// What is under `## Notes`, as written; none when there is nothing.
pub(super) fn read(doc: &Document) -> Option<String> {
    let lines = doc.body_lines();
    let notes = section(doc, &lines, SECTION)?;
    let text: Vec<&str> = lines[notes]
        .iter()
        .skip(1)
        .map(|l| doc.line_text(l.line).trim_end())
        .collect();
    let text = text.join("\n").trim_matches('\n').to_string();
    (!text.is_empty()).then_some(text)
}

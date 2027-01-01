//! Unlinked mentions (see "Unlinked mentions" in
//! `docs/space-format/links.md`): the other Pages naming a Page's title
//! without linking it, found on demand through the search index (a phrase
//! query for the title, then each candidate read and held to the mention
//! rule), and "link it", which turns one mention into a wiki link.

use serde::{Deserialize, Serialize};

use crate::board::heading;
use crate::format::Document;
use crate::pages::{Author, PageError, Written};
use crate::search::SearchIndex;
use crate::spaces::Space;
use crate::wiki::{blank_inline_code, blank_links};

/// How many Pages the title's phrase query asks for first; more, if more match.
const CANDIDATES: usize = 1000;

/// One place another Page names a Page's title without linking it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mention {
    /// The mentioning Page's Space-relative path.
    pub path: String,
    /// Its first `# ` heading, else its file name without `.md`.
    pub title: String,
    /// The 1-based line the mention is on.
    pub line: usize,
    /// That line, trimmed, for context.
    pub text: String,
    /// The byte offset of the mention in the (untrimmed) line.
    pub column: usize,
    /// The title as written there.
    pub found: String,
}

/// A Page's title and the places other Pages name it without linking it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnlinkedMentions {
    /// Its first `# ` heading; none, and nothing can mention it.
    pub title: Option<String>,
    /// By path, then line.
    pub mentions: Vec<Mention>,
}

#[derive(Debug, thiserror::Error)]
pub enum MentionError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error("`{path}` changed: line {line} no longer says \"{found}\" there")]
    Moved {
        path: String,
        line: usize,
        found: String,
    },
    #[error(transparent)]
    Search(#[from] crate::search::SearchError),
}

impl Space {
    /// The unlinked mentions of the Page at `path`, by path then line: its
    /// title (first `# ` heading; none, none found), any case, on word
    /// boundaries, outside links, code and frontmatter, in every other Page.
    pub fn unlinked_mentions(
        &self,
        index: &SearchIndex,
        path: &str,
    ) -> Result<UnlinkedMentions, MentionError> {
        let page = self.read(path)?;
        let Some(title) = heading(&Document::parse(page.text())) else {
            return Ok(UnlinkedMentions {
                title: None,
                mentions: Vec::new(),
            });
        };
        let own = page.path().to_string();
        let query = format!("\"{}\"", title.replace('"', " "));
        let first = index.search(&query, CANDIDATES)?;
        let mut hits = if first.total > first.hits.len() {
            index.search(&query, first.total)?.hits
        } else {
            first.hits
        };
        hits.sort_by(|a, b| a.path.cmp(&b.path));
        let mut found = Vec::new();
        for hit in hits.into_iter().filter(|h| h.path != own) {
            let Ok(other) = self.read(&hit.path) else {
                continue;
            };
            for (line, column, raw) in mentions_in(other.text(), &title) {
                found.push(Mention {
                    path: hit.path.clone(),
                    title: hit.title.clone(),
                    line,
                    text: raw.trim().to_string(),
                    found: raw[column..column + matched_len(&raw[column..], &title)].to_string(),
                    column,
                });
            }
        }
        Ok(UnlinkedMentions {
            title: Some(title),
            mentions: found,
        })
    }

    /// "link it": rewrites that one mention to `[[<target>|<text as
    /// written>]]` (`target` without `.md`), refusing if the line no longer
    /// says it there.
    pub fn link_mention(
        &self,
        mention: &Mention,
        target: &str,
        by: Author,
    ) -> Result<Written, MentionError> {
        let text = self.read(&mention.path)?.text().to_string();
        let moved = || MentionError::Moved {
            path: mention.path.clone(),
            line: mention.line,
            found: mention.found.clone(),
        };
        // The line, then the mention inside it (never running into the next line).
        let index = mention.line.checked_sub(1).ok_or_else(moved)?;
        let mut start = 0;
        let mut lines = text.split_inclusive('\n');
        for skipped in lines.by_ref().take(index) {
            start += skipped.len();
        }
        let line = lines.next().ok_or_else(moved)?;
        let end_in_line = mention
            .column
            .checked_add(mention.found.len())
            .ok_or_else(moved)?;
        if line
            .trim_end_matches(['\n', '\r'])
            .get(mention.column..end_in_line)
            != Some(mention.found.as_str())
        {
            return Err(moved());
        }
        let (at, end) = (start + mention.column, start + end_in_line);
        let link = format!(
            "[[{}|{}]]",
            target.strip_suffix(".md").unwrap_or(target),
            mention.found
        );
        let new = format!("{}{link}{}", &text[..at], &text[end..]);
        Ok(self.write_over(&mention.path, &text, &new, by)?)
    }
}

/// The mentions of `title` in `text`: (1-based line, byte column, the line).
fn mentions_in(text: &str, title: &str) -> Vec<(usize, usize, String)> {
    let doc = Document::parse(text);
    let mut found = Vec::new();
    for line in doc.body_lines().into_iter().filter(|l| !l.in_code) {
        let raw = doc.line_text(line.line);
        let open = blank_links(&blank_inline_code(raw));
        let mut from = 0;
        while let Some((at, len)) = next_match(&open, title, from) {
            found.push((line.number, at, raw.to_string()));
            from = at + len;
        }
    }
    found
}

/// The next match of `title` in `line` at or after byte `from`, any case,
/// on word boundaries: (byte offset, byte length).
fn next_match(line: &str, title: &str, from: usize) -> Option<(usize, usize)> {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    line.char_indices()
        .filter(|(i, _)| *i >= from)
        .find_map(|(i, _)| {
            let len = matched_len(&line[i..], title);
            let before = line[..i].chars().next_back();
            let after = line[i + len..].chars().next();
            (len > 0 && !word(before) && !word(after)).then_some((i, len))
        })
}

/// How many bytes of `text`'s start are `title`, any case (0: it isn't).
fn matched_len(text: &str, title: &str) -> usize {
    let mut chars = text.char_indices();
    for t in title.chars() {
        match chars.next() {
            Some((_, c)) if c.to_lowercase().eq(t.to_lowercase()) => {}
            _ => return 0,
        }
    }
    chars.next().map_or(text.len(), |(i, _)| i)
}

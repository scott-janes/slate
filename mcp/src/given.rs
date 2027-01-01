//! What this session's agent knows of each Page: the text `read` gave it,
//! or that it wrote. `write` replaces an existing Page only if it still
//! reads that, so a change by the user, another agent or a sync is never
//! written over unseen. In memory only: a new session reads again.

use std::collections::HashMap;

use slate_core::diff;
use slate_core::pages::{Author, Page, PageError, PagePath, Written};
use slate_core::spaces::Space;

/// The most lines of a change a refusal shows.
const SHOWN: usize = 60;

const INSTEAD: &str = "or use `edit` to change only part of it";

/// Each Page's text as last given out or written, by Space and path.
#[derive(Debug, Default)]
pub struct Given(HashMap<(String, String), String>);

impl Given {
    /// The agent was given the whole of `page`.
    pub fn read(&mut self, space: &Space, page: &Page) {
        self.know(space.name(), page.path(), page.text());
    }

    /// The agent wrote a Page. It then knows the text only if it knew the
    /// one before: an `edit` of a Page changed meanwhile leaves that change
    /// unseen.
    pub fn wrote(&mut self, written: &Written) {
        let knew = written
            .before()
            .is_none_or(|before| self.knows(written.space(), before));
        if knew {
            self.know(written.space(), written.path(), written.text());
        }
    }

    fn know(&mut self, space: &str, path: &str, text: &str) {
        self.0
            .insert((space.to_string(), path.to_string()), text.to_string());
    }

    /// Whether replacing `text` loses nothing the agent hasn't seen: some
    /// Page it knows in `space` reads it (whichever path it had then, so a
    /// renamed Page is still known), or there is nothing in it.
    fn knows(&self, space: &str, text: &str) -> bool {
        text.trim().is_empty()
            || self
                .0
                .iter()
                .any(|((s, _), known)| s == space && same(known, text))
    }

    /// Writes `text` as the whole Page at `path`, or refuses, saying what
    /// to do: an existing Page the agent hasn't read, or that changed or
    /// went since.
    pub fn write(
        &mut self,
        space: &Space,
        path: &PagePath,
        text: &str,
        by: Author,
    ) -> Result<Written, String> {
        let base = match space.read(path.as_str()) {
            Ok(page) if self.knows(space.name(), page.text()) => page.text().to_string(),
            Ok(page) => return Err(self.refusal(space, path, page.text())),
            Err(PageError::NotFound { .. }) => {
                self.gone(space, path)?;
                String::new()
            }
            Err(e) => return Err(e.to_string()),
        };
        space
            .write_over(path.as_str(), &base, text, by)
            .map_err(|e| match e {
                // Changed between the look above and the write.
                PageError::ChangedOnDisk { disk, .. } => self.refusal(space, path, &disk),
                e => e.to_string(),
            })
    }

    fn refusal(&self, space: &Space, path: &PagePath, disk: &str) -> String {
        let page = format!("`{}` in Space `{}`", path.as_str(), space.name());
        let key = (space.name().to_string(), path.as_str().to_string());
        match self.0.get(&key) {
            Some(known) => format!(
                "{page} changed since you last read it, so nothing was written. What changed:\n\
                 {}\n\
                 `read` it again, make your change to that text and write it, {INSTEAD}.",
                changes(known, disk)
            ),
            None => format!(
                "{page} already exists and you haven't read it in this session, so nothing was \
                 written. `read` it first, then write it, {INSTEAD}."
            ),
        }
    }

    /// Refuses a Page the agent knows that is gone: once, so that asked
    /// again it is made anew, but always while its UID is on another Page.
    fn gone(&mut self, space: &Space, path: &PagePath) -> Result<(), String> {
        let key = (space.name().to_string(), path.as_str().to_string());
        let Some(known) = self.0.get(&key) else {
            return Ok(());
        };
        let gone = format!(
            "`{}` in Space `{}` was moved or deleted since you last read it, so nothing was written.",
            path.as_str(),
            space.name()
        );
        let uid = slate_core::format::Document::parse(known.as_str())
            .value("uid")
            .map(str::to_string);
        if let Some(moved) = uid.and_then(|uid| space.read(&uid).ok()) {
            return Err(format!(
                "{gone} It is now `{}`: `read` and write that.",
                moved.path()
            ));
        }
        self.0.remove(&key);
        Err(format!("{gone} To make it again, write it once more."))
    }
}

/// The same text, but for its line endings (git or an editor may change
/// them all).
fn same(a: &str, b: &str) -> bool {
    a == b || a.replace("\r\n", "\n") == b.replace("\r\n", "\n")
}

/// What turned `old` into `new`, as `- ` and `+ ` lines under `line <n>:`
/// (in `new`), cut at [`SHOWN`] lines.
fn changes(old: &str, new: &str) -> String {
    let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
    let mut lines = Vec::new();
    for hunk in diff::diff(&old, &new) {
        lines.push(format!("line {}:", hunk.new_start + 1));
        let marked = |mark: &str, l: &String| format!("{mark} {}", l.trim_end_matches('\n'));
        lines.extend(hunk.old.iter().map(|l| marked("-", l)));
        lines.extend(hunk.new.iter().map(|l| marked("+", l)));
    }
    let more = lines.len().saturating_sub(SHOWN);
    lines.truncate(SHOWN);
    if more > 0 {
        lines.push(format!("… and {more} more lines"));
    }
    lines.join("\n")
}

//! Quick capture (see "Quick capture" in `docs/space-format/tasks.md`): one line
//! of text into the default Space, as a todo on `todo.md` or a
//! `needs-triage` note in the Inbox. Never writes over a Page.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::board::one_line_title;
use crate::cards::{CardError, TODO_PAGE};
use crate::pages::{Author, PageError, Written};
use crate::plans::slug;
use crate::spaces::{Space, Spaces};

/// The longest a note's file name (without `.md` or `-2`) gets.
const NAME_LIMIT: usize = 48;

/// What quick capture saves: the kind and its one line of text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "text", rename_all = "lowercase")]
pub enum Capture {
    Todo(String),
    Note(String),
}

impl Spaces {
    /// Where `capture` would save: the default Space and the Page.
    pub fn capture_target(&self, capture: &Capture) -> Result<(String, String), CardError> {
        let space = self.default_space();
        Ok((space.name().to_string(), space.capture_path(capture)?))
    }

    /// Saves `capture` into the default Space.
    pub fn capture(
        &self,
        capture: &Capture,
        by: Author,
        today: Date,
    ) -> Result<Written, CardError> {
        self.default_space().capture(capture, by, today)
    }
}

impl Space {
    /// The Page `capture` would be saved to: `todo.md`, or the Inbox note's
    /// first free name.
    pub fn capture_path(&self, capture: &Capture) -> Result<String, CardError> {
        match capture {
            Capture::Todo(text) => {
                one_line_title(text)?;
                Ok(TODO_PAGE.to_string())
            }
            Capture::Note(text) => {
                let name = note_name(one_line_title(text)?);
                let inbox = self.inbox();
                let free = (1..)
                    .map(|n| match n {
                        1 => format!("{inbox}/{name}.md"),
                        n => format!("{inbox}/{name}-{n}.md"),
                    })
                    .find(|p| !self.path().join(p).exists())
                    .expect("a free name");
                Ok(free)
            }
        }
    }

    /// Saves `capture`: a todo appended to `todo.md`, or a new note Page.
    pub fn capture(
        &self,
        capture: &Capture,
        by: Author,
        today: Date,
    ) -> Result<Written, CardError> {
        match capture {
            Capture::Todo(text) => self.add_todo(text, by),
            Capture::Note(text) => {
                let title = one_line_title(text)?;
                let text = format!(
                    "---\ntype: note\nstage: needs-triage\ncategory: note\ncreated: {today}\n---\n# {title}\n"
                );
                // A Page made meanwhile under the name is taken next time round.
                loop {
                    let path = self.capture_path(capture)?;
                    match self.create_page(&path, &text, by.clone()) {
                        Err(PageError::PageExists { .. }) => continue,
                        written => return Ok(written?),
                    }
                }
            }
        }
    }
}

/// The note's file name: `text` as a slug, cut at a `-` to `NAME_LIMIT`.
fn note_name(text: &str) -> String {
    let mut name = slug(text);
    if name.len() > NAME_LIMIT {
        let cut = if name.as_bytes()[NAME_LIMIT] == b'-' {
            NAME_LIMIT
        } else {
            name[..NAME_LIMIT].rfind('-').unwrap_or(NAME_LIMIT)
        };
        name.truncate(cut);
    }
    if name.is_empty() {
        "note".to_string()
    } else {
        name
    }
}

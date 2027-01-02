//! One status field (`docs/space-format/cards.md`, "Status and stage"): a Page
//! card's column is its `status:` in the column words, its lifecycle is
//! `stage:`. Older Pages carry `state:`; the one table that reads it
//! ([`from_state`]) is used both to read them for one release and by
//! `slate migrate-status` ([`migrate`], [`Space::migrate_status`]), which
//! rewrites only those lines.

use crate::format::Document;
use crate::history::{By, Commit, HistoryError};
use crate::page_cards::Column;
use crate::pages::{Author, PageError};
use crate::spaces::Space;

/// The commit subject `slate migrate-status` commits with.
pub const MIGRATE_SUBJECT: &str = "slate: migrate status";

/// A Page's type for the Board: its `type:` (a template's `page_type:`),
/// `plan` for a `plan.md` without one.
pub(crate) fn kind<'a>(path: &str, doc: &'a Document) -> Option<&'a str> {
    match doc.value("type") {
        Some("template") => doc.value("page_type"),
        Some(kind) => Some(kind),
        None if is_plan_md(path) => Some("plan"),
        None => None,
    }
}

fn is_plan_md(path: &str) -> bool {
    path == "plan.md" || path.ends_with("/plan.md")
}

/// Whether a Page of type `kind` is a Page card by its type alone.
fn card_type(kind: Option<&str>) -> bool {
    matches!(kind, Some("plan" | "spec" | "ticket" | "grill-round"))
}

/// What a card moving from `from` (None: no column yet) to `to` changes
/// besides `status:` (see "Moving a card" in `docs/space-format/cards.md`):
/// `since: <today>` when the column changes, in place or as the last key;
/// out of Blocked, `blocked_reason:` goes, and into or out of Doing any
/// `building:` (`crate::claim` puts the new one there). Every status change slate writes
/// goes through this.
pub(crate) fn entered(
    doc: &mut Document,
    from: Option<Column>,
    to: Column,
    today: jiff::civil::Date,
) {
    if from != Some(to) {
        doc.set("since", &today.to_string());
        doc.remove(crate::claim::KEY);
    }
    if to != Column::Blocked {
        doc.remove("blocked_reason");
    }
    if to != Column::Doing {
        doc.remove(crate::claim::KEY);
    }
}

/// The column a `status:` word reads as: a column word, a grill round's
/// `answered` (Done), or an older word through the `state:` table.
pub fn column_of_status(word: &str) -> Option<Column> {
    match word {
        "answered" => Some(Column::Done),
        _ => word.parse().ok().or_else(|| old_column(word)),
    }
}

/// The column an older word means (the `state:` table's `status`), when it
/// is one the table knows.
fn old_column(word: &str) -> Option<Column> {
    Some(match word {
        "draft" | "review" => Column::AwaitingYou,
        "grilled" | "specced" | "ready" | "todo" => Column::Todo,
        "grilling" | "doing" | "in-progress" | "active" => Column::Doing,
        "blocked" | "paused" => Column::Blocked,
        "done" | "moved" => Column::Done,
        _ => return None,
    })
}

/// The old `state:` table ("Old `state:`" in the format doc): the `status:`
/// and `stage:` an old `state:` word on a Page of type `kind` stands for.
/// `card` says whether the Page is a Page card; one that isn't only moves
/// its word to `stage:`.
pub fn from_state(kind: Option<&str>, card: bool, state: &str) -> (Option<Column>, Option<String>) {
    if !card {
        return (None, Some(state.to_string()));
    }
    let stage = match (kind, state) {
        (Some("plan"), "ready") => Some("specced"),
        (_, "draft" | "grilling" | "grilled" | "specced" | "ready" | "moved") => Some(state),
        (_, word) if old_column(word).is_none() => Some(word),
        _ => None,
    };
    (
        Some(old_column(state).unwrap_or(Column::Todo)),
        stage.map(str::to_string),
    )
}

/// A Page's column (when it is a Page card) and stage, read from its
/// frontmatter: `status:` and `stage:`, else what its `state:` stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageStatus {
    /// Its column, from `status:` (or `state:`); To do without either.
    pub column: Column,
    /// Whether `status:` or `state:` named the column (none: To do by default).
    pub named: bool,
    pub stage: Option<String>,
}

/// An older word in `status:`: one the `state:` table knows that isn't a
/// column word (nor a grill round's `answered`).
fn old_status(doc: &Document) -> Option<&str> {
    doc.value("status").filter(|word| {
        *word != "answered"
            && !Column::ALL.iter().any(|c| c.as_str() == *word)
            && old_column(word).is_some()
    })
}

/// Reads the Page at `path` whose text is `doc` (not a grill round's boxes:
/// see `grill::round_of`).
pub fn read(path: &str, doc: &Document) -> PageStatus {
    let kind = kind(path, doc);
    let status = doc.value("status");
    let card = card_type(kind) || status.is_some();
    // The old word: `state:`, else an older word in `status:`.
    let (old_column, old_stage) = match doc.value("state").or_else(|| old_status(doc)) {
        Some(word) => from_state(kind, card, word),
        None => (None, None),
    };
    let column = status.and_then(column_of_status).or(old_column);
    PageStatus {
        column: column.unwrap_or(Column::Todo),
        named: column.is_some(),
        stage: doc.value("stage").map(str::to_string).or(old_stage),
    }
}

/// The word to show for a Page (its stage, else its `status:` word): the
/// plan sidebar, pipeline and stack. None when it has neither.
pub fn label(path: &str, doc: &Document) -> Option<String> {
    let read = read(path, doc);
    read.stage.or_else(|| {
        if let Some(status) = doc.value("status")
            && column_of_status(status).is_none()
        {
            return Some(status.to_string());
        }
        read.named.then(|| read.column.as_str().to_string())
    })
}

/// The Page at `path` with text `doc` rewritten by the `state:` table
/// ("Migrating `state:`" in the format doc), or `None` when nothing
/// changes. Only its `state:` and `status:` lines change (a `stage:` line
/// is added beside one of them).
pub fn migrate(path: &str, doc: &Document) -> Option<Document> {
    let kind = kind(path, doc);
    let card = card_type(kind) || doc.get("status").is_some();
    let mut new = doc.clone();
    let mut has_stage = doc.get("stage").is_some();
    if doc.get("state").is_some() {
        let (column, stage) = match doc.value("state") {
            Some(state) => from_state(kind, card, state),
            None => (None, None),
        };
        let mut lines: Vec<(&str, &str)> = Vec::new();
        if let Some(column) = column.filter(|_| doc.get("status").is_none()) {
            lines.push(("status", column.as_str()));
        }
        if let Some(stage) = stage.as_deref().filter(|_| !has_stage) {
            lines.push(("stage", stage));
            has_stage = true;
        }
        new.replace_key("state", &lines);
    }
    if let Some(word) = old_status(doc) {
        let (column, stage) = from_state(kind, true, word);
        let column = column.unwrap_or(Column::Todo);
        let mut lines = vec![("status", column.as_str())];
        if let Some(stage) = stage.as_deref().filter(|_| !has_stage) {
            lines.push(("stage", stage));
        }
        new.replace_key("status", &lines);
    }
    (new != *doc).then_some(new)
}

/// What `slate migrate-status` did: the Pages it rewrote (or would have,
/// on a dry run), and its commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migrated {
    pub pages: Vec<String>,
    /// `slate: migrate status`, when the Space is in git and Pages changed.
    pub commit: Option<Commit>,
}

#[derive(Debug, thiserror::Error)]
pub enum MigrateError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error(transparent)]
    History(#[from] HistoryError),
}

impl Space {
    /// Rewrites every Page's `state:` (and older `status:` words) in place
    /// by the `state:` table, then commits them as `slate: migrate status`
    /// when the Space is in git. With `dry_run`, only lists them. Pages
    /// that aren't UTF-8 text are skipped. In git, a Page to rewrite with
    /// uncommitted edits refuses the whole run before anything is written;
    /// a run that fails partway commits the Pages it already rewrote.
    pub fn migrate_status(&self, dry_run: bool) -> Result<Migrated, MigrateError> {
        let mut todo = Vec::new();
        for path in self.pages()? {
            let Ok(text) = std::fs::read_to_string(self.path().join(&path)) else {
                continue;
            };
            if let Some(new) = migrate(&path, &Document::parse(text.as_str())) {
                todo.push((path, text, new));
            }
        }
        let pages: Vec<String> = todo.iter().map(|(p, _, _)| p.clone()).collect();
        if dry_run {
            return Ok(Migrated {
                pages,
                commit: None,
            });
        }
        self.refuse_uncommitted(&pages)?;
        let mut written = Vec::new();
        for (path, text, new) in &todo {
            if let Err(e) = self.write_over(path, text, new.as_str(), Author::User) {
                self.commit_migrated(&written)?;
                return Err(e.into());
            }
            written.push(path.clone());
        }
        let commit = self.commit_migrated(&written)?;
        Ok(Migrated { pages, commit })
    }

    /// Commits the Pages a migration rewrote as `slate: migrate status`,
    /// when the Space is in git and any were.
    fn commit_migrated(&self, pages: &[String]) -> Result<Option<Commit>, HistoryError> {
        if pages.is_empty() || !self.is_repo() {
            return Ok(None);
        }
        self.commit_as(pages, By::You, MIGRATE_SUBJECT)
    }
}

//! The claim on a ticket being built: `building: <computer> <claim id>` in
//! its frontmatter (see "Who is building it" in `docs/space-format/cards.md`),
//! so that of two computers sharing a Space only one builds it.
//!
//! [`Space::claim`] puts it on the remote first, in a commit on the remote's
//! newest: git takes one of two such pushes, which decides who has the
//! ticket. No file here changes before that, so losing leaves nothing
//! behind. [`Space::unclaim`] takes it back when the run didn't start. A
//! claim counts only while the ticket is Doing, and slate drops the line
//! with every move out of it (`status::entered`).

use std::fmt;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use jiff::civil::Date;

use crate::format::Document;
use crate::history::{HistoryError, OnTop, Put};
use crate::in_progress::{Guard, GuardTicket, guards};
use crate::links::{RandomUids, UidSource};
use crate::page_cards::{Column, PageCard};
use crate::pages::{Author, Written};
use crate::settings::History;
use crate::spaces::Space;

/// The key of the claim in a Page's frontmatter.
pub const KEY: &str = "building";
/// How long claiming may hold a run up before it starts without.
pub const CLAIM_WITHIN: Duration = Duration::from_secs(15);
/// How often a push the remote refuses is made again.
const TRIES: usize = 3;
/// The longest a computer's name is on a ticket, in characters.
const NAME_LENGTH: usize = 40;
/// The keys a claim changes, or a move of the ticket does.
const KEYS: [&str; 6] = ["status", "state", "done", "since", "blocked_reason", KEY];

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

/// What this computer is called on a ticket: `chosen` (`[agents] computer`),
/// else the system's name for it, as one plain line whatever it was.
pub fn computer_name(chosen: &str) -> String {
    static SYSTEM: OnceLock<String> = OnceLock::new();
    let chosen = plain_name(chosen);
    if !chosen.is_empty() {
        return chosen;
    }
    let system = || {
        let name = crate::platform::computer_name().unwrap_or_default();
        Some(plain_name(&name)).filter(|n| !n.is_empty())
    };
    SYSTEM
        .get_or_init(|| system().unwrap_or_else(|| "a computer".to_string()))
        .clone()
}

/// `name` with only what a frontmatter value holds as it is: letters,
/// digits, `-`, `_`, `.` and single spaces, starting with a letter or digit.
fn plain_name(name: &str) -> String {
    let plain: String = name
        .chars()
        .filter(|c| !matches!(c, '\'' | '’'))
        .map(|c| match c {
            c if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') => c,
            _ => ' ',
        })
        .collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    let line = words.join(" ");
    let line = line.trim_start_matches(|c: char| !c.is_alphanumeric());
    let short: String = line.chars().take(NAME_LENGTH).collect();
    short.trim_end().to_string()
}

/// What a claim goes past.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Past {
    /// Nothing: no other ticket of the plan may be in progress.
    Nothing,
    /// Other tickets it doesn't wait for (Build in a worktree).
    Others,
    /// Anything, another computer's claim too (Build anyway).
    Anything,
}

/// What became of claiming a ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claimed {
    /// It is this computer's.
    Made(Box<Made>),
    /// Nobody could be asked: the run may start, saying this.
    Unchecked(String),
    /// Nothing to share it with: slate doesn't sync the Space, or the Page
    /// is kept on this computer.
    NotShared,
}

/// A claim made, with what [`Space::unclaim`] needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The Page claimed.
    pub path: String,
    pub claim: Claim,
    /// The Space's commit that holds it.
    pub commit: String,
    before: String,
    after: String,
    /// The Page here, when it has taken the claim in.
    pub written: Option<Written>,
}

/// The ticket is another's, in words.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("{0}")]
pub struct Refused(pub String);

const UNCHECKED: &str = "Couldn't check your other computers";

/// Why a claim wasn't made: the ticket is taken, or it can't be known.
enum Not {
    Free(Refused),
    Known(HistoryError),
    /// In words, after "Couldn't check your other computers".
    Sure(String),
}

impl From<HistoryError> for Not {
    fn from(e: HistoryError) -> Self {
        Not::Known(e)
    }
}

impl Space {
    /// Claims the Page at `path` (a ticket, or a plan with none) for a Build
    /// on this computer, in at most `limit`. Refused when it is another's by
    /// now, or `past` doesn't go past what is in progress in its plan.
    /// Only in a Space slate syncs by itself.
    pub fn claim(
        &self,
        path: &str,
        past: Past,
        history: &History,
        today: Date,
        limit: Duration,
    ) -> Result<Claimed, Refused> {
        if self.private_repo(path).is_some() || !self.auto_syncs(history) {
            return Ok(Claimed::NotShared);
        }
        let claim = Claim {
            computer: self.computer().to_string(),
            id: RandomUids.next_uid(),
        };
        match self.make_claim(path, past, claim, today, Instant::now() + limit) {
            Ok(made) => Ok(Claimed::Made(Box::new(made))),
            Err(Not::Free(refused)) => Err(refused),
            Err(Not::Known(e)) if e.is_unreachable() => {
                Ok(Claimed::Unchecked(format!("{UNCHECKED}.")))
            }
            Err(Not::Known(e)) => Ok(Claimed::Unchecked(format!("{UNCHECKED}: {e}"))),
            Err(Not::Sure(why)) => Ok(Claimed::Unchecked(format!("{UNCHECKED}: {why}"))),
        }
    }

    fn make_claim(
        &self,
        path: &str,
        past: Past,
        claim: Claim,
        today: Date,
        by: Instant,
    ) -> Result<Made, Not> {
        let top = OnTop::begin(self, by)?;
        let edit = |text: &str| claimed(path, text, &claim, today);
        for _ in 0..TRIES {
            top.fetch()?;
            // Before anything else: the copy here may be unable to follow.
            self.is_free(&top, path, past)?;
            match top.level() {
                Err(e) if e.is_behind() => continue,
                done => done?,
            }
            let Some(before) = top.page(path)? else {
                return Err(Not::Sure(format!("{path} isn't on the server yet")));
            };
            if before.contains('\u{fffd}') {
                return Err(Not::Sure(format!("{path} isn't plain text")));
            }
            if top.is_staged(path)? {
                return Err(Not::Sure(format!(
                    "you have staged a change to {path}: commit it first"
                )));
            }
            let after = edit(&before);
            let name = self.named(path, &before);
            let subject = format!("slate: {name} is being built on {}", claim.computer);
            match top.put(path, &after, &subject)? {
                Put::Behind => continue,
                Put::Taken(commit) => {
                    // It is ours whatever happens now: what can't be taken
                    // in here comes with the next sync.
                    let written = top.take(path, &after, edit).ok();
                    return Ok(Made {
                        path: path.to_string(),
                        claim,
                        commit,
                        before,
                        after,
                        written,
                    });
                }
            }
        }
        Err(Not::Free(Refused(
            "Your other computers are changing this Space right now: try again".to_string(),
        )))
    }

    /// Whether the Page at `path` is free on the remote, as `past` allows.
    fn is_free(&self, top: &OnTop, path: &str, past: Past) -> Result<(), Not> {
        let Some(text) = top.page(path)? else {
            return Ok(());
        };
        let Some(card) =
            PageCard::read(self.name(), path, &text).filter(|_| past != Past::Anything)
        else {
            return Ok(());
        };
        let refuse = |why: String| Err(Not::Free(Refused(why)));
        let name = self.named(path, &text);
        let here = self
            .read(path)
            .ok()
            .and_then(|p| PageCard::read(self.name(), path, p.text()));
        if card.done() && !here.is_some_and(|c| c.done()) {
            return refuse(format!("{name} is Done already, on another computer"));
        }
        if let Some(Guard::InProgress { on: Some(on), .. }) = self.elsewhere(&card) {
            return refuse(format!("{name} is already being built on {on}"));
        }
        let plan = self.plan_of(path).filter(|plan| plan != path);
        let Some(folder) = plan.as_deref().and_then(|p| p.strip_suffix("plan.md")) else {
            return Ok(());
        };
        let cards: Vec<PageCard> = top
            .pages_in(folder)?
            .iter()
            .filter_map(|(path, text)| PageCard::read(self.name(), path, text))
            .filter(|c| c.kind.as_deref() == Some("ticket"))
            .collect();
        let tickets: Vec<GuardTicket> = cards
            .iter()
            .map(|c| GuardTicket {
                path: &c.path,
                id: c.ticket_id.as_deref().unwrap_or(&c.title),
                column: c.column,
                blocked_by: &c.blocked_by,
                activity: None,
                on: c.building.as_deref().filter(|on| *on != self.computer()),
            })
            .collect();
        match guards(&tickets).remove(path) {
            None => Ok(()),
            Some(Guard::Busy { .. }) if past == Past::Others => Ok(()),
            Some(guard) => refuse(guard.refusal()),
        }
    }

    /// A ticket's id, else its title.
    fn named(&self, path: &str, text: &str) -> String {
        PageCard::read(self.name(), path, text)
            .map(|c| c.ticket_id.unwrap_or(c.title))
            .unwrap_or_else(|| path.to_string())
    }

    /// Takes `made` back: its run didn't start. The ticket gets its old
    /// status again, on the remote first, unless it has moved on since. With
    /// no answer from the remote it changes here, and the next sync tells the
    /// others. The Page here, when it changed.
    pub fn unclaim(&self, made: &Made, limit: Duration) -> Result<Option<Written>, HistoryError> {
        match self.take_back(made, Instant::now() + limit) {
            Ok(written) => Ok(written),
            Err(_) => {
                let page = self.read(&made.path)?;
                let old = made.undone(page.text());
                let Some(old) = old else { return Ok(None) };
                let by = Author::Slate;
                Ok(Some(self.write_over(&made.path, page.text(), &old, by)?))
            }
        }
    }

    fn take_back(&self, made: &Made, by: Instant) -> Result<Option<Written>, HistoryError> {
        let top = OnTop::begin(self, by)?;
        for _ in 0..TRIES {
            top.fetch()?;
            match top.level() {
                Err(e) if e.is_behind() => continue,
                done => done?,
            }
            let there = top.page(&made.path)?.unwrap_or_default();
            let Some(old) = made.undone(&there) else {
                return Ok(None);
            };
            let name = self.named(&made.path, &there);
            let subject = format!("slate: {name} wasn't started on {}", made.claim.computer);
            if let Put::Taken(_) = top.put(&made.path, &old, &subject)? {
                let undo = |text: &str| made.undone(text).unwrap_or_else(|| text.to_string());
                return top.take(&made.path, &old, undo).map(Some);
            }
        }
        Err(HistoryError::TimedOut {
            command: "push".to_string(),
            seconds: 0,
        })
    }
}

impl Made {
    /// `text` as it was before the claim; None when the claim isn't on it.
    fn undone(&self, text: &str) -> Option<String> {
        if text == self.after {
            return Some(self.before.clone());
        }
        let mut doc = Document::parse(text);
        if Claim::of(&self.path, &doc)? != self.claim {
            return None;
        }
        copy_keys(&Document::parse(self.before.as_str()), &mut doc);
        Some(doc.into_string())
    }
}

/// `text`, the Page at `path`, moved to Doing and claimed.
fn claimed(path: &str, text: &str, claim: &Claim, today: Date) -> String {
    let doc = Document::parse(text);
    let from = PageCard::read("", path, text).map(|c| c.column);
    let mut new = crate::status::migrate(path, &doc).unwrap_or(doc);
    new.set("status", Column::Doing.as_str());
    new.remove("done");
    crate::status::entered(&mut new, from, Column::Doing, today);
    new.set(KEY, &claim.to_string());
    new.into_string()
}

/// Gives `to` the [`KEYS`] as `from` has them.
fn copy_keys(from: &Document, to: &mut Document) {
    for key in KEYS {
        match from.get(key).map(str::trim) {
            Some(value) => to.set(key, value),
            None => to.remove(key),
        }
    }
}

/// `[base, ours, theirs]` of the Page at `path`, which two computers
/// changed, with the same [`KEYS`] in each, when one of them claimed it. The
/// one that moved it wins over the one that only claimed it, and of two
/// claims `theirs`, the server's. None when no claim is in it.
pub(crate) fn settled(path: &str, base: &str, ours: &str, theirs: &str) -> Option<[String; 3]> {
    let docs = [base, ours, theirs].map(Document::parse);
    let [column, our_column, their_column] =
        [&docs[0], &docs[1], &docs[2]].map(|doc| crate::status::read(path, doc).column);
    let [_, our_claim, their_claim] =
        [&docs[0], &docs[1], &docs[2]].map(|doc| Claim::of(path, doc));
    if docs.iter().all(|doc| doc.value(KEY).is_none()) {
        return None;
    }
    let ours_wins = if our_column == their_column {
        our_claim.is_some() && their_claim.is_none()
    } else if their_column == column || our_column == column {
        their_column == column
    } else if our_claim.is_some() == their_claim.is_some() {
        // Moved to two places: that isn't slate's to choose.
        return None;
    } else {
        their_claim.is_some()
    };
    let side = docs[if ours_wins { 1 } else { 2 }].clone();
    Some(docs.map(|mut doc| {
        copy_keys(&side, &mut doc);
        doc.into_string()
    }))
}

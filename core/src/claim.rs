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
use crate::watcher::from_outside;

/// The key of the claim in a Page's frontmatter.
pub const KEY: &str = "building";
/// How long claiming may hold a run up before it starts without.
pub const CLAIM_WITHIN: Duration = Duration::from_secs(15);
/// How often a push the remote refuses is made again.
const TRIES: usize = 3;
/// The longest a computer's name is on a ticket, in characters.
const NAME_LENGTH: usize = 40;
/// How long another push gets to end before a claim's is made again.
const PUSH_PAUSE: Duration = Duration::from_millis(300);
/// The ids of the last claims made here, a line each, beside the repository's
/// own files.
const MADE_HERE: &str = "slate-claims";
const MADE_KEPT: usize = 200;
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
    /// The plan's other tickets, waited for or not (changes asked of a built
    /// ticket, in its own worktree).
    Plan,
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
        let by = Instant::now() + limit;
        let made = from_outside(|| self.make_claim(path, past, claim, today, by));
        match made {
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
        let mut tip = None;
        for _ in 0..TRIES {
            top.fetch()?;
            if tip.replace(top.tip()).is_some_and(|last| last == top.tip()) {
                // Refused with nothing new there: another push is under way.
                std::thread::sleep(PUSH_PAUSE.min(by.saturating_duration_since(Instant::now())));
                top.fetch()?;
            }
            // Before anything else: the copy here may be unable to follow.
            self.is_free(&top, path, past)?;
            let seen = top.tip();
            if let Put::Behind = top.level()? {
                continue;
            }
            if top.tip() != seen {
                self.is_free(&top, path, past)?;
            }
            // A commit made here while the claim goes out must be able to
            // come together with it.
            if let Some(why) = self.cant_merge()? {
                return Err(Not::Sure(why.to_string()));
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
            self.remember(&claim)?;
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
        // Only another computer's commits make the ticket theirs to wait for:
        // a server that takes nothing may not hold every Build up.
        top.fetch()?;
        if tip.is_some_and(|last| last == top.tip()) {
            return Err(Not::Sure("the server didn't take the claim".to_string()));
        }
        Err(Not::Free(Refused(
            "Your other computers are changing this Space right now: try again".to_string(),
        )))
    }

    /// Whether the Page at `path` is free on the remote, as `past` allows.
    /// What was moved here and hasn't gone out yet counts as moved.
    fn is_free(&self, top: &OnTop, path: &str, past: Past) -> Result<(), Not> {
        if past == Past::Anything {
            return Ok(());
        }
        let Some(text) = top.page(path)? else {
            return Ok(());
        };
        let plan = self.plan_of(path).filter(|plan| plan != path);
        let there = match plan.as_deref().and_then(|p| p.strip_suffix("plan.md")) {
            Some(folder) => top.pages_in(folder)?,
            None => vec![(path.to_string(), text.clone())],
        };
        // With no commit in common nothing here is known to be newer.
        let base = top.base().ok();
        let wanted: Vec<(String, String)> = there
            .iter()
            .filter_map(|(path, _)| Some((path.clone(), base.clone()?)))
            .collect();
        let mut before = self.pages_at(&wanted)?;
        before.resize(there.len(), None);
        let cards: Vec<PageCard> = there
            .iter()
            .zip(&before)
            .filter_map(|((path, text), before)| self.newest(path, text, before.as_deref()))
            .collect();
        let refuse = |why: String| Err(Not::Free(Refused(why)));
        let name = self.named(path, &text);
        let Some(card) = cards.iter().find(|c| c.path == path) else {
            return Ok(());
        };
        if card.done() && !self.card_here(path).is_some_and(|c| c.done()) {
            return refuse(format!("{name} is Done already, on another computer"));
        }
        if let Some(Guard::InProgress { on: Some(on), .. }) = self.elsewhere(card) {
            return refuse(format!("{name} is already being built on {on}"));
        }
        let tickets: Vec<GuardTicket> = cards
            .iter()
            .filter(|c| plan.is_some() && c.kind.as_deref() == Some("ticket"))
            .map(|c| GuardTicket {
                path: &c.path,
                id: c.ticket_id.as_deref().unwrap_or(&c.title),
                column: c.column,
                blocked_by: &c.blocked_by,
                activity: None,
                on: c.builder().filter(|on| *on != self.computer()),
            })
            .collect();
        match guards(&tickets).remove(path) {
            None => Ok(()),
            Some(Guard::Busy { .. }) if matches!(past, Past::Others | Past::Plan) => Ok(()),
            Some(Guard::WaitsFor { .. }) if past == Past::Plan => Ok(()),
            Some(guard) => refuse(guard.refusal()),
        }
    }

    fn card_here(&self, path: &str) -> Option<PageCard> {
        let page = self.read(path).ok()?;
        PageCard::read(self.name(), path, page.text())
    }

    /// The card of the Page at `path` that is the newest: the remote's
    /// (`there`), or the one here when only that has been moved since both
    /// were the same (`before`). None when that one is gone.
    fn newest(&self, path: &str, there: &str, before: Option<&str>) -> Option<PageCard> {
        let card = |text: &str| PageCard::read(self.name(), path, text);
        let at = |c: &PageCard| (c.column, c.building.clone());
        let remote = card(there)?;
        match before.and_then(card) {
            Some(before) if at(&before) == at(&remote) => self.card_here(path),
            _ => Some(remote),
        }
    }

    /// Notes `claim` as one of this computer's, in the repository's own
    /// folder: another computer may have the same name.
    fn remember(&self, claim: &Claim) -> Result<(), HistoryError> {
        let file = self.git_path(MADE_HERE)?;
        let made = std::fs::read_to_string(&file).unwrap_or_default();
        let old: Vec<&str> = made.lines().collect();
        let mut kept = old[old.len().saturating_sub(MADE_KEPT)..].join("\n");
        kept.push_str(&format!("\n{}\n", claim.id));
        std::fs::write(&file, kept).map_err(|e| HistoryError::Git {
            args: "claim".to_string(),
            problem: format!("{}: {e}", file.display()),
        })
    }

    /// The other computer `claim` is on, as it is said; None for this one.
    pub(crate) fn other_computer(&self, claim: &Claim) -> Option<String> {
        if claim.computer != self.computer() {
            return Some(claim.computer.clone());
        }
        let made = self
            .git_path(MADE_HERE)
            .map(|file| std::fs::read_to_string(file).unwrap_or_default());
        let here = claim.id.is_empty() || made.is_ok_and(|m| m.lines().any(|id| id == claim.id));
        (!here).then(|| format!("another computer called {}", claim.computer))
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
        from_outside(|| self.give_back(made, Instant::now() + limit))
    }

    fn give_back(&self, made: &Made, by: Instant) -> Result<Option<Written>, HistoryError> {
        match self.take_back(made, by) {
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
            if let Put::Behind = top.level()? {
                continue;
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
    pub(crate) fn undone(&self, text: &str) -> Option<String> {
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

/// Whether `text` is `base` with nothing but a claim made or given back.
pub(crate) fn only_claimed(base: &str, text: &str) -> bool {
    let [base, mut doc] = [base, text].map(Document::parse);
    if base.value(KEY).is_none() && doc.value(KEY).is_none() {
        return false;
    }
    copy_keys(&base, &mut doc);
    doc.as_str() == base.as_str()
}

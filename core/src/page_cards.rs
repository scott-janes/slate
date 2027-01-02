//! Page cards (`docs/space-format/cards.md`, "Page cards"): the agent Board's one
//! card per Page (plans, specs, tickets, grill rounds and any Page with a
//! frontmatter `status:`), its column read from the frontmatter (`status.rs`),
//! moving one (its `status:`, `done:` and `priority:`), and adding one to
//! the Inbox. Line Cards (`cards.rs`) are untouched by any of this.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::board::heading;
use crate::cards::{Card, DEFAULT_AGENT, PageContext, RoundCount, TODO_PAGE, Task};
use crate::claude::SwCommand;
use crate::format::Document;
use crate::grill;
use crate::pages::{Author, Page, PageError, Written};
use crate::spaces::Space;

pub use crate::rollup::{RolledTicket, Rollup, TicketGroup};

/// A Page card's Board column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Column {
    AwaitingYou,
    Todo,
    /// `doing` (an older `in-progress` is read as it).
    #[serde(alias = "in-progress")]
    Doing,
    Blocked,
    Done,
}

/// A gated card's blocked-run reason.
pub const REVIEW_FIRST: &str = "Review first: open it in REVIEW and accept it";

/// A gated plan card's: one of its tickets or specs is what waits.
pub const REVIEW_FIRST_PLAN: &str =
    "Review first: a ticket or spec of this plan has a change nobody reviewed; accept it in REVIEW";

impl Column {
    /// Left to right.
    pub const ALL: [Column; 5] = [
        Column::AwaitingYou,
        Column::Todo,
        Column::Doing,
        Column::Blocked,
        Column::Done,
    ];

    /// As a `status:` value: `awaiting-you`, `todo`, `doing`, `blocked`, `done`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Column::AwaitingYou => "awaiting-you",
            Column::Todo => "todo",
            Column::Doing => "doing",
            Column::Blocked => "blocked",
            Column::Done => "done",
        }
    }
}

impl std::str::FromStr for Column {
    type Err = PageCardError;

    fn from_str(value: &str) -> Result<Self, PageCardError> {
        Column::ALL
            .into_iter()
            .find(|c| c.as_str() == value || (value == "in-progress" && *c == Column::Doing))
            .ok_or_else(|| PageCardError::BadColumn {
                value: value.to_string(),
            })
    }
}

/// What Enter does on a Page card in Awaiting you (see "The Board rule" in
/// `docs/space-format/cards.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionKind {
    /// Answer a grill round's open questions.
    Answer,
    /// Approve a spec (`status: todo`, `stage: ready`).
    Approve,
    /// Review a ticket in REVIEW.
    Review,
    /// Review the code a ticket or small plan changed, in REVIEW
    /// (`crate::code_review`).
    CodeReview,
    /// Open the Page in WRITE (a plan, any other Page).
    Open,
}

/// A Page card's one action, in plain words: "Answer 3 questions",
/// "Approve spec", "Review TICK-011". Only in Awaiting you.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Action {
    pub kind: ActionKind,
    pub label: String,
}

/// Open and total task lines (outside code) on a Page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Progress {
    pub open: usize,
    pub total: usize,
}

/// One Page on the agent Board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageCard {
    pub space: String,
    pub path: String,
    /// The first `# ` heading, else the file name without `.md`.
    pub title: String,
    /// Its `type:` (`grill-round` → `grill`); `plan` for a `plan.md` without one.
    pub kind: Option<String>,
    pub project: Option<String>,
    pub agent: String,
    pub column: Column,
    /// Frontmatter `status:`, as written.
    pub status: Option<String>,
    /// Its stage: frontmatter `stage:`, else its old `state:`'s (see
    /// "Status and stage" in the format doc). A pill; never its column.
    pub stage: Option<String>,
    pub priority: Option<u8>,
    /// Frontmatter `done:`.
    pub done_date: Option<Date>,
    /// Frontmatter `since:`: the day it entered its column (see "Moving a
    /// card" in `docs/space-format/cards.md`).
    pub since: Option<Date>,
    /// Frontmatter `blocked_reason:`, while it is Blocked (boxed, like
    /// `blocked_by`).
    pub blocked_reason: Option<Box<str>>,
    /// The claim of the computer that builds it (frontmatter `building:`,
    /// while it is Doing; `crate::claim`). Serialized as the computer.
    pub building: Option<Box<crate::claim::Claim>>,
    /// Whole days in its column on the Board's today: from `since:`, else
    /// from its file's last change. Set by [`Space::page_board`].
    pub age_days: Option<i32>,
    /// Task lines (for a grill round, its questions).
    pub progress: Progress,
    /// For a grill round: its open and total questions.
    pub round: Option<RoundCount>,
    /// A ticket's `id:`, else the `TICK-NNN` its file name starts with.
    pub ticket_id: Option<String>,
    /// A ticket's frontmatter `blocked_by:` ids, as written (boxed: a
    /// Board column holds many cards).
    pub blocked_by: Box<[String]>,
    /// Frontmatter `plan:` as written (a plan folder's name).
    pub plan_key: Option<String>,
    /// A grill round's frontmatter `round:`.
    pub round_number: Option<u32>,
    /// Its one action, when in Awaiting you.
    pub action: Option<Action>,
    /// The `plan.md` of the plan it belongs to (a ticket, grill round or
    /// spec), set by [`Space::board_cards`].
    pub plan: Option<String>,
    /// That plan's title (boxed, as few cards have a plan).
    pub plan_title: Option<Box<str>>,
    /// For a plan with tickets: them, counted ([`Space::board_cards`]).
    pub tickets: Option<Rollup>,
    /// Counted on its plan's card rather than shown as its own (the Board
    /// rule; [`Space::board_cards`]).
    pub rolled_up: bool,
    /// A plan's Jira badge (frontmatter `ticket:`; see "Jira badge"); boxed
    /// like `blocked_by`, as few cards have one.
    pub jira: Option<Box<crate::pipeline::Jira>>,
    /// Its next step when that is an agent's ("Write spec", "Make
    /// tickets", "Build"): the Board card's run icon. None in Awaiting you
    /// (the card's own action is yours), in Done, and on grill rounds (they
    /// go on with Send answers). Set by [`Space::linked_page_cards`].
    pub run: Option<crate::claude::SwCommand>,
    /// The review gate holds its next step (set instead of `run`):
    /// [`PageCard::blocked_run`] says why.
    pub review_first: bool,
    /// The in-progress guard (`crate::in_progress`), boxed as few cards have
    /// one: set instead of `run` by [`Space::guard_cards`].
    pub guard: Option<Box<crate::in_progress::Guard>>,
    /// A ticket's or plan's `review_base:` and `review_head:`, in Awaiting
    /// you. [`Space::mark_code_reviews`] keeps it only where the project
    /// has Code review on: then the card waits for its code review.
    pub code_review: Option<Box<crate::code_review::ReviewRange>>,
}

impl PageCard {
    /// Why its next step can't run yet, if it can't: the review gate's
    /// "Review first: …".
    pub fn blocked_run(&self) -> Option<&'static str> {
        let plan = self.kind.as_deref() == Some("plan");
        self.review_first.then_some(if plan {
            REVIEW_FIRST_PLAN
        } else {
            REVIEW_FIRST
        })
    }

    /// Its run button's label: the step, with the ticket it builds on a
    /// Build ("Build TICK-021"): a ticket's own id, or a plan's first ready
    /// ticket (in To do, waiting on nothing open); None when
    /// [`PageCard::run`] is.
    pub fn run_label(&self) -> Option<String> {
        let step = self.run?.label();
        let next = || {
            self.tickets.as_ref().and_then(|r| {
                r.tickets
                    .iter()
                    .filter(|t| t.group == crate::rollup::TicketGroup::Next)
                    .min_by(|a, b| crate::rollup::id_key(&a.id).cmp(&crate::rollup::id_key(&b.id)))
                    .map(|t| t.id.as_str())
            })
        };
        let id = match self.run {
            Some(crate::claude::SwCommand::Build) => self.ticket_id.as_deref().or_else(next),
            _ => None,
        };
        // (`next` is the lowest-numbered ready ticket: the build takes them in order.)
        Some(match id {
            Some(id) => format!("{step} {id}"),
            None => step.to_string(),
        })
    }

    /// The Page card the Page at `path` with text `text` is, if it is one.
    pub fn read(space: &str, path: &str, text: &str) -> Option<PageCard> {
        if path == TODO_PAGE {
            return None;
        }
        let doc = Document::parse(text);
        let page_type = doc.value("type");
        if page_type == Some(crate::code_review::PAGE_TYPE) {
            return None;
        }
        let plan_md = path == "plan.md" || path.ends_with("/plan.md");
        // A Page in a `tickets/` folder is a ticket without saying so (see
        // "The Board rule" in `docs/space-format/cards.md`).
        let untyped_ticket = page_type.is_none() && path.rsplit('/').nth(1) == Some("tickets");
        let status = doc.value("status").map(str::to_string);
        let is_card = matches!(page_type, Some("plan" | "spec" | "ticket" | "grill-round"))
            || (page_type.is_none() && plan_md)
            || untyped_ticket
            || status.is_some();
        if !is_card {
            return None;
        }
        let round = grill::round_of(&doc);
        let read = crate::status::read(path, &doc);
        let column = round
            .as_ref()
            .and_then(|r| crate::status::column_of_status(&r.status))
            .unwrap_or(read.column);
        let stage = read.stage;
        let context = PageContext::new(path, &doc);
        let file = path.rsplit('/').next().unwrap_or(path);
        let stem = file.trim_end_matches(".md");
        let title = heading(&doc).unwrap_or_else(|| stem.to_string());
        let kind = context
            .kind()
            .map(str::to_string)
            .or_else(|| plan_md.then(|| "plan".to_string()))
            .or_else(|| untyped_ticket.then(|| "ticket".to_string()));
        let ticket_id = (kind.as_deref() == Some("ticket")).then(|| {
            doc.value("id")
                .map(str::to_string)
                .or_else(|| ticket_id(stem))
        });
        let ticket_id = ticket_id.flatten();
        let progress = match &round {
            Some(r) => Progress {
                open: r.open(),
                total: r.questions.len(),
            },
            None => tasks(&doc),
        };
        let action = (column == Column::AwaitingYou).then(|| {
            let (kind, label) = match kind.as_deref() {
                Some("grill") => {
                    let n = round.as_ref().map_or(0, |r| r.open());
                    let s = if n == 1 { "" } else { "s" };
                    (ActionKind::Answer, format!("Answer {n} question{s}"))
                }
                // An approved spec (`stage: ready`) back in Awaiting you is read, not approved again.
                Some("spec") if stage.as_deref() != Some("ready") => {
                    (ActionKind::Approve, "Approve spec".to_string())
                }
                Some("ticket") => (
                    ActionKind::Review,
                    format!("Review {}", ticket_id.as_deref().unwrap_or(&title)),
                ),
                // Opens it in WRITE: there is no plan to review in REVIEW.
                Some("plan") => (ActionKind::Open, "Review plan".to_string()),
                _ => (ActionKind::Open, "Open page".to_string()),
            };
            Action { kind, label }
        });
        let code_review = (action.is_some() && matches!(kind.as_deref(), Some("ticket" | "plan")))
            .then(|| crate::code_review::ReviewRange::of(&doc))
            .flatten()
            .map(Box::new);
        let blocked_by = match kind.as_deref() {
            Some("ticket") => doc
                .value("blocked_by")
                .map(crate::pipeline::id_list)
                .unwrap_or_default()
                .into_boxed_slice(),
            _ => Box::default(),
        };
        let jira = (kind.as_deref() == Some("plan"))
            .then(|| crate::pipeline::jira_of(&doc))
            .flatten()
            .map(Box::new);
        Some(PageCard {
            space: space.to_string(),
            path: path.to_string(),
            title,
            kind,
            project: context.project().map(str::to_string),
            agent: doc
                .value("agent")
                .map_or_else(|| DEFAULT_AGENT.to_string(), str::to_string),
            column,
            status,
            stage,
            priority: match doc.value("priority") {
                Some("1") => Some(1),
                Some("2") => Some(2),
                Some("3") => Some(3),
                _ => None,
            },
            done_date: match &round {
                Some(r) => r.done_date,
                None => doc.value("done").and_then(|d| d.parse().ok()),
            },
            since: doc.value("since").and_then(|d| d.parse().ok()),
            blocked_reason: (column == Column::Blocked)
                .then(|| doc.value("blocked_reason"))
                .flatten()
                .filter(|r| !r.trim().is_empty())
                .map(Box::from),
            building: crate::claim::Claim::of(path, &doc).map(Box::new),
            age_days: None,
            progress,
            round: round.as_ref().map(|r| RoundCount {
                open: r.open(),
                total: r.questions.len(),
            }),
            blocked_by,
            ticket_id,
            plan_key: doc.value("plan").map(str::to_string),
            round_number: doc.value("round").and_then(|n| n.parse().ok()),
            action,
            plan: None,
            plan_title: None,
            tickets: None,
            rolled_up: false,
            jira,
            run: None,
            review_first: false,
            guard: None,
            code_review,
        })
    }

    /// Whether the Board's default Done window shows it: in Done with a
    /// `done:` date on or after Monday of `today`'s week, as todos are
    /// (never without one).
    pub fn done_this_week(&self, today: Date) -> bool {
        crate::cards::DoneRange::ThisWeek.includes(self.done(), self.done_date, today)
    }

    /// The computer that builds it.
    pub fn builder(&self) -> Option<&str> {
        self.building.as_ref().map(|claim| claim.computer.as_str())
    }

    pub fn done(&self) -> bool {
        self.column == Column::Done
    }
}

/// `TICK-NNN` from the start of a file name.
pub(crate) fn ticket_id(stem: &str) -> Option<String> {
    let rest = stem.strip_prefix("TICK-")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!digits.is_empty()).then(|| format!("TICK-{digits}"))
}

/// The number a file name ends in (`round-02` → 2).
fn trailing_number(stem: &str) -> Option<u32> {
    let digits: String = stem
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().ok()
}

/// The folder of a `plan.md`, if `path` is one (`""` for the Space's own).
fn plan_folder(path: &str) -> Option<&str> {
    if path == "plan.md" {
        Some("")
    } else {
        path.strip_suffix("/plan.md")
    }
}

/// Links Page cards as the Board rule does: each ticket, grill round and
/// spec to its plan, a grill round titled after it, a plan's tickets
/// counted on it, and which cards are rolled up.
fn link(cards: &mut [PageCard]) {
    let plans: Vec<(String, String, String)> = cards
        .iter()
        .filter_map(|c| {
            let folder = plan_folder(&c.path)?;
            let name = folder.rsplit('/').next().unwrap_or(folder);
            Some((c.path.clone(), folder.to_string(), name.to_string()))
        })
        .collect();
    let owner = |card: &PageCard| -> Option<String> {
        if let Some(key) = card.plan_key.as_deref()
            && let Some((path, ..)) = plans.iter().find(|(_, _, name)| name == key)
        {
            return Some(path.clone());
        }
        plans
            .iter()
            .filter(|(_, folder, _)| {
                folder.is_empty() || card.path.starts_with(&format!("{folder}/"))
            })
            .max_by_key(|(_, folder, _)| folder.len())
            .map(|(path, ..)| path.clone())
    };
    for card in cards.iter_mut() {
        if matches!(card.kind.as_deref(), Some("ticket" | "grill" | "spec"))
            && plan_folder(&card.path).is_none()
        {
            card.plan = owner(card);
        }
    }
    let by_path: std::collections::HashMap<String, (String, Column)> = cards
        .iter()
        .filter(|c| plan_folder(&c.path).is_some())
        .map(|c| (c.path.clone(), (c.title.clone(), c.column)))
        .collect();
    // A grill round's number: `round:`, its file name's, else its place.
    let mut place: std::collections::HashMap<String, u32> = Default::default();
    for card in cards.iter_mut() {
        let Some(plan) = card.plan.clone() else {
            continue;
        };
        let (plan_title, plan_column) = by_path[&plan].clone();
        card.plan_title = Some(plan_title.as_str().into());
        let kind = card.kind.as_deref();
        if kind == Some("grill") {
            let seen = place.entry(plan).or_default();
            *seen += 1;
            let stem = card.path.rsplit('/').next().unwrap_or(&card.path);
            let n = card
                .round_number
                .or_else(|| trailing_number(stem.trim_end_matches(".md")))
                .unwrap_or(*seen);
            card.title = format!("Grill: {plan_title} #{n}");
        }
        card.rolled_up = match kind {
            // An approved spec says no more than its plan card does: the
            // plan carries Make tickets until the tickets skill sends it to Done.
            Some("ticket" | "spec") => matches!(card.column, Column::Todo | Column::Done),
            Some("grill") => card.done() && plan_column == Column::Done,
            _ => false,
        };
    }
    let mut rollups = crate::rollup::roll_up(cards);
    for card in cards.iter_mut() {
        card.tickets = rollups.remove(&card.path);
    }
}

pub(crate) fn tasks(doc: &Document) -> Progress {
    doc.body_lines()
        .into_iter()
        .filter(|l| !l.in_code)
        .filter_map(|l| Task::parse(doc.line_text(l.line)))
        .fold(Progress::default(), |mut p, task| {
            p.total += 1;
            if !task.ticked {
                p.open += 1;
            }
            p
        })
}

/// A Page card as the app gets it: the fields a line [`Card`] has (its
/// `id` is its path, its `status` its column as a line Card's status says
/// it, Doing being `in-progress`; `done` when in Done), so the Board shows
/// both alike, and `page` with the Page card's own (`page.column` is the
/// `status:` word).
impl Serialize for PageCard {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let run = self.run_label();
        #[derive(Serialize)]
        struct Page<'a> {
            column: Column,
            #[serde(rename = "type")]
            kind: Option<&'a str>,
            status: Option<&'a str>,
            stage: Option<&'a str>,
            progress: Progress,
            action: Option<&'a Action>,
            plan: Option<&'a str>,
            plan_title: Option<&'a str>,
            tickets: Option<&'a Rollup>,
            rolled_up: bool,
            jira: Option<&'a crate::pipeline::Jira>,
            run: Option<&'a str>,
            blocked_run: Option<&'a str>,
            guard: Option<&'a crate::in_progress::Guard>,
            since: Option<String>,
            age_days: Option<i32>,
            blocked_reason: Option<&'a str>,
            building: Option<&'a str>,
        }
        #[derive(Serialize)]
        struct Out<'a> {
            id: &'a str,
            space: &'a str,
            path: &'a str,
            line: usize,
            title: &'a str,
            done: bool,
            status: &'a str,
            project: Option<&'a str>,
            kind: Option<&'a str>,
            agent: &'a str,
            priority: Option<u8>,
            done_date: Option<String>,
            due: Option<String>,
            group: Option<&'a str>,
            personal: bool,
            round: Option<RoundCount>,
            page: Page<'a>,
        }
        Out {
            id: &self.path,
            space: &self.space,
            path: &self.path,
            line: 1,
            title: &self.title,
            done: self.done(),
            status: match self.column {
                Column::Doing => "in-progress",
                column => column.as_str(),
            },
            project: self.project.as_deref(),
            kind: self.kind.as_deref(),
            agent: &self.agent,
            priority: self.priority,
            done_date: self.done_date.map(|d| d.to_string()),
            due: None,
            group: None,
            personal: false,
            round: self.round,
            page: Page {
                column: self.column,
                kind: self.kind.as_deref(),
                status: self.status.as_deref(),
                stage: self.stage.as_deref(),
                progress: self.progress,
                action: self.action.as_ref(),
                plan: self.plan.as_deref(),
                plan_title: self.plan_title.as_deref(),
                tickets: self.tickets.as_ref(),
                rolled_up: self.rolled_up,
                jira: self.jira.as_deref(),
                run: run.as_deref(),
                blocked_run: self.blocked_run(),
                guard: self.guard.as_deref(),
                since: self.since.map(|d| d.to_string()),
                age_days: self.age_days,
                blocked_reason: self.blocked_reason.as_deref(),
                building: self.builder(),
            },
        }
        .serialize(serializer)
    }
}

/// A change to a Page card. Fields left `None` stay as they are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PageEdit {
    /// Move it to this column.
    pub column: Option<Column>,
    pub priority: Option<u8>,
    /// true: to Done; false: out of Done, to To do.
    pub done: Option<bool>,
    /// With a move to Blocked: why, as `blocked_reason:` (one line).
    /// Ignored for any other column.
    pub reason: Option<String>,
}

/// A Page card after [`Space::set_page`]: as it is now, and the write.
#[derive(Debug, Clone)]
pub struct EditedPage {
    pub card: PageCard,
    pub written: Written,
}

/// An approved spec: the spec as it is now and its write, and its plan's
/// write when the plan moved from `grilled` to `specced`.
#[derive(Debug)]
pub struct ApprovedSpec {
    pub card: PageCard,
    pub written: Written,
    pub plan: Option<Written>,
}

#[derive(Debug, thiserror::Error)]
pub enum PageCardError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error("`{page}` holds a code review's comments and is never a card: move the Page it is of")]
    CodeReview { page: String },
    #[error(
        "`{page}` is a grill round: it moves to Done by itself once every \
         question is answered (answer them in the grill form, or with \
         answer_grill), and isn't moved by hand"
    )]
    GrillRound { page: String },
    #[error("`{value}` isn't a Board column; use awaiting-you, todo, doing, blocked or done")]
    BadColumn { value: String },
    #[error("`{value}` isn't a priority; use 1 (top), 2 or 3 (low)")]
    BadPriority { value: u8 },
    #[error("nothing to change: give a column (status), a priority or done")]
    NothingToChange,
    #[error("`{page}` isn't a spec (`type: spec`): only a spec is approved")]
    NotASpec { page: String },
    #[error("a card's title is one line of text, not `{title}`")]
    BadTitle { title: String },
    #[error("a blocked reason is one line of text, not `{reason}`")]
    BadReason { reason: String },
}

impl Space {
    /// Every Page card in this Space, in path order.
    pub fn page_cards(&self) -> Result<Vec<PageCard>, PageError> {
        Ok(self
            .pages()?
            .into_iter()
            .filter_map(|path| {
                let text = std::fs::read_to_string(self.path().join(&path)).ok()?;
                let card = PageCard::read(self.name(), &path, &text)?;
                // An untyped Page in `tickets/` is a ticket only in a plan.
                let untyped = card.kind.as_deref() == Some("ticket")
                    && card.status.is_none()
                    && Document::parse(&text).value("type").is_none();
                (!untyped || self.plan_of(&path).is_some()).then_some(card)
            })
            .collect())
    }

    /// Every Page card, linked as the Board rule does (see "The Board rule"
    /// in `docs/space-format/cards.md`): tickets, grill rounds and specs to their
    /// plans, grill rounds titled after them, plans counting their tickets.
    /// Rolled-up tickets (and a Done plan's Done children) are left out
    /// unless `rolled_up`; so is a card in Done before Monday of `today`'s
    /// week (by its `done:`). Path order.
    pub fn board_cards(&self, today: Date, rolled_up: bool) -> Result<Vec<PageCard>, PageError> {
        self.board_cards_guarded(today, rolled_up, &[])
    }

    /// [`Space::board_cards`] with the in-progress guard from `activity`
    /// ([`Space::guard_cards`]), applied before any card is left out (a
    /// plan's guard needs all its tickets).
    pub fn board_cards_guarded(
        &self,
        today: Date,
        rolled_up: bool,
        activity: &[crate::activity::Activity],
    ) -> Result<Vec<PageCard>, PageError> {
        let mut cards = self.linked_page_cards()?;
        self.guard_cards(&mut cards, activity);
        Ok(cards
            .into_iter()
            .filter(|c| {
                if c.rolled_up {
                    rolled_up
                } else {
                    !c.done() || c.done_this_week(today)
                }
            })
            .collect())
    }

    /// Every Page card linked as the Board rule does, without the agents'
    /// next steps ([`Space::linked_page_cards`] adds those): what a plan's
    /// pipeline and stack need to find its tickets.
    pub(crate) fn linked_cards(&self) -> Result<Vec<PageCard>, PageError> {
        let mut cards = self.page_cards()?;
        link(&mut cards);
        self.mark_code_reviews(&mut cards);
        Ok(cards)
    }

    /// Every Page card, linked as the Board rule does, none left out.
    pub fn linked_page_cards(&self) -> Result<Vec<PageCard>, PageError> {
        self.linked_page_cards_gated(&std::collections::BTreeSet::new())
    }

    /// [`Space::linked_page_cards`], with the review gate: a card in
    /// `gated` (from [`Space::review_gate`]) that has a step gets
    /// `blocked_run` ("Review first: …") instead.
    pub fn linked_page_cards_gated(
        &self,
        gated: &std::collections::BTreeSet<String>,
    ) -> Result<Vec<PageCard>, PageError> {
        let mut cards = self.linked_cards()?;
        for card in &mut cards {
            // A card with a human action has no step, except a draft plan:
            // yours to review ("Review plan"), or to grill from the Board.
            let draft_plan =
                card.kind.as_deref() == Some("plan") && card.stage.as_deref() == Some("draft");
            let agents_step = (card.action.is_none() || draft_plan)
                && card.column != Column::Done
                && card.kind.as_deref() != Some("grill");
            if agents_step {
                card.run = self.for_claude(&card.path).ok().map(|next| next.command);
            }
        }
        // A plan whose spec is shown as its own card (waiting for approval,
        // or Doing or Blocked) has no step: the spec's own comes first.
        let open_specs: std::collections::HashSet<String> = cards
            .iter()
            .filter(|c| c.kind.as_deref() == Some("spec") && !c.rolled_up)
            .filter_map(|c| c.plan.clone())
            .collect();
        for card in &mut cards {
            if card.kind.as_deref() == Some("plan")
                && card.run == Some(SwCommand::Tickets)
                && open_specs.contains(&card.path)
            {
                card.run = None;
            }
        }
        for card in &mut cards {
            if card.run.is_some() && gated.contains(&card.path) {
                card.run = None;
                card.review_first = true;
            }
        }
        Ok(cards)
    }

    /// Approves the spec at `path`: `status: todo` and `stage: ready` (an
    /// old `state:` rewritten first), so it leaves Awaiting you for To do,
    /// with `since: today` when that changes its column. Only a spec.
    pub fn approve_spec(
        &self,
        path: &str,
        by: Author,
        today: Date,
    ) -> Result<ApprovedSpec, PageCardError> {
        let page = self.read(path)?;
        let doc = page.document();
        if doc.value("type") != Some("spec") {
            return Err(PageCardError::NotASpec {
                page: page.path().to_string(),
            });
        }
        let before = PageCard::read(self.name(), page.path(), page.text()).map(|c| c.column);
        let mut new = crate::status::migrate(page.path(), doc).unwrap_or_else(|| doc.clone());
        new.set("status", Column::Todo.as_str());
        new.set("stage", "ready");
        crate::status::entered(&mut new, before, Column::Todo, today);
        let written = self.write_over(page.path(), page.text(), new.as_str(), by.clone())?;
        let card =
            PageCard::read(self.name(), page.path(), new.as_str()).expect("a spec is a Page card");
        let plan = self.mark_plan_specced(page.path(), by)?;
        Ok(ApprovedSpec {
            card,
            written,
            plan,
        })
    }

    /// The approved spec's plan, when it is `grilled`, goes to `stage:
    /// specced` (as approving in chat does); any other stage is left alone.
    /// Returns the plan's write, if there was one.
    fn mark_plan_specced(&self, spec: &str, by: Author) -> Result<Option<Written>, PageError> {
        let Some(plan) = self.plan_md_of(spec) else {
            return Ok(None);
        };
        let page = self.read(&plan)?;
        let doc = page.document();
        let read = crate::status::read(page.path(), doc);
        if doc.value("type") != Some("plan") || read.stage.as_deref() != Some("grilled") {
            return Ok(None);
        }
        let mut new = crate::status::migrate(page.path(), doc).unwrap_or_else(|| doc.clone());
        new.set("stage", "specced");
        let written = self.write_over(page.path(), page.text(), new.as_str(), by)?;
        Ok(Some(written))
    }

    /// Moves the Page card at `path` to `edit.column` (or ticks it into, or
    /// out of, Done) and sets its priority, in its frontmatter (see "Moving a
    /// Page card" in `docs/space-format/cards.md`): only the lines it changes are
    /// touched. A grill round is refused: it is answered, not moved.
    pub fn set_page(
        &self,
        path: &str,
        edit: &PageEdit,
        by: Author,
        today: Date,
    ) -> Result<EditedPage, PageCardError> {
        self.set_read_page(&self.read(path)?, edit, by, today)
    }

    /// [`Space::set_page`] on a Page already read: refused when it changed since.
    pub(crate) fn set_read_page(
        &self,
        page: &Page,
        edit: &PageEdit,
        by: Author,
        today: Date,
    ) -> Result<EditedPage, PageCardError> {
        if let Some(priority) = edit.priority.filter(|p| !(1..=3).contains(p)) {
            return Err(PageCardError::BadPriority { value: priority });
        }
        // A reason only goes with a move to Blocked; with anything else it is ignored.
        let reason = edit
            .reason
            .as_deref()
            .map(str::trim)
            .filter(|r| !r.is_empty() && edit.column == Some(Column::Blocked));
        if let Some(r) = reason.filter(|r| r.contains(['\n', '\r'])) {
            return Err(PageCardError::BadReason {
                reason: r.to_string(),
            });
        }
        if edit.column.is_none() && edit.priority.is_none() && edit.done.is_none() {
            return Err(PageCardError::NothingToChange);
        }
        let doc = page.document();
        if doc.value("type") == Some(crate::code_review::PAGE_TYPE) {
            return Err(PageCardError::CodeReview {
                page: page.path().to_string(),
            });
        }
        let now = PageCard::read(self.name(), page.path(), page.text());
        let current = now.as_ref().map_or(Column::Todo, |c| c.column);
        let target = edit.column.or(match edit.done {
            Some(true) => Some(Column::Done),
            Some(false) if current == Column::Done => Some(Column::Todo),
            _ => None,
        });
        if grill::is_round(doc) && (target.is_some() || edit.done.is_some()) {
            return Err(PageCardError::GrillRound {
                page: page.path().to_string(),
            });
        }
        let mut new = doc.clone();
        if let Some(column) = target {
            // slate never writes `state:`: an old one is rewritten first.
            if let Some(migrated) = crate::status::migrate(page.path(), doc) {
                new = migrated;
            }
            new.set("status", column.as_str());
            if column == Column::Done {
                if doc.value("done").is_none() {
                    new.set("done", &today.to_string());
                }
            } else {
                new.remove("done");
            }
            crate::status::entered(&mut new, now.as_ref().map(|c| c.column), column, today);
            if let Some(reason) = reason {
                new.set("blocked_reason", reason);
            }
        }
        if let Some(priority) = edit.priority {
            new.set("priority", &priority.to_string());
        }
        let written = self.write_over(page.path(), page.text(), new.as_str(), by)?;
        let mut card = PageCard::read(self.name(), page.path(), new.as_str())
            .expect("a Page with a status: is a Page card");
        self.mark_code_reviews(std::slice::from_mut(&mut card));
        Ok(EditedPage { card, written })
    }

    /// The Board's `a`: a new Page card in the Inbox titled `title`, with
    /// `status: awaiting-you` and `created:` today. Never replaces a Page.
    pub fn add_page_card(
        &self,
        title: &str,
        by: Author,
        today: Date,
    ) -> Result<Written, PageCardError> {
        let title = title.trim();
        let name = crate::templates::file_name(title);
        if name.is_empty() || title.contains(['\n', '\r']) {
            return Err(PageCardError::BadTitle {
                title: title.to_string(),
            });
        }
        let path = format!("{}/{name}.md", self.inbox());
        let text = format!("---\nstatus: awaiting-you\ncreated: {today}\n---\n# {title}\n");
        Ok(self.create_page(&path, &text, by)?)
    }
}

/// A line [`Card`] or a [`PageCard`], as a Board column holds them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum BoardCard {
    Page(Box<PageCard>),
    Line(Box<Card>),
}

impl BoardCard {
    pub fn path(&self) -> &str {
        match self {
            BoardCard::Page(p) => &p.path,
            BoardCard::Line(c) => &c.path,
        }
    }
}

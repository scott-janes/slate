//! Page cards (`docs/space-format.md`, "Page cards"): the agent Board's one
//! card per Page (plans, specs, tickets, grill rounds and any Page with a
//! frontmatter `status:`), its column read from the frontmatter, moving one
//! (its `status:` or `state:`, `done:` and `priority:`), and adding one to
//! the Inbox. Line Cards (`cards.rs`) are untouched by any of this.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::board::heading;
use crate::cards::{Card, DEFAULT_AGENT, PageContext, RoundCount, TODO_PAGE, Task};
use crate::format::Document;
use crate::grill;
use crate::pages::{Author, PageError, Written};
use crate::spaces::Space;

/// A Page card's Board column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Column {
    AwaitingYou,
    Todo,
    InProgress,
    Blocked,
    Done,
}

impl Column {
    /// Left to right.
    pub const ALL: [Column; 5] = [
        Column::AwaitingYou,
        Column::Todo,
        Column::InProgress,
        Column::Blocked,
        Column::Done,
    ];

    /// As a `status:` value: `awaiting-you`, `todo`, `in-progress`, `blocked`, `done`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Column::AwaitingYou => "awaiting-you",
            Column::Todo => "todo",
            Column::InProgress => "in-progress",
            Column::Blocked => "blocked",
            Column::Done => "done",
        }
    }

    /// The column a `status:` value names (a grill round's `answered` is Done).
    fn of_status(value: &str) -> Option<Column> {
        match value {
            "answered" => Some(Column::Done),
            _ => Column::ALL.into_iter().find(|c| c.as_str() == value),
        }
    }

    /// The column a `status:` or `state:` value means (INSIGHTS reads
    /// them from History).
    pub(crate) fn of_word(value: &str) -> Option<Column> {
        Column::of_status(value).or_else(|| Column::of_state(value))
    }

    /// The column a `state:` value means.
    fn of_state(value: &str) -> Option<Column> {
        Some(match value {
            "draft" | "review" => Column::AwaitingYou,
            "grilled" | "ready" | "todo" => Column::Todo,
            "doing" | "in-progress" | "active" => Column::InProgress,
            "blocked" | "paused" => Column::Blocked,
            "done" | "moved" => Column::Done,
            _ => return None,
        })
    }
}

impl std::str::FromStr for Column {
    type Err = PageCardError;

    fn from_str(value: &str) -> Result<Self, PageCardError> {
        Column::ALL
            .into_iter()
            .find(|c| c.as_str() == value)
            .ok_or_else(|| PageCardError::BadColumn {
                value: value.to_string(),
            })
    }
}

/// The state a Page type writes for `column`, when it has a word for it.
fn state_word(page_type: Option<&str>, column: Column) -> Option<&'static str> {
    use Column::*;
    Some(match (page_type?, column) {
        ("plan", AwaitingYou) | ("spec", AwaitingYou) => "draft",
        ("plan", Todo) | ("spec", Todo) => "ready",
        ("plan", InProgress) => "active",
        ("plan", Blocked) => "paused",
        ("spec", InProgress) => "in-progress",
        ("ticket", AwaitingYou) => "review",
        ("ticket", Todo) => "todo",
        ("ticket", InProgress) => "doing",
        ("ticket", Blocked) => "blocked",
        ("plan" | "spec" | "ticket", Done) => "done",
        _ => return None,
    })
}

/// What Enter does on a Page card in Awaiting you (see "The Board rule" in
/// `docs/space-format.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionKind {
    /// Answer a grill round's open questions.
    Answer,
    /// Approve a spec (`state: ready`).
    Approve,
    /// Review a ticket in REVIEW.
    Review,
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

/// A plan card's tickets: how many are open (not in Done) of all of them,
/// and each, in path order.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Rollup {
    pub open: usize,
    pub total: usize,
    pub tickets: Vec<RolledTicket>,
}

/// One ticket listed on its plan's card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RolledTicket {
    pub path: String,
    pub id: String,
    pub title: String,
    /// Frontmatter `state:` (or `status:`), as written.
    pub state: Option<String>,
    pub column: Column,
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
    /// Frontmatter `status:` and `state:`, as written.
    pub status: Option<String>,
    pub state: Option<String>,
    pub priority: Option<u8>,
    /// Frontmatter `done:`.
    pub done_date: Option<Date>,
    /// Task lines (for a grill round, its questions).
    pub progress: Progress,
    /// For a grill round: its open and total questions.
    pub round: Option<RoundCount>,
    /// A ticket's `id:`, else the `TICK-NNN` its file name starts with.
    pub ticket_id: Option<String>,
    /// Frontmatter `plan:` as written (a plan folder's name).
    pub plan_key: Option<String>,
    /// A grill round's frontmatter `round:`.
    pub round_number: Option<u32>,
    /// Its one action, when in Awaiting you.
    pub action: Option<Action>,
    /// The `plan.md` of the plan it belongs to (a ticket, grill round or
    /// spec), set by [`Space::board_cards`].
    pub plan: Option<String>,
    /// For a plan with tickets: them, counted ([`Space::board_cards`]).
    pub tickets: Option<Rollup>,
    /// Counted on its plan's card rather than shown as its own (the Board
    /// rule; [`Space::board_cards`]).
    pub rolled_up: bool,
    /// A plan's Jira badge (frontmatter `ticket:`; see "Jira badge").
    pub jira: Option<crate::pipeline::Jira>,
    /// Its next step when that is an agent's ("Write spec", "Make
    /// tickets", "Build"): the Board card's run icon. None in Awaiting you
    /// (the card's own action is yours), in Done, and on grill rounds (they
    /// go on with Send answers). Set by [`Space::linked_page_cards`].
    pub run: Option<crate::claude::SwCommand>,
}

impl PageCard {
    /// Its run button's label: the step, with the ticket's id on a
    /// ticket's Build ("Build TICK-021"); None when [`PageCard::run`] is.
    pub fn run_label(&self) -> Option<String> {
        let step = self.run?.label();
        Some(match (&self.ticket_id, self.run) {
            (Some(id), Some(crate::claude::SwCommand::Build)) => format!("{step} {id}"),
            _ => step.to_string(),
        })
    }

    /// The Page card the Page at `path` with text `text` is, if it is one.
    pub fn read(space: &str, path: &str, text: &str) -> Option<PageCard> {
        if path == TODO_PAGE {
            return None;
        }
        let doc = Document::parse(text);
        let page_type = doc.value("type");
        let plan_md = path == "plan.md" || path.ends_with("/plan.md");
        let status = doc.value("status").map(str::to_string);
        let is_card = matches!(page_type, Some("plan" | "spec" | "ticket" | "grill-round"))
            || (page_type.is_none() && plan_md)
            || status.is_some();
        if !is_card {
            return None;
        }
        let state = doc.value("state").map(str::to_string);
        let round = grill::round_of(&doc);
        let read = |value: &str| Column::of_status(value).or_else(|| Column::of_state(value));
        let column = match &round {
            Some(r) => read(&r.status),
            None => status.as_deref().and_then(read),
        }
        .or_else(|| state.as_deref().and_then(Column::of_state))
        .unwrap_or(Column::Todo);
        let context = PageContext::new(path, &doc);
        let file = path.rsplit('/').next().unwrap_or(path);
        let stem = file.trim_end_matches(".md");
        let title = heading(&doc).unwrap_or_else(|| stem.to_string());
        let kind = context
            .kind()
            .map(str::to_string)
            .or_else(|| plan_md.then(|| "plan".to_string()));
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
                Some("spec") => (ActionKind::Approve, "Approve spec".to_string()),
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
        let jira = (kind.as_deref() == Some("plan"))
            .then(|| crate::pipeline::jira_of(&doc))
            .flatten();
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
            state,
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
            progress,
            round: round.as_ref().map(|r| RoundCount {
                open: r.open(),
                total: r.questions.len(),
            }),
            ticket_id,
            plan_key: doc.value("plan").map(str::to_string),
            round_number: doc.value("round").and_then(|n| n.parse().ok()),
            action,
            plan: None,
            tickets: None,
            rolled_up: false,
            jira,
            run: None,
        })
    }

    /// Whether the Board's default Done window shows it: in Done, until 7
    /// days after its `done:` date (never without one).
    pub fn done_this_week(&self, today: Date) -> bool {
        self.done()
            && self
                .done_date
                .is_some_and(|d| today <= d.saturating_add(jiff::Span::new().days(7)))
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
            Some("ticket") => matches!(card.column, Column::Todo | Column::Done),
            Some("grill") => card.done() && plan_column == Column::Done,
            _ => false,
        };
    }
    let mut rollups: std::collections::HashMap<String, Rollup> = Default::default();
    for card in cards.iter().filter(|c| c.kind.as_deref() == Some("ticket")) {
        let Some(plan) = &card.plan else { continue };
        let r = rollups.entry(plan.clone()).or_default();
        r.total += 1;
        if !card.done() {
            r.open += 1;
        }
        r.tickets.push(RolledTicket {
            path: card.path.clone(),
            id: card.ticket_id.clone().unwrap_or_else(|| card.title.clone()),
            title: card.title.clone(),
            state: card.state.clone().or_else(|| card.status.clone()),
            column: card.column,
        });
    }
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
/// `id` is its path, its `status` its column, `done` when in Done), so the
/// Board shows both alike, and `page` with the Page card's own.
impl Serialize for PageCard {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let run = self.run_label();
        #[derive(Serialize)]
        struct Page<'a> {
            column: Column,
            #[serde(rename = "type")]
            kind: Option<&'a str>,
            status: Option<&'a str>,
            state: Option<&'a str>,
            progress: Progress,
            action: Option<&'a Action>,
            plan: Option<&'a str>,
            tickets: Option<&'a Rollup>,
            rolled_up: bool,
            jira: Option<&'a crate::pipeline::Jira>,
            run: Option<&'a str>,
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
            status: self.column.as_str(),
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
                state: self.state.as_deref(),
                progress: self.progress,
                action: self.action.as_ref(),
                plan: self.plan.as_deref(),
                tickets: self.tickets.as_ref(),
                rolled_up: self.rolled_up,
                jira: self.jira.as_ref(),
                run: run.as_deref(),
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
}

/// A Page card after [`Space::set_page`]: as it is now, and the write.
#[derive(Debug, Clone)]
pub struct EditedPage {
    pub card: PageCard,
    pub written: Written,
}

#[derive(Debug, thiserror::Error)]
pub enum PageCardError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error(
        "`{page}` is a grill round: it moves to Done by itself once every \
         question is answered (answer them in the grill form, or with \
         answer_grill), and isn't moved by hand"
    )]
    GrillRound { page: String },
    #[error("`{value}` isn't a Board column; use awaiting-you, todo, in-progress, blocked or done")]
    BadColumn { value: String },
    #[error("`{value}` isn't a priority; use 1 (top), 2 or 3 (low)")]
    BadPriority { value: u8 },
    #[error("nothing to change: give a column (status), a priority or done")]
    NothingToChange,
    #[error("`{page}` isn't a spec (`type: spec`): only a spec is approved")]
    NotASpec { page: String },
    #[error("a Page card's title is one line of text, not `{title}`")]
    BadTitle { title: String },
}

impl Space {
    /// Every Page card in this Space, in path order.
    pub fn page_cards(&self) -> Result<Vec<PageCard>, PageError> {
        Ok(self
            .pages()?
            .into_iter()
            .filter_map(|path| {
                let text = std::fs::read_to_string(self.path().join(&path)).ok()?;
                PageCard::read(self.name(), &path, &text)
            })
            .collect())
    }

    /// Every Page card, linked as the Board rule does (see "The Board rule"
    /// in `docs/space-format.md`): tickets, grill rounds and specs to their
    /// plans, grill rounds titled after them, plans counting their tickets.
    /// Rolled-up tickets (and a Done plan's Done children) are left out
    /// unless `rolled_up`; so is a card in Done past 7 days after its
    /// `done:` (from `today`). Path order.
    pub fn board_cards(&self, today: Date, rolled_up: bool) -> Result<Vec<PageCard>, PageError> {
        Ok(self
            .linked_page_cards()?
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

    /// Every Page card, linked as the Board rule does, none left out.
    pub fn linked_page_cards(&self) -> Result<Vec<PageCard>, PageError> {
        let mut cards = self.page_cards()?;
        link(&mut cards);
        for card in &mut cards {
            let agents_step = card.action.is_none()
                && card.column != Column::Done
                && card.kind.as_deref() != Some("grill");
            if agents_step {
                card.run = self.for_claude(&card.path).ok().map(|next| next.command);
            }
        }
        Ok(cards)
    }

    /// Approves the spec at `path`: `state: ready` (its `status:`, if any,
    /// removed), so it leaves Awaiting you for To do. Only a spec.
    pub fn approve_spec(&self, path: &str, by: Author) -> Result<EditedPage, PageCardError> {
        let page = self.read(path)?;
        let doc = page.document();
        if doc.value("type") != Some("spec") {
            return Err(PageCardError::NotASpec {
                page: page.path().to_string(),
            });
        }
        let mut new = doc.clone();
        new.set("state", "ready");
        new.remove("status");
        let written = self.write_over(page.path(), page.text(), new.as_str(), by)?;
        let card =
            PageCard::read(self.name(), page.path(), new.as_str()).expect("a spec is a Page card");
        Ok(EditedPage { card, written })
    }

    /// Moves the Page card at `path` to `edit.column` (or ticks it into, or
    /// out of, Done) and sets its priority, in its frontmatter (see "Moving a
    /// Page card" in `docs/space-format.md`): only the lines it changes are
    /// touched. A grill round is refused: it is answered, not moved.
    pub fn set_page(
        &self,
        path: &str,
        edit: &PageEdit,
        by: Author,
        today: Date,
    ) -> Result<EditedPage, PageCardError> {
        if let Some(priority) = edit.priority.filter(|p| !(1..=3).contains(p)) {
            return Err(PageCardError::BadPriority { value: priority });
        }
        if *edit == PageEdit::default() {
            return Err(PageCardError::NothingToChange);
        }
        let page = self.read(path)?;
        let doc = page.document();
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
            let page_type = doc.value("type");
            let page_type = page_type.or_else(|| {
                (page.path() == "plan.md" || page.path().ends_with("/plan.md")).then_some("plan")
            });
            match (doc.get("status"), doc.get("state")) {
                (None, Some(_)) => match state_word(page_type, column) {
                    Some(word) => new.set("state", word),
                    None => new.set("status", column.as_str()),
                },
                _ => new.set("status", column.as_str()),
            }
            if column == Column::Done {
                if doc.value("done").is_none() {
                    new.set("done", &today.to_string());
                }
            } else {
                new.remove("done");
            }
        }
        if let Some(priority) = edit.priority {
            new.set("priority", &priority.to_string());
        }
        let written = self.write_over(page.path(), page.text(), new.as_str(), by)?;
        let card = PageCard::read(self.name(), page.path(), new.as_str())
            .expect("a Page with a status: is a Page card");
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
    Page(PageCard),
    Line(Card),
}

impl BoardCard {
    pub fn path(&self) -> &str {
        match self {
            BoardCard::Page(p) => &p.path,
            BoardCard::Line(c) => &c.path,
        }
    }
}

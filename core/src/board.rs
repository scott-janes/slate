//! What BOARD and TODAY show: one Space's Board (its Cards in status
//! columns, filtered), its plans (folders holding a `plan.md`), Today
//! across every Space, the most recently modified Pages, and adding a Card.
//! Nothing here changes a file except [`Space::add_card`].

use std::time::SystemTime;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::cards::{Card, CardError, CardFilter, CardStatus, DoneRange, parse};
use crate::format::Document;
use crate::grill;
pub use crate::page_cards::BoardCard;
use crate::page_cards::{Column, PageCard, ticket_id};
use crate::pages::{Author, PageError, Written};
use crate::spaces::{Space, Spaces};

/// Which done Cards the Board's Done column shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DoneWindow {
    /// Done since Monday of this week.
    #[default]
    ThisWeek,
    /// Done in the seven days before this week's Monday.
    LastWeek,
    /// Every done Card, undated ones included (last).
    All,
}

impl From<DoneWindow> for DoneRange {
    fn from(w: DoneWindow) -> Self {
        match w {
            DoneWindow::ThisWeek => DoneRange::ThisWeek,
            DoneWindow::LastWeek => DoneRange::LastWeek,
            DoneWindow::All => DoneRange::All,
        }
    }
}

/// Whose Cards the Board shows (see "Todos" in `docs/space-format/tasks.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BoardView {
    /// Agent Cards: Awaiting you, Doing, Blocked, Done.
    #[default]
    Agent,
    /// Personal Cards (todos): To do (every open todo not in progress),
    /// Doing (in progress), Done.
    Personal,
    /// Both, each in its status's column (`todo` in To do).
    All,
}

/// What the Board shows. Fields left `None` match anything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoardFilter {
    pub project: Option<String>,
    pub agent: Option<String>,
    pub kind: Option<String>,
    pub done: DoneWindow,
    pub view: BoardView,
}

/// The Page in the Inbox the Board's `a` adds Cards to.
pub const CARDS_PAGE: &str = "cards.md";

/// How many Cards the Recently modified column holds at most.
pub const RECENT_CARDS: usize = 20;

/// One Space's Cards in columns.
#[derive(Debug, Clone, Serialize)]
pub struct Board {
    /// Open todos: in the Personal view every open personal Card not in
    /// progress, in the All view those with `status: todo`; empty in the
    /// Agent view. Priorities first.
    pub todo: Vec<Card>,
    /// Open, `awaiting-you`, priorities first (1, 2, 3, then none).
    pub awaiting: Vec<Card>,
    pub in_progress: Vec<Card>,
    pub blocked: Vec<Card>,
    /// Done in the filter's window, newest Done date first (undated last).
    pub done: Vec<Card>,
    /// Open Cards (any status) from the most recently modified Pages first.
    pub recent: Vec<Card>,
    /// What there is to filter by, from every Card in the Space.
    pub facets: Facets,
    /// When each Page with a Card on the Board was last modified (seconds
    /// since the Unix epoch), by path: a Card's age.
    pub modified: std::collections::BTreeMap<String, i64>,
}

/// The Board as the app shows it ([`Space::page_board`]): Page cards in
/// the Agent view, todos (line Cards) in the Personal view, both in All.
#[derive(Debug, Clone, Serialize)]
pub struct PageBoard {
    pub todo: Vec<BoardCard>,
    /// Priorities first (1, 2, 3, then none), then path order; so is every
    /// column but Done.
    pub awaiting: Vec<BoardCard>,
    pub in_progress: Vec<BoardCard>,
    pub blocked: Vec<BoardCard>,
    /// Done in the filter's window, newest Done date first (undated last).
    pub done: Vec<BoardCard>,
    /// Open cards from the most recently modified Pages first.
    pub recent: Vec<BoardCard>,
    pub facets: Facets,
    /// When each Page on the Board was last modified (seconds since the
    /// Unix epoch), by path: a card's age.
    pub modified: std::collections::BTreeMap<String, i64>,
}

/// The projects, agents and kinds of a Space's Cards, sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Facets {
    pub projects: Vec<String>,
    pub agents: Vec<String>,
    pub kinds: Vec<String>,
}

/// A Page and when it was last modified (seconds since the Unix epoch).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecentPage {
    pub path: String,
    pub modified: i64,
}

/// A plan: a folder holding a `plan.md`, with what is in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// The folder, Space-relative.
    pub folder: String,
    /// Its `plan.md`.
    pub path: String,
    /// `plan.md`'s first `# ` heading, else the folder's name.
    pub title: String,
    /// `plan.md`'s stage, else its `status:` (`status::label`).
    pub state: Option<String>,
    /// `plan.md`'s Board column, from its `status:` (or an old `state:`).
    pub column: Column,
    /// `plan.md`'s `done:` date: with the Board's done window, whether the
    /// plan is still on the Board (BOARD's sidebar lists the others apart).
    #[serde(serialize_with = "date_text")]
    pub done_date: Option<Date>,
    /// Whether it still has a card on the Board: open, or done inside the
    /// Board's done window (`plans_on_board`; `plans` leaves it true).
    pub on_board: bool,
    /// Pages with `type: spec`, or in a `spec/` folder.
    pub specs: Vec<PlanPage>,
    /// Grill rounds (`type: grill-round`).
    pub rounds: Vec<PlanRound>,
    /// Pages with `type: ticket`, or in a `tickets/` folder.
    pub tickets: Vec<PlanTicket>,
}

/// A date as `YYYY-MM-DD` (or null), as the UI reads frontmatter dates.
fn date_text<S: serde::Serializer>(date: &Option<Date>, s: S) -> Result<S::Ok, S::Error> {
    match date {
        Some(d) => s.serialize_some(&d.to_string()),
        None => s.serialize_none(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlanPage {
    pub path: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlanRound {
    pub path: String,
    pub title: String,
    pub status: String,
    pub open: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlanTicket {
    pub path: String,
    /// Frontmatter `id:`, else the `TICK-NNN` the file name starts with,
    /// else the file name.
    pub id: String,
    pub title: String,
    /// Its stage, else its `status:` (`status::label`).
    pub state: Option<String>,
    /// Its Board column, from its `status:` (or an old `state:`).
    pub column: Column,
}

/// One Space's part of Today: its open Cards waiting on someone.
#[derive(Debug, Clone, Serialize)]
pub struct SpaceToday {
    pub space: String,
    /// Page cards in the Awaiting you column (`page_cards`), priorities first.
    pub pages: Vec<PageCard>,
    /// Page cards in the Board's Doing and Blocked columns (the
    /// Board rule: `board_cards`), priorities first.
    pub pages_in_progress: Vec<PageCard>,
    pub pages_blocked: Vec<PageCard>,
    /// Open line Cards; Doing and Blocked leave out those on the Page
    /// of a Page card shown here (the card stands for them).
    pub awaiting: Vec<Card>,
    pub in_progress: Vec<Card>,
    pub blocked: Vec<Card>,
}

/// A Page read for the Board: its path, modification time and Cards.
struct PageCards {
    path: String,
    modified: i64,
    cards: Vec<Card>,
}

/// A column's cards with each ticket moved to just after its plan's card
/// when that is in the same column (its order among its plan's tickets
/// kept); the rest stay where they are.
fn after_their_plans(cards: Vec<&PageCard>) -> Vec<&PageCard> {
    let plans: std::collections::HashSet<&str> = cards
        .iter()
        .filter(|c| c.kind.as_deref() == Some("plan"))
        .map(|c| c.path.as_str())
        .collect();
    let mut followers: std::collections::HashMap<&str, Vec<&PageCard>> = Default::default();
    let mut rest = Vec::with_capacity(cards.len());
    for card in cards {
        match card.plan.as_deref() {
            Some(plan) if card.kind.as_deref() == Some("ticket") && plans.contains(plan) => {
                followers.entry(plan).or_default().push(card);
            }
            _ => rest.push(card),
        }
    }
    let mut out = Vec::with_capacity(rest.len());
    for card in rest {
        out.push(card);
        if let Some(tickets) = followers.remove(card.path.as_str()) {
            out.extend(tickets);
        }
    }
    out
}

fn seconds(time: SystemTime) -> i64 {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

/// Sorts Cards with a priority first (1, 2, 3), keeping their order otherwise.
fn by_priority(cards: &mut [Card]) {
    cards.sort_by_key(|c| c.priority.unwrap_or(u8::MAX));
}

fn open_with(cards: &[Card], status: CardStatus) -> Vec<Card> {
    let mut out: Vec<Card> = cards
        .iter()
        .filter(|c| !c.done && c.status == status)
        .cloned()
        .collect();
    by_priority(&mut out);
    out
}

fn sorted_unique(values: impl Iterator<Item = String>) -> Vec<String> {
    let mut v: Vec<String> = values.collect();
    v.sort();
    v.dedup();
    v
}

impl Space {
    fn folder_error(&self, source: std::io::Error) -> CardError {
        CardError::SpaceFolder {
            space: self.name().to_string(),
            path: self.path().display().to_string(),
            source,
        }
    }

    /// Every Page with its modification time and Cards, in path order.
    fn line_cards_by_page(&self) -> Result<Vec<PageCards>, CardError> {
        let paths = self.page_paths("").map_err(|e| self.folder_error(e))?;
        Ok(paths
            .into_iter()
            .filter_map(|path| {
                let file = self.path().join(&path);
                let text = std::fs::read_to_string(&file).ok()?;
                let modified = std::fs::metadata(&file)
                    .and_then(|m| m.modified())
                    .map(seconds)
                    .unwrap_or(0);
                Some(PageCards {
                    path: path.clone(),
                    modified,
                    cards: parse(self.name(), &path, &text),
                })
            })
            .collect())
    }

    /// The Board: this Space's Cards matching `filter` in columns; `today`
    /// places the Done window.
    pub fn board(&self, filter: &BoardFilter, today: Date) -> Result<Board, CardError> {
        let mut pages = self.line_cards_by_page()?;
        let all = || pages.iter().flat_map(|p| p.cards.iter());
        let facets = Facets {
            projects: sorted_unique(all().filter_map(|c| c.project.clone())),
            agents: sorted_unique(all().map(|c| c.agent.clone())),
            kinds: sorted_unique(all().filter_map(|c| c.kind.clone())),
        };
        let matching = CardFilter {
            project: filter.project.clone(),
            agent: filter.agent.clone(),
            kind: filter.kind.clone(),
            personal: match filter.view {
                BoardView::Agent => Some(false),
                BoardView::Personal => Some(true),
                BoardView::All => None,
            },
            ..Default::default()
        };
        for page in &mut pages {
            page.cards.retain(|c| matching.matches(c, today));
        }
        let cards: Vec<Card> = pages.iter().flat_map(|p| p.cards.clone()).collect();

        let window = DoneRange::from(filter.done);
        let in_window = CardFilter {
            done: Some(window),
            ..Default::default()
        };
        let mut done: Vec<Card> = cards
            .iter()
            .filter(|c| in_window.matches(c, today))
            .cloned()
            .collect();
        // Newest first; undated (only under All) last.
        done.sort_by_key(|a| std::cmp::Reverse(a.done_date));

        // Stable: a Page's Cards keep their order.
        pages.sort_by_key(|a| std::cmp::Reverse(a.modified));
        let recent = pages
            .iter()
            .flat_map(|p| p.cards.iter().filter(|c| !c.done).cloned())
            .take(RECENT_CARDS)
            .collect();

        let (todo, awaiting, blocked) = match filter.view {
            BoardView::Personal => {
                let mut todo: Vec<Card> = cards
                    .iter()
                    .filter(|c| !c.done && c.status != CardStatus::InProgress)
                    .cloned()
                    .collect();
                by_priority(&mut todo);
                (todo, Vec::new(), Vec::new())
            }
            _ => (
                open_with(&cards, CardStatus::Todo),
                open_with(&cards, CardStatus::AwaitingYou),
                open_with(&cards, CardStatus::Blocked),
            ),
        };
        let modified = pages
            .iter()
            .filter(|p| !p.cards.is_empty())
            .map(|p| (p.path.clone(), p.modified))
            .collect();
        Ok(Board {
            modified,
            todo,
            awaiting,
            in_progress: open_with(&cards, CardStatus::InProgress),
            blocked,
            done,
            recent,
            facets,
        })
    }

    /// The Board as the app shows it (see "Page cards" in
    /// `docs/space-format/cards.md`): the Agent view is Page cards, one per Page;
    /// the Personal view is todos, one line Card each ([`Space::board`]);
    /// All is both, Page cards first in each column.
    pub fn page_board(&self, filter: &BoardFilter, today: Date) -> Result<PageBoard, CardError> {
        self.page_board_gated(filter, today, &std::collections::BTreeSet::new())
    }

    /// [`Space::page_board`] with the review gate: the cards in `gated`
    /// (from [`Space::review_gate`]) show why their step waits instead.
    pub fn page_board_gated(
        &self,
        filter: &BoardFilter,
        today: Date,
        gated: &std::collections::BTreeSet<String>,
    ) -> Result<PageBoard, CardError> {
        self.page_board_guarded(filter, today, gated, &[])
    }

    /// [`Space::page_board_gated`] with the in-progress guard from agent
    /// `activity` ([`Space::guard_cards`]): while a plan has a ticket in
    /// progress, no other step of it is offered.
    pub fn page_board_guarded(
        &self,
        filter: &BoardFilter,
        today: Date,
        gated: &std::collections::BTreeSet<String>,
        activity: &[crate::activity::Activity],
    ) -> Result<PageBoard, CardError> {
        let todos = match filter.view {
            BoardView::Agent => None,
            _ => Some(self.board(
                &BoardFilter {
                    view: BoardView::Personal,
                    ..filter.clone()
                },
                today,
            )?),
        };
        let tz = jiff::tz::TimeZone::system();
        let mut pages: Vec<(PageCard, i64)> = match filter.view {
            BoardView::Personal => Vec::new(),
            _ => {
                let mut cards = self.linked_page_cards_gated(gated)?;
                self.guard_cards(&mut cards, activity);
                cards
            }
            .into_iter()
            .map(|mut card| {
                let modified = std::fs::metadata(self.path().join(&card.path))
                    .and_then(|m| m.modified())
                    .map(seconds)
                    .unwrap_or(0);
                card.age_days = card
                    .since
                    .or_else(|| crate::clock::date_of(modified, &tz))
                    .and_then(|entered| today.since(entered).ok())
                    // A `since:` after today (written by hand) is no age.
                    .map(|span| span.get_days().max(0));
                (card, modified)
            })
            .collect(),
        };
        let mut facets = Facets {
            projects: sorted_unique(pages.iter().filter_map(|(c, _)| c.project.clone())),
            agents: sorted_unique(pages.iter().map(|(c, _)| c.agent.clone())),
            kinds: sorted_unique(pages.iter().filter_map(|(c, _)| c.kind.clone())),
        };
        let eq = |want: &Option<String>, got: Option<&str>| {
            want.as_deref().is_none_or(|w| Some(w) == got)
        };
        // The Board rule: rolled-up tickets are on their plan's card.
        pages.retain(|(c, _)| {
            !c.rolled_up
                && eq(&filter.project, c.project.as_deref())
                && eq(&filter.agent, Some(&c.agent))
                && eq(&filter.kind, c.kind.as_deref())
        });

        let column = |col: Column| -> Vec<BoardCard> {
            let mut out: Vec<&PageCard> = pages
                .iter()
                .map(|(c, _)| c)
                .filter(|c| c.column == col)
                .collect();
            // Priority first, then the longest in the column (see "Moving a
            // card" in `docs/space-format/cards.md`).
            out.sort_by_key(|c| {
                (
                    c.priority.unwrap_or(u8::MAX),
                    std::cmp::Reverse(c.age_days.unwrap_or(0)),
                )
            });
            after_their_plans(out)
                .into_iter()
                .cloned()
                .map(|c| BoardCard::Page(Box::new(c)))
                .collect()
        };
        let window = DoneRange::from(filter.done);
        let mut done: Vec<&PageCard> = pages
            .iter()
            .map(|(c, _)| c)
            .filter(|c| window.includes(c.done(), c.done_date, today))
            .collect();
        done.sort_by_key(|a| std::cmp::Reverse(a.done_date));
        let mut recent: Vec<&(PageCard, i64)> = pages.iter().filter(|(c, _)| !c.done()).collect();
        recent.sort_by_key(|a| std::cmp::Reverse(a.1));
        let mut modified: std::collections::BTreeMap<String, i64> =
            pages.iter().map(|(c, m)| (c.path.clone(), *m)).collect();

        let mut board = PageBoard {
            todo: column(Column::Todo),
            awaiting: column(Column::AwaitingYou),
            in_progress: column(Column::Doing),
            blocked: column(Column::Blocked),
            done: done
                .into_iter()
                .cloned()
                .map(|c| BoardCard::Page(Box::new(c)))
                .collect(),
            recent: Vec::new(),
            facets: Facets::default(),
            modified: Default::default(),
        };
        let mut recent: Vec<(i64, BoardCard)> = recent
            .into_iter()
            .map(|(c, m)| (*m, BoardCard::Page(Box::new(c.clone()))))
            .collect();
        if let Some(todos) = todos {
            let line = |cards: Vec<Card>| cards.into_iter().map(|c| BoardCard::Line(Box::new(c)));
            board.todo.extend(line(todos.todo));
            board.in_progress.extend(line(todos.in_progress));
            board.done.extend(line(todos.done));
            recent.extend(todos.recent.into_iter().map(|c| {
                let m = todos.modified.get(&c.path).copied().unwrap_or(0);
                (m, BoardCard::Line(Box::new(c)))
            }));
            modified.extend(todos.modified);
            let merge = |a: &mut Vec<String>, b: Vec<String>| {
                a.extend(b);
                a.sort();
                a.dedup();
            };
            merge(&mut facets.projects, todos.facets.projects);
            merge(&mut facets.agents, todos.facets.agents);
            merge(&mut facets.kinds, todos.facets.kinds);
        }
        // Stable: equal times keep Page cards first, a Page's Cards in order.
        recent.sort_by_key(|a| std::cmp::Reverse(a.0));
        board.recent = recent
            .into_iter()
            .map(|(_, c)| c)
            .take(RECENT_CARDS)
            .collect();
        board.facets = facets;
        board.modified = modified;
        Ok(board)
    }

    /// The `limit` most recently modified Pages, newest first.
    pub fn recent_pages(&self, limit: usize) -> Result<Vec<RecentPage>, PageError> {
        let mut pages: Vec<RecentPage> = self
            .pages()?
            .into_iter()
            .map(|path| {
                let modified = std::fs::metadata(self.path().join(&path))
                    .and_then(|m| m.modified())
                    .map(seconds)
                    .unwrap_or(0);
                RecentPage { path, modified }
            })
            .collect();
        pages.sort_by_key(|a| std::cmp::Reverse(a.modified));
        pages.truncate(limit);
        Ok(pages)
    }

    /// `plans`, each saying whether it is still on the Board: open, or done
    /// inside `window` (the Board's Done window) as of `today`.
    pub fn plans_on_board(&self, window: DoneWindow, today: Date) -> Result<Vec<Plan>, CardError> {
        let mut plans = self.plans()?;
        for plan in &mut plans {
            plan.on_board = plan.column != Column::Done
                || DoneRange::from(window).includes(true, plan.done_date, today);
        }
        Ok(plans)
    }

    /// The plans in this Space: every folder holding a `plan.md`, sorted by
    /// the folder they are in, newest (by name, which starts with a date)
    /// first. A Page belongs to the deepest plan folder above it.
    pub fn plans(&self) -> Result<Vec<Plan>, CardError> {
        let paths = self.page_paths("").map_err(|e| self.folder_error(e))?;
        let folders: Vec<String> = paths
            .iter()
            .filter_map(|p| {
                p.strip_suffix("/plan.md")
                    .map(str::to_string)
                    .or_else(|| (p == "plan.md").then(String::new))
            })
            .collect();
        let read = |path: &str| -> Option<Document> {
            std::fs::read_to_string(self.path().join(path))
                .ok()
                .map(Document::parse)
        };
        let mut plans: Vec<Plan> = folders
            .iter()
            .map(|folder| {
                let path = if folder.is_empty() {
                    "plan.md".to_string()
                } else {
                    format!("{folder}/plan.md")
                };
                let doc = read(&path);
                let name = folder.rsplit('/').next().unwrap_or(folder).to_string();
                Plan {
                    folder: folder.clone(),
                    title: doc.as_ref().and_then(heading).unwrap_or(name),
                    state: doc.as_ref().and_then(|d| crate::status::label(&path, d)),
                    column: doc
                        .as_ref()
                        .map_or(Column::Todo, |d| crate::status::read(&path, d).column),
                    done_date: doc
                        .as_ref()
                        .and_then(|d| d.value("done"))
                        .and_then(|d| d.parse().ok()),
                    on_board: true,
                    path,
                    specs: Vec::new(),
                    rounds: Vec::new(),
                    tickets: Vec::new(),
                }
            })
            .collect();

        for path in &paths {
            let owner = plans
                .iter_mut()
                .filter(|p| p.folder.is_empty() || path.starts_with(&format!("{}/", p.folder)))
                .max_by_key(|p| p.folder.len());
            let Some(plan) = owner else { continue };
            if *path == plan.path {
                continue;
            }
            let Some(doc) = read(path) else { continue };
            let inside = &path[if plan.folder.is_empty() {
                0
            } else {
                plan.folder.len() + 1
            }..];
            let in_folder = |name: &str| inside.starts_with(&format!("{name}/"));
            let file = path.rsplit('/').next().unwrap_or(path);
            let stem = file.trim_end_matches(".md");
            let title = heading(&doc).unwrap_or_else(|| stem.to_string());
            let kind = doc.value("type");
            if let Some(round) = grill::round_of(&doc) {
                plan.rounds.push(PlanRound {
                    path: path.clone(),
                    title,
                    open: round.open(),
                    total: round.questions.len(),
                    status: round.status,
                });
            } else if kind == Some("ticket") || (kind.is_none() && in_folder("tickets")) {
                let id = doc
                    .value("id")
                    .map(str::to_string)
                    .or_else(|| ticket_id(stem))
                    .unwrap_or_else(|| stem.to_string());
                plan.tickets.push(PlanTicket {
                    path: path.clone(),
                    id,
                    title,
                    state: crate::status::label(path, &doc),
                    column: crate::status::read(path, &doc).column,
                });
            } else if kind == Some("spec") || (kind.is_none() && in_folder("spec")) {
                plan.specs.push(PlanPage {
                    path: path.clone(),
                    title,
                });
            }
        }

        plans.sort_by(|a, b| {
            let parent = |p: &Plan| p.folder.rsplit_once('/').map_or("", |(d, _)| d).to_string();
            parent(a)
                .cmp(&parent(b))
                .then_with(|| b.folder.cmp(&a.folder))
        });
        Ok(plans)
    }

    /// The Board's `a`: adds a Card titled `title`, `awaiting-you`, to
    /// `cards.md` in the Space's Inbox (see "Plans" in
    /// `docs/space-format/plans.md`), made if it isn't there.
    pub fn add_inbox_card(&self, title: &str, by: Author) -> Result<Written, CardError> {
        let path = format!("{}/{CARDS_PAGE}", self.inbox());
        self.add_card(&path, title, by)
    }

    /// Adds a Card titled `title`, `awaiting-you`, as the last line of the
    /// Page at `path` (made if it isn't there).
    pub fn add_card(&self, path: &str, title: &str, by: Author) -> Result<Written, CardError> {
        let title = one_line_title(title)?;
        self.append_line(path, &format!("* [ ] {title} [status: awaiting-you]"), by)
    }

    /// Appends `line` as the last line of the Page at `path` (made if it
    /// isn't there), keeping its line endings.
    pub(crate) fn append_line(
        &self,
        path: &str,
        line: &str,
        by: Author,
    ) -> Result<Written, CardError> {
        let (base, text) = match self.read(path) {
            Ok(page) => {
                let doc = Document::parse(page.text());
                let eol = doc.line_ending();
                let text = page.text();
                let longer = if text.is_empty() {
                    format!("{line}{eol}")
                } else if text.ends_with('\n') {
                    format!("{text}{line}{eol}")
                } else {
                    format!("{text}{eol}{line}{eol}")
                };
                (text.to_string(), longer)
            }
            Err(PageError::NotFound { .. }) => (String::new(), format!("{line}\n")),
            Err(e) => return Err(e.into()),
        };
        Ok(self.write_over(path, &base, &text, by)?)
    }
}

/// `title` trimmed, if it is one non-empty line.
pub(crate) fn one_line_title(title: &str) -> Result<&str, CardError> {
    let title = title.trim();
    if title.is_empty() || title.contains(['\n', '\r']) {
        return Err(CardError::BadTitle {
            title: title.to_string(),
        });
    }
    Ok(title)
}

/// The first `# ` heading outside code, trimmed.
pub(crate) fn heading(doc: &Document) -> Option<String> {
    doc.body_lines()
        .into_iter()
        .filter(|l| !l.in_code)
        .find_map(|l| {
            doc.line_text(l.line)
                .strip_prefix("# ")
                .map(|h| h.trim().to_string())
        })
}

impl Spaces {
    /// Today: each Space's Page cards awaiting you, and its open
    /// `awaiting-you`, `in-progress` and `blocked` agent Cards (a grill
    /// round's Card left out when its Page card is listed) (priorities first; todos are in [`Spaces::todos`]),
    /// Spaces in config order. Spaces whose folder doesn't exist are skipped.
    pub fn today(&self, today: Date) -> Result<Vec<SpaceToday>, CardError> {
        self.today_guarded(today, &[])
    }

    /// [`Spaces::today`] with the in-progress guard from agent `activity`
    /// (as the Board has it): a ticket in progress offers no step, and
    /// carries its guard (what it is doing).
    pub fn today_guarded(
        &self,
        today: Date,
        activity: &[crate::activity::Activity],
    ) -> Result<Vec<SpaceToday>, CardError> {
        let open = CardFilter {
            done: Some(DoneRange::Open),
            personal: Some(false),
            ..Default::default()
        };
        let mut out = Vec::new();
        for space in self.list() {
            if !space.path().is_dir() {
                continue;
            }
            let board = space.board_cards_guarded(today, false, activity)?;
            let column = |column: Column| -> Vec<PageCard> {
                let mut cards: Vec<PageCard> = board
                    .iter()
                    .filter(|p| p.column == column)
                    .cloned()
                    .collect();
                cards.sort_by_key(|p| p.priority.unwrap_or(u8::MAX));
                cards
            };
            let pages = column(Column::AwaitingYou);
            // A grill round is a line Card and a Page card: show it once.
            let cards: Vec<Card> = space
                .cards(&open, today)?
                .into_iter()
                .filter(|c| {
                    c.kind.as_deref() != Some("grill") || !pages.iter().any(|p| p.path == c.path)
                })
                .collect();
            // Doing and Blocked are the Board's: a line Card on a Page
            // card TODAY shows counts as that card.
            let pages_in_progress = column(Column::Doing);
            let pages_blocked = column(Column::Blocked);
            let shown = |path: &str| {
                pages
                    .iter()
                    .chain(&pages_in_progress)
                    .chain(&pages_blocked)
                    .any(|p| p.path == path)
            };
            let lines_with = |status: CardStatus| -> Vec<Card> {
                open_with(&cards, status)
                    .into_iter()
                    .filter(|c| !shown(&c.path))
                    .collect()
            };
            let in_progress = lines_with(CardStatus::InProgress);
            let blocked = lines_with(CardStatus::Blocked);
            out.push(SpaceToday {
                space: space.name().to_string(),
                pages_in_progress,
                pages_blocked,
                pages,
                awaiting: open_with(&cards, CardStatus::AwaitingYou),
                in_progress,
                blocked,
            });
        }
        Ok(out)
    }
}

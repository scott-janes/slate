//! What PLAN and TODAY show: one Space's Board (its Cards in status
//! columns, filtered), its plans (folders holding a `plan.md`), Today
//! across every Space, the most recently modified Pages, and adding a Card.
//! Nothing here changes a file except [`Space::add_card`].

use std::time::SystemTime;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::cards::{Card, CardError, CardFilter, CardStatus, DoneRange, parse};
use crate::format::Document;
use crate::grill;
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

/// Whose Cards the Board shows (see "Todos" in `docs/space-format.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BoardView {
    /// Agent Cards: Awaiting you, In progress, Blocked, Done.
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
    /// `plan.md`'s frontmatter `state:` (or `status:`).
    pub state: Option<String>,
    /// Pages with `type: spec`, or in a `spec/` folder.
    pub specs: Vec<PlanPage>,
    /// Grill rounds (`type: grill-round`).
    pub rounds: Vec<PlanRound>,
    /// Pages with `type: ticket`, or in a `tickets/` folder.
    pub tickets: Vec<PlanTicket>,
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
    /// Frontmatter `state:` (or `status:`).
    pub state: Option<String>,
}

/// One Space's part of Today: its open Cards waiting on someone.
#[derive(Debug, Clone, Serialize)]
pub struct SpaceToday {
    pub space: String,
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
    fn page_cards(&self) -> Result<Vec<PageCards>, CardError> {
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
        let mut pages = self.page_cards()?;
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
        done.sort_by(|a, b| b.done_date.cmp(&a.done_date));

        // Stable: a Page's Cards keep their order.
        pages.sort_by(|a, b| b.modified.cmp(&a.modified));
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
        pages.sort_by(|a, b| b.modified.cmp(&a.modified));
        pages.truncate(limit);
        Ok(pages)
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
                    state: doc.as_ref().and_then(state),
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
                    state: state(&doc),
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
    /// `docs/space-format.md`), made if it isn't there.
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
        let text = match self.read(path) {
            Ok(page) => {
                let doc = Document::parse(page.text());
                let eol = doc.line_ending();
                let text = page.text();
                if text.is_empty() {
                    format!("{line}{eol}")
                } else if text.ends_with('\n') {
                    format!("{text}{line}{eol}")
                } else {
                    format!("{text}{eol}{line}{eol}")
                }
            }
            Err(PageError::NotFound { .. }) => format!("{line}\n"),
            Err(e) => return Err(e.into()),
        };
        Ok(self.write(path, &text, by)?)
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
fn heading(doc: &Document) -> Option<String> {
    doc.body_lines()
        .into_iter()
        .filter(|l| !l.in_code)
        .find_map(|l| {
            doc.line_text(l.line)
                .strip_prefix("# ")
                .map(|h| h.trim().to_string())
        })
}

fn state(doc: &Document) -> Option<String> {
    doc.value("state")
        .or_else(|| doc.value("status"))
        .map(str::to_string)
}

/// `TICK-NNN` from the start of a file name.
fn ticket_id(stem: &str) -> Option<String> {
    let rest = stem.strip_prefix("TICK-")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!digits.is_empty()).then(|| format!("TICK-{digits}"))
}

impl Spaces {
    /// Today: each Space's open `awaiting-you`, `in-progress` and `blocked`
    /// agent Cards (priorities first; todos are in [`Spaces::todos`]),
    /// Spaces in config order. Spaces whose folder doesn't exist are skipped.
    pub fn today(&self, today: Date) -> Result<Vec<SpaceToday>, CardError> {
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
            let cards = space.cards(&open, today)?;
            out.push(SpaceToday {
                space: space.name().to_string(),
                awaiting: open_with(&cards, CardStatus::AwaitingYou),
                in_progress: open_with(&cards, CardStatus::InProgress),
                blocked: open_with(&cards, CardStatus::Blocked),
            });
        }
        Ok(out)
    }
}

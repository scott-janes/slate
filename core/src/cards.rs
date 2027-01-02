//! Cards: task lines with a `[status: …]` attribute, and every task line of
//! a Space's `todo.md` (`docs/space-format/tasks.md`).
//!
//! [`parse`] reads every Card of one Page; nothing here changes a file.

use std::ops::Range;

use jiff::civil::Date;

use crate::format::Document;
use crate::grill::{self, Round};
use crate::pages::{Author, PageError, Written};

/// The agent a Card is for when it has no `[agent: …]` (and a grill
/// round's Card always).
pub const DEFAULT_AGENT: &str = "claude";

/// A Space's todo list: every task line on it is a Card.
pub const TODO_PAGE: &str = "todo.md";

/// The status of a personal todo, and of a task on `todo.md` without one.
pub const TODO_STATUS: &str = CardStatus::Todo.as_str();

/// A status a Card can be set to (see "status" in `docs/space-format/tasks.md`).
/// A Card read from a Page keeps any status as written ([`Card::status`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CardStatus {
    /// The user must act.
    AwaitingYou,
    /// An agent is working on it.
    InProgress,
    /// Waiting on something outside.
    Blocked,
    /// A personal todo.
    Todo,
}

impl CardStatus {
    /// Every status, in the order the format doc lists them.
    pub const ALL: [CardStatus; 4] = [
        CardStatus::AwaitingYou,
        CardStatus::InProgress,
        CardStatus::Blocked,
        CardStatus::Todo,
    ];

    /// As written in a Page: `awaiting-you`, `in-progress`, `blocked`, `todo`.
    pub const fn as_str(self) -> &'static str {
        match self {
            CardStatus::AwaitingYou => "awaiting-you",
            CardStatus::InProgress => "in-progress",
            CardStatus::Blocked => "blocked",
            CardStatus::Todo => "todo",
        }
    }
}

impl std::fmt::Display for CardStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for CardStatus {
    type Err = CardError;

    fn from_str(value: &str) -> Result<Self, CardError> {
        CardStatus::ALL
            .into_iter()
            .find(|s| s.as_str() == value)
            .ok_or_else(|| CardError::BadStatus {
                value: value.to_string(),
            })
    }
}

impl PartialEq<CardStatus> for String {
    fn eq(&self, other: &CardStatus) -> bool {
        self == other.as_str()
    }
}

/// One Card, as read from its Page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The Space the Page is in.
    pub space: String,
    /// The Page's Space-relative path, e.g. `plans/v1/plan.md`.
    pub path: String,
    /// The Card's 1-based line number in the file.
    pub line: usize,
    /// The line exactly as read (without its line ending).
    pub text: String,
    /// The task text with attributes removed and runs of spaces collapsed.
    pub title: String,
    /// The box is ticked.
    pub done: bool,
    pub status: String,
    pub project: Option<String>,
    pub kind: Option<String>,
    pub agent: String,
    /// `1`, `2` or `3`; any other value reads as none.
    pub priority: Option<u8>,
    pub done_date: Option<Date>,
    /// `[due: …]`, when it is a date.
    pub due: Option<Date>,
    /// On `todo.md`: the nearest heading above the Card.
    pub group: Option<String>,
    /// Every attribute on the line, in order, as written.
    pub attributes: Vec<(String, String)>,
    /// For a grill round's Card: how many of its questions are open.
    pub round: Option<RoundCount>,
}

impl Card {
    /// A personal Card (a todo): on `todo.md`, or with `status: todo`.
    pub fn personal(&self) -> bool {
        self.path == TODO_PAGE || self.status == TODO_STATUS
    }
}

/// A Card as the app gets it: its fields, its `id`, and its Done date as
/// `YYYY-MM-DD` (the line's text and attributes are left out).
impl serde::Serialize for Card {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(serde::Serialize)]
        struct Out<'a> {
            id: String,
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
        }
        Out {
            id: self.id(),
            space: &self.space,
            path: &self.path,
            line: self.line,
            title: &self.title,
            done: self.done,
            status: &self.status,
            project: self.project.as_deref(),
            kind: self.kind.as_deref(),
            agent: &self.agent,
            priority: self.priority,
            done_date: self.done_date.map(|d| d.to_string()),
            due: self.due.map(|d| d.to_string()),
            group: self.group.as_deref(),
            personal: self.personal(),
            round: self.round,
        }
        .serialize(serializer)
    }
}

/// A grill round's open and total question counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct RoundCount {
    pub open: usize,
    pub total: usize,
}

/// What is still open on one Page, for the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
pub struct OpenCounts {
    /// Cards with an unticked box (a grill round's own Card isn't counted).
    pub cards: usize,
    /// A grill round's unticked questions.
    pub questions: usize,
}

/// The open Cards and grill questions on the Page at `path` with text `text`.
pub fn open_counts(path: &str, text: &str) -> OpenCounts {
    parse("", path, text)
        .iter()
        .fold(OpenCounts::default(), |mut n, card| {
            match card.round {
                Some(round) => n.questions += round.open,
                None if !card.done => n.cards += 1,
                None => {}
            }
            n
        })
}

/// Every Card of the Page at `path` (Space-relative) with text `text`.
pub fn parse(space: &str, path: &str, text: &str) -> Vec<Card> {
    let doc = Document::parse(text);
    // A code review's comments are checklist lines, whatever they say.
    if doc.value("type") == Some(crate::code_review::PAGE_TYPE) {
        return Vec::new();
    }
    let context = PageContext::new(path, &doc);
    let round = grill::round_of(&doc);
    let mut cards: Vec<Card> = round
        .iter()
        .map(|r| context.round_card(space, path, &doc, r))
        .collect();
    let todo_list = path == TODO_PAGE;
    let mut group: Option<String> = None;
    for l in doc.body_lines().into_iter().filter(|l| !l.in_code) {
        let line = doc.line_text(l.line);
        if todo_list && let Some(heading) = heading_text(line) {
            group = Some(heading);
            continue;
        }
        let Some(task) = Task::parse(line) else {
            continue;
        };
        // A grill round's questions are never Cards.
        if round.is_some() && task.indent == 0 {
            continue;
        }
        let todo = todo_list.then(|| (TODO_STATUS, group.clone()));
        cards.extend(context.card(space, path, l.number, line, &task, todo));
    }
    cards
}

/// `N` from a grill round's file name `round-NN.md`, leading zeros dropped.
fn round_number(path: &str) -> Option<u32> {
    let file = path.rsplit('/').next().unwrap_or(path);
    let digits = file.strip_prefix("round-")?.strip_suffix(".md")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// A markdown heading's text (`## Home` → `Home`), if the line is one.
fn heading_text(line: &str) -> Option<String> {
    let rest = line.trim_start_matches('#');
    let level = line.len() - rest.len();
    if !(1..=6).contains(&level) || !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return None;
    }
    Some(rest.trim().trim_end_matches('#').trim().to_string())
}

/// What a Page gives every Card on it: the inferred project and kind.
pub(crate) struct PageContext {
    project: Option<String>,
    kind: Option<String>,
}

impl PageContext {
    pub(crate) fn new(path: &str, doc: &Document) -> Self {
        let from_path = ["projects/", "Projects/"].iter().find_map(|prefix| {
            let rest = path.strip_prefix(prefix)?;
            let (slug, _) = rest.split_once('/')?;
            (!slug.is_empty()).then(|| slug.to_string())
        });
        let project = from_path.or_else(|| doc.value("project").map(str::to_string));
        let kind = doc.value("type").map(|t| match t {
            "grill-round" => "grill".to_string(),
            _ => t.to_string(),
        });
        Self { project, kind }
    }

    pub(crate) fn project(&self) -> Option<&str> {
        self.project.as_deref()
    }

    pub(crate) fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }

    /// The one Card a grill round shows as. Its line is the frontmatter
    /// `status:` line (or line 1 without one).
    fn round_card(&self, space: &str, path: &str, doc: &Document, round: &Round) -> Card {
        let (line, text) = doc
            .key_line("status")
            .unwrap_or_else(|| (1, doc.as_str().lines().next().unwrap_or("").to_string()));
        let name = round_number(path)
            .map(|n| format!("round {n}"))
            .or_else(|| round.heading.clone())
            .unwrap_or_else(|| path.trim_end_matches(".md").to_string());
        let open = round.open();
        let total = round.questions.len();
        Card {
            space: space.to_string(),
            path: path.to_string(),
            line,
            text,
            title: format!("{name}: {open} of {total} open"),
            done: round.status == "answered",
            status: round.status.clone(),
            project: self.project.clone(),
            kind: self.kind.clone(),
            agent: DEFAULT_AGENT.to_string(),
            priority: None,
            done_date: round.done_date,
            due: None,
            group: None,
            attributes: Vec::new(),
            round: Some(RoundCount { open, total }),
        }
    }

    fn card(
        &self,
        space: &str,
        path: &str,
        number: usize,
        line: &str,
        task: &Task,
        todo: Option<(&str, Option<String>)>,
    ) -> Option<Card> {
        let attrs = task.attributes(line);
        let get = |key: &str| {
            attrs
                .iter()
                .find(|a| a.key == key)
                .map(|a| a.value.to_string())
        };
        let (default_status, group) = todo.unzip();
        let status = get("status").or_else(|| default_status.map(str::to_string))?;
        Some(Card {
            space: space.to_string(),
            path: path.to_string(),
            line: number,
            text: line.to_string(),
            title: task.title(line),
            done: task.ticked,
            status,
            project: get("project").or_else(|| self.project.clone()),
            kind: get("kind").or_else(|| self.kind.clone()),
            agent: get("agent").unwrap_or_else(|| DEFAULT_AGENT.to_string()),
            priority: get("priority").and_then(|p| match p.as_str() {
                "1" => Some(1),
                "2" => Some(2),
                "3" => Some(3),
                _ => None,
            }),
            done_date: get("done").and_then(|d| d.parse().ok()),
            due: get("due").and_then(|d| d.parse().ok()),
            group: group.flatten(),
            attributes: attrs
                .iter()
                .map(|a| (a.key.to_string(), a.value.to_string()))
                .collect(),
            round: None,
        })
    }
}

/// A task line: `<indent><bullet> [ ] <text>`. Byte offsets are into the line.
#[derive(Debug, Clone)]
pub(crate) struct Task {
    /// Bytes of indentation before the bullet.
    pub(crate) indent: usize,
    /// Offset of the box's mark (the space or `x` between the brackets).
    pub(crate) mark: usize,
    pub(crate) ticked: bool,
    /// Where the task text starts.
    pub(crate) text_start: usize,
}

impl Task {
    pub(crate) fn parse(line: &str) -> Option<Self> {
        let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
        let rest = &line[indent..];
        if !(rest.starts_with("* ") || rest.starts_with("- ") || rest.starts_with("+ ")) {
            return None;
        }
        let ticked = match rest.get(2..5)? {
            "[ ]" => false,
            "[x]" | "[X]" => true,
            _ => return None,
        };
        let after = &rest[5..];
        if !(after.is_empty() || after.starts_with(' ')) {
            return None;
        }
        Some(Self {
            indent,
            mark: indent + 3,
            ticked,
            text_start: (indent + 6).min(line.len()),
        })
    }

    pub(crate) fn attributes<'a>(&self, line: &'a str) -> Vec<Attribute<'a>> {
        attributes(line, self.text_start)
    }

    /// The task text without attributes, runs of whitespace collapsed.
    pub(crate) fn title(&self, line: &str) -> String {
        let mut text = String::new();
        let mut at = self.text_start;
        for a in self.attributes(line) {
            text.push_str(&line[at..a.range.start]);
            text.push(' ');
            at = a.range.end;
        }
        text.push_str(&line[at..]);
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// One `[key: value]` on a line; `range` covers the brackets.
#[derive(Debug, Clone)]
pub(crate) struct Attribute<'a> {
    pub(crate) key: &'a str,
    pub(crate) value: &'a str,
    pub(crate) range: Range<usize>,
}

/// The attributes in `line` from byte `from` on. `[[wiki links]]` are skipped.
fn attributes(line: &str, from: usize) -> Vec<Attribute<'_>> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = from;
    while i < bytes.len() {
        if bytes[i] != b'[' {
            i += 1;
            continue;
        }
        if bytes.get(i + 1) == Some(&b'[') {
            i = line[i..].find("]]").map_or(bytes.len(), |end| i + end + 2);
            continue;
        }
        let Some(close) = line[i..].find(']').map(|c| i + c) else {
            break;
        };
        let inner = &line[i + 1..close];
        let attribute = inner.split_once(':').filter(|(key, _)| {
            !key.is_empty()
                && key
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        });
        match attribute {
            Some((key, value)) => {
                out.push(Attribute {
                    key,
                    value: value.trim(),
                    range: i..close + 1,
                });
                i = close + 1;
            }
            None => i += 1,
        }
    }
    out
}

/// Which Cards a query returns. Every field left `None` matches anything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardFilter {
    pub status: Option<String>,
    pub project: Option<String>,
    pub agent: Option<String>,
    pub kind: Option<String>,
    pub priority: Option<u8>,
    pub done: Option<DoneRange>,
    /// `true`: only personal Cards (todos); `false`: only agent Cards.
    pub personal: Option<bool>,
}

/// Open Cards, or done Cards by Done date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoneRange {
    /// Not done.
    Open,
    /// Done with a Done date on or after Monday of this week.
    ThisWeek,
    /// Done with a Done date in the seven days before this week's Monday.
    LastWeek,
    /// Every done Card, with or without a Done date.
    All,
}

#[derive(Debug, thiserror::Error)]
pub enum CardError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error(
        "`{id}` isn't a task id; use the `id` of a task from `tasks` \
         (`<path>:<line>:<hash>`)"
    )]
    BadId { id: String },
    #[error("line {line} of `{page}` has changed since it was read; read the tasks again")]
    Changed { page: String, line: usize },
    #[error(
        "Task `{id}` isn't in Space `{space}`; it is in {}",
        spaces_to_give(found)
    )]
    OtherSpace {
        id: String,
        space: String,
        found: Vec<String>,
    },
    #[error("`{value}` isn't a task status; use awaiting-you, in-progress, blocked or todo")]
    BadStatus { value: String },
    #[error("`{value}` isn't a priority; use 1 (top), 2 or 3 (low)")]
    BadPriority { value: u8 },
    #[error("a task's title is one line of text, not `{title}`")]
    BadTitle { title: String },
    #[error("Task `{id}` isn't a todo (on `todo.md`, or `status: todo`)")]
    NotATodo { id: String },
    #[error("nothing to change: give a status, a priority or done")]
    NothingToChange,
    #[error("line {line} of `{page}` isn't a task (`* [ ] …`) outside a code block")]
    NotATask { page: String, line: usize },
    #[error(
        "`{page}` is a grill round: its Card changes as its questions are \
         answered; use answer_grill"
    )]
    GrillRound { page: String },
    #[error("the folder of Space `{space}` ({path}) can't be read: {source}")]
    SpaceFolder {
        space: String,
        path: String,
        source: std::io::Error,
    },
}

fn spaces_to_give(found: &[String]) -> String {
    match found {
        [one] => format!("Space `{one}`: give `space: \"{one}\"`"),
        many => format!(
            "Spaces {}: give `space` as one of them",
            many.iter()
                .map(|s| format!("`{s}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

impl CardFilter {
    pub fn matches(&self, card: &Card, today: Date) -> bool {
        let eq = |want: &Option<String>, got: Option<&str>| {
            want.as_deref().is_none_or(|w| Some(w) == got)
        };
        eq(&self.status, Some(&card.status))
            && eq(&self.project, card.project.as_deref())
            && eq(&self.agent, Some(&card.agent))
            && eq(&self.kind, card.kind.as_deref())
            && self.priority.is_none_or(|p| card.priority == Some(p))
            && self.done.is_none_or(|range| range.matches(card, today))
            && self.personal.is_none_or(|p| card.personal() == p)
    }
}

impl DoneRange {
    fn matches(self, card: &Card, today: Date) -> bool {
        self.includes(card.done, card.done_date, today)
    }

    /// Whether something done (or not) with Done date `date` is in this range.
    pub fn includes(self, done: bool, date: Option<Date>, today: Date) -> bool {
        let monday = week_start(today);
        let last_monday = monday.saturating_sub(jiff::Span::new().days(7));
        match self {
            DoneRange::Open => !done,
            DoneRange::All => done,
            DoneRange::ThisWeek => done && date.is_some_and(|d| d >= monday),
            DoneRange::LastWeek => done && date.is_some_and(|d| d >= last_monday && d < monday),
        }
    }
}

/// Monday of `today`'s week.
fn week_start(today: Date) -> Date {
    let back = i64::from(today.weekday().to_monday_zero_offset());
    today.saturating_sub(jiff::Span::new().days(back))
}

/// Sorts Cards with a priority first (1, 2, 3), keeping file order otherwise.
fn sort(cards: &mut [Card]) {
    cards.sort_by_key(|c| c.priority.unwrap_or(u8::MAX));
}

impl crate::spaces::Space {
    /// Every Card in this Space that `filter` matches; `today` places "this
    /// week". Hidden files and folders are skipped.
    pub fn cards(&self, filter: &CardFilter, today: Date) -> Result<Vec<Card>, CardError> {
        let mut cards = self.unsorted_cards(filter, today)?;
        sort(&mut cards);
        Ok(cards)
    }

    fn unsorted_cards(&self, filter: &CardFilter, today: Date) -> Result<Vec<Card>, CardError> {
        let pages = self
            .page_paths("")
            .map_err(|source| CardError::SpaceFolder {
                space: self.name().to_string(),
                path: self.path().display().to_string(),
                source,
            })?;
        Ok(pages
            .into_iter()
            .filter_map(|path| {
                let text = std::fs::read_to_string(self.path().join(&path)).ok()?;
                Some(parse(self.name(), &path, &text))
            })
            .flatten()
            .filter(|c| filter.matches(c, today))
            .collect())
    }
}

impl crate::spaces::Spaces {
    /// Every Card in every Space that `filter` matches, Spaces in config
    /// order. Spaces whose folder doesn't exist are skipped.
    pub fn cards(&self, filter: &CardFilter, today: Date) -> Result<Vec<Card>, CardError> {
        let mut cards = Vec::new();
        for space in self.list() {
            if space.path().is_dir() {
                cards.extend(space.unsorted_cards(filter, today)?);
            }
        }
        sort(&mut cards);
        Ok(cards)
    }
}

/// A change to one Card. Fields left `None` (or out of the JSON the app
/// sends) stay as they are.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CardEdit {
    pub status: Option<CardStatus>,
    pub priority: Option<u8>,
    pub done: Option<bool>,
    /// Sets `[due: …]` (pushing a todo to tomorrow; not from the app's JSON).
    #[serde(skip)]
    pub due: Option<Date>,
}

/// A Card after [`Space::set_card`](crate::spaces::Space::set_card): the
/// Card as it is now, and the write.
#[derive(Debug, Clone)]
pub struct EditedCard {
    pub card: Card,
    pub written: Written,
}

impl Card {
    /// The Card's id: `<path>:<line>:<hash of the line>`. Edits by id fail if
    /// the line has changed since the Card was read.
    pub fn id(&self) -> String {
        format!("{}:{}:{:08x}", self.path, self.line, line_hash(&self.text))
    }
}

/// FNV-1a: a short fingerprint of a line, to notice it changed.
pub(crate) fn line_hash(line: &str) -> u32 {
    line.bytes().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

pub(crate) struct CardId<'a> {
    pub(crate) path: &'a str,
    pub(crate) line: usize,
    pub(crate) hash: u32,
}

impl<'a> CardId<'a> {
    pub(crate) fn parse(id: &'a str) -> Result<Self, CardError> {
        let bad = || CardError::BadId { id: id.to_string() };
        let mut parts = id.rsplitn(3, ':');
        let hash = parts.next().ok_or_else(bad)?;
        let line = parts.next().ok_or_else(bad)?;
        let path = parts.next().ok_or_else(bad)?;
        Ok(Self {
            path,
            line: line.parse().map_err(|_| bad())?,
            hash: u32::from_str_radix(hash, 16).map_err(|_| bad())?,
        })
    }
}

impl crate::spaces::Space {
    /// Applies `edit` to the Card with id `id` (see [`Card::id`]), rewriting
    /// only its line. Ticking adds `[done: <today>]`; unticking removes it.
    /// Fails, changing nothing, if the line is no longer what was read.
    /// Returns the Card as it is now (with its new id).
    pub fn set_card(
        &self,
        id: &str,
        edit: &CardEdit,
        by: Author,
        today: Date,
    ) -> Result<EditedCard, CardError> {
        if let Some(priority) = edit.priority.filter(|p| !(1..=3).contains(p)) {
            return Err(CardError::BadPriority { value: priority });
        }
        if *edit == CardEdit::default() {
            return Err(CardError::NothingToChange);
        }
        let id = CardId::parse(id)?;
        let page = self.read(id.path)?;
        let mut doc = Document::parse(page.text());
        let changed = || CardError::Changed {
            page: page.path().to_string(),
            line: id.line,
        };
        let card = parse(self.name(), page.path(), page.text())
            .into_iter()
            .find(|c| c.line == id.line)
            .ok_or_else(changed)?;
        if line_hash(&card.text) != id.hash {
            return Err(changed());
        }
        if card.round.is_some() {
            return Err(CardError::GrillRound {
                page: page.path().to_string(),
            });
        }
        let body_line = doc
            .body_lines()
            .into_iter()
            .find(|l| l.number == id.line)
            .expect("a Card is on a body line");
        let line = card.text.clone();
        let mut new = line;
        if let Some(status) = edit.status {
            new = set_attribute(&new, "status", status.as_str());
        }
        if let Some(priority) = edit.priority {
            new = set_attribute(&new, "priority", &priority.to_string());
        }
        if let Some(due) = edit.due {
            new = set_attribute(&new, "due", &due.to_string());
        }
        match edit.done {
            Some(true) if !card.done => {
                new = set_mark(&new, 'x');
                new = set_attribute(&new, "done", &today.to_string());
            }
            Some(false) if card.done => {
                new = set_mark(&new, ' ');
                new = remove_attribute(&new, "done");
            }
            _ => {}
        }
        doc.replace_line(body_line.line, &new);
        let written = self.save(page.path(), page.text(), doc.as_str(), by)?;
        let card = parse(self.name(), page.path(), doc.as_str())
            .into_iter()
            .find(|c| c.line == id.line)
            .expect("an edited Card keeps its line and its status");
        Ok(EditedCard { card, written })
    }
}

impl crate::spaces::Spaces {
    /// [`Space::set_card`](crate::spaces::Space::set_card) in Space `space`
    /// (`None`: the default). When the Card isn't there but is in other
    /// Spaces, the error names them.
    pub fn set_card(
        &self,
        space: Option<&str>,
        id: &str,
        edit: &CardEdit,
        by: Author,
        today: Date,
    ) -> Result<EditedCard, CardError> {
        let target = self.get(space).map_err(PageError::from)?;
        match target.set_card(id, edit, by, today) {
            Err(e @ (CardError::Changed { .. } | CardError::Page(PageError::NotFound { .. }))) => {
                let found: Vec<String> = self
                    .list()
                    .iter()
                    .filter(|s| *s != target && s.has_card(id))
                    .map(|s| s.name().to_string())
                    .collect();
                if found.is_empty() {
                    Err(e)
                } else {
                    Err(CardError::OtherSpace {
                        id: id.to_string(),
                        space: target.name().to_string(),
                        found,
                    })
                }
            }
            result => result,
        }
    }
}

impl crate::spaces::Space {
    /// Whether this Space has the Card with id `id`, its line unchanged.
    fn has_card(&self, id: &str) -> bool {
        let Ok(id) = CardId::parse(id) else {
            return false;
        };
        let Ok(page) = self.read(id.path) else {
            return false;
        };
        parse(self.name(), page.path(), page.text())
            .iter()
            .any(|c| c.line == id.line && line_hash(&c.text) == id.hash)
    }
}

/// A task line after [`Space::toggle_task`](crate::spaces::Space::toggle_task).
#[derive(Debug, Clone)]
pub struct ToggledTask {
    /// The box is now ticked.
    pub done: bool,
    /// The whole Page's text as written.
    pub text: String,
    pub written: Written,
}

impl crate::spaces::Space {
    /// Ticks or unticks the task on 1-based line `line` of the Page at
    /// `path`, which must still read `expected`. A Card is ticked as
    /// [`set_card`](Self::set_card) does (adding or removing its Done date);
    /// any other task line only has its box changed. Only that line changes.
    /// A grill round's questions are refused: they are answered.
    pub fn toggle_task(
        &self,
        path: &str,
        line: usize,
        expected: &str,
        by: Author,
        today: Date,
    ) -> Result<ToggledTask, CardError> {
        let page = self.read(path)?;
        let page_path = page.path().to_string();
        let mut doc = Document::parse(page.text());
        let body_line = doc
            .body_lines()
            .into_iter()
            .find(|l| l.number == line && !l.in_code);
        let task = body_line.and_then(|l| Task::parse(doc.line_text(l.line)));
        let (Some(body_line), Some(task)) = (body_line, task) else {
            return Err(CardError::NotATask {
                page: page_path,
                line,
            });
        };
        let text = doc.line_text(body_line.line).to_string();
        if text != expected {
            return Err(CardError::Changed {
                page: page_path,
                line,
            });
        }
        if task.indent == 0 && grill::round_of(&doc).is_some() {
            return Err(CardError::GrillRound { page: page_path });
        }
        let card = parse(self.name(), &page_path, page.text())
            .into_iter()
            .find(|c| c.line == line && c.round.is_none());
        if let Some(card) = card {
            let edit = CardEdit {
                done: Some(!card.done),
                ..Default::default()
            };
            let edited = self.set_card(&card.id(), &edit, by, today)?;
            let text = self.read(&page_path)?.text().to_string();
            return Ok(ToggledTask {
                done: edited.card.done,
                text,
                written: edited.written,
            });
        }
        let new = set_mark(&text, if task.ticked { ' ' } else { 'x' });
        doc.replace_line(body_line.line, &new);
        let written = self.save(&page_path, page.text(), doc.as_str(), by)?;
        Ok(ToggledTask {
            done: !task.ticked,
            text: doc.into_string(),
            written,
        })
    }
}

/// Sets `[key: value]` on a task line: replaces the value of the first one
/// in place, or appends the attribute at the end of the line.
pub(crate) fn set_attribute(line: &str, key: &str, value: &str) -> String {
    let task = Task::parse(line).expect("a task line");
    match task.attributes(line).into_iter().find(|a| a.key == key) {
        Some(a) => {
            let inner = &line[a.range.start + 1..a.range.end - 1];
            let after_colon = inner.find(':').map_or(0, |c| c + 1);
            let lead = inner[after_colon..].len() - inner[after_colon..].trim_start().len();
            let value_start = a.range.start + 1 + after_colon + lead;
            let value_end = value_start + a.value.len();
            format!("{}{value}{}", &line[..value_start], &line[value_end..])
        }
        None if line.ends_with([' ', '\t']) => format!("{line}[{key}: {value}]"),
        None => format!("{line} [{key}: {value}]"),
    }
}

/// Removes the first `[key: …]` from a task line, with one space before it.
fn remove_attribute(line: &str, key: &str) -> String {
    let task = Task::parse(line).expect("a task line");
    match task.attributes(line).into_iter().find(|a| a.key == key) {
        Some(a) => {
            let start = if line[..a.range.start].ends_with(' ') {
                a.range.start - 1
            } else {
                a.range.start
            };
            format!("{}{}", &line[..start], &line[a.range.end..])
        }
        None => line.to_string(),
    }
}

/// Sets the box's mark: `x` ticks, a space unticks.
pub(crate) fn set_mark(line: &str, mark: char) -> String {
    let task = Task::parse(line).expect("a task line");
    if line[task.mark..].starts_with(mark) {
        return line.to_string();
    }
    format!("{}{mark}{}", &line[..task.mark], &line[task.mark + 1..])
}

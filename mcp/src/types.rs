//! The tools' arguments and results, as the client sees them (their
//! JSON schemas come from these types).

use slate_core::cards::{Card, DoneRange};
use slate_core::grill_wait::{WaitOutcome, WaitResult};
use slate_core::page_cards::PageCard;
use slate_core::pages::{Author, Written};
use slate_core::spaces::McpAccess;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The `spaces` tool's result.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SpacesList {
    /// Name of the default Space, used when a tool's `space` is left out.
    pub default: String,
    pub spaces: Vec<SpaceInfo>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SpaceInfo {
    pub name: String,
    /// Absolute path of the Space folder.
    pub path: String,
    pub default: bool,
    /// What `slate mcp` may do in the Space: `read-write`, or `read-only` (every tool that writes refuses).
    pub mcp: Access,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Access {
    ReadWrite,
    ReadOnly,
}

impl From<McpAccess> for Access {
    fn from(access: McpAccess) -> Self {
        match access {
            McpAccess::ReadWrite => Self::ReadWrite,
            McpAccess::ReadOnly => Self::ReadOnly,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadArgs {
    /// The Page: a Space-relative path (`plans/v1/plan.md`; the `.md` may be left out, as in links), a Page UID (`k3f9x2qa`) or a `slate://` link.
    pub path: String,
    /// Space name (see `spaces`). Leave out for the default Space, or the Space a link names.
    pub space: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WriteArgs {
    /// The Page: a Space-relative path (`.md` optional), a Page UID or a `slate://` link. Missing folders are created.
    pub path: String,
    /// The whole new text of the Page.
    pub text: String,
    /// Space name (see `spaces`). Leave out for the default Space, or the Space a link names.
    pub space: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditArgs {
    /// The Page: a Space-relative path (`.md` optional), a Page UID or a `slate://` link.
    pub path: String,
    /// Text to replace. Must be in the Page exactly once, matching exactly.
    pub old: String,
    /// Replacement text.
    pub new: String,
    /// Space name (see `spaces`). Leave out for the default Space, or the Space a link names.
    pub space: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TasksArgs {
    /// Space name (see `spaces`). Leave out to list tasks from every Space.
    pub space: Option<String>,
    /// `awaiting-you`, `in-progress`, `blocked` or `todo` (other values written in files match as written).
    pub status: Option<String>,
    /// Project slug, e.g. `aeris`.
    pub project: Option<String>,
    /// Agent name, e.g. `claude`.
    pub agent: Option<String>,
    /// Kind, e.g. `plan`, `spec`, `ticket`, `grill`, `review`.
    pub kind: Option<String>,
    /// 1 (top), 2 or 3 (low).
    pub priority: Option<u8>,
    /// Open or done tasks: `open`, `this-week` (done since Monday), `last-week`, or `done` (all done). Leave out for both.
    pub done: Option<DoneArg>,
    /// true: only the user's personal todos (tasks on the Space's `todo.md`, or with status `todo`); false: only agent tasks. Leave out for both.
    pub personal: Option<bool>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum DoneArg {
    Open,
    ThisWeek,
    LastWeek,
    Done,
}

impl From<DoneArg> for DoneRange {
    fn from(d: DoneArg) -> Self {
        match d {
            DoneArg::Open => DoneRange::Open,
            DoneArg::ThisWeek => DoneRange::ThisWeek,
            DoneArg::LastWeek => DoneRange::LastWeek,
            DoneArg::Done => DoneRange::All,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TasksResult {
    pub tasks: Vec<TaskInfo>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TaskInfo {
    /// Pass to `set_task` (with `space`). Changes when the task's line changes.
    pub id: String,
    pub space: String,
    pub path: String,
    /// 1-based line number in the Page.
    pub line: usize,
    pub title: String,
    /// The box is ticked.
    pub done: bool,
    pub status: String,
    pub project: Option<String>,
    pub kind: Option<String>,
    pub agent: String,
    pub priority: Option<u8>,
    /// `YYYY-MM-DD`, when ticked with a Done date.
    pub done_date: Option<String>,
    /// A personal todo (on `todo.md`, or with status `todo`) rather than an agent task.
    pub personal: bool,
    /// `YYYY-MM-DD`: the day a todo is for (`[due: …]`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    /// On `todo.md`: the heading the todo is under.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Every `[key: value]` on the line, as written.
    pub attributes: BTreeMap<String, String>,
    /// For a grill round's task: its open and total question counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<RoundCountInfo>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RoundCountInfo {
    pub open: usize,
    pub total: usize,
}

impl From<Card> for TaskInfo {
    fn from(c: Card) -> Self {
        let personal = c.personal();
        Self {
            id: c.id(),
            space: c.space,
            path: c.path,
            line: c.line,
            title: c.title,
            done: c.done,
            status: c.status,
            project: c.project,
            kind: c.kind,
            agent: c.agent,
            priority: c.priority,
            done_date: c.done_date.map(|d| d.to_string()),
            personal,
            due: c.due.map(|d| d.to_string()),
            group: c.group,
            attributes: c.attributes.into_iter().collect(),
            round: c.round.map(|r| RoundCountInfo {
                open: r.open,
                total: r.total,
            }),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CardsArgs {
    /// Space name (see `spaces`). Leave out to list cards from every Space.
    pub space: Option<String>,
    /// The Board column: `awaiting-you`, `todo`, `doing`, `blocked` or `done`.
    pub status: Option<String>,
    /// Project slug, e.g. `aeris`.
    pub project: Option<String>,
    /// Kind: `plan`, `spec`, `ticket`, `grill`, or another Page `type:`.
    pub kind: Option<String>,
    /// Also list the tickets the Board counts on their plan's card (in To do
    /// or Done) rather than showing as their own (`rolled_up: true` on each).
    pub rolled_up: Option<bool>,
    /// Deprecated: a task filter from before `tasks` (see `tasks`). Given
    /// (or `priority`, `done` or `personal`; `status` alone never), `cards`
    /// lists tasks, as `tasks` does, under `cards`.
    pub agent: Option<String>,
    /// Deprecated: a task filter (see `agent`).
    pub priority: Option<u8>,
    /// Deprecated: a task filter (see `agent`).
    pub done: Option<DoneArg>,
    /// Deprecated: a task filter (see `agent`).
    pub personal: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CardsResult {
    pub cards: Vec<CardOrTask>,
}

/// A card; or, for `cards` called the old way (deprecated), a task.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum CardOrTask {
    Card(CardInfo),
    Task(TaskInfo),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CardInfo {
    pub space: String,
    /// Space-relative path: pass it to `set_page` (with `space`).
    pub path: String,
    /// The Page's first `# ` heading, else its file name.
    pub title: String,
    /// The Board column, from the frontmatter `status:`: `awaiting-you`, `todo`, `doing`, `blocked` or `done`.
    pub column: String,
    /// The Page's `type:` (`grill-round` as `grill`).
    pub kind: Option<String>,
    pub project: Option<String>,
    pub agent: String,
    pub priority: Option<u8>,
    /// Frontmatter `status:` as written.
    pub status: Option<String>,
    /// Its stage (a plan's `draft`/`grilling`/`grilled`/`specced`, a spec's `draft`/`ready`): frontmatter `stage:`, else an old `state:`'s. Never its column.
    pub stage: Option<String>,
    /// `YYYY-MM-DD`: frontmatter `done:`.
    pub done_date: Option<String>,
    /// Open and total task lines (a grill round: its questions).
    pub progress: RoundCountInfo,
    /// For a grill round: its open and total questions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<RoundCountInfo>,
    /// In Awaiting you: the one thing the user does, e.g. `{ kind: answer, label: "Answer 3 questions" }`
    /// (kinds: `answer`, `approve`, `review`, `open`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<ActionInfo>,
    /// A ticket's, grill round's or spec's plan: its `plan.md` path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// A plan's tickets: open (not Done) and total, and each.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tickets: Option<RollupInfo>,
    /// Counted on its plan's card rather than shown on the Board as its own.
    pub rolled_up: bool,
    /// `YYYY-MM-DD`: frontmatter `since:`, the day it entered its column.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// While Blocked: why (frontmatter `blocked_reason:`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked_reason: Option<String>,
    /// While Doing: the computer that builds it (frontmatter `building:`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub building: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ActionInfo {
    /// `answer`, `approve`, `review` or `open`.
    pub kind: String,
    pub label: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RollupInfo {
    pub open: usize,
    pub total: usize,
    pub tickets: Vec<RolledTicketInfo>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RolledTicketInfo {
    pub path: String,
    pub id: String,
    pub title: String,
    pub stage: Option<String>,
    /// Its Board column.
    pub column: String,
    /// Where its plan's card lists it: `doing`, `awaiting-you`, `next`,
    /// `blocked` or `done` (the list is in that order, then priority, then id).
    pub group: String,
    pub priority: Option<u8>,
    /// The plan's tickets it waits on that are not yet in Done.
    pub blocked_by: Vec<String>,
}

impl From<PageCard> for CardInfo {
    fn from(c: PageCard) -> Self {
        Self {
            column: c.column.as_str().to_string(),
            space: c.space,
            path: c.path,
            title: c.title,
            kind: c.kind,
            project: c.project,
            agent: c.agent,
            priority: c.priority,
            status: c.status,
            stage: c.stage,
            done_date: c.done_date.map(|d| d.to_string()),
            since: c.since.map(|d| d.to_string()),
            blocked_reason: c.blocked_reason.map(String::from),
            building: c.building.map(|claim| claim.computer),
            progress: RoundCountInfo {
                open: c.progress.open,
                total: c.progress.total,
            },
            round: c.round.map(|r| RoundCountInfo {
                open: r.open,
                total: r.total,
            }),
            action: c.action.map(|a| ActionInfo {
                kind: serde_json::to_value(a.kind)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default(),
                label: a.label,
            }),
            plan: c.plan,
            tickets: c.tickets.map(|r| RollupInfo {
                open: r.open,
                total: r.total,
                tickets: r
                    .tickets
                    .into_iter()
                    .map(|t| RolledTicketInfo {
                        path: t.path,
                        id: t.id,
                        title: t.title,
                        stage: t.stage,
                        column: t.column.as_str().to_string(),
                        group: serde_json::to_value(t.group)
                            .ok()
                            .and_then(|v| v.as_str().map(str::to_string))
                            .unwrap_or_default(),
                        priority: t.priority,
                        blocked_by: t.blocked_by,
                    })
                    .collect(),
            }),
            rolled_up: c.rolled_up,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetPageArgs {
    /// The Page: a Space-relative path (`.md` optional), a Page UID or a `slate://` link.
    pub path: String,
    /// Space name (see `spaces`). Leave out for the default Space, or the Space a link names.
    pub space: Option<String>,
    /// Move it to this Board column (its `status:`): `awaiting-you`, `todo`, `doing`, `blocked` or `done`.
    pub status: Option<String>,
    /// 1 (top), 2 or 3 (low): frontmatter `priority:`.
    pub priority: Option<u8>,
    /// true moves it to Done (adding today's `done:`); false moves it out of Done, to To do.
    pub done: Option<bool>,
    /// With `status: blocked`: why, in one line, written as `blocked_reason:` and shown on the card ("blocked 3d: <reason>"). Ignored for any other status; leaving Blocked removes it.
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetPageResult {
    #[serde(flatten)]
    pub written: WriteResult,
    /// The card as it is now.
    pub card: CardInfo,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetTaskArgs {
    /// The task's `id` from `tasks`.
    pub id: String,
    /// The task's Space (its `space` from `tasks`). Leave out for the default Space.
    pub space: Option<String>,
    /// `awaiting-you`, `in-progress`, `blocked` or `todo` (a personal todo).
    pub status: Option<String>,
    /// 1 (top), 2 or 3 (low).
    pub priority: Option<u8>,
    /// true ticks the task and adds today's Done date; false unticks it and removes the date.
    pub done: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetTaskResult {
    #[serde(flatten)]
    pub written: WriteResult,
    /// The task as it is now (with its new `id`).
    pub task: TaskInfo,
}

/// `set_card`'s result (deprecated): `set_task`'s, the task under `card`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SetCardResult {
    #[serde(flatten)]
    pub written: WriteResult,
    /// The task as it is now (with its new `id`).
    pub card: TaskInfo,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AnswerGrillArgs {
    /// The grill round Page: a Space-relative path (`plans/v1/grill/round-01.md`, `.md` optional), a Page UID or a `slate://` link.
    pub path: String,
    /// The question: `Q3` (or `3`).
    pub question: String,
    /// The user's own answer. Leave out to accept the question's suggestion.
    pub answer: Option<String>,
    /// Space name (see `spaces`). Leave out for the default Space, or the Space a link names.
    pub space: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AnswerGrillResult {
    #[serde(flatten)]
    pub written: WriteResult,
    pub round: RoundInfo,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RoundInfo {
    /// `awaiting-you`, or `answered` once every question is ticked.
    pub status: String,
    pub open: usize,
    pub total: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchArgs {
    /// Words to find (every one must match, in any case). `"a phrase"` matches the words together, `-word` or `-"a phrase"` leaves Pages with it out, `title:word` and `path:word` look only in the title or path; `TICK-013` matches as a phrase.
    pub query: String,
    /// Space name (see `spaces`). Leave out for the default Space.
    pub space: Option<String>,
    /// `text` (full-text, the default) or `semantic`: Pages closest in meaning to the query (a sentence or a few words), ranked by a local embedding model. Semantic search is off until the user turns it on in slate's Settings; while off, this mode returns an error saying so.
    pub mode: Option<SearchMode>,
    /// The most hits to return, best first (default 20, at most 100). `total` counts them all.
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SearchMode {
    Text,
    Semantic,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SearchInfo {
    pub space: String,
    /// How many Pages matched in all.
    pub total: usize,
    /// The best matches first.
    pub hits: Vec<SearchHitInfo>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SearchHitInfo {
    /// Space-relative path: pass to `read`.
    pub path: String,
    /// The Page's first `# ` heading, else its file name.
    pub title: String,
    /// The 1-based line of `snippet`.
    pub line: usize,
    /// The line that best shows the match (a long one cut, with `…`).
    pub snippet: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ResolveArgs {
    /// The Page: a Space-relative path (`.md` optional), a Page UID (`k3f9x2qa`) or a `slate://` link.
    pub path: String,
    /// Space name (see `spaces`). Leave out for the default Space, or the Space a link names; a bare UID without `space` is searched in every Space.
    pub space: Option<String>,
    /// Like "Copy link" in the app: give the Page a `uid:` if it has none, so `link` is the stable `slate://<space>/page/<uid>`. Writes the Page the first time.
    #[serde(default)]
    pub copy_link: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ResolveResult {
    pub space: String,
    /// Space-relative path, e.g. `plans/v1/plan.md`.
    pub path: String,
    /// The Page's name: its path without `.md` (what `[[wiki links]]` use).
    pub name: String,
    /// The Page UID (frontmatter `uid:`), if it has one.
    pub uid: Option<String>,
    /// `slate://<space>/page/<uid>` when the Page has a UID (survives renames), otherwise `slate://<space>/open/<path>`.
    pub link: String,
    /// False when the path names no Page yet.
    pub exists: bool,
    /// True when this call added the `uid:` (`copy_link`).
    pub uid_added: bool,
    /// Who the `uid:` write is recorded as, when this call added it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<By>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TemplatesArgs {
    /// Space name (see `spaces`). Leave out for the default Space.
    pub space: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TemplatesResult {
    pub templates: Vec<TemplateInfo>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TemplateInfo {
    /// Pass to `create_from_template` (case doesn't matter).
    pub name: String,
    /// `built-in`, or `space` for a Page in the Space's `templates/` folder (which overrides a built-in of the same name).
    pub source: String,
    /// The template Page's path, for a Space template.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The `type:` of Pages made from it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_type: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateFromTemplateArgs {
    /// Template name from `templates`, e.g. `Ticket` or `Grill round` (case doesn't matter).
    pub template: String,
    /// The new Page's title: fills `{{title}}` and names the file `<title>.md`.
    pub title: String,
    /// Project slug: fills `{{project}}` (empty when left out).
    pub project: Option<String>,
    /// Other placeholders to fill, e.g. `{"id": "TICK-003", "plan": "2026-01-14-auth", "round": "2", "spec": "SPEC-001", "branch": "main"}`. `{{date}}` is always today.
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    /// Where to create it: a Space-relative `.md` path, or a folder to put `<title>.md` in. Leave out for the Space's Inbox (`inbox/`, or `Inbox/` when only that exists).
    pub path: Option<String>,
    /// Space name (see `spaces`). Leave out for the default Space.
    pub space: Option<String>,
}

/// The `write` and `edit` tools' result.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WriteResult {
    pub space: String,
    pub path: String,
    /// Who the write is recorded as: `"user"`, `"slate"` or `{"agent": name}`.
    pub by: By,
    /// True when the write made a new Page.
    pub created: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum By {
    User,
    Agent(String),
    Slate,
}

impl From<Written> for WriteResult {
    fn from(w: Written) -> Self {
        Self {
            space: w.space().to_string(),
            path: w.path().to_string(),
            by: match w.by() {
                Author::User => By::User,
                Author::Agent(name) => By::Agent(name.clone()),
                Author::Slate => By::Slate,
            },
            created: w.created(),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WaitArgs {
    /// The grill round Page: a Space-relative path (`.md` optional), a Page UID or a `slate://` link.
    pub path: String,
    /// Space name (see `spaces`). Leave out for the default Space, or the Space a link names.
    pub space: Option<String>,
    /// Give up after this many seconds (default 240, at most 1800) with outcome `timeout`; call again to keep waiting.
    pub timeout_seconds: Option<u64>,
    /// `all` (default): wait until every question is answered; `any`: until any question is. A rephrase request always ends the wait.
    pub until: Option<UntilArg>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum UntilArg {
    All,
    Any,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct WaitInfo {
    /// `answered`, `rephrase`, `changed` (with `until: any`) or `timeout` (call again).
    pub outcome: String,
    pub open: usize,
    pub total: usize,
    /// Every answered question.
    pub answers: Vec<WaitAnswerInfo>,
    /// Questions answered while waiting.
    pub newly_answered: Vec<String>,
    /// Questions with a `rephrase:` line: reword them and remove the line.
    pub rephrase: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct WaitAnswerInfo {
    pub id: String,
    pub question: String,
    /// The user's answer, or the suggestion when it was accepted.
    pub answer: String,
    pub accepted: bool,
}

impl From<WaitResult> for WaitInfo {
    fn from(r: WaitResult) -> Self {
        Self {
            outcome: match r.outcome {
                WaitOutcome::Answered => "answered",
                WaitOutcome::Rephrase => "rephrase",
                WaitOutcome::Changed => "changed",
                WaitOutcome::Timeout => "timeout",
            }
            .to_string(),
            open: r.open,
            total: r.total,
            answers: r
                .answers
                .into_iter()
                .map(|a| WaitAnswerInfo {
                    id: a.id,
                    question: a.question,
                    answer: a.answer,
                    accepted: a.accepted,
                })
                .collect(),
            newly_answered: r.newly_answered,
            rephrase: r.rephrase,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StartRunArgs {
    /// The Page the step is for, as the prompt gives it: a `slate://` link.
    pub page: String,
    /// `grill`, `spec`, `tickets`, `build`, `pickup` or `triage`.
    pub step: String,
    /// The commit this computer's copy must have, as the prompt gives it. Leave out when it gives none.
    pub commit: Option<String>,
    /// The claim the ticket must carry, as the prompt gives it. Leave out when it gives none.
    pub claim: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct StartRunInfo {
    /// The Space the Page is in: the `space` other tools take.
    pub space: String,
    /// The Space's folder on this computer.
    pub folder: String,
    /// The Page's Space-relative path.
    pub path: String,
    /// The skill to read and follow.
    pub skill: String,
    /// The skill's argument: the Page's file on this computer.
    pub argument: String,
    /// The slug of the Page's project; `null` outside a project.
    pub project: Option<String>,
    /// The project's repo folder on this computer; `null` when slate doesn't
    /// know one here.
    pub repo: Option<String>,
    /// The project's base branch; `null` when the Space doesn't name one.
    pub base_branch: Option<String>,
    /// `trunk` or `stacked`; `null` when the Space's project map doesn't
    /// have the project.
    pub flow: Option<String>,
    /// slate's version on this computer.
    pub version: String,
}

impl From<slate_core::start_run::Started> for StartRunInfo {
    fn from(s: slate_core::start_run::Started) -> Self {
        Self {
            space: s.space,
            folder: s.folder.display().to_string(),
            path: s.path,
            skill: s.skill.display().to_string(),
            argument: s.argument.display().to_string(),
            project: s.project,
            repo: s.repo.map(|repo| repo.display().to_string()),
            base_branch: s.base_branch,
            flow: s.flow.map(|flow| flow.name().to_string()),
            version: s.version.to_string(),
        }
    }
}

//! slate-mcp: the `slate mcp` stdio server, a thin layer over slate-core.
//! Each tool loads what it needs from slate-core on every call, so edits to
//! the Spaces config are seen without restarting the server.

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{Json, Peer, RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

use slate_core::cards::{Card, CardEdit, CardFilter, DoneRange};
use slate_core::clock::Clock;
use slate_core::pages::{Author, Written};
use slate_core::spaces::{Space, Spaces, SpacesConfig};

/// Runs the MCP server on stdin/stdout until the client disconnects.
pub async fn serve_stdio(
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
) -> Result<(), Box<dyn std::error::Error>> {
    let service = SlateServer::new(config, clock)
        .serve(rmcp::transport::stdio())
        .await?;
    service.waiting().await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SlateServer {
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
    tool_router: ToolRouter<Self>,
}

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
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadArgs {
    /// Space-relative path of the Page, ending in `.md`, e.g. `plans/v1/plan.md`.
    pub path: String,
    /// Space name (see `spaces`). Leave out for the default Space.
    pub space: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WriteArgs {
    /// Space-relative path of the Page, ending in `.md`. Missing folders are created.
    pub path: String,
    /// The whole new text of the Page.
    pub text: String,
    /// Space name (see `spaces`). Leave out for the default Space.
    pub space: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditArgs {
    /// Space-relative path of the Page, ending in `.md`.
    pub path: String,
    /// Text to replace. Must be in the Page exactly once, matching exactly.
    pub old: String,
    /// Replacement text.
    pub new: String,
    /// Space name (see `spaces`). Leave out for the default Space.
    pub space: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CardsArgs {
    /// Space name (see `spaces`). Leave out to list Cards from every Space.
    pub space: Option<String>,
    /// `awaiting-you`, `in-progress` or `blocked` (other values written in files match as written).
    pub status: Option<String>,
    /// Project slug, e.g. `aeris`.
    pub project: Option<String>,
    /// Agent name, e.g. `claude`.
    pub agent: Option<String>,
    /// Kind, e.g. `plan`, `spec`, `ticket`, `grill`, `review`.
    pub kind: Option<String>,
    /// 1 (top), 2 or 3 (low).
    pub priority: Option<u8>,
    /// Open or done Cards: `open`, `this-week` (done since Monday), `last-week`, or `done` (all done). Leave out for both.
    pub done: Option<DoneArg>,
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
pub struct CardsResult {
    pub cards: Vec<CardInfo>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CardInfo {
    /// Pass to `set_card` (with `space`). Changes when the Card's line changes.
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
    /// Every `[key: value]` on the line, as written.
    pub attributes: BTreeMap<String, String>,
    /// For a grill round's Card: its open and total question counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<RoundCountInfo>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RoundCountInfo {
    pub open: usize,
    pub total: usize,
}

impl From<Card> for CardInfo {
    fn from(c: Card) -> Self {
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
            attributes: c.attributes.into_iter().collect(),
            round: c.round.map(|r| RoundCountInfo {
                open: r.open,
                total: r.total,
            }),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetCardArgs {
    /// The Card's `id` from `cards`.
    pub id: String,
    /// The Card's Space (its `space` from `cards`). Leave out for the default Space.
    pub space: Option<String>,
    /// `awaiting-you`, `in-progress` or `blocked`.
    pub status: Option<String>,
    /// 1 (top), 2 or 3 (low).
    pub priority: Option<u8>,
    /// true ticks the Card and adds today's Done date; false unticks it and removes the date.
    pub done: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetCardResult {
    #[serde(flatten)]
    pub written: WriteResult,
    /// The Card as it is now (with its new `id`).
    pub card: Option<CardInfo>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AnswerGrillArgs {
    /// Space-relative path of the grill round Page, e.g. `plans/v1/grill/round-01.md`.
    pub path: String,
    /// The question: `Q3` (or `3`).
    pub question: String,
    /// The user's own answer. Leave out to accept the question's suggestion.
    pub answer: Option<String>,
    /// Space name (see `spaces`). Leave out for the default Space.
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

/// The connected agent, named by the client's `initialize` info.
fn agent(peer: &Peer<RoleServer>) -> Author {
    let name = peer
        .peer_info()
        .map(|info| info.client_info.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "unknown-agent".to_string());
    Author::Agent(name)
}

#[tool_router]
impl SlateServer {
    pub fn new(config: SpacesConfig, clock: Arc<dyn Clock>) -> Self {
        Self {
            config,
            clock,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "List the configured slate Spaces (name, folder path, which is the default). Other tools take an optional `space` name and use the default when it is left out."
    )]
    async fn spaces(&self) -> Result<Json<SpacesList>, String> {
        let spaces = self.config.load().map_err(|e| e.to_string())?;
        Ok(Json(SpacesList {
            default: spaces.default_space().name().to_string(),
            spaces: spaces
                .list()
                .iter()
                .map(|s| SpaceInfo {
                    name: s.name().to_string(),
                    path: s.path().display().to_string(),
                    default: s.is_default(),
                })
                .collect(),
        }))
    }

    #[tool(
        description = "Read a Page (a markdown file) by its Space-relative path, e.g. `plans/v1/plan.md`. Returns the Page's whole text."
    )]
    async fn read(&self, Parameters(args): Parameters<ReadArgs>) -> Result<String, String> {
        let spaces = self.load_spaces()?;
        let space = space(&spaces, args.space.as_deref())?;
        let page = space.read(&args.path).map_err(|e| e.to_string())?;
        Ok(page.text().to_string())
    }

    #[tool(
        description = "Write a whole Page by Space-relative path (`.md`), creating it and its folders if needed. Replaces any existing text; for a small change use `edit`."
    )]
    async fn write(
        &self,
        Parameters(args): Parameters<WriteArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<Json<WriteResult>, String> {
        let spaces = self.load_spaces()?;
        let space = space(&spaces, args.space.as_deref())?;
        let written = space
            .write(&args.path, &args.text, agent(&peer))
            .map_err(|e| e.to_string())?;
        Ok(Json(written.into()))
    }

    #[tool(
        description = "Edit a Page by replacing `old` with `new`. `old` must appear in the Page exactly once, matching exactly (whitespace included); include surrounding lines to make it unique."
    )]
    async fn edit(
        &self,
        Parameters(args): Parameters<EditArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<Json<WriteResult>, String> {
        let spaces = self.load_spaces()?;
        let space = space(&spaces, args.space.as_deref())?;
        let written = space
            .edit(&args.path, &args.old, &args.new, agent(&peer))
            .map_err(|e| e.to_string())?;
        Ok(Json(written.into()))
    }

    #[tool(
        description = "List Cards (task lines with a status) in one Space, or every Space when `space` is left out. Filter by status, project, agent, kind, priority and done (`open`, `this-week`, `last-week`, `done`). A grill round is one Card (kind `grill`) with open/total question counts; answer it with `answer_grill`. Cards with a priority come first."
    )]
    async fn cards(
        &self,
        Parameters(args): Parameters<CardsArgs>,
    ) -> Result<Json<CardsResult>, String> {
        let spaces = self.load_spaces()?;
        let filter = CardFilter {
            status: args.status,
            project: args.project,
            agent: args.agent,
            kind: args.kind,
            priority: args.priority,
            done: args.done.map(Into::into),
        };
        let today = self.clock.today();
        let cards = match args.space.as_deref() {
            Some(name) => space(&spaces, Some(name))?.cards(&filter, today),
            None => spaces.cards(&filter, today),
        }
        .map_err(|e| e.to_string())?;
        Ok(Json(CardsResult {
            cards: cards.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        description = "Change one Card by its `id` from `cards`: set `status` (awaiting-you, in-progress, blocked), `priority` (1-3), or `done` (true ticks it with today's Done date, false unticks it). Only the Card's line changes. Fails if the line changed since `cards` read it: list the Cards again. Grill round Cards change through `answer_grill`."
    )]
    async fn set_card(
        &self,
        Parameters(args): Parameters<SetCardArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<Json<SetCardResult>, String> {
        let spaces = self.load_spaces()?;
        let space = space(&spaces, args.space.as_deref())?;
        let edit = CardEdit {
            status: args.status,
            priority: args.priority,
            done: args.done,
        };
        let today = self.clock.today();
        let written = space
            .set_card(&args.id, &edit, agent(&peer), today)
            .map_err(|e| e.to_string())?;
        let line = args
            .id
            .rsplit(':')
            .nth(1)
            .and_then(|l| l.parse::<usize>().ok());
        let card = space
            .read(written.path())
            .ok()
            .and_then(|page| {
                slate_core::cards::parse(space.name(), page.path(), page.text())
                    .into_iter()
                    .find(|c| Some(c.line) == line)
            })
            .map(Into::into);
        Ok(Json(SetCardResult {
            written: written.into(),
            card,
        }))
    }

    #[tool(
        description = "Answer a question in a grill round Page. Leave out `answer` to accept the question's suggestion (ticks it); give `answer` to write it on the question's `answer:` line and tick it. When every question is ticked the round becomes `answered`."
    )]
    async fn answer_grill(
        &self,
        Parameters(args): Parameters<AnswerGrillArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<Json<AnswerGrillResult>, String> {
        let spaces = self.load_spaces()?;
        let space = space(&spaces, args.space.as_deref())?;
        let written = space
            .answer_grill(
                &args.path,
                &args.question,
                args.answer.as_deref(),
                agent(&peer),
                self.clock.today(),
            )
            .map_err(|e| e.to_string())?;
        let page = space.read(written.path()).map_err(|e| e.to_string())?;
        let round = slate_core::grill::parse_round(page.text())
            .ok_or_else(|| format!("`{}` is no longer a grill round", written.path()))?;
        Ok(Json(AnswerGrillResult {
            written: written.into(),
            round: RoundInfo {
                status: round.status.clone(),
                open: round.open(),
                total: round.questions.len(),
            },
        }))
    }

    fn load_spaces(&self) -> Result<Spaces, String> {
        self.config.load().map_err(|e| e.to_string())
    }
}

fn space<'a>(spaces: &'a Spaces, name: Option<&str>) -> Result<&'a Space, String> {
    spaces.get(name).map_err(|e| e.to_string())
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for SlateServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("slate", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "slate: read and edit the user's markdown Spaces. Start with `spaces` to see which Spaces exist. Pages are addressed by Space-relative path (`plans/v1/plan.md`): `read` one, `edit` it to change part of it, `write` to create or replace it. `cards` lists Cards (task lines with a status) across Spaces; `set_card` changes one Card's status, priority or done; `answer_grill` answers a grill round's question.",
            )
    }
}

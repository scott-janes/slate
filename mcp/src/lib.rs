//! slate-mcp: the `slate mcp` stdio server, a thin layer over slate-core.
//! Each tool loads what it needs from slate-core on every call, so edits to
//! the Spaces config are seen without restarting the server.

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{Json, Peer, RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use slate_core::pages::{Author, Written};
use slate_core::spaces::{Space, Spaces, SpacesConfig};

/// Runs the MCP server on stdin/stdout until the client disconnects.
pub async fn serve_stdio(config: SpacesConfig) -> Result<(), Box<dyn std::error::Error>> {
    let service = SlateServer::new(config)
        .serve(rmcp::transport::stdio())
        .await?;
    service.waiting().await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SlateServer {
    config: SpacesConfig,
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
    pub fn new(config: SpacesConfig) -> Self {
        Self {
            config,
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
                "slate: read and edit the user's markdown Spaces. Start with `spaces` to see which Spaces exist. Pages are addressed by Space-relative path (`plans/v1/plan.md`): `read` one, `edit` it to change part of it, `write` to create or replace it.",
            )
    }
}

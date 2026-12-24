//! slate-mcp: the `slate mcp` stdio server, a thin layer over slate-core.
//! Each tool loads what it needs from slate-core on every call, so edits to
//! the Spaces config are seen without restarting the server.

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{Json, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Serialize;
use slate_core::spaces::SpacesConfig;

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
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for SlateServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("slate", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "slate: read and edit the user's markdown Spaces. Start with `spaces` to see which Spaces exist.",
            )
    }
}

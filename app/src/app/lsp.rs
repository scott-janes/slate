//! Hover and go to definition in code reviews (`slate_core::lsp`): the
//! language servers of the review a window shows, and Settings' list of them.
//! The servers that run are the app's (`State::servers`), by window label.

use std::sync::Arc;

use slate_core::lsp::{CodeServers, Programs, ServerRow, Servers};
use slate_core::runner::CommandRunner;

use super::*;

/// Where the servers' programs are looked for: where the agents' are.
fn programs(env: &AgentEnv) -> Programs {
    Programs {
        home: env.home.clone(),
        path: env.path.clone(),
        extra: env.extra.clone(),
    }
}

/// The servers slate knows, and which of them are on this computer.
pub fn language_servers(config: &SpacesConfig, env: &AgentEnv) -> CommandResult<Vec<ServerRow>> {
    let settings = config.load_settings().map_err(message)?;
    Ok(slate_core::lsp::rows(
        &settings.code_review.servers,
        &programs(env),
    ))
}

impl WindowSpace<'_> {
    /// Starts the servers for the code review of the Page at `path`, which
    /// window `label` shows (its `whole` change or what is new); runs git.
    /// `turn`: from `servers`, when that was asked for.
    pub fn open_code_servers(
        &self,
        (label, turn): (&str, u64),
        path: &str,
        whole: bool,
        servers: &Arc<Servers>,
        env: &AgentEnv,
        runner: &dyn CommandRunner,
    ) -> CommandResult<CodeServers> {
        let settings = self.config.load_settings().map_err(message)?;
        let head = self.with(|space| {
            space
                .code_review_head(path, whole, self.config.home(), runner)
                .map_err(message)
        })?;
        Ok(servers.open(
            label,
            turn,
            &head,
            &settings.code_review.servers,
            &programs(env),
        ))
    }
}

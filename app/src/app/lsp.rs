//! Hover and go to definition in code reviews (`slate_core::lsp`): the
//! language servers of the review a window shows, and Settings' list of them.
//! The servers that run are the app's (`State::servers`), by window label. With
//! no checkout for them at the review's commit, slate makes one
//! (`Space::review_worktree`), which goes when the review is approved.

use std::sync::Arc;

use slate_core::lsp::{CodeServers, Programs, ServerRow, Servers};
use slate_core::runner::CommandRunner;
use slate_core::worktrees::WorktreeSweep;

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
    /// window `label` shows (its `whole` change or what is new); runs git, and
    /// makes the review's worktree if they need one.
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
        let (set, programs) = (&settings.code_review.servers, programs(env));
        let (head, why) = self.with(|space| {
            let mut head = space
                .code_review_head(path, whole, self.config.home(), runner)
                .map_err(message)?;
            let mut why = None;
            if head.checkout.is_none() && slate_core::lsp::has_server(&head, set, &programs) {
                match space.review_worktree(path, &head, runner) {
                    Ok(made) => head.checkout = made,
                    // The code is read all the same, without them.
                    Err(e) => why = Some(e),
                }
            }
            Ok((head, why))
        })?;
        Ok(CodeServers {
            no_checkout_why: why,
            ..servers.open(label, turn, &head, set, &programs)
        })
    }

    /// Removes the worktrees of the code review of the Page at `path`, now
    /// approved, once the servers in them are gone; runs git.
    pub fn remove_review_worktrees(
        &self,
        path: &str,
        servers: &Servers,
        runner: &dyn CommandRunner,
    ) -> CommandResult<WorktreeSweep> {
        self.with(|space| {
            space
                .remove_review_worktrees(path, self.config.home(), runner, |at| servers.leave(at))
                .map_err(message)
        })
    }
}

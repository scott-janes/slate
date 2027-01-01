//! A Build's claim on its ticket (`slate_core::claim`): made while the run
//! is prepared, once nothing here stands in its way and before anything is
//! written, and given back when the run doesn't start.

use super::*;
use crate::agent::{RunClaim, RunRecord, RunRequest};
use slate_core::claim::{CLAIM_WITHIN, Claimed, Past};

/// What a claim needs of the app.
#[derive(Clone, Copy)]
pub struct Claiming<'a> {
    /// What waits for auto-commit: committed first, so the claim is made on
    /// the newest there is here.
    pub history: &'a Mutex<AutoCommit>,
    pub today: Date,
}

impl<'a> WindowSpace<'a> {
    /// The same, claiming the tickets it builds. Without it no other
    /// computer is asked for anything.
    pub fn claiming(mut self, claiming: Claiming<'a>) -> Self {
        self.claiming = Some(claiming);
        self
    }

    /// Claims what a Build of the Page at `path` builds, or says why it may
    /// not start. One that couldn't ask the other computers is said once:
    /// the next tickets of the same run don't wait for them again.
    pub(super) fn claim_for(
        &self,
        space: &Space,
        path: &str,
        purpose: RunFor,
    ) -> CommandResult<RunClaim> {
        let past = match purpose {
            RunFor::SendAnswers => return Ok(RunClaim::default()),
            RunFor::NextStep | RunFor::TicketSession => Past::Nothing,
            RunFor::Worktree => Past::Others,
            RunFor::BuildAnyway => Past::Anything,
        };
        let (Some(claiming), false) = (&self.claiming, self.alone.get()) else {
            return Ok(RunClaim::default());
        };
        let settings = self.config.load_settings().map_err(message)?.history;
        let Some(ticket) = space
            .built_from(path)
            .filter(|_| space.auto_syncs(&settings))
        else {
            return Ok(RunClaim::default());
        };
        for flushed in claiming.history.locked().flush_space(space) {
            if let Err(e) = flushed.result {
                eprintln!("slate: can't commit in `{}`: {e}", flushed.space);
            }
        }
        let claimed = space
            .claim(&ticket, past, &settings, claiming.today, CLAIM_WITHIN)
            .map_err(message)?;
        Ok(match claimed {
            Claimed::NotShared => RunClaim::default(),
            Claimed::Unchecked(warning) => {
                self.alone.set(true);
                RunClaim {
                    made: None,
                    warning: Some(warning),
                }
            }
            Claimed::Made(made) => {
                if let Some(written) = &made.written {
                    self.wrote(written);
                }
                RunClaim {
                    made: Some(made),
                    warning: None,
                }
            }
        })
    }

    /// Gives a claim back: its run didn't start.
    pub(super) fn give_back(&self, claim: &RunClaim) {
        let Some(made) = &claim.made else { return };
        let given = self.with(|space| space.unclaim(made, CLAIM_WITHIN).map_err(message));
        match given {
            Ok(Some(written)) => self.wrote(&written),
            Ok(None) => {}
            Err(e) => eprintln!("slate: `{}` still says it is being built: {e}", made.path),
        }
    }

    /// Starts `req`, giving its claim back when that fails.
    pub fn launch(
        &self,
        req: RunRequest,
        start: impl FnOnce(RunRequest) -> CommandResult<RunRecord>,
    ) -> CommandResult<RunRecord> {
        let claim = req.claim.clone();
        start(req).inspect_err(|_| self.give_back(&claim))
    }
}

/// `space`, claiming the tickets it builds as the app does.
pub(super) fn claiming<'a>(space: WindowSpace<'a>, state: &'a State) -> WindowSpace<'a> {
    space.claiming(Claiming {
        history: &state.history,
        today: state.clock.today(),
    })
}

/// Runs `req`, with its warning as a toast.
pub(super) fn run_saying<R: tauri::Runtime>(
    emitter: &impl tauri::Emitter<R>,
    state: &State,
    req: RunRequest,
) -> CommandResult<RunRecord> {
    let (space, claim) = (req.space.clone(), req.claim.clone());
    let run = state.agents.run(req)?;
    if claim.made.is_some() {
        // The windows' ahead/behind badge.
        let _ = emitter.emit(HISTORY_EVENT, &space);
    }
    if let Some(text) = claim.warning {
        let event = crate::agent::AgentEvent::Notice { text, error: false };
        let _ = emitter.emit(AGENT_EVENT, event);
    }
    Ok(run)
}

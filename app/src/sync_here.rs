//! `slate pull [<space>]` and `slate push [<space>]`: a Space synced now
//! from a terminal, in the slate with no app (the app has Sync for it, and
//! knows which changes are the user's own).

use slate_core::history::{By, HistoryError};
use slate_core::spaces::{Space, SpacesConfig};

/// Takes in what the other computers sent, of the Space `name` (else the
/// default one).
pub fn pull(config: &SpacesConfig, name: Option<&str>) -> Result<String, String> {
    with(config, name, |space| {
        let name = space.name();
        let out = space.pull().map_err(|e| match e.is_passing() {
            true => format!(
                "{name} has edits here to a Page that changed elsewhere too: \
                 `slate push {name}` commits yours and puts them together"
            ),
            false => e.to_string(),
        })?;
        Ok(match out.pulled {
            true => format!("{name}: took in {}", commits(out.behind)),
            false => format!("{name} is up to date"),
        })
    })
}

/// Commits everything waiting in the Space `name` (else the default one),
/// takes in what the other computers sent, and sends it all. Pages an agent
/// wrote lately through slate go in as Claude's, others as changed outside.
pub fn push(config: &SpacesConfig, name: Option<&str>) -> Result<String, String> {
    with(config, name, |space| {
        let name = space.name();
        let now = slate_core::presence::now_seconds();
        let sessions = slate_core::presence::read_active(&config.presence_dir(), now);
        let by = |page: &str| {
            let wrote = sessions
                .iter()
                .flat_map(|s| &s.pages)
                .any(|t| t.space == name && t.path == page);
            if wrote { By::Claude } else { By::Outside }
        };
        let committed = space.commit_everything(by).map_err(|e| e.to_string())?;
        let out = space
            .sync()
            .map_err(|e| match (e.is_unreachable(), committed) {
                (true, 1..) => format!("{e}\nYour changes are committed here: push again later"),
                _ => e.to_string(),
            })?;
        let mut did = Vec::new();
        if committed > 0 {
            let s = if committed == 1 { "" } else { "s" };
            did.push(format!("committed {committed} file{s}"));
        }
        if out.pulled {
            did.push(format!("took in {}", commits(out.behind)));
        }
        if out.pushed {
            did.push("pushed".to_string());
        }
        Ok(match did.is_empty() {
            true => format!("{name} is up to date"),
            false => format!("{name}: {}", did.join(", ")),
        })
    })
}

fn with(
    config: &SpacesConfig,
    name: Option<&str>,
    work: impl FnOnce(&Space) -> Result<String, String>,
) -> Result<String, String> {
    let spaces = config.load().map_err(|e| e.to_string())?;
    let space = spaces.get(name).map_err(|e| e.to_string())?;
    if !space.has_remote() {
        return Err(HistoryError::NoRemote.to_string());
    }
    work(space)
}

fn commits(n: u32) -> String {
    match n {
        1 => "1 commit".to_string(),
        n => format!("{n} commits"),
    }
}

//! Syncing where no app is open to do it (a server): with `[history]
//! sync_without_app` on, the Spaces in `auto_sync_spaces` sync at start,
//! after each commit, every [`EVERY`] and at the end, on a thread of its
//! own. No tool waits for it, and a remote that can't be reached is tried
//! less often: agents work on this computer's copy whatever it says. With
//! the setting off no remote is ever asked for anything.

use std::collections::HashMap;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use slate_core::spaces::SpacesConfig;

/// How often the remotes are looked at: an agent may be waiting for an
/// answer typed on another computer.
const EVERY: Duration = Duration::from_secs(30);
/// How often once none could be reached.
const EVERY_AWAY: Duration = Duration::from_secs(5 * 60);

/// The syncing thread.
pub(crate) struct Syncing {
    ask: Sender<Ask>,
    thread: JoinHandle<()>,
}

enum Ask {
    Now,
    /// Once more, then no more.
    Last,
}

/// Asks for a sync now.
pub(crate) struct Asker(Sender<Ask>);

impl Asker {
    pub(crate) fn ask(&self) {
        // Its thread only ends with the session.
        let _ = self.0.send(Ask::Now);
    }
}

impl Syncing {
    pub(crate) fn start(config: SpacesConfig) -> Self {
        let (ask, asked) = channel();
        let thread = std::thread::spawn(move || {
            let mut said = HashMap::new();
            loop {
                let every = match round(&config, &mut said) {
                    true => EVERY,
                    false => EVERY_AWAY,
                };
                match asked.recv_timeout(every) {
                    Ok(Ask::Now) | Err(RecvTimeoutError::Timeout) => {}
                    Ok(Ask::Last) | Err(RecvTimeoutError::Disconnected) => {
                        round(&config, &mut said);
                        return;
                    }
                }
            }
        });
        Self { ask, thread }
    }

    pub(crate) fn asker(&self) -> Asker {
        Asker(self.ask.clone())
    }

    /// The last sync, after the session's last commit. What it can't send
    /// goes with the next session's first.
    pub(crate) fn finish(self) {
        let _ = self.ask.send(Ask::Last);
        let _ = self.thread.join();
    }
}

/// Syncs each Space asked for; whether every remote could be reached. A
/// problem goes to stderr (the client's log) once, until it changes.
fn round(config: &SpacesConfig, said: &mut HashMap<String, String>) -> bool {
    let (Ok(settings), Ok(spaces)) = (config.load_settings(), config.load()) else {
        return true;
    };
    let history = settings.history;
    if !history.sync_without_app {
        return true;
    }
    let mut reached = true;
    for space in spaces.list().iter().filter(|s| s.auto_syncs(&history)) {
        // What an agent wrote with its own tools, not slate's. An app that
        // is open commits it after two quiet periods.
        let left = match history.auto_commit(space.name()) {
            true => space.commit_left(history.quiet() * 3).map(drop),
            false => Ok(()),
        };
        let Err(e) = left.and_then(|()| space.sync().map(drop)) else {
            said.remove(space.name());
            continue;
        };
        if e.is_unreachable() {
            reached = false;
        } else if !e.is_passing() {
            let text = e.to_string();
            if said.get(space.name()) != Some(&text) {
                eprintln!("slate mcp: can't sync `{}`: {text}", space.name());
                said.insert(space.name().to_string(), text);
            }
        }
    }
    reached
}

//! The poller behind a live t3 run: slate's launcher exits as soon as
//! the server names the thread, so a thread of slate's own polls
//! `t3 thread show` for the run's messages, its activity and its end.
//! There is no CLI to stop a thread: stopping here only stops slate
//! polling — the thread keeps running in T3 Code.

use std::time::Duration;

use serde_json::Value;

use super::*;

/// One poll's verdict, parsed before the lock is taken.
enum Outcome {
    /// Still going: the thread isn't terminal (or the line wasn't JSON
    /// yet).
    Working,
    /// The run ends here: `code`, the lines to show and the thread's
    /// own `error`, if any.
    End {
        code: i32,
        lines: Vec<String>,
        error: Option<String>,
    },
}

/// What one live t3 run's poller holds: the run's key and generation,
/// the thread it follows, and everything `sink` works from.
pub(super) struct Poller {
    pub(super) inner: Arc<Mutex<Inner>>,
    pub(super) emit: Arc<dyn Fn(AgentEvent) + Send + Sync>,
    pub(super) now: Arc<dyn Fn() -> i64 + Send + Sync>,
    pub(super) activity: Option<PathBuf>,
    pub(super) runner: Arc<dyn ProcessRunner>,
    pub(super) settings: AgentsSettings,
    /// `PATH` for `t3`: the run's own child environment.
    pub(super) path: String,
    pub(super) key: String,
    pub(super) generation: u64,
    /// The thread a resume sent to; `None` for a thread the launcher's
    /// line still has to name (a new one).
    pub(super) known: Option<String>,
    /// The placeholder a new run started with: the adopted id differs.
    pub(super) placeholder: String,
    pub(super) flag: Arc<AtomicBool>,
}

impl Poller {
    /// Starts the poller on its own thread.
    pub(super) fn start(self) {
        std::thread::spawn(move || self.run());
    }

    /// Polls until the run ends, its live entry is gone or replaced
    /// (Stop, another run, slate quitting), or the flag is set.
    fn run(self) {
        let mut id = self.known.clone();
        let mut shown = 0usize;
        loop {
            if self.flag.load(Ordering::SeqCst) {
                return;
            }
            // Still ours? (And the adopted id, for a new thread.)
            {
                let guard = self.inner.locked();
                let Some(live) = guard
                    .live
                    .get(&self.key)
                    .filter(|l| l.generation == self.generation)
                else {
                    return;
                };
                if id.is_none() && live.session != self.placeholder {
                    id = Some(live.session.clone());
                }
            }
            let Some(id) = id.clone() else {
                // The launcher hasn't named the thread yet.
                std::thread::sleep(Duration::from_millis(50));
                continue;
            };
            // The CLI runs with no lock held.
            let out = self
                .runner
                .output(&t3_show(&self.settings, &id, &self.path));
            if self.flag.load(Ordering::SeqCst) {
                return;
            }
            if self.poll(out, &mut shown) {
                return;
            }
            std::thread::sleep(Duration::from_secs(
                u64::from(self.settings.t3_poll_secs).max(1),
            ));
        }
    }

    /// One poll: new messages out as lines, the run ended when the
    /// thread is. `true` when the poller is done.
    fn poll(&self, out: Result<(i32, String), String>, shown: &mut usize) -> bool {
        // Parse first: the lock is only for applying.
        let mut new_lines = Vec::new();
        let outcome = match out {
            Ok((0, text)) => match serde_json::from_str::<Value>(&text) {
                Ok(v) => {
                    let status = v["thread"]["status"].as_str().unwrap_or("");
                    let error = v["error"]
                        .as_str()
                        .filter(|t| !t.trim().is_empty())
                        .map(str::to_string);
                    // Messages past the ones already shown: the run's
                    // own prompt is one of them, and `user` stays out
                    // of the panel.
                    if let Some(messages) = v["messages"].as_array() {
                        for message in messages.iter().skip(*shown) {
                            if message["role"] != "user"
                                && let Some(text) = message["text"].as_str()
                            {
                                new_lines.extend(text.lines().map(str::to_string));
                            }
                        }
                        *shown = messages.len();
                    }
                    if error.is_some() || terminal(status) {
                        Outcome::End {
                            code: if status == "completed" { 0 } else { 1 },
                            lines: std::mem::take(&mut new_lines),
                            error,
                        }
                    } else {
                        Outcome::Working
                    }
                }
                // A line that isn't JSON (yet): still working.
                Err(_) => Outcome::Working,
            },
            // A show that fails means the thread (or the server) is
            // gone: the run ends failed, as an exit would.
            Ok((_, text)) => Outcome::End {
                code: 1,
                lines: text.lines().map(str::to_string).collect(),
                error: None,
            },
            Err(e) => Outcome::End {
                code: 1,
                lines: vec![e.to_string()],
                error: None,
            },
        };

        let mut guard = self.inner.locked();
        let Some(live) = guard
            .live
            .get_mut(&self.key)
            .filter(|l| l.generation == self.generation)
        else {
            return true;
        };
        let now = (self.now)();
        live.last_active = now;
        let run = live.run;
        match outcome {
            Outcome::Working => {
                set_activity(
                    self.activity.as_deref(),
                    live,
                    Some(slate_core::activity::ActivityState::Working),
                    now,
                );
                drop(guard);
                for line in new_lines {
                    if let Some(run) = run {
                        (self.emit)(AgentEvent::Output { run, line });
                    }
                }
                false
            }
            Outcome::End { code, lines, error } => {
                if let Some(gone) = guard.live.remove(&self.key) {
                    gone.halt_poll();
                    set_activity(self.activity.as_deref(), &gone, None, now);
                }
                let ended = run.and_then(|id| finish(&mut guard, id, Some(code), now));
                drop(guard);
                if let Some(run) = run {
                    for line in lines {
                        (self.emit)(AgentEvent::Output { run, line });
                    }
                    if let Some(error) = error {
                        for line in error.lines() {
                            (self.emit)(AgentEvent::Output {
                                run,
                                line: line.to_string(),
                            });
                        }
                    }
                }
                if let Some(record) = ended {
                    (self.emit)(AgentEvent::Run {
                        run: Box::new(record),
                    });
                }
                true
            }
        }
    }
}

/// A `t3 thread show` status the run can't come back from.
fn terminal(status: &str) -> bool {
    matches!(
        status,
        "completed" | "interrupted" | "failed" | "cancelled" | "rolled_back" | "idle"
    )
}

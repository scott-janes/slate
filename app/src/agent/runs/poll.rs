//! The poller behind a live t3 run: slate's launcher exits as soon as
//! the server names the thread and the run (`runId`), so a thread of
//! slate's own polls `t3 thread show` for that run's messages, its
//! activity and its end. It follows the run, not the thread: a resumed
//! thread still shows its last run as `completed` until the send lands,
//! and `show` prints only the latest messages, so both are matched by
//! the run's id. There is no CLI to stop a thread: stopping here only
//! stops slate polling — the thread keeps running in T3 Code.

use std::time::Duration;

use serde_json::Value;

use super::*;

/// One poll's verdict, parsed before the lock is taken.
#[derive(Debug, PartialEq)]
enum Outcome {
    /// Still going: the run hasn't started or ended (or the line wasn't
    /// JSON yet). `waiting`: T3 Code is asking the user something.
    Working { waiting: bool },
    /// The run ends here: `code`, the lines to show and the thread's
    /// own `error`, if any.
    End {
        code: i32,
        lines: Vec<String>,
        error: Option<String>,
    },
}

/// What one live t3 run's poller holds: the run's key and generation
/// and everything `sink` works from.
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
    pub(super) flag: Arc<AtomicBool>,
}

/// How many polls in a row may fail before the run is given up: T3 Code
/// restarting (an update) fails a few, and the run goes on after it.
const FAILED_POLLS: u32 = 5;

/// How long after the `failed`th failed poll the next comes: 30 seconds in
/// all before a run is given up.
fn retry_after(failed: u32) -> Duration {
    Duration::from_secs(u64::from(failed) * 3)
}

/// What the poller has seen of its run so far.
#[derive(Debug, Default)]
struct Seen {
    /// The run's agent messages already shown.
    shown: usize,
    /// The run has been the thread's active or latest run.
    started: bool,
    /// T3 Code was asking the user something at the last poll.
    waiting: bool,
    /// How many polls in a row failed.
    failed: u32,
    /// The thread's link in T3 Code, once a poll gave it (and shown).
    link: Option<String>,
}

impl Poller {
    /// Starts the poller on its own thread.
    pub(super) fn start(self) {
        std::thread::spawn(move || self.run());
    }

    /// Polls until the run ends, its live entry is gone or replaced
    /// (Stop, another run, slate quitting), or the flag is set.
    fn run(self) {
        let mut seen = Seen::default();
        loop {
            if self.flag.load(Ordering::SeqCst) {
                return;
            }
            // Still ours? And has the launcher named the run yet?
            let target = {
                let guard = self.inner.locked();
                let Some(live) = guard
                    .live
                    .get(&self.key)
                    .filter(|l| l.generation == self.generation)
                else {
                    return;
                };
                live.t3_run.clone().map(|run| (live.session.clone(), run))
            };
            let Some((thread, run)) = target else {
                // The launcher hasn't named the run yet.
                std::thread::sleep(Duration::from_millis(50));
                continue;
            };
            // The CLI runs with no lock held.
            let out = self
                .runner
                .output(&t3_poll(&self.settings, &thread, &self.path));
            if self.flag.load(Ordering::SeqCst) {
                return;
            }
            if self.poll(out, &run, &mut seen) {
                return;
            }
            let every = Duration::from_secs(u64::from(self.settings.t3_poll_secs).max(1));
            std::thread::sleep(every.max(retry_after(seen.failed)));
        }
    }

    /// One poll: new messages out as lines, the run ended when it has.
    /// `true` when the poller is done.
    fn poll(&self, out: Result<(i32, String), String>, run_id: &str, seen: &mut Seen) -> bool {
        // Parse first: the lock is only for applying.
        let mut new_lines = Vec::new();
        let outcome = parse(out, run_id, seen, &mut new_lines);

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
        if live.t3_link.is_none() {
            live.t3_link = seen.link.clone();
        }
        let run = live.run;
        match outcome {
            Outcome::Working { waiting } => {
                let state = if waiting {
                    slate_core::activity::ActivityState::Waiting
                } else {
                    slate_core::activity::ActivityState::Working
                };
                set_activity(self.activity.as_deref(), live, Some(state), now);
                drop(guard);
                if waiting && !seen.waiting {
                    new_lines.push(T3_WAITING.to_string());
                }
                seen.waiting = waiting;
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
                    for line in lines
                        .into_iter()
                        .chain(error.iter().flat_map(|e| e.lines().map(str::to_string)))
                    {
                        (self.emit)(AgentEvent::Output { run, line });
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

/// Reads one `t3 thread show` answer for run `run_id`: its new agent
/// messages go to `new_lines`, and whether it has ended.
fn parse(
    out: Result<(i32, String), String>,
    run_id: &str,
    seen: &mut Seen,
    new_lines: &mut Vec<String>,
) -> Outcome {
    let text = match out {
        Ok((0, text)) => text,
        // A show that keeps failing means the thread (or the server) is
        // gone: the run ends failed, as an exit would.
        Ok((_, problem)) | Err(problem) => {
            seen.failed += 1;
            if seen.failed < FAILED_POLLS {
                return Outcome::Working {
                    waiting: seen.waiting,
                };
            }
            return Outcome::End {
                code: 1,
                lines: problem.lines().map(str::to_string).collect(),
                error: None,
            };
        }
    };
    seen.failed = 0;
    // A line that isn't JSON (yet): still working.
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return Outcome::Working {
            waiting: seen.waiting,
        };
    };
    let thread = &v["thread"];
    // The thread's page in T3 Code, once: where to watch or answer it.
    if seen.link.is_none()
        && let Some(link) = thread["link"].as_str()
    {
        new_lines.push(format!("{T3_THREAD} {link}"));
        seen.link = Some(link.to_string());
    }
    let ours = |key: &str| thread[key].as_str() == Some(run_id);
    let active = ours("activeRunId");
    let latest = ours("latestRunId");
    seen.started |= active || latest;
    // This run's agent messages, past the ones already shown (its prompt
    // is a `user` message and stays out of the panel).
    if let Some(messages) = v["messages"].as_array() {
        let said: Vec<&str> = messages
            .iter()
            .filter(|m| m["runId"].as_str() == Some(run_id) && m["role"] != "user")
            .filter_map(|m| m["text"].as_str())
            .collect();
        for text in said.iter().skip(seen.shown) {
            new_lines.extend(text.lines().map(str::to_string));
        }
        seen.shown = seen.shown.max(said.len());
    }
    // Until the run has started, the thread's status and error are an
    // earlier run's.
    if !seen.started || active {
        let waiting = active && thread["pendingRequestCount"].as_u64().unwrap_or(0) > 0;
        return Outcome::Working { waiting };
    }
    let status = thread["status"].as_str().unwrap_or("");
    let error = v["error"]
        .as_str()
        .filter(|t| !t.trim().is_empty())
        .map(str::to_string);
    // Ours is no longer the active run: it ended, or a later message
    // (sent in T3 Code) took over after it.
    let done = !latest || terminal(status) || error.is_some();
    if !done {
        return Outcome::Working { waiting: false };
    }
    let ok = !latest || (error.is_none() && matches!(status, "completed" | "idle"));
    Outcome::End {
        code: if ok { 0 } else { 1 },
        lines: std::mem::take(new_lines),
        error,
    }
}

/// A `t3 thread show` status the run can't come back from.
fn terminal(status: &str) -> bool {
    matches!(
        status,
        "completed" | "interrupted" | "failed" | "cancelled" | "rolled_back" | "idle"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(json: &str, seen: &mut Seen) -> (Outcome, Vec<String>) {
        let mut lines = Vec::new();
        let outcome = parse(Ok((0, json.to_string())), "run:2", seen, &mut lines);
        (outcome, lines)
    }

    /// T3 Code restarting fails a few polls: the run goes on after them,
    /// and ends only when they keep failing.
    #[test]
    fn a_few_failed_polls_do_not_end_the_run() {
        let mut seen = Seen::default();
        let fail = |seen: &mut Seen| {
            let down = Ok((1, "can't reach T3 Code".to_string()));
            parse(down, "run:2", seen, &mut Vec::new())
        };
        for _ in 0..4 {
            assert_eq!(fail(&mut seen), Outcome::Working { waiting: false });
        }
        let up = r#"{"thread":{"status":"running","activeRunId":"run:2","latestRunId":"run:2"},"messages":[]}"#;
        assert_eq!(show(up, &mut seen).0, Outcome::Working { waiting: false });
        for _ in 0..4 {
            assert_eq!(fail(&mut seen), Outcome::Working { waiting: false });
        }
        assert_eq!(
            fail(&mut seen),
            Outcome::End {
                code: 1,
                lines: vec!["can't reach T3 Code".to_string()],
                error: None
            }
        );
    }

    /// A resume's first poll can land before the send: the thread still
    /// shows its last run, completed. That isn't this run's end.
    #[test]
    fn an_earlier_runs_completed_status_does_not_end_this_run() {
        let mut seen = Seen::default();
        let (outcome, lines) = show(
            r#"{"thread":{"status":"completed","activeRunId":null,"latestRunId":"run:1"},
                "messages":[{"role":"assistant","runId":"run:1","text":"old reply"}],"error":null}"#,
            &mut seen,
        );
        assert_eq!(outcome, Outcome::Working { waiting: false });
        assert!(
            lines.is_empty(),
            "the earlier run's reply stays out: {lines:?}"
        );
    }

    /// Only this run's agent messages show, each once, however many of
    /// the thread's earlier messages the window holds.
    #[test]
    fn only_this_runs_messages_show_once_each() {
        let mut seen = Seen::default();
        let (outcome, lines) = show(
            r#"{"thread":{"status":"running","activeRunId":"run:2","latestRunId":"run:2"},
                "messages":[{"role":"assistant","runId":"run:1","text":"old"},
                            {"role":"user","runId":"run:2","text":"prompt"},
                            {"role":"assistant","runId":"run:2","text":"one"}]}"#,
            &mut seen,
        );
        assert_eq!(outcome, Outcome::Working { waiting: false });
        assert_eq!(lines, ["one"]);
        // The window slid: the old message and the prompt fell out.
        let (outcome, lines) = show(
            r#"{"thread":{"status":"completed","activeRunId":null,"latestRunId":"run:2"},
                "messages":[{"role":"assistant","runId":"run:2","text":"one"},
                            {"role":"assistant","runId":"run:2","text":"two"}]}"#,
            &mut seen,
        );
        assert_eq!(
            outcome,
            Outcome::End {
                code: 0,
                lines: vec!["two".to_string()],
                error: None
            }
        );
        assert!(lines.is_empty());
    }

    /// A run that finished between two polls still ends: it is the
    /// latest run and no longer active.
    #[test]
    fn a_run_that_finished_between_polls_ends() {
        let mut seen = Seen::default();
        let (outcome, _) = show(
            r#"{"thread":{"status":"failed","activeRunId":null,"latestRunId":"run:2"},
                "messages":[],"error":"Claude exploded"}"#,
            &mut seen,
        );
        assert_eq!(
            outcome,
            Outcome::End {
                code: 1,
                lines: vec![],
                error: Some("Claude exploded".to_string())
            }
        );
    }

    /// The thread's link shows once, before its messages.
    #[test]
    fn the_threads_link_shows_once() {
        let mut seen = Seen::default();
        let json = r#"{"thread":{"status":"running","activeRunId":"run:2","latestRunId":"run:2","link":"https://app.t3.codes/threads/x"},
            "messages":[{"role":"assistant","runId":"run:2","text":"one"}]}"#;
        let (_, lines) = show(json, &mut seen);
        assert_eq!(
            lines,
            ["Open in T3 Code: https://app.t3.codes/threads/x", "one"]
        );
        let (_, lines) = show(json, &mut seen);
        assert!(lines.is_empty(), "{lines:?}");
    }

    /// A pending request (an approval, a question) is T3 Code waiting
    /// on the user: still working, but waiting.
    #[test]
    fn a_pending_request_is_waiting() {
        let mut seen = Seen::default();
        let (outcome, _) = show(
            r#"{"thread":{"status":"running","activeRunId":"run:2","latestRunId":"run:2","pendingRequestCount":1},"messages":[]}"#,
            &mut seen,
        );
        assert_eq!(outcome, Outcome::Working { waiting: true });
    }

    /// A later message sent in T3 Code took over after this run: this
    /// run is over.
    #[test]
    fn a_later_run_taking_over_ends_this_one() {
        let mut seen = Seen {
            started: true,
            ..Seen::default()
        };
        let (outcome, _) = show(
            r#"{"thread":{"status":"running","activeRunId":"run:3","latestRunId":"run:3"},"messages":[]}"#,
            &mut seen,
        );
        assert!(
            matches!(outcome, Outcome::End { code: 0, .. }),
            "{outcome:?}"
        );
    }
}

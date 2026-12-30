//! The runs of one slate process: one agent session per plan, its live
//! process, the run history and its log.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use slate_core::agents::{
    AgentKind, AgentSession, AgentsSettings, CommandLine, RunMode, SessionUse, T3Output, Terminal,
    headless_command, interactive_command, stream_user_message, terminal_command_titled,
    wezterm_list, wezterm_spawn, wezterm_start,
};
use slate_core::runs::RunLog;

use super::*;

pub use slate_core::runs::RunRecord;

/// What the Agent panel is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AgentEvent {
    /// A run started, or changed (ended, touched Pages).
    Run { run: Box<RunRecord> },
    /// A line of output for run `run`.
    Output { run: u64, line: String },
    /// Something to say in a toast: a parallel run started tickets the
    /// last Done unblocked, or couldn't start one (`error`).
    Notice { text: String, error: bool },
}

/// One run request, with everything the app looked up.
#[derive(Debug, Clone)]
pub struct RunRequest {
    pub space: String,
    pub page: String,
    pub plan: Option<String>,
    /// The plan's `uid:`: its run log.
    pub plan_uid: Option<String>,
    pub agent: AgentKind,
    /// The model the sw step (or the agent's default) picked; `None`:
    /// the agent's or the project's default model runs.
    pub model: Option<String>,
    pub mode: RunMode,
    pub prompt: String,
    pub cwd: PathBuf,
    /// Where a terminal run opens, and WezTerm's CLI when it is installed.
    pub terminal: Terminal,
    pub wezterm: Option<PathBuf>,
    /// The plan's session, or a lone Page's own; `None`: a fresh one.
    pub session: Option<SessionUse>,
    pub settings: AgentsSettings,
    /// `PATH` for the child.
    pub path: String,
    /// The ticket a run with its own session is for (a worktree run): its
    /// live process is the ticket's, so it runs beside its plan's.
    pub ticket: Option<String>,
    /// The ticket's worktree the run works in.
    pub worktree: Option<PathBuf>,
    /// A terminal run's window or tab title (the ticket's id).
    pub title: Option<String>,
}

impl RunRequest {
    /// Whose run this is: the ticket's (its own session), else the plan's,
    /// else the lone Page's.
    fn owner(&self) -> &str {
        self.ticket
            .as_deref()
            .or(self.plan.as_deref())
            .unwrap_or(&self.page)
    }

    /// Its live process's key, by [`Self::owner`].
    fn live_key(&self) -> String {
        key(&self.space, self.owner())
    }
}

/// Whether a run continues the plan's stored session or starts a new one
/// (and what to store): the stored one is kept while it is the same agent's.
pub fn plan_session(
    stored: Option<&AgentSession>,
    agent: AgentKind,
    new_id: impl FnOnce() -> String,
) -> (SessionUse, Option<AgentSession>) {
    match stored {
        Some(s) if s.agent == agent => (SessionUse::Resume(s.id.clone()), None),
        _ => {
            let id = new_id();
            (
                SessionUse::New(id.clone()),
                Some(AgentSession { agent, id }),
            )
        }
    }
}

/// A live process, as [`AgentRuns::live`] lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LiveProcess {
    pub space: String,
    pub plan: String,
    pub session: String,
    pub agent: AgentKind,
    pub last_active: i64,
}

/// A plan's live process.
struct Live {
    process: Box<dyn Process>,
    agent: AgentKind,
    session: String,
    /// The Space and Page of its latest run: where its activity shows.
    space: String,
    page: String,
    last_active: i64,
    /// The run its process is working on.
    run: Option<u64>,
    /// Bumped per process, so a dead one's exit doesn't end a newer one.
    generation: u64,
    /// Its last stderr lines, shown only if it fails.
    log: std::collections::VecDeque<String>,
    /// Set while a poller thread owns this t3 run (Live mode): stopping
    /// or replacing the run flags it to end.
    poll: Option<Arc<AtomicBool>>,
    /// The t3 run id the launcher's `--json` line named (`start` and
    /// `send` both print one): the poller follows only this run's
    /// messages and status, never the thread's earlier runs.
    t3_run: Option<String>,
}

impl Live {
    /// Ends this run's poller, if it has one: the flag is enough — the
    /// poller checks it around every sleep and CLI call, and the
    /// entry's removal or generation change ends it regardless.
    fn halt_poll(&self) {
        if let Some(flag) = &self.poll {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

/// How many stderr lines a failed run shows.
const LOG_TAIL: usize = 20;

#[derive(Default)]
struct Inner {
    live: HashMap<String, Live>,
    history: Vec<RunRecord>,
    next_id: u64,
    next_generation: u64,
}

/// The runs of one slate process (every window shares them).
pub struct AgentRuns {
    runner: Arc<dyn ProcessRunner>,
    emit: Arc<dyn Fn(AgentEvent) + Send + Sync>,
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
    inner: Arc<Mutex<Inner>>,
    /// Where the headless runs' agent activity goes (the presence
    /// folder); `None`: nowhere.
    activity: Option<PathBuf>,
    /// Where a t3 run's server-minted thread id is stored (`None` in
    /// tests that don't watch adoption).
    session_store: Option<SessionStore>,
}

/// Sets (or with `None` clears) a live process's agent activity in `dir`.
/// A failed write only costs the badge.
fn set_activity(
    dir: Option<&Path>,
    live: &Live,
    state: Option<slate_core::activity::ActivityState>,
    now: i64,
) {
    let Some(dir) = dir else { return };
    let _ = match state {
        Some(state) => slate_core::activity::record(
            dir,
            &slate_core::activity::Activity {
                session: live.session.clone(),
                agent: live.agent,
                space: live.space.clone(),
                page: live.page.clone(),
                state,
                at: now,
            },
        ),
        None => slate_core::activity::clear(dir, &live.session),
    };
}

/// Where a t3 run's adopted session is stored: (space, plan-or-page,
/// the session). t3's thread id is minted by its server, so the run
/// adopts it when its `--json` line names one.
pub type SessionStore = Arc<dyn Fn(&str, &str, AgentSession) + Send + Sync>;

/// One t3 run's adoption target (see [`AgentRuns::with_session_store`]).
struct Adopt {
    space: String,
    page: String,
    store: Option<SessionStore>,
}

/// The key of a plan's (or a lone Page's) session.
fn key(space: &str, plan_or_page: &str) -> String {
    format!("{space}\u{0}{plan_or_page}")
}

impl AgentRuns {
    pub fn new(
        runner: Arc<dyn ProcessRunner>,
        emit: Arc<dyn Fn(AgentEvent) + Send + Sync>,
        now: Arc<dyn Fn() -> i64 + Send + Sync>,
    ) -> Self {
        Self {
            runner,
            emit,
            now,
            inner: Arc::new(Mutex::new(Inner::default())),
            activity: None,
            session_store: None,
        }
    }

    /// Stores each adopted t3 thread id through `f` (space, plan-or-page,
    /// session), the same place prepare stores a plan's session.
    pub fn with_session_store(mut self, f: SessionStore) -> Self {
        self.session_store = Some(f);
        self
    }

    /// Keeps each headless run's agent activity in `dir` (the presence
    /// folder): working on a run, waiting once Claude's turn ends, gone
    /// when the process ends. (Terminal runs get theirs from Claude
    /// Code's hooks, `slate hook`.)
    pub fn with_activity(mut self, dir: PathBuf) -> Self {
        self.activity = Some(dir);
        self
    }

    /// Keeps every run in its plan's log in `log` (each change appended),
    /// and starts from the runs logged before: the history survives a
    /// restart. A run logged as running ended when slate last quit.
    pub fn with_log(mut self, log: RunLog) -> Self {
        {
            let mut inner = self.inner.locked();
            inner.history = log
                .all()
                .into_iter()
                .map(|mut r| {
                    r.running = false;
                    r
                })
                .collect();
            inner.next_id = inner.next_id.max(log.last_id());
        }
        let emit = self.emit.clone();
        self.emit = Arc::new(move |event| {
            if let AgentEvent::Run { run } = &event {
                let _ = log.append(run);
            }
            emit(event)
        });
        self
    }

    pub fn runner(&self) -> &Arc<dyn ProcessRunner> {
        &self.runner
    }

    /// The session ids with a live process.
    pub fn live_sessions(&self) -> Vec<String> {
        self.live().into_iter().map(|l| l.session).collect()
    }

    /// Every live process: its Space, plan (or lone Page), session and agent.
    pub fn live(&self) -> Vec<LiveProcess> {
        let mut live: Vec<LiveProcess> = self
            .inner
            .locked()
            .live
            .iter()
            .filter_map(|(k, l)| {
                let (space, plan) = k.split_once('\u{0}')?;
                Some(LiveProcess {
                    space: space.to_string(),
                    plan: plan.to_string(),
                    session: l.session.clone(),
                    agent: l.agent,
                    last_active: l.last_active,
                })
            })
            .collect();
        live.sort_by_key(|a| std::cmp::Reverse(a.last_active));
        live
    }

    /// Opens `line` (an interactive command) in `terminal`. WezTerm: a new
    /// tab in the running one (`wezterm cli spawn`) when `wezterm cli list`
    /// says one runs, else `wezterm start`, which is WezTerm's GUI itself,
    /// so it is started and not waited for.
    pub fn open_terminal(
        &self,
        terminal: Terminal,
        wezterm: Option<&Path>,
        line: &CommandLine,
        title: Option<&str>,
    ) -> Result<(), String> {
        let opener = match terminal {
            Terminal::WezTerm => {
                let wezterm = wezterm.unwrap_or(Path::new("wezterm"));
                let mut list = wezterm_list(wezterm);
                list.env = line.env.clone();
                let running = matches!(self.runner.output(&list), Ok((0, _)));
                if !running {
                    let start = wezterm_start(wezterm, line);
                    return self.runner.spawn(&start, Box::new(|_| {})).map(|_| ());
                }
                let spawn = wezterm_spawn(wezterm, line);
                let (code, out) = self.runner.output(&spawn)?;
                if code != 0 {
                    return Err(format!("the terminal didn't open: {}", out.trim()));
                }
                // `cli spawn` prints the new pane's id: its tab takes the title.
                if let Some(title) = title {
                    let mut set = wezterm_list(wezterm);
                    set.args = ["cli", "set-tab-title", "--pane-id", out.trim(), title]
                        .map(str::to_string)
                        .to_vec();
                    let _ = self.runner.output(&set);
                }
                return Ok(());
            }
            other => terminal_command_titled(other, line, title),
        };
        let (code, out) = self.runner.output(&opener)?;
        if code != 0 {
            return Err(format!("the terminal didn't open: {}", out.trim()));
        }
        Ok(())
    }

    /// The runs so far, oldest first.
    pub fn history(&self) -> Vec<RunRecord> {
        self.inner.locked().history.clone()
    }

    /// Whether the plan (or lone Page) `plan` in `space` has a live process.
    #[cfg(test)]
    pub fn is_live(&self, space: &str, plan: &str) -> bool {
        self.inner.locked().live.contains_key(&key(space, plan))
    }

    /// Starts a run (see the module doc).
    pub fn run(&self, req: RunRequest) -> Result<RunRecord, String> {
        match req.mode {
            RunMode::Terminal => self.run_in_terminal(req),
            RunMode::Headless => self.run_headless(req),
        }
    }

    fn record(&self, req: &RunRequest, command: String) -> RunRecord {
        let mut inner = self.inner.locked();
        self.record_in(&mut inner, req, command)
    }

    /// A new run record, its id taken from `inner` (whose lock the caller holds).
    fn record_in(&self, inner: &mut Inner, req: &RunRequest, command: String) -> RunRecord {
        inner.next_id += 1;
        RunRecord {
            id: inner.next_id,
            space: req.space.clone(),
            page: req.page.clone(),
            plan: req.plan.clone(),
            plan_uid: req.plan_uid.clone(),
            agent: req.agent,
            mode: req.mode,
            command,
            prompt: req.prompt.clone(),
            session: req.session.as_ref().map(|s| s.id().to_string()),
            started: (self.now)(),
            ended: None,
            exit_code: None,
            pages: Vec::new(),
            running: false,
            ticket: req.ticket.clone(),
            worktree: req.worktree.as_ref().map(|w| w.display().to_string()),
        }
    }

    fn run_in_terminal(&self, mut req: RunRequest) -> Result<RunRecord, String> {
        let session = req
            .session
            .clone()
            .unwrap_or_else(|| SessionUse::New(slate_core::agents::new_session_id()));
        // The run keeps the session it opened, so `slate hook` can find it.
        req.session = Some(session.clone());
        let mut line = interactive_command(
            &req.settings,
            req.agent,
            Some(&req.prompt),
            &session,
            &req.cwd,
            req.model.as_deref(),
        )
        .map_err(|e| e.to_string())?;
        line.env = env_for(&req.path, session.id(), req.agent);
        // One process per session: the terminal takes it over.
        self.stop(&req.space, req.owner());
        let mut run = self.record(&req, line.to_string());
        let opened = self.open_terminal(
            req.terminal,
            req.wezterm.as_deref(),
            &line,
            req.title.as_deref(),
        );
        run.ended = Some((self.now)());
        run.exit_code = Some(if opened.is_ok() { 0 } else { 1 });
        self.push(run.clone());
        opened.map(|_| run)
    }

    /// The check for a live process, the message or the new process, and
    /// the run's assignment all happen under one lock, so the process's
    /// events (its exit above all) land before or after, never between.
    fn run_headless(&self, req: RunRequest) -> Result<RunRecord, String> {
        let k = req.live_key();
        let mut session = req
            .session
            .clone()
            .unwrap_or_else(|| SessionUse::New(slate_core::agents::new_session_id()));
        // t3's thread id is minted by its server: a resume of a thread
        // that is gone (or of a placeholder from a run that never adopted
        // one) starts a new thread instead. Stopping this run only stops
        // slate waiting on it — the thread keeps running in T3 Code.
        if req.agent == AgentKind::T3
            && let SessionUse::Resume(id) = &session
            && !self.t3_thread_alive(&req.settings, id, &req.path)
        {
            session = SessionUse::New(slate_core::agents::new_session_id());
        }
        // A resumed thread keeps its model unless told otherwise: the
        // step's model (with T3's provider) is set before the send.
        if req.agent == AgentKind::T3
            && let SessionUse::Resume(id) = &session
            && let Some(configure) =
                t3_configure(&req.settings, id, req.model.as_deref(), &req.path)
        {
            match self.runner.output(&configure) {
                Ok((0, _)) => {}
                Ok((_, out)) => {
                    return Err(format!(
                        "T3 Code didn't switch the thread's model: {}",
                        out.trim()
                    ));
                }
                Err(e) => return Err(format!("T3 Code didn't switch the thread's model: {e}")),
            }
        }
        let mut inner = self.inner.locked();
        if let Some(live) = inner.live.get(&k) {
            if live.run.is_some() {
                return Err(
                    "the agent is still working on this plan: wait for it, or Stop it (<c-c> in the Agent panel)"
                        .to_string(),
                );
            }
            if live.agent == req.agent
                && live.session == session.id()
                && req.agent == AgentKind::Claude
            {
                // The plan's live process: the prompt is its next message.
                let mut run = self.record_in(
                    &mut inner,
                    &req,
                    "(message to the live session)".to_string(),
                );
                let now = (self.now)();
                let live = inner
                    .live
                    .get_mut(&k)
                    .ok_or("the agent's process has ended: run it again")?;
                live.process.write_line(&stream_user_message(&req.prompt))?;
                live.run = Some(run.id);
                live.last_active = now;
                live.page = req.page.clone();
                set_activity(
                    self.activity.as_deref(),
                    live,
                    Some(slate_core::activity::ActivityState::Working),
                    now,
                );
                run.running = true;
                inner.history.push(run.clone());
                drop(inner);
                (self.emit)(AgentEvent::Run {
                    run: Box::new(run.clone()),
                });
                return Ok(run);
            }
            // Another agent or session: this one ends first.
            if let Some(mut old) = inner.live.remove(&k) {
                old.halt_poll();
                old.process.kill();
                set_activity(self.activity.as_deref(), &old, None, (self.now)());
            }
        }
        let mut line = headless_command(
            &req.settings,
            req.agent,
            &req.prompt,
            &session,
            &req.cwd,
            req.model.as_deref(),
        )
        .map_err(|e| e.to_string())?;
        // Final mode waits on the run: one process, the reply at the end.
        if req.agent == AgentKind::T3 && req.settings.t3_output == T3Output::Final {
            line.args.push("--wait".to_string());
        }
        line.env = env_for(&req.path, session.id(), req.agent);
        let mut run = self.record_in(&mut inner, &req, line.to_string());
        run.running = true;
        inner.next_generation += 1;
        let generation = inner.next_generation;
        // Its events wait on this lock until the process is in `live`.
        let adopt = (req.agent == AgentKind::T3).then(|| Adopt {
            space: req.space.clone(),
            page: req.page.clone(),
            store: self.session_store.clone(),
        });
        // Live mode: the launcher only names the thread (its process
        // exits at once), so a poller of slate's own watches the thread
        // until the run ends. Final mode keeps its single `--wait`.
        let live_t3 = req.agent == AgentKind::T3 && req.settings.t3_output == T3Output::Live;
        let events = self.sink(k.clone(), generation, req.agent, adopt, live_t3);
        let mut process = self.runner.spawn(&line, events)?;
        if let Some(first) = &line.stdin
            && let Err(e) = process.write_line(first)
        {
            process.kill();
            return Err(e);
        }
        let poll = live_t3.then(|| Arc::new(AtomicBool::new(false)));
        let live = Live {
            process,
            agent: req.agent,
            session: session.id().to_string(),
            space: req.space.clone(),
            page: req.page.clone(),
            last_active: (self.now)(),
            run: Some(run.id),
            generation,
            log: Default::default(),
            poll: poll.clone(),
            t3_run: None,
        };
        set_activity(
            self.activity.as_deref(),
            &live,
            Some(slate_core::activity::ActivityState::Working),
            live.last_active,
        );
        inner.live.insert(k.clone(), live);
        inner.history.push(run.clone());
        drop(inner);
        (self.emit)(AgentEvent::Run {
            run: Box::new(run.clone()),
        });
        if let Some(flag) = poll {
            poll::Poller {
                inner: self.inner.clone(),
                emit: self.emit.clone(),
                now: self.now.clone(),
                activity: self.activity.clone(),
                runner: self.runner.clone(),
                settings: req.settings.clone(),
                path: req.path.clone(),
                key: k,
                generation,
                flag,
            }
            .start();
        }
        Ok(run)
    }

    /// Whether t3 still has thread `id`: its `show` exits non-zero when
    /// the thread is gone ("is no longer available").
    fn t3_thread_alive(&self, settings: &AgentsSettings, id: &str, path: &str) -> bool {
        self.runner
            .output(&t3_show(settings, id, path))
            .is_ok_and(|(code, _)| code == 0)
    }

    /// Where one process's events go: output lines to its run; Claude's
    /// `result` message ends the run (the process stays for the next);
    /// its exit ends the run and the process. `live_t3`: a Live-mode t3
    /// launcher, whose exit hands the run to the poller once its line
    /// named the t3 run.
    fn sink(
        &self,
        k: String,
        generation: u64,
        agent: AgentKind,
        adopt: Option<Adopt>,
        live_t3: bool,
    ) -> EventSink {
        let inner = self.inner.clone();
        let emit = self.emit.clone();
        let now = self.now.clone();
        let activity = self.activity.clone();
        Box::new(move |event| {
            let mut guard = inner.locked();
            let Some(live) = guard
                .live
                .get_mut(&k)
                .filter(|l| l.generation == generation)
            else {
                return;
            };
            live.last_active = now();
            let run = live.run;
            match event {
                ProcessEvent::Line(line) => {
                    // t3: the `--json` line naming the thread adopts its
                    // server-minted id in place of the placeholder.
                    let t3_id = (agent == AgentKind::T3)
                        .then(|| t3_thread_id(&line))
                        .flatten();
                    if let Some(run_id) =
                        (agent == AgentKind::T3).then(|| t3_run_id(&line)).flatten()
                    {
                        live.t3_run = Some(run_id);
                    }
                    if let Some(id) = &t3_id
                        && live.session != *id
                    {
                        set_activity(activity.as_deref(), live, None, now());
                        live.session = id.clone();
                        if live.run.is_some() {
                            set_activity(
                                activity.as_deref(),
                                live,
                                Some(slate_core::activity::ActivityState::Working),
                                now(),
                            );
                        }
                    }
                    let result = (agent == AgentKind::Claude)
                        .then(|| turn_result(&line))
                        .flatten();
                    if result.is_some() {
                        live.run = None;
                        set_activity(
                            activity.as_deref(),
                            live,
                            Some(slate_core::activity::ActivityState::Waiting),
                            now(),
                        );
                    }
                    let ended = result.and_then(|ok| {
                        let run = run?;
                        finish(&mut guard, run, Some(if ok { 0 } else { 1 }), now())
                    });
                    // The run's record carries the adopted id as well.
                    if let (Some(id), Some(run_id)) = (&t3_id, run)
                        && let Some(record) = guard
                            .history
                            .iter_mut()
                            .find(|r| r.id == run_id && r.running)
                    {
                        record.session = Some(id.clone());
                    }
                    let stored = match (&t3_id, &adopt) {
                        (Some(id), Some(a)) => a
                            .store
                            .clone()
                            .map(|f| (a.space.clone(), a.page.clone(), id.clone(), f)),
                        _ => None,
                    };
                    // t3's reply (or its error) shows as its own lines;
                    // anything else (a status-only line) as it came.
                    let shown = if agent != AgentKind::T3 {
                        vec![line]
                    } else if live_t3 && t3_ack(&line) {
                        // Live mode's launch ack: the poller streams
                        // what the thread says instead.
                        Vec::new()
                    } else {
                        t3_text(&line)
                    };
                    drop(guard);
                    if let Some((space, page, id, store)) = stored {
                        store(
                            &space,
                            &page,
                            AgentSession {
                                agent: AgentKind::T3,
                                id,
                            },
                        );
                    }
                    for text in shown {
                        if let Some(run) = run {
                            emit(AgentEvent::Output { run, line: text });
                        }
                    }
                    if let Some(record) = ended {
                        emit(AgentEvent::Run {
                            run: Box::new(record),
                        });
                    }
                }
                ProcessEvent::Log(line) => {
                    if live.log.len() == LOG_TAIL {
                        live.log.pop_front();
                    }
                    live.log.push_back(line);
                }
                ProcessEvent::Exit(code) => {
                    // A live t3 run's launcher exiting doesn't end it once
                    // its line named the t3 run: the poller owns it. A
                    // launcher that named none failed (no server, a
                    // refused model): the run ends here, as any exit.
                    if live_t3 && live.t3_run.is_some() {
                        return;
                    }
                    let log = guard
                        .live
                        .remove(&k)
                        .map(|l| {
                            l.halt_poll();
                            set_activity(activity.as_deref(), &l, None, now());
                            l.log
                        })
                        .unwrap_or_default();
                    let ended = run.and_then(|run| finish(&mut guard, run, code, now()));
                    drop(guard);
                    // A failure shows why: the agent's last log lines.
                    if let Some(run) = run.filter(|_| matches!(code, Some(c) if c != 0)) {
                        for line in log {
                            emit(AgentEvent::Output { run, line });
                        }
                    }
                    if let Some(record) = ended {
                        emit(AgentEvent::Run {
                            run: Box::new(record),
                        });
                    }
                }
            }
        })
    }

    fn push(&self, run: RunRecord) {
        self.inner.locked().history.push(run.clone());
        (self.emit)(AgentEvent::Run { run: Box::new(run) });
    }

    /// Stops the plan's (or lone Page's) process; its session is kept, so
    /// the next run resumes it. The run it was on ends with no exit code.
    pub fn stop(&self, space: &str, plan: &str) -> bool {
        let mut inner = self.inner.locked();
        let Some(mut live) = inner.live.remove(&key(space, plan)) else {
            return false;
        };
        live.halt_poll();
        live.process.kill();
        set_activity(self.activity.as_deref(), &live, None, (self.now)());
        let ended = live
            .run
            .and_then(|run| finish(&mut inner, run, None, (self.now)()));
        drop(inner);
        if let Some(run) = ended {
            (self.emit)(AgentEvent::Run { run: Box::new(run) });
        }
        true
    }

    /// Ends every process (slate is quitting).
    pub fn stop_all(&self) {
        let keys: Vec<String> = self.inner.locked().live.keys().cloned().collect();
        for k in keys {
            if let Some((space, plan)) = k.split_once('\u{0}') {
                self.stop(space, plan);
            }
        }
    }

    /// Ends the processes idle (no output, not on a run) for
    /// `idle_minutes` as of `now`; returns how many.
    pub fn reap_idle(&self, now: i64, idle_minutes: u32) -> usize {
        let idle: Vec<String> = self
            .inner
            .locked()
            .live
            .iter()
            .filter(|(_, l)| l.run.is_none() && now - l.last_active >= i64::from(idle_minutes) * 60)
            .map(|(k, _)| k.clone())
            .collect();
        for k in &idle {
            if let Some((space, plan)) = k.split_once('\u{0}') {
                self.stop(space, plan);
            }
        }
        idle.len()
    }

    /// Notes Pages changed outside slate in `space` on every run going
    /// there.
    pub fn touched(&self, space: &str, paths: &[String]) {
        let mut changed = Vec::new();
        {
            let mut inner = self.inner.locked();
            for run in inner
                .history
                .iter_mut()
                .filter(|r| r.running && r.space == space)
            {
                let before = run.pages.len();
                for p in paths {
                    if !run.pages.contains(p) {
                        run.pages.push(p.clone());
                    }
                }
                if run.pages.len() != before {
                    changed.push(run.clone());
                }
            }
        }
        for run in changed {
            (self.emit)(AgentEvent::Run { run: Box::new(run) });
        }
    }
}

/// Ends run `id` in the history; returns it.
fn finish(inner: &mut Inner, id: u64, code: Option<i32>, now: i64) -> Option<RunRecord> {
    let run = inner.history.iter_mut().find(|r| r.id == id && r.running)?;
    run.running = false;
    run.ended = Some(now);
    run.exit_code = code;
    Some(run.clone())
}

/// For a stream-json line from Claude: `Some(ok)` when it is the turn's
/// `result` message.
fn turn_result(line: &str) -> Option<bool> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    (v["type"] == "result").then(|| v["is_error"] != true)
}

/// The `threadId` of a t3 `--json` line, when it names one.
fn t3_thread_id(line: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    v["threadId"].as_str().map(str::to_string)
}

/// The `runId` of a t3 `--json` line: the run `start` or `send` began.
fn t3_run_id(line: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    v["runId"].as_str().map(str::to_string)
}

/// Whether a t3 line is only the launch ack: a thread id and no reply
/// or error. In Live mode the panel skips it — the poller streams what
/// the thread actually says.
fn t3_ack(line: &str) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
        return false;
    };
    let said = |key: &str| v[key].as_str().is_some_and(|t| !t.trim().is_empty());
    v["threadId"].as_str().is_some() && !said("reply") && !said("error")
}

/// What a t3 `--json` line shows: its reply (or its error) as its own
/// lines; anything else (a status-only line) as it came, for the panel
/// to map.
fn t3_text(line: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
        return vec![line.to_string()];
    };
    for key in ["reply", "error"] {
        if let Some(text) = v[key].as_str().filter(|t| !t.trim().is_empty()) {
            return text.lines().map(str::to_string).collect();
        }
    }
    vec![line.to_string()]
}

/// `t3 <args>`: the headless template's program, run from `/` with
/// the child's `PATH`.
fn t3_cli(settings: &AgentsSettings, args: &[&str], path: &str) -> CommandLine {
    let program = settings
        .commands(AgentKind::T3)
        .headless
        .split_whitespace()
        .next()
        .unwrap_or("t3")
        .to_string();
    CommandLine {
        program,
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: PathBuf::from("/"),
        env: vec![("PATH".to_string(), path.to_string())],
        stdin: None,
    }
}

/// `t3 thread show <id> --json`: whether the thread is still there.
fn t3_show(settings: &AgentsSettings, id: &str, path: &str) -> CommandLine {
    t3_cli(settings, &["thread", "show", id, "--json"], path)
}

/// How many of a thread's latest messages a live poll asks for: `show`
/// prints only 10 unless told, and one run can say more than that.
pub(super) const T3_POLL_MESSAGES: &str = "200";

/// `t3 thread show <id> --messages 200 --json`: a live poll.
fn t3_poll(settings: &AgentsSettings, id: &str, path: &str) -> CommandLine {
    t3_cli(
        settings,
        &[
            "thread",
            "show",
            id,
            "--messages",
            T3_POLL_MESSAGES,
            "--json",
        ],
        path,
    )
}

/// `t3 thread configure <id> --provider <p> --model <m>`, when the run
/// picked a model and T3's provider is set (t3 takes only the pair).
fn t3_configure(
    settings: &AgentsSettings,
    id: &str,
    model: Option<&str>,
    path: &str,
) -> Option<CommandLine> {
    let model = model.map(str::trim).filter(|m| !m.is_empty())?;
    let provider = settings.t3_provider.trim();
    if provider.is_empty() {
        return None;
    }
    Some(t3_cli(
        settings,
        &[
            "thread",
            "configure",
            id,
            "--provider",
            provider,
            "--model",
            model,
            "--json",
        ],
        path,
    ))
}

/// The child's environment: `PATH` with the CLI folders, and the session id
/// and agent for the `slate mcp` it starts (presence matches the plan's
/// session and names the agent).
pub(crate) fn env_for(path: &str, session: &str, agent: AgentKind) -> Vec<(String, String)> {
    vec![
        ("PATH".to_string(), path.to_string()),
        ("SLATE_AGENT_SESSION".to_string(), session.to_string()),
        ("SLATE_AGENT".to_string(), agent.name().to_string()),
    ]
}

mod poll;
#[cfg(test)]
mod tests;

//! A plan's agent runs (or a lone Page's: one outside any plan), kept
//! across restarts: one small JSON-lines log per plan or Page in the data
//! dir (`<data root>/runs/<uid>.jsonl`, never in a Space), a line per
//! change to a run (started, touched Pages, ended), the latest line for a
//! run winning. The Agent panel's history and the Sessions view read it;
//! [`sessions`] groups the runs by agent session. Beside it, `<uid>.session`
//! holds the current agent session ([`RunLog::current`]; see
//! `crate::agent_session`), and `<uid>.tours` the tours another model was
//! asked for ([`RunLog::claim_tour`]).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::agents::{AgentKind, AgentSession, RunMode};

/// One run: a prompt sent to an agent, headless or in a terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    pub id: u64,
    pub space: String,
    /// The Page the run is for.
    pub page: String,
    /// Its plan's `plan.md`, when it is in one.
    pub plan: Option<String>,
    /// The `uid:` of its session Page (its plan, else the Page itself):
    /// the log the run is kept in. (Named for plans, which were first.)
    #[serde(default)]
    pub plan_uid: Option<String>,
    pub agent: AgentKind,
    pub mode: RunMode,
    /// The command line, as a shell would take it.
    pub command: String,
    pub prompt: String,
    /// The plan's session id.
    pub session: Option<String>,
    /// Unix seconds.
    pub started: i64,
    pub ended: Option<i64>,
    pub exit_code: Option<i32>,
    /// Pages changed outside slate while it ran.
    pub pages: Vec<String>,
    /// True while its process is working on it.
    pub running: bool,
    /// The ticket a run in its own session is for (a worktree run).
    #[serde(default)]
    pub ticket: Option<String>,
    /// The worktree it ran in.
    #[serde(default)]
    pub worktree: Option<String>,
}

/// The run logs in one folder.
#[derive(Debug, Clone)]
pub struct RunLog {
    dir: PathBuf,
}

/// A plan uid safe as a file name.
fn file_name(uid: &str) -> String {
    uid.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn read_file(file: &Path) -> Vec<RunRecord> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut latest: BTreeMap<u64, RunRecord> = BTreeMap::new();
    for line in text.lines() {
        if let Ok(run) = serde_json::from_str::<RunRecord>(line) {
            latest.insert(run.id, run);
        }
    }
    latest.into_values().collect()
}

impl RunLog {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn file(&self, plan_uid: &str) -> PathBuf {
        self.dir.join(format!("{}.jsonl", file_name(plan_uid)))
    }

    /// Takes the plan's log lock (`.<uid>.lock` beside it), held until the
    /// file returned is dropped, so an append never lands in a log that
    /// [`RunLog::forget`] is replacing (in this process or another).
    fn lock(&self, plan_uid: &str) -> std::io::Result<std::fs::File> {
        std::fs::create_dir_all(&self.dir)?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join(format!(".{}.lock", file_name(plan_uid))))?;
        file.lock()?;
        Ok(file)
    }

    /// Adds `run` as it is now to its plan's log; false (nothing written)
    /// for a run outside a plan.
    pub fn append(&self, run: &RunRecord) -> std::io::Result<bool> {
        let Some(uid) = &run.plan_uid else {
            return Ok(false);
        };
        let _lock = self.lock(uid)?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.file(uid))?;
        let line = serde_json::to_string(run).expect("a run serialises");
        writeln!(file, "{line}")?;
        Ok(true)
    }

    /// The plan's runs, each as last written, oldest first. Unreadable
    /// lines are skipped.
    pub fn runs(&self, plan_uid: &str) -> Vec<RunRecord> {
        read_file(&self.file(plan_uid))
    }

    /// Every plan's runs, oldest first.
    pub fn all(&self) -> Vec<RunRecord> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut runs: Vec<RunRecord> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
            .flat_map(|p| read_file(&p))
            .collect();
        runs.sort_by_key(|r| (r.started, r.id));
        runs
    }

    /// The highest run id in any log (new runs count on from it).
    pub fn last_id(&self) -> u64 {
        self.all().iter().map(|r| r.id).max().unwrap_or(0)
    }

    fn session_file(&self, plan_uid: &str) -> PathBuf {
        self.dir.join(format!("{}.session", file_name(plan_uid)))
    }

    /// The plan's current agent session (`<plan uid>.session`), if it has
    /// one that reads.
    pub fn current(&self, plan_uid: &str) -> Option<AgentSession> {
        let text = std::fs::read_to_string(self.session_file(plan_uid)).ok()?;
        AgentSession::parse(&text)
    }

    /// Sets (or with `None` drops) the plan's current agent session.
    pub fn set_current(
        &self,
        plan_uid: &str,
        session: Option<&AgentSession>,
    ) -> std::io::Result<()> {
        let file = self.session_file(plan_uid);
        match session {
            Some(s) => {
                std::fs::create_dir_all(&self.dir)?;
                let tmp = self
                    .dir
                    .join(format!(".{}.session.partial", file_name(plan_uid)));
                std::fs::write(&tmp, format!("{s}\n"))?;
                crate::platform::replace_file(&tmp, &file)
            }
            None => match std::fs::remove_file(file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        }
    }

    /// Whether a tour of `page` at the commit `head` is the caller's to have
    /// written (`crate::code_review`): the first to ask, in any process, and
    /// nobody after. Kept in `<plan uid>.tours` beside the plan's log.
    pub fn claim_tour(&self, plan_uid: &str, page: &str, head: &str) -> std::io::Result<bool> {
        let _lock = self.lock(plan_uid)?;
        let file = self.tours_file(plan_uid);
        let claim = format!("{head} {page}");
        let claimed = match std::fs::read_to_string(&file) {
            Ok(claimed) => claimed,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        if claimed.lines().any(|l| l == claim) {
            return Ok(false);
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)?;
        writeln!(file, "{claim}")?;
        Ok(true)
    }

    fn tours_file(&self, plan_uid: &str) -> PathBuf {
        self.dir.join(format!("{}.tours", file_name(plan_uid)))
    }

    /// Deletes the plan's (or ticket's) run log and `.session` file, under
    /// its log lock (left in place, as `forget` leaves it); returns how
    /// many of the two there were. What was claimed of its tours goes too.
    pub fn remove(&self, uid: &str) -> std::io::Result<usize> {
        let _lock = self.lock(uid)?;
        match std::fs::remove_file(self.tours_file(uid)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let mut removed = 0;
        for file in [self.file(uid), self.session_file(uid)] {
            match std::fs::remove_file(file) {
                Ok(()) => removed += 1,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        Ok(removed)
    }

    /// The session ids any log or `.session` file other than `uids`' uses.
    pub fn sessions_elsewhere(&self, uids: &[String]) -> std::collections::HashSet<String> {
        let mine: Vec<String> = uids.iter().map(|u| file_name(u)).collect();
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Default::default();
        };
        let mut ids = std::collections::HashSet::new();
        for path in entries.flatten().map(|e| e.path()) {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if stem.starts_with('.') || mine.iter().any(|m| m == stem) {
                continue;
            }
            match path.extension().and_then(|e| e.to_str()) {
                Some("jsonl") => ids.extend(read_file(&path).into_iter().filter_map(|r| r.session)),
                Some("session") => {
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    ids.extend(AgentSession::parse(&text).map(|s| s.id));
                }
                _ => {}
            }
        }
        ids
    }

    /// Drops session `session`'s runs from the plan's log (the rest kept,
    /// one line each); returns how many went.
    pub fn forget(&self, plan_uid: &str, session: &str) -> std::io::Result<usize> {
        let _lock = self.lock(plan_uid)?;
        let runs = self.runs(plan_uid);
        let (gone, kept): (Vec<_>, Vec<_>) = runs
            .into_iter()
            .partition(|r| r.session.as_deref() == Some(session));
        if gone.is_empty() {
            return Ok(0);
        }
        let file = self.file(plan_uid);
        let tmp = self
            .dir
            .join(format!(".{}.jsonl.partial", file_name(plan_uid)));
        let text: String = kept
            .iter()
            .map(|r| serde_json::to_string(r).expect("a run serialises") + "\n")
            .collect();
        std::fs::write(&tmp, text)?;
        crate::platform::replace_file(&tmp, &file)?;
        Ok(gone.len())
    }
}

/// One agent session of a plan, as the Sessions view lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionSummary {
    pub agent: AgentKind,
    pub id: String,
    /// Unix seconds: its first run's start, and its latest activity (a
    /// run's end, or start while running); 0 with no runs.
    pub started: i64,
    pub last_active: i64,
    /// A process (or an agent writing through slate's MCP) is on it now.
    pub live: bool,
    /// It is the plan's `agent_session:`.
    pub current: bool,
    pub run_count: usize,
    /// Every Page its runs touched, once, in the order first touched.
    pub pages: Vec<String>,
    /// Its runs, newest first.
    pub runs: Vec<RunRecord>,
}

/// A plan's sessions from its `runs`: the `current` one (its
/// `agent_session:`) listed even before a logged run, `live` the session
/// ids at work now. Newest activity first.
pub fn sessions(
    runs: &[RunRecord],
    current: Option<&AgentSession>,
    live: &[String],
) -> Vec<SessionSummary> {
    let mut by_id: Vec<SessionSummary> = Vec::new();
    for run in runs {
        let Some(id) = &run.session else { continue };
        let at = match by_id.iter().position(|s| &s.id == id) {
            Some(at) => at,
            None => {
                by_id.push(SessionSummary {
                    agent: run.agent,
                    id: id.clone(),
                    started: run.started,
                    last_active: run.started,
                    live: false,
                    current: false,
                    run_count: 0,
                    pages: Vec::new(),
                    runs: Vec::new(),
                });
                by_id.len() - 1
            }
        };
        let s = &mut by_id[at];
        s.started = s.started.min(run.started);
        s.last_active = s.last_active.max(run.ended.unwrap_or(run.started));
        s.run_count += 1;
        for p in &run.pages {
            if !s.pages.contains(p) {
                s.pages.push(p.clone());
            }
        }
        s.runs.push(run.clone());
    }
    if let Some(c) = current
        && !by_id.iter().any(|s| s.id == c.id)
    {
        by_id.push(SessionSummary {
            agent: c.agent,
            id: c.id.clone(),
            started: 0,
            last_active: 0,
            live: false,
            current: false,
            run_count: 0,
            pages: Vec::new(),
            runs: Vec::new(),
        });
    }
    for s in &mut by_id {
        s.current = current.is_some_and(|c| c.id == s.id);
        s.live = live.contains(&s.id) || s.runs.iter().any(|r| r.running);
        s.runs.sort_by_key(|a| std::cmp::Reverse((a.started, a.id)));
    }
    by_id.sort_by(|a, b| {
        b.last_active
            .cmp(&a.last_active)
            .then(b.current.cmp(&a.current))
    });
    by_id
}

//! Cleaning up a plan's sessions (`Space::clean_up_sessions`): a plan Done
//! more than N days ago has its Claude transcripts moved to the Trash (a
//! fake that moves them into a temp folder and records each), its OpenCode
//! sessions deleted through `opencode` (a fake runner: missing → skipped and
//! reported), its T3 Code threads left in T3 Code (its CLI can't delete
//! them), and its run log and `.session` files (the plan's and its
//! tickets') deleted. Pages, worktrees and a plan Done 6 days ago stay.

mod support;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use slate_core::agents::{AgentKind, AgentSession, RunMode};
use slate_core::cleanup::{Cleanup, Trash};
use slate_core::runner::{CommandRunner, Ran};
use slate_core::runs::{RunLog, RunRecord};
use slate_core::transcript::claude_project_dir;
use support::TempSpace;

const OLD: &str = "projects/app/plans/2026-12-01-old/plan.md";
const RECENT: &str = "projects/app/plans/2026-12-10-recent/plan.md";

/// Moves each file into its own folder and records where it was.
struct FakeTrash {
    bin: tempfile::TempDir,
    trashed: Mutex<Vec<PathBuf>>,
}

impl FakeTrash {
    fn new() -> Self {
        Self {
            bin: tempfile::tempdir().unwrap(),
            trashed: Mutex::new(Vec::new()),
        }
    }
}

impl Trash for FakeTrash {
    fn trash(&self, file: &Path) -> Result<(), String> {
        let mut trashed = self.trashed.lock().unwrap();
        let to = self.bin.path().join(trashed.len().to_string());
        std::fs::rename(file, to).map_err(|e| e.to_string())?;
        trashed.push(file.to_path_buf());
        Ok(())
    }
}

/// Answers `opencode` (or says it isn't installed) and records each call.
struct FakeOpenCode {
    installed: bool,
    calls: Mutex<Vec<String>>,
}

impl FakeOpenCode {
    fn new(installed: bool) -> Self {
        Self {
            installed,
            calls: Mutex::new(Vec::new()),
        }
    }
}

impl CommandRunner for FakeOpenCode {
    fn run(&self, program: &str, args: &[&str], _cwd: &Path) -> Result<Ran, String> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("{program} {}", args.join(" ")));
        if !self.installed {
            return Err(format!("{program} isn't installed"));
        }
        Ok(Ran {
            code: 0,
            stdout: String::new(),
            stderr: String::new(),
        })
    }
}

fn run(
    id: u64,
    plan_uid: &str,
    agent: AgentKind,
    session: &str,
    worktree: Option<&str>,
) -> RunRecord {
    RunRecord {
        id,
        space: "chalk".into(),
        page: OLD.into(),
        plan: Some(OLD.into()),
        plan_uid: Some(plan_uid.into()),
        agent,
        mode: RunMode::Terminal,
        command: "claude".into(),
        prompt: "/sw:build".into(),
        session: Some(session.into()),
        started: id as i64,
        ended: Some(id as i64),
        exit_code: Some(0),
        pages: Vec::new(),
        running: false,
        ticket: None,
        worktree: worktree.map(str::to_string),
    }
}

fn claude(id: &str) -> AgentSession {
    AgentSession {
        agent: AgentKind::Claude,
        id: id.into(),
    }
}

fn put(file: &Path) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, "{}\n").unwrap();
}

struct World {
    env: TempSpace,
    log: RunLog,
    _data: tempfile::TempDir,
    /// sess-a (the plan's, in the Space's folder), its folder, sess-b (a
    /// ticket's, in its worktree), sess-c (the recent plan's), sess-z (none's).
    a: PathBuf,
    a_dir: PathBuf,
    b: PathBuf,
    c: PathBuf,
    z: PathBuf,
    worktree: PathBuf,
}

/// The old plan (Done 2026-12-20) with TICK-001 and 002, the recent one
/// (Done 2026-12-22), an open one; their run logs, sessions and transcripts.
fn world() -> World {
    let env = TempSpace::new();
    let dir = "projects/app/plans/2026-12-01-old";
    env.put(
        OLD,
        "---\ntype: plan\nuid: plan-old\nstatus: done\ndone: 2026-12-20\n---\n# Old\n",
    );
    env.put(
        &format!("{dir}/tickets/TICK-001-a.md"),
        "---\ntype: ticket\nid: TICK-001\nuid: t-001\nstatus: done\n---\n# TICK-001: A\n",
    );
    env.put(
        &format!("{dir}/tickets/TICK-002-b.md"),
        "---\ntype: ticket\nid: TICK-002\nuid: t-002\nstatus: done\n---\n# TICK-002: B\n",
    );
    env.put(
        RECENT,
        "---\ntype: plan\nuid: plan-recent\nstatus: done\ndone: 2026-12-22\n---\n# Recent\n",
    );
    env.put(
        "projects/app/plans/2026-12-15-open/plan.md",
        "---\ntype: plan\nuid: plan-open\nstatus: doing\n---\n# Open\n",
    );
    let data = tempfile::tempdir().unwrap();
    let log = RunLog::new(data.path().join("runs"));
    let home = env.home();
    let worktree = home.join("git/app/.worktrees/2026-12-01-old-TICK-001");
    std::fs::create_dir_all(&worktree).unwrap();
    let wt = worktree.display().to_string();
    log.append(&run(1, "plan-old", AgentKind::Claude, "sess-a", None))
        .unwrap();
    log.append(&run(2, "plan-old", AgentKind::OpenCode, "oc-1", None))
        .unwrap();
    log.append(&run(3, "plan-old", AgentKind::Claude, "sess-b", Some(&wt)))
        .unwrap();
    log.append(&run(4, "plan-recent", AgentKind::Claude, "sess-c", None))
        .unwrap();
    log.set_current("plan-old", Some(&claude("sess-a")))
        .unwrap();
    log.set_current("t-001", Some(&claude("sess-b"))).unwrap();
    log.set_current("plan-recent", Some(&claude("sess-c")))
        .unwrap();
    let space_dir = env.spaces().default_space().path().to_path_buf();
    let a = claude_project_dir(&home, &space_dir).join("sess-a.jsonl");
    let a_dir = claude_project_dir(&home, &space_dir).join("sess-a");
    let b = claude_project_dir(&home, &worktree).join("sess-b.jsonl");
    let c = claude_project_dir(&home, &space_dir).join("sess-c.jsonl");
    let z = claude_project_dir(&home, &space_dir).join("sess-z.jsonl");
    for f in [&a, &b, &c, &z] {
        put(f);
    }
    put(&a_dir.join("subagents/agent-1.jsonl"));
    World {
        env,
        log,
        _data: data,
        a,
        a_dir,
        b,
        c,
        z,
        worktree,
    }
}

fn today() -> jiff::civil::Date {
    "2026-12-28".parse().unwrap()
}

#[test]
fn a_plan_done_over_7_days_loses_its_sessions_and_logs_the_rest_stay() {
    let w = world();
    let space = w.env.spaces().default_space().clone();
    let pages_before: Vec<String> = [OLD, RECENT].iter().map(|p| w.env.contents(p)).collect();
    let trash = FakeTrash::new();
    let opencode = FakeOpenCode::new(true);

    let done = space.clean_up_sessions(7, today(), &w.log, &w.env.home(), &opencode, &trash);

    assert_eq!(
        done,
        Cleanup {
            plans: vec![OLD.to_string()],
            trashed: vec![w.a.clone(), w.a_dir.clone(), w.b.clone()],
            opencode: vec!["oc-1".to_string()],
            logs: 3,
            skipped: vec![],
        }
    );
    assert_eq!(
        *trash.trashed.lock().unwrap(),
        vec![w.a.clone(), w.a_dir.clone(), w.b.clone()]
    );
    assert_eq!(
        *opencode.calls.lock().unwrap(),
        vec!["opencode session delete oc-1"]
    );
    assert!(w.log.runs("plan-old").is_empty());
    assert_eq!(w.log.current("plan-old"), None);
    assert_eq!(w.log.current("t-001"), None);
    // Done 6 days ago: untouched.
    assert_eq!(w.log.runs("plan-recent").len(), 1);
    assert_eq!(w.log.current("plan-recent"), Some(claude("sess-c")));
    assert!(w.c.exists() && w.z.exists());
    // Pages and worktrees are never touched.
    let pages_after: Vec<String> = [OLD, RECENT].iter().map(|p| w.env.contents(p)).collect();
    assert_eq!(pages_after, pages_before);
    assert!(w.worktree.is_dir());

    // A second cleanup finds nothing left.
    let again = space.clean_up_sessions(7, today(), &w.log, &w.env.home(), &opencode, &trash);
    assert_eq!(again, Cleanup::default());
}

#[test]
fn opencode_missing_skips_its_sessions_and_says_so_the_rest_still_go() {
    let w = world();
    let space = w.env.spaces().default_space().clone();
    let trash = FakeTrash::new();
    let opencode = FakeOpenCode::new(false);

    let done = space.clean_up_sessions(7, today(), &w.log, &w.env.home(), &opencode, &trash);

    assert_eq!(done.opencode, Vec::<String>::new());
    assert_eq!(
        done.skipped,
        vec!["OpenCode session oc-1 not removed: opencode isn't installed".to_string()]
    );
    assert_eq!(
        done.trashed,
        vec![w.a.clone(), w.a_dir.clone(), w.b.clone()]
    );
    // Something skipped: the plan's logs stay, so tomorrow tries again.
    assert_eq!(done.plans, vec![OLD.to_string()]);
    assert_eq!(done.logs, 0);
    assert_eq!(w.log.runs("plan-old").len(), 3);

    let installed = FakeOpenCode::new(true);
    let again = space.clean_up_sessions(7, today(), &w.log, &w.env.home(), &installed, &trash);
    assert_eq!(again.opencode, vec!["oc-1".to_string()]);
    assert_eq!(again.logs, 3);
}

#[test]
fn opencode_failing_is_skipped_with_what_it_said() {
    let w = world();
    let space = w.env.spaces().default_space().clone();
    struct Failing;
    impl CommandRunner for Failing {
        fn run(&self, _: &str, _: &[&str], _: &Path) -> Result<Ran, String> {
            Ok(Ran {
                code: 1,
                stdout: String::new(),
                stderr: "no such session\n".into(),
            })
        }
    }

    let done = space.clean_up_sessions(
        7,
        today(),
        &w.log,
        &w.env.home(),
        &Failing,
        &FakeTrash::new(),
    );

    assert_eq!(
        done.skipped,
        vec!["OpenCode session oc-1 not removed: no such session".to_string()]
    );
}

#[test]
fn a_session_another_plan_or_page_still_uses_is_left_alone() {
    let w = world();
    let space = w.env.spaces().default_space().clone();
    // sess-a is now also an Inbox Page's current session, and sess-b ran
    // for the open plan too.
    w.log
        .set_current("inbox-page", Some(&claude("sess-a")))
        .unwrap();
    w.log
        .append(&run(5, "plan-open", AgentKind::Claude, "sess-b", None))
        .unwrap();
    let trash = FakeTrash::new();

    let done = space.clean_up_sessions(
        7,
        today(),
        &w.log,
        &w.env.home(),
        &FakeOpenCode::new(true),
        &trash,
    );

    assert_eq!(done.trashed, Vec::<PathBuf>::new());
    assert_eq!(done.opencode, vec!["oc-1".to_string()]);
    assert!(w.a.exists() && w.b.exists());
}

#[test]
fn a_plan_with_a_run_under_way_waits() {
    let w = world();
    let space = w.env.spaces().default_space().clone();
    let mut live = run(6, "plan-old", AgentKind::Claude, "sess-a", None);
    live.running = true;
    w.log.append(&live).unwrap();

    let done = space.clean_up_sessions(
        7,
        today(),
        &w.log,
        &w.env.home(),
        &FakeOpenCode::new(true),
        &FakeTrash::new(),
    );

    assert_eq!(done, Cleanup::default());
    assert!(w.a.exists());
}

#[test]
fn done_exactly_7_days_ago_or_without_a_done_date_stays() {
    let w = world();
    let space = w.env.spaces().default_space().clone();
    w.env.put(
        OLD,
        "---\ntype: plan\nuid: plan-old\nstatus: done\ndone: 2026-12-21\n---\n# Old\n",
    );
    let opencode = FakeOpenCode::new(true);
    let trash = FakeTrash::new();
    assert_eq!(
        space.clean_up_sessions(7, today(), &w.log, &w.env.home(), &opencode, &trash),
        Cleanup::default()
    );

    w.env.put(
        OLD,
        "---\ntype: plan\nuid: plan-old\nstatus: done\n---\n# Old\n",
    );
    assert_eq!(
        space.clean_up_sessions(7, today(), &w.log, &w.env.home(), &opencode, &trash),
        Cleanup::default()
    );
    assert_eq!(w.log.runs("plan-old").len(), 3);
}

#[test]
fn a_longer_window_or_zero_days_cleans_nothing() {
    let w = world();
    let space = w.env.spaces().default_space().clone();
    let trash = FakeTrash::new();
    let opencode = FakeOpenCode::new(true);

    for days in [8, 0] {
        let done = space.clean_up_sessions(days, today(), &w.log, &w.env.home(), &opencode, &trash);
        assert_eq!(done, Cleanup::default(), "{days} days");
    }
    assert!(w.a.exists());
    assert_eq!(w.log.runs("plan-old").len(), 3);
}

#[test]
fn a_t3_thread_stays_in_t3_and_never_blocks_the_cleanup() {
    let w = world();
    w.log
        .append(&run(5, "plan-old", AgentKind::T3, "th-1", None))
        .unwrap();
    let space = w.env.spaces().default_space().clone();
    let trash = FakeTrash::new();
    let opencode = FakeOpenCode::new(true);

    let done = space.clean_up_sessions(7, today(), &w.log, &w.env.home(), &opencode, &trash);

    assert_eq!(
        done.opencode,
        vec!["oc-1".to_string()],
        "OpenCode's session is still deleted"
    );
    assert!(
        done.skipped.is_empty(),
        "t3's CLI has no thread delete, so nothing is skipped and the logs still go"
    );
    assert!(w.log.runs("plan-old").is_empty());
    assert!(
        !opencode
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.contains("th-1")),
        "no CLI is asked about the thread"
    );
}

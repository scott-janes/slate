//! A Build claims its ticket before it starts, in a Space slate syncs (real
//! git: this computer's Space, another's clone, a bare remote), and gives it
//! back when the agent doesn't start.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use super::agents::{agent_env, give_repo};
use super::*;
use crate::agent::fake::FakeRunner;
use crate::agent::{AgentRuns, RunRecord, RunRequest};
use crate::app::claims::Claiming;
use slate_core::claim::{Claim, Past};
use slate_core::format::Document;
use slate_core::spaces::Space;

const PLAN: &str = "plans/v1/plan.md";
const T20: &str = "plans/v1/tickets/TICK-020-t.md";
const T21: &str = "plans/v1/tickets/TICK-021-t.md";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        // Long ago: nothing here waits for a review.
        .env("GIT_AUTHOR_DATE", "2026-01-01T09:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T09:00:00Z")
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// This computer, Laptop, with the Space `notes` (plan v1, its tickets
/// TICK-020 and TICK-021 ready), and the same Space on another, Desk.
struct Synced {
    root: tempfile::TempDir,
    config: SpacesConfig,
    desk: Space,
    history: Mutex<AutoCommit>,
    repo: PathBuf,
}

fn synced(auto_sync: bool) -> Synced {
    let root = tempfile::TempDir::new().unwrap();
    let at = root.path();
    let config = config_with_space(at);
    let settings = |computer: &str, sync: bool| {
        let spaces = if sync { "[\"notes\"]" } else { "[]" };
        format!("\n[agents]\ncomputer = \"{computer}\"\n\n[history]\nauto_sync_spaces = {spaces}\n")
    };
    let file = at.join("config/config.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text + &settings("Laptop", auto_sync)).unwrap();

    let notes = at.join("notes");
    std::fs::create_dir_all(notes.join("plans/v1/tickets")).unwrap();
    std::fs::write(
        notes.join(PLAN),
        "---\ntype: plan\nstatus: todo\nstage: specced\nproject: p\n---\n# V1\n",
    )
    .unwrap();
    for (n, path) in [(20, T20), (21, T21)] {
        let text = format!(
            "---\ntype: ticket\nid: TICK-0{n}\nuid: ticket{n}\nstatus: todo\nbranch: feat/v1-{n}\n---\n# TICK-0{n}: T\n"
        );
        std::fs::write(notes.join(path), text).unwrap();
    }
    let repo = give_repo(at);
    git(&repo, &["init", "--quiet", "-b", "main"]);
    std::fs::write(repo.join("readme"), "r").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "--quiet", "-m", "Start"]);

    git(at, &["init", "--quiet", "--bare", "-b", "main", "remote"]);
    let url = at.join("remote").display().to_string();
    git(&notes, &["init", "--quiet", "-b", "main"]);
    git(&notes, &["add", "-A"]);
    git(&notes, &["commit", "--quiet", "-m", "Start"]);
    git(&notes, &["remote", "add", "origin", &url]);
    git(&notes, &["push", "--quiet", "-u", "origin", "main"]);
    git(at, &["clone", "--quiet", &url, "desk"]);

    std::fs::create_dir_all(at.join("config-desk")).unwrap();
    std::fs::write(
        at.join("config-desk/config.toml"),
        format!(
            "[[space]]\nname = \"notes\"\npath = '{}'\n{}",
            at.join("desk").display(),
            settings("Desk", true)
        ),
    )
    .unwrap();
    let desk = SpacesConfig::new(at.join("config-desk"), at.join("home"));
    Synced {
        desk: desk.load().unwrap().default_space().clone(),
        config,
        history: Mutex::new(AutoCommit::default()),
        repo,
        root,
    }
}

impl Synced {
    fn space(&self) -> WindowSpace<'_> {
        notes(&self.config).claiming(Claiming {
            history: &self.history,
            today: "2026-01-16".parse().unwrap(),
        })
    }

    fn prepare(&self, path: &str, purpose: RunFor) -> CommandResult<RunRequest> {
        let env = agent_env(self.root.path());
        self.space().prepare_run(path, None, None, purpose, &env)
    }

    /// The computer that builds the Page at `path`, as Desk sees it.
    fn seen_from_desk(&self, path: &str) -> Option<String> {
        self.desk.sync().unwrap();
        let text = std::fs::read_to_string(self.desk.path().join(path)).unwrap();
        Claim::of(path, &Document::parse(text)).map(|c| c.computer)
    }

    fn claimed_on_desk(&self, path: &str) {
        let settings = slate_core::settings::History {
            auto_sync_spaces: vec!["notes".into()],
            ..Default::default()
        };
        let day = "2026-01-16".parse().unwrap();
        self.desk
            .claim(path, Past::Nothing, &settings, day, Duration::from_secs(30))
            .unwrap();
    }

    fn here(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.path().join("notes").join(path)).unwrap()
    }

    fn unplug(&self) {
        std::fs::rename(self.root.path().join("remote"), self.root.path().join("r")).unwrap();
    }
}

fn agent_runs(fake: &Arc<FakeRunner>) -> AgentRuns {
    AgentRuns::new(fake.clone(), Arc::new(|_| {}), Arc::new(|| 1000))
        .on(slate_core::platform::Os::Mac)
}

#[test]
fn a_build_has_its_ticket_on_every_computer_before_it_starts() {
    let s = synced(true);

    let req = s.prepare(T20, RunFor::NextStep).unwrap();

    assert!(req.claim.made.is_some());
    assert_eq!(req.claim.warning, None);
    assert_eq!(s.seen_from_desk(T20).as_deref(), Some("Laptop"));
}

#[test]
fn a_plans_build_is_told_which_ticket_it_claimed() {
    let s = synced(true);

    let req = s.prepare(PLAN, RunFor::NextStep).unwrap();

    assert!(req.prompt.contains("TICK-020"), "{}", req.prompt);
    assert_eq!(s.seen_from_desk(T20).as_deref(), Some("Laptop"));
    assert_eq!(s.seen_from_desk(T21), None);
}

#[test]
fn a_ticket_another_computer_just_took_isnt_built_unless_told_to() {
    let s = synced(true);
    s.claimed_on_desk(T20);

    // Nothing of it has arrived here yet.
    let refused = s.prepare(T20, RunFor::Worktree).unwrap_err();
    assert_eq!(refused, "TICK-020 is already being built on Desk");
    assert!(!s.repo.join(".worktrees").exists(), "no worktree is made");

    s.prepare(T20, RunFor::BuildAnyway).unwrap();
    assert_eq!(s.seen_from_desk(T20).as_deref(), Some("Laptop"));
}

#[test]
fn an_agent_that_doesnt_start_leaves_the_ticket_as_it_was_everywhere() {
    let s = synced(true);
    let before = s.here(T20);
    let req = s.prepare(T20, RunFor::NextStep).unwrap();
    assert_ne!(s.here(T20), before);

    let failed = s
        .space()
        .launch(req, |_| Err("can't start claude: not found".into()));

    assert_eq!(failed.unwrap_err(), "can't start claude: not found");
    assert_eq!(s.here(T20), before);
    assert_eq!(s.seen_from_desk(T20), None);
}

#[test]
fn with_the_remote_away_a_parallel_run_starts_and_warns_once() {
    let s = synced(true);
    s.unplug();
    let env = agent_env(s.root.path());
    let runs = agent_runs(&Arc::new(FakeRunner::default()));
    let warnings = Mutex::new(Vec::new());
    let start = |req: RunRequest| {
        warnings.lock().unwrap().push(req.claim.warning.clone());
        runs.run(req)
    };
    let space = s.space();
    let run = space
        .with(|n| {
            n.ticket_run_plan(PLAN, &AgentsSettings::default(), None)
                .map_err(message)
        })
        .unwrap();

    let started: Vec<RunRecord> = TicketRuns::default()
        .start(&space, run, &env, &start)
        .unwrap()
        .into_iter()
        .map(Result::unwrap)
        .collect();

    assert_eq!(started.len(), 2);
    let warnings = warnings.into_inner().unwrap();
    assert!(warnings[0].is_some());
    assert_eq!(warnings[1], None);
}

#[test]
fn a_parallel_run_claims_each_ticket() {
    let s = synced(true);
    let env = agent_env(s.root.path());
    let runs = agent_runs(&Arc::new(FakeRunner::default()));
    let space = s.space();
    let run = space
        .with(|n| {
            n.ticket_run_plan(PLAN, &AgentsSettings::default(), None)
                .map_err(message)
        })
        .unwrap();

    let started = TicketRuns::default()
        .start(&space, run, &env, &|req| runs.run(req))
        .unwrap();

    assert!(started.iter().all(Result::is_ok), "{started:?}");
    assert_eq!(s.seen_from_desk(T20).as_deref(), Some("Laptop"));
    assert_eq!(s.seen_from_desk(T21).as_deref(), Some("Laptop"));
}

#[test]
fn a_space_slate_doesnt_sync_by_itself_is_built_in_as_ever() {
    let s = synced(false);
    let before = s.here(T20);
    s.unplug();

    let req = s.prepare(T20, RunFor::NextStep).unwrap();

    assert!(req.claim.made.is_none());
    assert_eq!(req.claim.warning, None);
    assert_eq!(s.here(T20), before);
}

/// An editor with the ticket open shows what the claim changed, asked for
/// there or not: with the old text, its next save would be a conflict.
#[test]
fn a_claim_and_its_end_reach_the_windows() {
    let s = synced(true);
    let (watcher, timing, rx) = watched(&s.config);
    let env = agent_env(s.root.path());
    let space = WindowSpace::new(&s.config, "notes", Some(&watcher)).claiming(Claiming {
        history: &s.history,
        today: "2026-01-16".parse().unwrap(),
    });
    let outside = |batch: PageChanges| {
        let mut changes = batch.changes.into_iter();
        changes.any(|c| c.path == T21 && c.origin == Origin::Outside)
    };

    let req = space
        .prepare_run(T21, None, None, RunFor::NextStep, &env)
        .unwrap();
    assert!(outside(next_batch(&watcher, &timing, &rx, &[T21])));
    space.launch(req, |_| Err("no".into())).unwrap_err();

    assert!(outside(next_batch(&watcher, &timing, &rx, &[T21])));
}

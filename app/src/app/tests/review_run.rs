//! Request changes on a code review: which session goes on with the change,
//! where, and with what; and when nothing is started.

use slate_core::activity::{self, Activity, ActivityState, HookEvent};
use slate_core::code_review::ReviewRange;
use slate_core::runs::{RunLog, RunRecord};

use super::agents::{agent_env, give_repo};
use super::*;
use crate::agent::AgentRuns;
use crate::agent::fake::{FakeRunner, cli_stub};

const PLAN: &str = "projects/p/plans/v1/plan.md";
const TICKET: &str = "projects/p/plans/v1/tickets/TICK-001-two.md";
const OTHER: &str = "projects/p/plans/v1/tickets/TICK-002-three.md";
const REVIEW: &str = "projects/p/plans/v1/reviews/2026-12-24-tick-001-code.md";
const WAITING: &str = "status: awaiting-you\nreview_head: a1b2c3d";

/// Plan v1 of project `p`, whose TICK-001 waits for its code review.
struct Rig {
    root: tempfile::TempDir,
    config: SpacesConfig,
    env: AgentEnv,
    fake: Arc<FakeRunner>,
    runs: AgentRuns,
}

fn rig() -> Rig {
    let root = tempfile::tempdir().unwrap();
    let config = config_with_space(root.path());
    give_repo(root.path());
    let env = agent_env(root.path());
    for cli in ["opencode", "t3"] {
        cli_stub(&root.path().join("bin"), cli);
    }
    let agents = AgentsSettings {
        sw_skills: root.path().join("skills").display().to_string(),
        t3_output: slate_core::agents::T3Output::Final,
        ..Default::default()
    };
    let settings = Settings {
        agents,
        ..Settings::default()
    };
    config.save_settings(&settings).unwrap();
    let fake = Arc::new(FakeRunner::default());
    let runs = AgentRuns::new(fake.clone(), Arc::new(|_| {}), Arc::new(|| 1000))
        .on(slate_core::platform::Os::Mac)
        .with_log(RunLog::new(config.runs_dir()));
    let rig = Rig {
        root,
        config,
        env,
        fake,
        runs,
    };
    let map = rig.text("_config.md");
    let map = map.replace("| Slug |", "| Slug | Code review |");
    let map = map
        .replace("|---|\n", "|---|---|\n")
        .replace("| p |", "| p | on |");
    rig.put("_config.md", &map);
    rig.put(
        PLAN,
        "---\ntype: plan\nuid: planplan\nstatus: doing\n---\n# V1\n",
    );
    rig.put(TICKET, &ticket(1, WAITING));
    rig
}

fn ticket(n: u32, front: &str) -> String {
    format!("---\ntype: ticket\nid: TICK-00{n}\nuid: ticket0{n}\n{front}\n---\n# TICK-00{n}: T\n")
}

impl Rig {
    fn put(&self, path: &str, text: &str) {
        let file = self.root.path().join("notes").join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn text(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.path().join("notes").join(path)).unwrap()
    }

    fn session(&self, uid: &str, session: &str) {
        let session = AgentSession::parse(session).unwrap();
        let log = notes(&self.config).run_log();
        log.set_current(uid, Some(&session)).unwrap();
    }

    /// An earlier build of TICK-001 in a worktree, in the plan's run log.
    fn built_in(&self, worktree: &std::path::Path, session: &str) {
        let run = RunRecord {
            id: 7,
            space: "notes".into(),
            page: TICKET.into(),
            plan: Some(PLAN.into()),
            plan_uid: Some("planplan".into()),
            agent: AgentKind::Claude,
            mode: RunMode::Terminal,
            command: String::new(),
            prompt: String::new(),
            session: Some(session.into()),
            started: 1,
            ended: Some(1),
            exit_code: Some(0),
            pages: Vec::new(),
            running: false,
            ticket: Some(TICKET.into()),
            worktree: Some(worktree.display().to_string()),
        };
        notes(&self.config).run_log().append(&run).unwrap();
    }

    fn doing(&self, session: &str, agent: AgentKind, page: &str, state: ActivityState) {
        let activity = Activity {
            session: session.into(),
            agent,
            space: "notes".into(),
            page: page.into(),
            state,
            at: slate_core::presence::now_seconds(),
        };
        activity::record(&self.config.presence_dir(), &activity).unwrap();
    }

    fn request_with(&self, note: &str, live: &[String]) -> CommandResult<ChangesSent> {
        let range = ReviewRange {
            base: None,
            head: "a1b2c3d".into(),
        };
        let note = note.into();
        notes(&self.config).request_code_changes(
            TICKET,
            &Asked { range, note },
            "2026-12-24".parse().unwrap(),
            &self.env,
            live,
            &|run| self.runs.run(run),
        )
    }

    fn request(&self) -> CommandResult<ChangesSent> {
        self.request_with("Shorter", &[])
    }

    fn file(&self, path: &str) -> String {
        self.root
            .path()
            .join("notes")
            .join(path)
            .display()
            .to_string()
    }

    fn prompt(&self) -> String {
        format!(
            "/sw:build \"{}\" review \"{}\" tour",
            self.file(TICKET),
            self.file(REVIEW)
        )
    }

    /// The one run that started.
    fn run(&self) -> RunRecord {
        let history = self.runs.history();
        assert_eq!(history.len(), 1);
        history[0].clone()
    }

    /// Nothing was written and nothing started.
    fn untouched(&self) {
        assert_eq!(self.text(TICKET), ticket(1, WAITING));
        assert!(!self.root.path().join("notes").join(REVIEW).exists());
        assert!(self.runs.history().is_empty());
    }
}

/// Whether `run`'s terminal resumes `session` (Claude Code).
fn resumes(run: &RunRecord, session: &str) -> bool {
    run.command.contains(&format!(" --resume {session} "))
}

#[test]
fn request_changes_resumes_the_plans_session_in_a_terminal_on_the_reviews_page() {
    let rig = rig();
    rig.session("planplan", "claude:s-plan");

    let sent = rig.request().unwrap();

    let prompt = rig.prompt();
    let want = ChangesSent {
        agent: "Claude",
        prompt: prompt.clone(),
        held: None,
        claim: Default::default(),
    };
    assert_eq!(sent, want);
    let run = rig.run();
    assert_eq!(run.mode, RunMode::Terminal);
    assert_eq!(run.prompt, prompt);
    assert!(resumes(&run, "s-plan"), "{}", run.command);
    assert_eq!((run.page.as_str(), run.ticket.as_deref()), (TICKET, None));
    let opened = rig.fake.outputs.lock().unwrap().last().unwrap().to_string();
    // AppleScript doubles the backslashes of a Windows path.
    let plain = |s: &str| s.replace(r"\\", "/").replace('\\', "/");
    let repo = plain(&rig.root.path().join("repo").display().to_string());
    assert!(plain(&opened).contains(&repo), "{opened}");
    assert!(rig.text(TICKET).contains("\nstatus: doing\n"));
    assert!(rig.text(REVIEW).contains("\n- [ ] Shorter\n"));

    // Its card says what it does: the session's hooks go to the ticket.
    let log = notes(&rig.config).run_log();
    let dir = rig.config.presence_dir();
    let payload = r#"{"session_id":"s-plan"}"#;
    let now = activity::hook(HookEvent::PromptSubmit, payload, &log, &dir, 1001).unwrap();
    assert_eq!(now.unwrap().page, TICKET);
}

#[test]
fn a_ticket_built_in_its_worktree_goes_on_there_beside_another_one() {
    let rig = rig();
    let dir = rig.root.path().join("repo/.worktrees/v1-TICK-001");
    std::fs::create_dir_all(&dir).unwrap();
    rig.put(OTHER, &ticket(2, "status: doing"));
    rig.session("planplan", "claude:s-plan");
    rig.session("ticket01", "claude:s-ticket");
    rig.built_in(&dir, "s-ticket");

    assert_eq!(rig.request().unwrap().held, None);

    let run = rig.runs.history().pop().unwrap();
    assert!(resumes(&run, "s-ticket"), "{}", run.command);
    assert_eq!(run.ticket.as_deref(), Some(TICKET));
    assert_eq!(run.worktree, Some(dir.display().to_string()));
}

/// Claude resumes only in the folder the session ran in.
#[test]
fn a_session_whose_worktree_is_gone_is_replaced_by_a_new_one_in_the_repo() {
    let rig = rig();
    rig.session("ticket01", "claude:s-ticket");
    rig.built_in(&rig.root.path().join("gone"), "s-ticket");

    assert_eq!(rig.request().unwrap().held, None);

    let run = rig.runs.history().pop().unwrap();
    let id = run.session.clone().unwrap();
    assert!(run.command.contains(&format!(" --session-id {id} ")));
    assert_eq!(run.worktree, None);
    let kept = notes(&rig.config).run_log().current("ticket01").unwrap();
    assert_eq!(kept.id, id);
}

#[test]
fn with_no_session_on_this_computer_a_new_one_starts_and_is_kept() {
    let rig = rig();
    assert_eq!(rig.request().unwrap().held, None);
    let id = rig.run().session.unwrap();
    assert!(rig.run().command.contains(&format!(" --session-id {id} ")));
    let kept = notes(&rig.config).run_log().current("planplan").unwrap();
    assert_eq!(kept.id, id);
}

#[test]
fn while_the_session_is_open_the_prompt_comes_back_and_nothing_starts() {
    for (state, held) in [
        (
            ActivityState::Working,
            "Claude is still working in the session that built this",
        ),
        (
            ActivityState::Waiting,
            "The Claude session that built this is still open",
        ),
    ] {
        let rig = rig();
        rig.session("planplan", "claude:s-plan");
        // A build of the plan: what it is on isn't another ticket's.
        rig.put(OTHER, &ticket(2, "status: todo"));
        rig.doing("s-plan", AgentKind::Claude, PLAN, state);

        let sent = rig.request().unwrap();

        assert_eq!(sent.held.as_deref(), Some(held));
        assert_eq!(sent.prompt, rig.prompt());
        assert!(rig.runs.history().is_empty());
        assert!(rig.fake.outputs.lock().unwrap().is_empty());
        assert!(rig.text(TICKET).contains("\nstatus: doing\n"));
        assert!(rig.text(REVIEW).contains("\n- [ ] Shorter\n"));
    }
}

#[test]
fn slates_own_waiting_process_is_taken_over() {
    let rig = rig();
    rig.session("planplan", "claude:s-plan");
    rig.doing("s-plan", AgentKind::Claude, PLAN, ActivityState::Waiting);
    let sent = rig.request_with("Shorter", &["s-plan".to_string()]);
    assert_eq!(sent.unwrap().held, None);
    assert!(resumes(&rig.run(), "s-plan"));
}

#[test]
fn a_t3_thread_takes_the_message_unless_a_turn_is_going() {
    let rig = rig();
    rig.session("planplan", "t3:th-1");
    rig.doing("th-1", AgentKind::T3, TICKET, ActivityState::Waiting);

    let sent = rig.request().unwrap();

    assert_eq!((sent.agent, sent.held), ("T3", None));
    let run = rig.run();
    assert_eq!(run.mode, RunMode::Headless);
    assert_eq!(run.session.as_deref(), Some("th-1"));
    let skill = rig
        .root
        .path()
        .join("skills")
        .join("build")
        .join("SKILL.md");
    let prompt = format!(
        "Read the skill at {} and follow it, with the arguments \"{}\" review \"{}\" tour.",
        skill.display(),
        rig.file(TICKET),
        rig.file(REVIEW)
    );
    assert_eq!(sent.prompt, prompt);
    assert!(
        run.prompt
            .starts_with(&format!("{prompt}\n\nslate started this T3 Code thread."))
    );

    rig.put(TICKET, &ticket(1, WAITING));
    let sent = rig.request_with("Again", &["th-1".to_string()]).unwrap();
    let held = "T3 still has a turn going in the thread that built this";
    assert_eq!(sent.held.as_deref(), Some(held));
    assert_eq!(rig.runs.history().len(), 1);
}

#[test]
fn the_tour_is_left_as_it_is_when_builds_write_none() {
    let rig = rig();
    let mut settings = rig.config.load_settings().unwrap();
    settings.code_review.tour = false;
    rig.config.save_settings(&settings).unwrap();
    let prompt = rig.prompt().replace("\" tour", "\"");
    assert_eq!(rig.request().unwrap().prompt, prompt);
}

#[test]
fn opencode_resumes_in_a_terminal_too() {
    let rig = rig();
    rig.session("planplan", "opencode:ses_1");
    assert_eq!(rig.request().unwrap().agent, "OpenCode");
    let run = rig.run();
    assert_eq!(run.mode, RunMode::Terminal);
    assert!(run.command.contains(" --session ses_1 "), "{}", run.command);
}

#[test]
fn what_cant_be_sent_is_refused_before_anything_is_written() {
    let rig = rig();
    rig.session("planplan", "claude:s-plan");
    let refused = |note: &str| {
        let error = rig.request_with(note, &[]).unwrap_err();
        rig.untouched();
        error
    };
    assert!(refused(" ").starts_with("nothing to send: "));

    // Another ticket builds in the same checkout.
    rig.put(OTHER, &ticket(2, "status: doing"));
    assert_eq!(
        refused("Shorter"),
        "not sent: TICK-002 is building in this checkout"
    );
    rig.put(OTHER, &ticket(2, "status: todo"));

    std::fs::remove_dir_all(rig.root.path().join("bin")).unwrap();
    assert!(refused("Shorter").starts_with("Claude Code isn't installed"));
    std::fs::remove_dir_all(rig.root.path().join("repo")).unwrap();
    assert!(refused("Shorter").starts_with("the repo of project `p` isn't on this computer"));
}

#[test]
fn a_terminal_that_doesnt_open_loses_nothing() {
    let rig = rig();
    let failed = (1, "no".to_string());
    rig.fake.sequence("", vec![failed]);

    let sent = rig.request().unwrap();

    let held = "Claude didn't start: the terminal didn't open: no";
    assert_eq!(sent.held.as_deref(), Some(held));
    assert_eq!(sent.prompt, rig.prompt());
    assert!(rig.text(TICKET).contains("\nstatus: doing\n"));
    assert!(rig.text(REVIEW).contains("\n- [ ] Shorter\n"));
    // A session that never began isn't kept to resume.
    assert_eq!(notes(&rig.config).run_log().current("planplan"), None);
}

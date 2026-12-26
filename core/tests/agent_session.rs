//! A plan's agent session, kept in the plan's run store in the data dir
//! (keyed by its `uid:`), never in the Space; and the move of an older
//! plan's `agent_session:` line into the store. Spaces in temp dirs.

mod support;

use slate_core::agents::{AgentKind, AgentSession};
use slate_core::links::UidSource;
use slate_core::pages::Author;
use slate_core::runs::RunLog;
use support::TempSpace;

/// UIDs `uid00001`, `uid00002`, …
struct Seq(u32);

impl UidSource for Seq {
    fn next_uid(&mut self) -> String {
        self.0 += 1;
        format!("uid{:05}", self.0)
    }
}

fn claude(id: &str) -> AgentSession {
    AgentSession {
        agent: AgentKind::Claude,
        id: id.into(),
    }
}

#[test]
fn the_session_lives_in_the_run_store_keyed_by_the_plans_uid() {
    let space = TempSpace::new();
    let plan = "---\ntype: plan\nstage: draft\nuid: plan0001\n---\n# V1\n\nBody\n";
    space.put("plans/v1/plan.md", plan);
    space.put(
        "plans/v1/grill/round-01.md",
        "---\ntype: grill-round\n---\n",
    );
    let store = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(store.path());
    let spaces = space.spaces();
    let s = spaces.default_space();

    assert_eq!(s.agent_session("plans/v1/grill/round-01.md", &log), None);
    let written = s
        .set_agent_session(
            "plans/v1/grill/round-01.md",
            Some(&claude("u-1")),
            &log,
            &mut Seq(0),
            Author::Slate,
        )
        .unwrap();

    assert!(written.is_empty(), "the plan isn't written");
    assert_eq!(space.contents("plans/v1/plan.md"), plan);
    assert_eq!(
        std::fs::read_to_string(store.path().join("plan0001.session")).unwrap(),
        "claude:u-1\n"
    );
    assert_eq!(
        s.agent_session("plans/v1/plan.md", &log),
        Some(claude("u-1"))
    );

    s.set_agent_session("plans/v1/plan.md", None, &log, &mut Seq(0), Author::Slate)
        .unwrap();
    assert_eq!(s.agent_session("plans/v1/plan.md", &log), None);
    assert!(!store.path().join("plan0001.session").exists());
}

#[test]
fn a_plan_without_a_uid_gets_one_on_its_first_session() {
    let space = TempSpace::new();
    space.put("plans/v1/plan.md", "---\ntype: plan\n---\n# V1\n");
    let store = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(store.path());
    let spaces = space.spaces();
    let s = spaces.default_space();

    let written = s
        .set_agent_session(
            "plans/v1/plan.md",
            Some(&claude("u-1")),
            &log,
            &mut Seq(0),
            Author::Slate,
        )
        .unwrap();

    assert_eq!(written.len(), 1);
    assert_eq!(
        space.contents("plans/v1/plan.md"),
        "---\ntype: plan\nuid: uid00001\n---\n# V1\n"
    );
    assert_eq!(
        s.agent_session("plans/v1/plan.md", &log),
        Some(claude("u-1"))
    );
}

#[test]
fn an_old_agent_session_line_still_reads_until_it_is_moved() {
    let space = TempSpace::new();
    let old = "---\ntype: plan\nuid: plan0001\nagent_session: claude:old-1\n---\n# V1\n";
    space.put("plans/v1/plan.md", old);
    let store = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(store.path());
    let spaces = space.spaces();
    let s = spaces.default_space();

    assert_eq!(
        s.agent_session("plans/v1/plan.md", &log),
        Some(claude("old-1"))
    );
    assert_eq!(
        space.contents("plans/v1/plan.md"),
        old,
        "reading writes nothing"
    );

    let written = s
        .migrate_agent_session("plans/v1/plan.md", &log, &mut Seq(0), Author::Slate)
        .unwrap();

    assert_eq!(written.len(), 1);
    assert_eq!(
        space.contents("plans/v1/plan.md"),
        "---\ntype: plan\nuid: plan0001\n---\n# V1\n"
    );
    assert_eq!(
        s.agent_session("plans/v1/plan.md", &log),
        Some(claude("old-1"))
    );
    assert!(
        s.migrate_agent_session("plans/v1/plan.md", &log, &mut Seq(0), Author::Slate)
            .unwrap()
            .is_empty(),
        "a moved plan has nothing left to move"
    );
}

#[test]
fn setting_a_session_drops_the_old_line_and_the_store_wins_over_it() {
    let space = TempSpace::new();
    space.put(
        "plans/v1/plan.md",
        "---\ntype: plan\nuid: plan0001\nagent_session: claude:old-1\n---\n# V1\n",
    );
    let store = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(store.path());
    log.set_current("plan0001", Some(&claude("new-2"))).unwrap();
    let spaces = space.spaces();
    let s = spaces.default_space();

    assert_eq!(
        s.agent_session("plans/v1/plan.md", &log),
        Some(claude("new-2"))
    );
    s.migrate_agent_session("plans/v1/plan.md", &log, &mut Seq(0), Author::Slate)
        .unwrap();
    assert_eq!(
        s.agent_session("plans/v1/plan.md", &log),
        Some(claude("new-2"))
    );

    space.put(
        "plans/v1/plan.md",
        "---\ntype: plan\nuid: plan0001\nagent_session: claude:old-1\n---\n# V1\n",
    );
    s.set_agent_session("plans/v1/plan.md", None, &log, &mut Seq(0), Author::User)
        .unwrap();
    assert_eq!(
        space.contents("plans/v1/plan.md"),
        "---\ntype: plan\nuid: plan0001\n---\n# V1\n"
    );
    assert_eq!(s.agent_session("plans/v1/plan.md", &log), None);
}

#[test]
fn migrating_a_space_moves_every_plans_line() {
    let space = TempSpace::new();
    space.put(
        "plans/a/plan.md",
        "---\ntype: plan\nuid: plana001\nagent_session: claude:a-1\n---\n# A\n",
    );
    space.put(
        "plans/b/plan.md",
        "---\ntype: plan\nagent_session: opencode:ses_2\n---\n# B\n",
    );
    space.put("plans/c/plan.md", "---\ntype: plan\n---\n# C\n");
    let store = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(store.path());
    let spaces = space.spaces();
    let s = spaces.default_space();

    let dry = s.migrate_agent_sessions(&log, &mut Seq(0), true).unwrap();
    assert_eq!(
        dry.pages,
        vec!["plans/a/plan.md".to_string(), "plans/b/plan.md".to_string()]
    );
    assert!(space.contents("plans/a/plan.md").contains("agent_session"));

    let moved = s.migrate_agent_sessions(&log, &mut Seq(0), false).unwrap();
    assert_eq!(moved.pages, dry.pages);
    assert_eq!(
        space.contents("plans/a/plan.md"),
        "---\ntype: plan\nuid: plana001\n---\n# A\n"
    );
    assert_eq!(
        space.contents("plans/b/plan.md"),
        "---\ntype: plan\nuid: uid00001\n---\n# B\n"
    );
    assert_eq!(log.current("plana001"), Some(claude("a-1")));
    assert_eq!(
        log.current("uid00001"),
        Some(AgentSession {
            agent: AgentKind::OpenCode,
            id: "ses_2".into()
        })
    );
}

#[test]
fn a_page_outside_a_plan_keeps_its_own_session_keyed_by_its_uid() {
    let space = TempSpace::new();
    space.put("inbox/idea.md", "# Idea\n");
    let store = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(store.path());
    let spaces = space.spaces();
    let s = spaces.default_space();

    assert_eq!(s.plan_of("inbox/idea.md"), None);
    assert_eq!(
        s.session_page("inbox/idea.md").as_deref(),
        Some("inbox/idea.md")
    );
    s.set_agent_session(
        "inbox/idea.md",
        Some(&claude("u-9")),
        &log,
        &mut Seq(0),
        Author::Slate,
    )
    .unwrap();

    assert_eq!(
        space.contents("inbox/idea.md"),
        "---\nuid: uid00001\n---\n# Idea\n"
    );
    assert_eq!(s.agent_session("inbox/idea.md", &log), Some(claude("u-9")));
}

#[test]
fn a_question_round_about_a_page_shares_that_pages_session() {
    let space = TempSpace::new();
    space.put("inbox/idea.md", "---\nuid: idea0001\n---\n# Idea\n");
    space.put(
        "inbox/grill/idea/round-01.md",
        "---\ntype: grill-round\npage: inbox/idea.md\nskill: triage\nstatus: answered\n---\n",
    );
    let store = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(store.path());
    let spaces = space.spaces();
    let s = spaces.default_space();
    log.set_current("idea0001", Some(&claude("u-7"))).unwrap();

    assert_eq!(
        s.session_page("inbox/grill/idea/round-01.md").as_deref(),
        Some("inbox/idea.md")
    );
    assert_eq!(
        s.agent_session("inbox/grill/idea/round-01.md", &log),
        Some(claude("u-7"))
    );
}

#[test]
fn send_answers_runs_the_rounds_skill_on_its_page_else_grills_its_plan() {
    let space = TempSpace::new();
    space.put("inbox/idea.md", "# Idea\n");
    space.put(
        "inbox/grill/idea/round-01.md",
        "---\ntype: grill-round\npage: inbox/idea.md\nskill: triage\n---\n",
    );
    space.put("plans/v1/plan.md", "---\ntype: plan\n---\n# V1\n");
    space.put(
        "plans/v1/grill/round-01.md",
        "---\ntype: grill-round\n---\n",
    );
    space.put(
        "plans/v1/grill/round-02.md",
        "---\ntype: grill-round\npage: plans/v1/plan.md\nskill: spec\n---\n",
    );
    space.put("notes/round.md", "---\ntype: grill-round\n---\n");
    let spaces = space.spaces();
    let s = spaces.default_space();
    let step = |path: &str| {
        s.answers_step(path)
            .map(|(next, page)| (next.to_string(), page))
            .map_err(|e| e.to_string())
    };
    let abs = |path: &str| space.dir().join(path).display().to_string();

    assert_eq!(
        step("inbox/grill/idea/round-01.md").unwrap(),
        (
            format!("/sw:triage \"{}\"", abs("inbox/idea.md")),
            "inbox/idea.md".to_string()
        )
    );
    assert_eq!(
        step("plans/v1/grill/round-01.md").unwrap(),
        (
            format!("/sw:grill \"{}\"", abs("plans/v1/plan.md")),
            "plans/v1/grill/round-01.md".to_string()
        ),
        "an older round: the grill on its plan"
    );
    assert!(
        step("plans/v1/grill/round-02.md")
            .unwrap()
            .0
            .starts_with("/sw:spec ")
    );
    assert_eq!(
        step("notes/round.md").unwrap_err(),
        "`notes/round.md` isn't in a plan and says no `page:`: Send answers has nothing to continue"
    );
}

// The format doc's example.

#[test]
fn format_doc_plan_agent_session() {
    let space = TempSpace::new();
    let path = support::page_of("plan-agent-session");
    space.put(&path, &support::block("plan-agent-session", "Before"));
    let store = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(store.path());
    let spaces = space.spaces();
    let s = spaces.default_space();

    s.migrate_agent_session(&path, &log, &mut Seq(0), Author::Slate)
        .unwrap();

    assert_eq!(
        space.contents(&path),
        support::block("plan-agent-session", "After")
    );
    assert_eq!(
        std::fs::read_to_string(store.path().join("k3f9x2qa.session")).unwrap(),
        support::block("plan-agent-session", "Reads as")
    );
}

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=Tester", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// A plan with edits not yet committed is the user's: migrating refuses,
/// naming it, and moves nothing.
#[test]
fn migrating_sessions_refuses_plans_with_uncommitted_edits() {
    let space = TempSpace::new();
    let dir = space.dir();
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    space.put(
        "plans/a/plan.md",
        "---\ntype: plan\nuid: plana001\nagent_session: claude:a-1\n---\n# A\n",
    );
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "--quiet", "-m", "Start"]);
    space.put(
        "plans/a/plan.md",
        "---\ntype: plan\nuid: plana001\nagent_session: claude:a-1\n---\n# A, editing\n",
    );
    let store = tempfile::TempDir::new().unwrap();
    let log = RunLog::new(store.path());
    let spaces = space.spaces();
    let s = spaces.default_space();

    let err = s
        .migrate_agent_sessions(&log, &mut Seq(0), false)
        .unwrap_err()
        .to_string();

    assert!(
        err.contains("plans/a/plan.md") && err.contains("uncommitted"),
        "{err}"
    );
    assert!(space.contents("plans/a/plan.md").contains("agent_session"));
    assert_eq!(log.current("plana001"), None);
}

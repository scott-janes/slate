//! Agent runs: what a run needs, prepared on a temp Space (the process
//! runner's own tests are in `crate::agent`).

use super::*;
use crate::agent::fake::cli_stub;

/// An `AgentEnv` whose PATH holds only `claude` (a stub, never run).
pub(super) fn agent_env(root: &std::path::Path) -> AgentEnv {
    let bin = root.join("bin");
    cli_stub(&bin, "claude");
    AgentEnv {
        home: root.join("home"),
        path: bin.display().to_string(),
        extra: Vec::new(),
        sw_plugin: slate_core::sw_plugin::SwPlugin::new(None, root.join("data/.plugin")),
        sw_plugin_error: None,
    }
}

/// A repo folder for project `p` in the Space's `_config.md`; plans that
/// say `project: p` run there.
pub(super) fn give_repo(root: &std::path::Path) -> std::path::PathBuf {
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(
        root.join("notes/_config.md"),
        format!(
            "| Repo path | Slug |\n|---|---|\n| {} | p |\n",
            repo.display()
        ),
    )
    .unwrap();
    repo
}

#[test]
fn a_plans_first_run_stores_its_session_and_the_next_resumes_it() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let space = root.path().join("notes");
    std::fs::create_dir_all(space.join("plans/v1")).unwrap();
    std::fs::write(
        space.join("plans/v1/plan.md"),
        "---\ntype: plan\nstate: draft\nproject: p\n---\n# V1\n",
    )
    .unwrap();
    let repo = give_repo(root.path());

    let first = notes(&config)
        .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
        .unwrap();
    let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
    assert!(
        !text.contains("agent_session"),
        "kept out of the note: {text}"
    );
    let uid = text
        .lines()
        .find_map(|l| l.strip_prefix("uid: "))
        .expect("the plan gets a uid");
    let id = current_session(&config, uid).expect("the session is in the store");
    let second = notes(&config)
        .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
        .unwrap();

    assert_eq!(first.session, Some(SessionUse::New(id.clone())));
    assert_eq!(second.session, Some(SessionUse::Resume(id)));
    assert_eq!(first.agent, AgentKind::Claude);
    assert_eq!(first.mode, RunMode::Headless);
    assert_eq!(first.plan.as_deref(), Some("plans/v1/plan.md"));
    assert_eq!(first.cwd, repo, "the project's repo, never the Space");
    assert_eq!(
        first.prompt,
        format!(
            "/sw:grill \"{}\"\n\n{}",
            space.join("plans/v1/plan.md").display(),
            slate_core::agents::PANEL_NOTE
        ),
        "a panel run says so"
    );
    assert_eq!(
        first.settings.claude.headless,
        format!("{} -p <prompt>", claude_stub(root.path()).display()),
        "the CLI found is what runs"
    );
}

/// Where `agent_env`'s stub `claude` is on this system.
fn claude_stub(root: &std::path::Path) -> std::path::PathBuf {
    let name = if cfg!(windows) {
        "claude.cmd"
    } else {
        "claude"
    };
    root.join("bin").join(name)
}

/// The plan's current session id in the run store.
fn current_session(config: &SpacesConfig, uid: &str) -> Option<String> {
    slate_core::runs::RunLog::new(config.runs_dir())
        .current(uid)
        .map(|s| s.id)
}

#[test]
fn a_run_on_an_older_plan_moves_its_agent_session_line_and_resumes_it() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let space = root.path().join("notes");
    std::fs::create_dir_all(space.join("plans/v1")).unwrap();
    std::fs::write(
        space.join("plans/v1/plan.md"),
        "---\ntype: plan\nstage: draft\nproject: p\nuid: plan0001\nagent_session: claude:old-1\n---\n# V1\n",
    )
    .unwrap();
    give_repo(root.path());

    let run = notes(&config)
        .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
        .unwrap();

    assert_eq!(run.session, Some(SessionUse::Resume("old-1".into())));
    assert_eq!(
        std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap(),
        "---\ntype: plan\nstage: draft\nproject: p\nuid: plan0001\n---\n# V1\n"
    );
    assert_eq!(
        current_session(&config, "plan0001").as_deref(),
        Some("old-1")
    );
}

#[test]
fn a_ticket_runs_in_a_terminal_and_send_answers_grills_the_plan() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let space = root.path().join("notes");
    std::fs::create_dir_all(space.join("plans/v1/tickets")).unwrap();
    std::fs::create_dir_all(space.join("plans/v1/grill")).unwrap();
    std::fs::write(
        space.join("plans/v1/plan.md"),
        "---\ntype: plan\nstate: ready\nproject: p\n---\n# V1\n",
    )
    .unwrap();
    give_repo(root.path());
    std::fs::write(
        space.join("plans/v1/tickets/TICK-001.md"),
        "---\ntype: ticket\n---\n# T\n",
    )
    .unwrap();
    std::fs::write(
        space.join("plans/v1/grill/round-01.md"),
        "---\ntype: grill-round\n---\n",
    )
    .unwrap();

    let ticket = notes(&config)
        .prepare_run(
            "plans/v1/tickets/TICK-001.md",
            None,
            None,
            RunFor::NextStep,
            &env,
        )
        .unwrap();
    let answers = notes(&config)
        .prepare_run(
            "plans/v1/grill/round-01.md",
            None,
            Some(RunMode::Headless),
            RunFor::SendAnswers,
            &env,
        )
        .unwrap();

    assert_eq!(ticket.mode, RunMode::Terminal);
    assert!(ticket.prompt.starts_with("/sw:build "));
    assert!(
        !ticket.prompt.contains("[slate panel run]"),
        "a terminal run has a person to ask"
    );
    assert_eq!(
        answers.prompt,
        format!(
            "/sw:grill \"{}\"\n\n{}",
            space.join("plans/v1/plan.md").display(),
            slate_core::agents::PANEL_NOTE
        )
    );
    assert!(
        matches!(answers.session, Some(SessionUse::Resume(_))),
        "the plan's one session"
    );
}

#[test]
fn send_answers_on_a_round_about_an_inbox_page_continues_its_triage_session() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let space = root.path().join("notes");
    std::fs::create_dir_all(space.join("inbox/grill/idea")).unwrap();
    std::fs::write(space.join("inbox/idea.md"), "# Idea\n").unwrap();

    let triage = notes(&config)
        .prepare_run("inbox/idea.md", None, None, RunFor::NextStep, &env)
        .unwrap();
    std::fs::write(
        space.join("inbox/grill/idea/round-01.md"),
        "---\ntype: grill-round\npage: inbox/idea.md\nskill: triage\nstatus: answered\n---\n",
    )
    .unwrap();
    let answers = notes(&config)
        .prepare_run(
            "inbox/grill/idea/round-01.md",
            None,
            None,
            RunFor::SendAnswers,
            &env,
        )
        .unwrap();

    let triage_prompt = format!(
        "/sw:triage \"{}\"\n\n{}",
        space.join("inbox/idea.md").display(),
        slate_core::agents::PANEL_NOTE
    );
    assert_eq!(triage.prompt, triage_prompt);
    assert_eq!(triage.mode, RunMode::Headless);
    let Some(SessionUse::New(id)) = &triage.session else {
        panic!("the Page's own session: {:?}", triage.session);
    };
    assert_eq!(answers.prompt, triage_prompt, "triage again on the Page");
    assert_eq!(answers.session, Some(SessionUse::Resume(id.clone())));
    assert_eq!(answers.page, "inbox/idea.md", "the live process's key");
    assert_eq!(answers.plan, None);
    assert_eq!(answers.cwd, triage.cwd);
}

pub(super) fn put_plan(root: &std::path::Path) -> std::path::PathBuf {
    let space = root.join("notes");
    std::fs::create_dir_all(space.join("plans/v1/tickets")).unwrap();
    std::fs::write(
        space.join("plans/v1/plan.md"),
        "---\ntype: plan\nstate: draft\nproject: p\n---\n# Plan v1\n",
    )
    .unwrap();
    std::fs::write(
        space.join("plans/v1/tickets/TICK-021.md"),
        "---\ntype: ticket\nid: TICK-021\nstate: todo\n---\n# T\n",
    )
    .unwrap();
    give_repo(root);
    space
}

#[test]
fn a_run_names_its_plans_log_and_opens_in_wezterm_when_installed() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let space = put_plan(root.path());

    let first = notes(&config)
        .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
        .unwrap();
    let wezterm = cli_stub(&root.path().join("bin"), "wezterm");
    let second = notes(&config)
        .prepare_run(
            "plans/v1/tickets/TICK-021.md",
            None,
            None,
            RunFor::NextStep,
            &env,
        )
        .unwrap();

    let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
    let uid = text
        .lines()
        .find_map(|l| l.strip_prefix("uid: "))
        .expect("the plan has a uid for its log");
    assert_eq!(first.plan_uid.as_deref(), Some(uid));
    assert_eq!(
        second.plan_uid.as_deref(),
        Some(uid),
        "the same plan, the same log"
    );
    assert_eq!(first.terminal, slate_core::agents::Terminal::Terminal);
    assert_eq!(second.terminal, slate_core::agents::Terminal::WezTerm);
    assert_eq!(second.wezterm, Some(wezterm));
}

#[test]
fn the_run_label_comes_from_the_core() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    put_plan(root.path());

    let plan = notes(&config).next_step("plans/v1/plan.md", None).unwrap();
    let ticket = notes(&config)
        .next_step("plans/v1/tickets/TICK-021.md", Some(AgentKind::OpenCode))
        .unwrap();

    assert_eq!(plan.label, "Grill with Claude");
    assert_eq!(ticket.label, "Build TICK-021");
    assert!(notes(&config).next_step("b.md", None).is_err());
}

fn logged(config: &SpacesConfig, uid: &str, id: u64, session: &str) {
    slate_core::runs::RunLog::new(config.runs_dir())
        .append(&crate::agent::RunRecord {
            id,
            space: "notes".into(),
            page: "plans/v1/plan.md".into(),
            plan: Some("plans/v1/plan.md".into()),
            plan_uid: Some(uid.into()),
            agent: AgentKind::Claude,
            mode: RunMode::Headless,
            command: "claude -p".into(),
            prompt: "/sw:grill".into(),
            session: Some(session.into()),
            started: 100 * id as i64,
            ended: Some(100 * id as i64 + 30),
            exit_code: Some(0),
            pages: vec!["plans/v1/plan.md".into()],
            running: false,
            ticket: None,
            worktree: None,
        })
        .unwrap();
}

#[test]
fn a_plans_sessions_come_from_its_log_and_can_be_made_current_or_forgotten() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let space = put_plan(root.path());
    std::fs::write(
        space.join("plans/v1/plan.md"),
        "---\ntype: plan\nstate: draft\nuid: plan0001\nagent_session: claude:s2\n---\n# Plan v1\n",
    )
    .unwrap();
    logged(&config, "plan0001", 1, "s1");
    logged(&config, "plan0001", 2, "s1");
    logged(&config, "plan0001", 3, "s2");
    // s1's transcript, in a fixture home.
    let projects = slate_core::transcript::claude_project_dir(&env.home, &space);
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(
        projects.join("s1.jsonl"),
        "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"hi\"}}\n",
    )
    .unwrap();

    let view = notes(&config)
        .plan_sessions("plans/v1/tickets/TICK-021.md", &["s2".to_string()], &env)
        .unwrap();

    assert_eq!(
        (view.plan.as_str(), view.title.as_str()),
        ("plans/v1/plan.md", "Plan v1")
    );
    let rows: Vec<(&str, usize, bool, bool, bool)> = view
        .sessions
        .iter()
        .map(|s| {
            (
                s.summary.id.as_str(),
                s.summary.run_count,
                s.summary.current,
                s.summary.live,
                s.transcript,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [("s2", 1, true, true, false), ("s1", 2, false, false, true)]
    );
    let turns = notes(&config)
        .session_transcript(
            "plans/v1/plan.md",
            &AgentSession {
                agent: AgentKind::Claude,
                id: "s1".into(),
            },
            &env,
        )
        .unwrap();
    assert_eq!(turns[0].text, "hi");

    notes(&config)
        .make_session_current(
            "plans/v1/plan.md",
            &AgentSession {
                agent: AgentKind::Claude,
                id: "s1".into(),
            },
        )
        .unwrap();
    let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
    assert!(!text.contains("agent_session"), "the old line goes: {text}");
    assert_eq!(current_session(&config, "plan0001").as_deref(), Some("s1"));

    notes(&config)
        .forget_session("plans/v1/plan.md", "s1")
        .unwrap();
    assert_eq!(
        current_session(&config, "plan0001"),
        None,
        "the current one goes"
    );
    let view = notes(&config)
        .plan_sessions("plans/v1/plan.md", &[], &env)
        .unwrap();
    let ids: Vec<&str> = view
        .sessions
        .iter()
        .map(|s| s.summary.id.as_str())
        .collect();
    assert_eq!(ids, ["s2"]);
}

#[test]
fn the_agents_tab_lists_live_sessions_with_their_plans() {
    let presence = vec![
        slate_core::presence::SessionPresence {
            id: "s1".into(),
            client: "claude-code".into(),
            last_seen: 500,
            pages: vec![
                slate_core::presence::Touched {
                    space: "notes".into(),
                    path: "plans/v1/grill/round-01.md".into(),
                    at: 500,
                },
                slate_core::presence::Touched {
                    space: "work".into(),
                    path: "x.md".into(),
                    at: 400,
                },
            ],
        },
        slate_core::presence::SessionPresence {
            id: "elsewhere".into(),
            client: "opencode".into(),
            last_seen: 600,
            pages: vec![slate_core::presence::Touched {
                space: "work".into(),
                path: "y.md".into(),
                at: 600,
            }],
        },
    ];
    let live = vec![
        crate::agent::LiveProcess {
            space: "notes".into(),
            plan: "plans/v2/plan.md".into(),
            session: "s2".into(),
            agent: AgentKind::OpenCode,
            last_active: 700,
        },
        crate::agent::LiveProcess {
            space: "notes".into(),
            plan: "plans/v1/plan.md".into(),
            session: "s1".into(),
            agent: AgentKind::Claude,
            last_active: 450,
        },
    ];

    let rows = live_sessions("notes", &live, &presence, |page| {
        let folder = page
            .split("/grill/")
            .next()
            .unwrap()
            .trim_end_matches("/plan.md");
        Some((format!("{folder}/plan.md"), format!("Plan {folder}")))
    });

    let got: Vec<(&str, &str, Option<&str>, i64)> = rows
        .iter()
        .map(|r| {
            (
                r.id.as_str(),
                r.agent.as_str(),
                r.plan.as_deref(),
                r.last_seen,
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("s2", "OpenCode", Some("plans/v2/plan.md"), 700),
            ("s1", "Claude", Some("plans/v1/plan.md"), 500)
        ]
    );
    assert_eq!(
        rows[1].pages,
        ["plans/v1/grill/round-01.md"],
        "only this Space's"
    );
}

#[test]
fn a_missing_cli_or_a_page_with_no_step_is_refused() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());

    let opencode = notes(&config).prepare_run(
        "b.md",
        Some(AgentKind::OpenCode),
        None,
        RunFor::NextStep,
        &env,
    );
    let no_step = notes(&config).prepare_run("b.md", None, None, RunFor::NextStep, &env);

    assert!(
        opencode
            .unwrap_err()
            .starts_with("OpenCode isn't installed")
    );
    assert!(
        no_step
            .unwrap_err()
            .starts_with("Copy for Claude has no `/sw:` command")
    );
}

#[test]
fn new_session_drops_the_plans_session() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let space = root.path().join("notes");
    std::fs::create_dir_all(space.join("plans/v1")).unwrap();
    let plan = "---\ntype: plan\n---\n# V1\n";
    std::fs::write(
        space.join("plans/v1/plan.md"),
        "---\ntype: plan\nagent_session: claude:u1\n---\n# V1\n",
    )
    .unwrap();

    let dropped = notes(&config)
        .drop_agent_session("plans/v1/plan.md")
        .unwrap();

    assert_eq!(dropped.as_deref(), Some("plans/v1/plan.md"));
    assert_eq!(
        std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap(),
        plan
    );
    assert_eq!(
        notes(&config)
            .drop_agent_session("b.md")
            .unwrap()
            .as_deref(),
        Some("b.md"),
        "a lone Page keeps (and drops) its own"
    );
    assert_eq!(notes(&config).drop_agent_session("nope.md").unwrap(), None);
}

#[test]
fn settings_show_the_exact_commands_before_the_first_run() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());

    let view = agents_view(&config, &env).unwrap();

    let claude = &view.agents[0];
    assert_eq!(claude.name, "claude");
    assert_eq!(
        claude.path.as_deref(),
        Some(claude_stub(root.path()).to_str().unwrap())
    );
    assert!(
        claude.headless.starts_with(
            "cd '<project repo>' && claude -p --input-format stream-json --output-format stream-json --verbose --session-id '<session id>' --allowedTools mcp__slate,Read,Grep,Glob --permission-prompts none"
        ),
        "{}",
        claude.headless
    );
    assert!(claude.headless.contains("stdin: {"), "{}", claude.headless);
    assert_eq!(view.agents[1].path, None);
    assert_eq!(
        view.agents[1].headless,
        "cd '<project repo>' && opencode run --session '<session id>' --format json '<prompt>'"
    );
}

#[test]
fn a_plan_with_no_project_is_refused_until_its_project_and_repo_are_given() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let space = root.path().join("notes");
    std::fs::create_dir_all(space.join("plans/v1")).unwrap();
    let plan = "---\ntype: plan\nstate: draft\n---\n# V1\n";
    std::fs::write(space.join("plans/v1/plan.md"), plan).unwrap();
    let repo = root.path().join("code");
    std::fs::create_dir_all(&repo).unwrap();

    let place = notes(&config).run_place("plans/v1/plan.md", &env).unwrap();
    let refused = notes(&config)
        .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
        .unwrap_err();

    assert_eq!(place.need, Some(slate_core::run_project::RunNeed::Project));
    assert!(refused.contains("pick its project and repo"), "{refused}");
    assert_eq!(
        std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap(),
        plan,
        "a refused run writes nothing (no uid, no session)"
    );

    let after = notes(&config)
        .set_run_project(
            "plans/v1/plan.md",
            "aeris",
            Some(&repo.display().to_string()),
            &env,
        )
        .unwrap();
    let run = notes(&config)
        .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
        .unwrap();

    assert_eq!(after.need, None);
    assert_eq!(run.cwd, repo);
    assert!(
        std::fs::read_to_string(space.join("_config.md"))
            .unwrap()
            .contains("| aeris |")
    );
}

#[test]
fn connect_sets_and_clears_a_projects_repo_through_the_window() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let space = root.path().join("notes");
    std::fs::create_dir_all(space.join("projects/aeris")).unwrap();
    let repo = root.path().join("code");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    let repo = repo.display().to_string();

    assert_eq!(
        notes(&config).project_repos().unwrap(),
        [slate_core::run_project::ProjectRepo {
            name: "aeris".into(),
            repo: None,
            here: false,
            found: false,
        }]
    );
    notes(&config)
        .set_project_repo("aeris", Some(&repo))
        .unwrap();
    assert_eq!(
        notes(&config).project_repos().unwrap()[0].repo.as_deref(),
        Some(repo.as_str())
    );
    notes(&config).set_project_repo("aeris", None).unwrap();
    assert_eq!(notes(&config).project_repos().unwrap()[0].repo, None);
}

// The sw plugin slate ships.

/// A plugin folder (just its manifest) at `dir`.
fn plugin_at(dir: &std::path::Path) {
    std::fs::create_dir_all(dir.join(".claude-plugin")).unwrap();
    std::fs::write(dir.join(".claude-plugin/plugin.json"), "{}").unwrap();
}

#[test]
fn the_bundled_plugin_is_the_installed_apps_else_the_repos() {
    let root = tempfile::TempDir::new().unwrap();
    let exe = root.path().join("slate.app/Contents/MacOS/slate");
    let resources = root.path().join("slate.app/Contents/Resources/plugin");
    let repo = root.path().join("repo/plugin");
    // The `.deb` and the AppImage, and Windows' installer.
    for (exe, plugin) in [
        ("usr/bin/slate", "usr/lib/slate/plugin"),
        ("Programs/slate/slate.exe", "Programs/slate/plugin"),
    ] {
        let (exe, plugin) = (root.path().join(exe), root.path().join(plugin));
        plugin_at(&plugin);
        assert_eq!(
            super::agents::bundled_plugin(Some(&exe), None),
            Some(plugin)
        );
    }

    let neither = super::agents::bundled_plugin(Some(&exe), Some(&repo));
    plugin_at(&repo);
    let dev = super::agents::bundled_plugin(Some(&exe), Some(&repo));
    plugin_at(&resources);
    let app = super::agents::bundled_plugin(Some(&exe), Some(&repo));

    assert_eq!(neither, None);
    assert_eq!(dev, Some(repo.clone()));
    assert_eq!(app, Some(resources));
    assert_eq!(super::agents::bundled_plugin(None, Some(&repo)), Some(repo));
}

/// Its `claude` is a shell script that answers.
#[cfg(unix)]
#[test]
fn start_notices_come_once_and_a_settings_failure_still_gives_the_copy_error() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::AtomicBool;
    let root = tempfile::TempDir::new().unwrap();
    let mut env = agent_env(root.path());
    std::fs::create_dir_all(&env.home).unwrap();
    let copy = root.path().join("data/.plugin");
    let bundle = root.path().join("bundle");
    std::fs::create_dir_all(bundle.join(".claude-plugin")).unwrap();
    std::fs::write(
        bundle.join(".claude-plugin/plugin.json"),
        "{ \"version\": \"0.1.0\" }",
    )
    .unwrap();
    // This `claude` answers every call with a listing: sw@slate 0.0.9 from the copy.
    let claude = root.path().join("bin/claude");
    std::fs::write(
        &claude,
        format!(
            "#!/bin/sh\necho '[{{\"id\":\"sw@slate\",\"version\":\"0.0.9\",\"scope\":\"user\",\"readFromFolder\":\"{}\"}}]'\n",
            copy.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    env.sw_plugin = slate_core::sw_plugin::SwPlugin::new(Some(bundle), copy.clone());
    env.sw_plugin_error = Some("Permission denied (os error 13)".to_string());
    let settings = AgentsSettings::default();
    let copy_error = StartNotice {
        kind: NoticeKind::Error,
        text: format!(
            "slate couldn't copy its sw plugin to {} on start: Permission denied (os error 13)",
            copy.display()
        ),
    };
    let taken = AtomicBool::new(false);
    let first = env.sw_start_notices(&crate::agent::RealRunner, Some(&settings), &taken);
    let again = env.sw_start_notices(&crate::agent::RealRunner, Some(&settings), &taken);
    let no_settings =
        env.sw_start_notices(&crate::agent::RealRunner, None, &AtomicBool::new(false));

    assert_eq!(
        first,
        vec![
            copy_error.clone(),
            StartNotice {
                kind: NoticeKind::Info,
                text: "sw plugin 0.0.9 installed, slate carries 0.1.0: Settings → Agents → Update"
                    .to_string(),
            },
        ]
    );
    assert_eq!(again, Vec::new(), "once per app, not per window");
    assert_eq!(no_settings, vec![copy_error]);
}

#[test]
fn a_run_on_a_page_outside_a_plan_is_logged_under_its_own_uid_and_lists_its_sessions() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let space = root.path().join("notes");
    std::fs::create_dir_all(space.join("inbox")).unwrap();
    std::fs::write(space.join("inbox/idea.md"), "# Idea\n").unwrap();

    let run = notes(&config)
        .prepare_run("inbox/idea.md", None, None, RunFor::NextStep, &env)
        .unwrap();
    let text = std::fs::read_to_string(space.join("inbox/idea.md")).unwrap();
    let uid = text
        .lines()
        .find_map(|l| l.strip_prefix("uid: "))
        .expect("the Page gets a uid, as Copy link gives it")
        .to_string();
    assert_eq!(run.plan, None);
    assert_eq!(run.plan_uid.as_deref(), Some(uid.as_str()));

    let SessionUse::New(id) = run.session.unwrap() else {
        panic!("a first run starts a session")
    };
    slate_core::runs::RunLog::new(config.runs_dir())
        .append(&crate::agent::RunRecord {
            id: 1,
            space: "notes".into(),
            page: "inbox/idea.md".into(),
            plan: None,
            plan_uid: Some(uid.clone()),
            agent: AgentKind::Claude,
            mode: RunMode::Headless,
            command: "claude -p".into(),
            prompt: "/sw:triage".into(),
            session: Some(id.clone()),
            started: 100,
            ended: Some(130),
            exit_code: Some(0),
            pages: vec![],
            running: false,
            ticket: None,
            worktree: None,
        })
        .unwrap();

    let view = notes(&config)
        .plan_sessions("inbox/idea.md", &[], &env)
        .unwrap();
    assert_eq!(
        (view.plan.as_str(), view.title.as_str()),
        ("inbox/idea.md", "Idea")
    );
    let rows: Vec<(&str, usize, bool)> = view
        .sessions
        .iter()
        .map(|s| {
            (
                s.summary.id.as_str(),
                s.summary.run_count,
                s.summary.current,
            )
        })
        .collect();
    assert_eq!(rows, [(id.as_str(), 1, true)]);
    let stored = notes(&config)
        .plan_session_of("inbox/idea.md", &env)
        .unwrap();
    assert_eq!(
        (
            stored.page.as_str(),
            stored.plan,
            stored.session.id.as_str()
        ),
        ("inbox/idea.md", None, id.as_str())
    );
}

#[test]
fn a_live_process_on_a_page_outside_a_plan_lists_that_page() {
    let live = vec![crate::agent::LiveProcess {
        space: "notes".into(),
        plan: "inbox/idea.md".into(),
        session: "t1".into(),
        agent: AgentKind::Claude,
        last_active: 700,
    }];

    let rows = live_sessions("notes", &live, &[], |_| None);

    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].plan.as_deref(), rows[0].pages.as_slice()),
        (None, ["inbox/idea.md".to_string()].as_slice())
    );
}

/// The in-progress guard holds runs whatever starts them (the Board, the
/// plan sidebar, TODAY): a ticket in Doing refuses a second build of its
/// plan, and itself runs again only as Build anyway.
#[test]
fn a_run_the_in_progress_guard_holds_is_refused_unless_built_anyway() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    let space = put_plan(root.path());
    std::fs::write(
        space.join("plans/v1/tickets/TICK-020.md"),
        "---\ntype: ticket\nid: TICK-020\nstatus: doing\n---\n# T\n",
    )
    .unwrap();

    let busy = notes(&config)
        .prepare_run(
            "plans/v1/tickets/TICK-021.md",
            None,
            None,
            RunFor::NextStep,
            &env,
        )
        .unwrap_err();
    assert_eq!(busy, "TICK-020 is building in this checkout");
    let doing = notes(&config)
        .prepare_run(
            "plans/v1/tickets/TICK-020.md",
            None,
            None,
            RunFor::NextStep,
            &env,
        )
        .unwrap_err();
    assert_eq!(doing, "TICK-020 is in progress: Build anyway runs it again");
    let anyway = notes(&config)
        .prepare_run(
            "plans/v1/tickets/TICK-020.md",
            None,
            None,
            RunFor::BuildAnyway,
            &env,
        )
        .unwrap();
    assert_eq!(anyway.page, "plans/v1/tickets/TICK-020.md");
}

#[test]
fn a_steps_agent_and_model_run_a_page_unless_one_was_chosen() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    give_repo(root.path());
    // The step's agent's CLI and its skills, so a run can be prepared.
    for name in ["opencode", "t3"] {
        cli_stub(&root.path().join("bin"), name);
    }
    let skill = root.path().join("skills/grill");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "# grill\n").unwrap();
    let plan = root.path().join("notes/plans/v1");
    std::fs::create_dir_all(&plan).unwrap();
    std::fs::write(
        plan.join("plan.md"),
        "---\ntype: plan\nstate: draft\nproject: p\n---\n# V1\n",
    )
    .unwrap();

    let mut agents = AgentsSettings {
        sw_skills: root.path().join("skills").display().to_string(),
        claude_model: "sonnet".to_string(),
        ..AgentsSettings::default()
    };
    agents.steps.insert(
        "grill".to_string(),
        slate_core::agents::StepChoice {
            agent: AgentKind::T3,
            model: "claude-haiku-5-5".to_string(),
        },
    );
    let settings = Settings {
        agents,
        ..Settings::default()
    };
    config.save_settings(&settings).unwrap();

    // The step's own choice runs it: its agent and its model.
    let stepped = notes(&config)
        .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
        .unwrap();
    assert_eq!(stepped.agent, AgentKind::T3);
    assert_eq!(stepped.model.as_deref(), Some("claude-haiku-5-5"));
    assert!(stepped.prompt.contains("SKILL.md"), "{}", stepped.prompt);

    // An agent chosen at run time wins, with that agent's own model.
    let chosen = notes(&config)
        .prepare_run(
            "plans/v1/plan.md",
            Some(AgentKind::Claude),
            None,
            RunFor::NextStep,
            &env,
        )
        .unwrap();
    assert_eq!(chosen.agent, AgentKind::Claude);
    assert_eq!(chosen.model.as_deref(), Some("sonnet"));
    assert!(chosen.prompt.starts_with("/sw:grill"), "{}", chosen.prompt);
}

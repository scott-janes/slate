//! Running agents: the command lines slate builds (nothing is run here),
//! the plan's `agent_session:`, where a run starts, finding the CLIs, and
//! the `[agents]` settings. Spaces in temp dirs.

mod support;

use std::path::{Path, PathBuf};

use slate_core::agents::{
    AgentKind, AgentSession, AgentsSettings, RunMode, SessionUse, Terminal, find_program,
    headless_command, interactive_command, project_repo, prompt_for, send_answers_prompt,
    stream_user_message, terminal_command, wezterm_list, wezterm_spawn, wezterm_start,
};
use slate_core::claude::{ForClaude, SwCommand};
use slate_core::pages::Author;
use support::TempSpace;

fn cwd() -> PathBuf {
    PathBuf::from("/work/slate")
}

#[test]
fn claude_runs_headless_as_one_stream_json_process_with_an_allow_list() {
    let settings = AgentsSettings::default();

    let first = headless_command(
        &settings,
        AgentKind::Claude,
        "/sw:grill \"/s/plan.md\"",
        &SessionUse::New("11111111-2222-4333-8444-555555555555".into()),
        &cwd(),
    )
    .unwrap();
    let later = headless_command(
        &settings,
        AgentKind::Claude,
        "x",
        &SessionUse::Resume("abc".into()),
        &cwd(),
    )
    .unwrap();

    assert_eq!(
        first.to_string(),
        "claude -p --input-format stream-json --output-format stream-json --verbose \
         --session-id 11111111-2222-4333-8444-555555555555 \
         --allowedTools mcp__slate,Read,Grep,Glob --permission-prompts none"
    );
    assert_eq!(
        first.stdin.as_deref(),
        Some(r#"{"message":{"content":"/sw:grill \"/s/plan.md\"","role":"user"},"type":"user"}"#)
    );
    assert_eq!(first.cwd, cwd());
    assert!(later.args.windows(2).any(|w| w == ["--resume", "abc"]));
    for line in [&first, &later] {
        let text = line.to_string();
        assert!(!text.contains("skip-permissions"), "{text}");
        assert!(!text.contains("bypassPermissions"), "{text}");
    }
}

#[test]
fn opencode_runs_headless_one_run_per_message_in_the_plans_session() {
    let settings = AgentsSettings::default();

    let run = headless_command(
        &settings,
        AgentKind::OpenCode,
        "do it",
        &SessionUse::New("ses-1".into()),
        &cwd(),
    )
    .unwrap();

    assert_eq!(
        run.to_string(),
        "opencode run --session ses-1 --format json 'do it'"
    );
    assert_eq!(run.stdin, None);
    assert!(!run.args.contains(&"--auto".to_string()));
}

#[test]
fn the_interactive_command_takes_the_session_and_the_prompt_or_none() {
    let settings = AgentsSettings::default();
    let line = |agent, prompt, session| {
        interactive_command(&settings, agent, prompt, &session, &cwd())
            .unwrap()
            .to_string()
    };

    assert_eq!(
        line(
            AgentKind::Claude,
            Some("/sw:build \"/s/t.md\""),
            SessionUse::New("u1".into())
        ),
        "claude --session-id u1 '/sw:build \"/s/t.md\"'"
    );
    assert_eq!(
        line(AgentKind::Claude, None, SessionUse::Resume("u1".into())),
        "claude --resume u1"
    );
    assert_eq!(
        line(
            AgentKind::OpenCode,
            Some("go"),
            SessionUse::Resume("s1".into())
        ),
        "opencode --session s1 --prompt go"
    );
    assert_eq!(
        line(AgentKind::OpenCode, None, SessionUse::Resume("s1".into())),
        "opencode --session s1"
    );
}

#[test]
fn a_template_set_in_settings_is_used() {
    let mut settings = AgentsSettings::default();
    settings.claude.headless = "/opt/bin/claude -p --model opus <prompt>".into();
    settings.claude.interactive = "".into();

    let run = headless_command(
        &settings,
        AgentKind::Claude,
        "x",
        &SessionUse::Resume("a".into()),
        &cwd(),
    )
    .unwrap();
    let none = interactive_command(
        &settings,
        AgentKind::Claude,
        None,
        &SessionUse::Resume("a".into()),
        &cwd(),
    );

    assert_eq!(run.program, "/opt/bin/claude");
    assert_eq!(&run.args[..3], ["-p", "--model", "opus"]);
    assert_eq!(
        none.unwrap_err().to_string(),
        "the Claude Code command template is empty: set it in Settings → Agents"
    );
}

#[test]
fn terminal_runs_open_the_configured_terminal() {
    let settings = AgentsSettings::default();
    let line = interactive_command(
        &settings,
        AgentKind::Claude,
        None,
        &SessionUse::Resume("u1".into()),
        Path::new("/work/my repo"),
    )
    .unwrap();

    let ghostty = terminal_command(Terminal::Ghostty, &line);
    let terminal = terminal_command(Terminal::Terminal, &line);
    let iterm = terminal_command(Terminal::ITerm, &line);

    assert_eq!(
        ghostty.to_string(),
        "open -na Ghostty --args '--working-directory=/work/my repo' -e claude --resume u1"
    );
    assert_eq!(terminal.program, "osascript");
    assert_eq!(
        terminal.args,
        [
            "-e",
            "tell application \"Terminal\"",
            "-e",
            "activate",
            "-e",
            "do script \"cd '/work/my repo' && claude --resume u1\"",
            "-e",
            "end tell"
        ]
    );
    assert_eq!(iterm.program, "osascript");
    assert!(
        iterm.args.contains(
            &"tell current session of w to write text \"cd '/work/my repo' && claude --resume u1\""
                .to_string()
        ),
        "{:?}",
        iterm.args
    );
}

#[test]
fn wezterm_opens_a_tab_in_the_running_wezterm_or_starts_it() {
    let settings = AgentsSettings::default();
    let line = interactive_command(
        &settings,
        AgentKind::Claude,
        Some("/sw:build \"/s/t.md\""),
        &SessionUse::Resume("u1".into()),
        Path::new("/work/my repo"),
    )
    .unwrap();
    let wezterm = Path::new("/opt/homebrew/bin/wezterm");

    let list = wezterm_list(wezterm);
    let spawn = wezterm_spawn(wezterm, &line);
    let start = wezterm_start(wezterm, &line);

    assert_eq!(
        list.to_string(),
        "/opt/homebrew/bin/wezterm cli list --format json",
        "read-only: it errors when no WezTerm GUI is running"
    );
    assert_eq!(
        spawn.to_string(),
        "/opt/homebrew/bin/wezterm cli spawn --cwd '/work/my repo' -- claude --resume u1 '/sw:build \"/s/t.md\"'"
    );
    assert_eq!(
        start.to_string(),
        "/opt/homebrew/bin/wezterm start --cwd '/work/my repo' -- claude --resume u1 '/sw:build \"/s/t.md\"'"
    );
    assert_eq!(spawn.cwd, PathBuf::from("/work/my repo"));
    assert_eq!(
        terminal_command(Terminal::WezTerm, &line).to_string(),
        "wezterm cli spawn --cwd '/work/my repo' -- claude --resume u1 '/sw:build \"/s/t.md\"'"
    );
}

/// A terminal starts the command in its own environment, not slate's, so
/// the session id and `PATH` go on the command line itself.
#[test]
fn every_terminal_run_carries_its_environment_on_the_command_line() {
    let settings = AgentsSettings::default();
    let mut line = interactive_command(
        &settings,
        AgentKind::Claude,
        None,
        &SessionUse::Resume("u1".into()),
        Path::new("/work"),
    )
    .unwrap();
    line.env = vec![
        ("PATH".into(), "/usr/bin:/opt/homebrew/bin".into()),
        ("SLATE_AGENT_SESSION".into(), "u1".into()),
    ];
    let env = "env PATH=/usr/bin:/opt/homebrew/bin SLATE_AGENT_SESSION=u1 claude --resume u1";
    let wezterm = Path::new("wezterm");

    assert_eq!(
        wezterm_spawn(wezterm, &line).to_string(),
        format!("wezterm cli spawn --cwd /work -- {env}")
    );
    assert_eq!(
        wezterm_start(wezterm, &line).to_string(),
        format!("wezterm start --cwd /work -- {env}")
    );
    assert_eq!(
        terminal_command(Terminal::Ghostty, &line).to_string(),
        format!("open -na Ghostty --args --working-directory=/work -e {env}")
    );
    for terminal in [Terminal::Terminal, Terminal::ITerm] {
        let script = terminal_command(terminal, &line).args.join(" ");
        assert!(script.contains(&format!("cd /work && {env}")), "{script}");
    }
}

#[test]
fn the_terminal_defaults_to_wezterm_when_it_is_installed() {
    let mut settings = AgentsSettings::default();
    assert_eq!(settings.terminal, None);
    assert_eq!(settings.terminal_for(true), Terminal::WezTerm);
    assert_eq!(settings.terminal_for(false), Terminal::Terminal);

    settings.terminal = Some(Terminal::ITerm);
    assert_eq!(
        settings.terminal_for(true),
        Terminal::ITerm,
        "a choice is kept"
    );
    assert_eq!(
        Terminal::ALL.map(|t| t.label()),
        ["WezTerm", "Terminal", "Ghostty", "iTerm"]
    );
}

#[test]
fn build_and_pickup_open_a_terminal_and_the_rest_run_headless() {
    assert_eq!(
        SwCommand::Build.default_mode(AgentKind::Claude),
        RunMode::Terminal
    );
    assert_eq!(
        SwCommand::Pickup.default_mode(AgentKind::Claude),
        RunMode::Terminal
    );
    for c in [
        SwCommand::Grill,
        SwCommand::Spec,
        SwCommand::Tickets,
        SwCommand::Triage,
    ] {
        assert_eq!(
            c.default_mode(AgentKind::Claude),
            RunMode::Headless,
            "{c:?}"
        );
        assert_eq!(
            c.default_mode(AgentKind::OpenCode),
            RunMode::Terminal,
            "{c:?}"
        );
    }
}

#[test]
fn claude_gets_the_sw_command_and_opencode_the_skills_skill_md() {
    let mut settings = AgentsSettings::default();
    let next = ForClaude {
        command: SwCommand::Grill,
        file: PathBuf::from("/s/plans/v1/plan.md"),
    };
    let home = Path::new("/Users/me");

    let claude = prompt_for(AgentKind::Claude, &next, &settings, home).unwrap();
    let no_skills = prompt_for(AgentKind::OpenCode, &next, &settings, home);
    settings.sw_skills = "~/git/agentic-workflow/skills".into();
    let opencode = prompt_for(AgentKind::OpenCode, &next, &settings, home).unwrap();
    let send = send_answers_prompt(
        AgentKind::Claude,
        Path::new("/s/plans/v1/plan.md"),
        &settings,
        home,
    )
    .unwrap();

    assert_eq!(claude, "/sw:grill \"/s/plans/v1/plan.md\"");
    assert!(
        no_skills
            .unwrap_err()
            .to_string()
            .contains("sw skills folder")
    );
    assert_eq!(
        opencode,
        "Read the skill at /Users/me/git/agentic-workflow/skills/grill/SKILL.md and follow it, \
         with the argument \"/s/plans/v1/plan.md\"."
    );
    assert_eq!(send, claude);
}

#[test]
fn a_stream_message_is_one_json_line() {
    let line = stream_user_message("two\nlines");
    assert!(!line.contains('\n'));
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(v["message"]["content"], "two\nlines");
}

// The plan's agent session.

#[test]
fn the_session_lives_on_the_plan_and_only_its_line_changes() {
    let space = TempSpace::new();
    let plan = "---\ntype: plan\nstate: draft\n---\n# V1\n\nBody\n";
    space.put("plans/v1/plan.md", plan);
    space.put(
        "plans/v1/grill/round-01.md",
        "---\ntype: grill-round\n---\n",
    );
    let spaces = space.spaces();
    let s = spaces.default_space();
    let session = AgentSession {
        agent: AgentKind::Claude,
        id: "u-1".into(),
    };

    assert_eq!(s.agent_session("plans/v1/grill/round-01.md"), None);
    s.set_agent_session("plans/v1/grill/round-01.md", Some(&session), Author::Slate)
        .unwrap();
    assert_eq!(
        space.contents("plans/v1/plan.md"),
        "---\ntype: plan\nstate: draft\nagent_session: claude:u-1\n---\n# V1\n\nBody\n"
    );
    assert_eq!(s.agent_session("plans/v1/plan.md"), Some(session));
    s.set_agent_session("plans/v1/plan.md", None, Author::Slate)
        .unwrap();
    assert_eq!(space.contents("plans/v1/plan.md"), plan);
}

#[test]
fn a_session_value_names_its_agent() {
    assert_eq!(
        AgentSession::parse("opencode:ses_9"),
        Some(AgentSession {
            agent: AgentKind::OpenCode,
            id: "ses_9".into()
        })
    );
    assert_eq!(AgentSession::parse("vim:1"), None);
    assert_eq!(AgentSession::parse("claude:"), None);
}

#[test]
fn a_page_outside_a_plan_has_no_session() {
    let space = TempSpace::new();
    space.put("inbox/idea.md", "# Idea\n");
    let spaces = space.spaces();
    let s = spaces.default_space();

    assert_eq!(s.plan_of("inbox/idea.md"), None);
    assert!(
        s.set_agent_session("inbox/idea.md", None, Author::Slate)
            .unwrap_err()
            .to_string()
            .contains("isn't in a plan")
    );
}

#[test]
fn a_page_belongs_to_the_deepest_plan_above_it() {
    let space = TempSpace::new();
    space.put("plans/v1/plan.md", "# V1\n");
    space.put("plans/v1/sub/plan.md", "# Sub\n");
    space.put("plans/v1/sub/tickets/TICK-001.md", "# T\n");
    let spaces = space.spaces();
    let s = spaces.default_space();

    assert_eq!(
        s.plan_of("plans/v1/sub/tickets/TICK-001.md").as_deref(),
        Some("plans/v1/sub/plan.md")
    );
    assert_eq!(
        s.plan_of("plans/v1/notes.md").as_deref(),
        Some("plans/v1/plan.md")
    );
}

// Where a run starts.

const PROJECT_MAP: &str = "---\ntype: config\n---\n# Project map\n\n\
| Repo path | Slug | Base branch | Flow | Notes |\n\
|---|---|---|---|---|\n\
| ~/git/personal/agentic-workflow | agentic-workflow | main | trunk | the sw plugin |\n\
| ~/git/personal/slate | slate | main | trunk | local only |\n";

#[test]
fn the_project_map_gives_a_projects_repo() {
    assert_eq!(
        project_repo(PROJECT_MAP, "slate").as_deref(),
        Some("~/git/personal/slate")
    );
    assert_eq!(project_repo(PROJECT_MAP, "aeris"), None);
    assert_eq!(project_repo("# none\n", "slate"), None);
}

#[test]
fn a_run_starts_in_the_projects_repo_else_the_space() {
    let space = TempSpace::new();
    space.put("_config.md", PROJECT_MAP);
    space.put("projects/slate/plans/v1/plan.md", "# V1\n");
    space.put("plans/x/plan.md", "---\nproject: slate\n---\n# X\n");
    space.put("projects/aeris/plans/v1/plan.md", "# A\n");
    let repo = space.home().join("git/personal/slate");
    std::fs::create_dir_all(&repo).unwrap();
    let spaces = space.spaces();
    let s = spaces.default_space();
    let home = space.home();

    assert_eq!(s.agent_cwd("projects/slate/plans/v1/plan.md", &home), repo);
    assert_eq!(s.agent_cwd("plans/x/plan.md", &home), repo);
    assert_eq!(
        s.agent_cwd("projects/aeris/plans/v1/plan.md", &home),
        space.dir()
    );
    // A repo that isn't there is the Space too.
    std::fs::remove_dir_all(&repo).unwrap();
    assert_eq!(
        s.agent_cwd("projects/slate/plans/v1/plan.md", &home),
        space.dir()
    );
}

// Finding the CLIs.

#[test]
fn a_cli_is_found_on_the_path_or_in_the_extra_folders() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::TempDir::new().unwrap();
    let on_path = root.path().join("bin");
    let extra = root.path().join("homebrew");
    std::fs::create_dir_all(&on_path).unwrap();
    std::fs::create_dir_all(&extra).unwrap();
    for (dir, name, mode) in [
        (&on_path, "claude", 0o755),
        (&extra, "opencode", 0o755),
        (&on_path, "notes", 0o644),
    ] {
        let file = dir.join(name);
        std::fs::write(&file, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    let path = on_path.display().to_string();

    assert_eq!(
        find_program("claude", &path, &[]),
        Some(on_path.join("claude"))
    );
    assert_eq!(find_program("opencode", &path, &[]), None);
    assert_eq!(
        find_program("opencode", &path, std::slice::from_ref(&extra)),
        Some(extra.join("opencode"))
    );
    assert_eq!(find_program("notes", &path, &[]), None);
    let full = on_path.join("claude").display().to_string();
    assert_eq!(find_program(&full, "", &[]), Some(on_path.join("claude")));
}

// Settings.

#[test]
fn agents_settings_default_to_claude_and_read_from_config() {
    let space = TempSpace::new();
    let config = space.config();
    assert_eq!(
        config.load_settings().unwrap().agents,
        AgentsSettings::default()
    );
    let defaults = AgentsSettings::default();
    assert_eq!(defaults.claude.headless, "claude -p <prompt>");
    assert_eq!(defaults.claude.interactive, "claude <prompt>");
    assert_eq!(defaults.opencode.headless, "opencode run <prompt>");
    assert_eq!(defaults.opencode.interactive, "opencode --prompt <prompt>");
    assert_eq!(defaults.idle_minutes, 30);

    let file = space.config_dir().join("config.toml");
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str("\n[agents]\ndefault = \"opencode\"\nidle_minutes = 10\nterminal = \"ghostty\"\n\n[agents.opencode]\nheadless = \"oc run <prompt>\"\ninteractive = \"oc <prompt>\"\n");
    std::fs::write(&file, text).unwrap();
    let agents = config.load_settings().unwrap().agents;

    assert_eq!(agents.default, AgentKind::OpenCode);
    assert_eq!(agents.idle_minutes, 10);
    assert_eq!(agents.terminal, Some(Terminal::Ghostty));
    assert_eq!(agents.opencode.headless, "oc run <prompt>");
    assert_eq!(agents.claude, defaults.claude);

    let mut settings = config.load_settings().unwrap();
    settings.agents.default = AgentKind::Claude;
    config.save_settings(&settings).unwrap();
    assert_eq!(
        config.load_settings().unwrap().agents.default,
        AgentKind::Claude
    );
    assert_eq!(
        config.load().unwrap().list().len(),
        1,
        "the Spaces are kept"
    );
}

// The format doc's examples.

#[test]
fn format_doc_plan_agent_session() {
    let space = TempSpace::new();
    let path = support::page_of("plan-agent-session");
    space.put(&path, &support::block("plan-agent-session", "Before"));
    let spaces = space.spaces();
    let s = spaces.default_space();
    let session = AgentSession {
        agent: AgentKind::Claude,
        id: "0f8e2c1a-5b7d-4e3f-9a6b-2c4d8e1f3a5b".into(),
    };

    s.set_agent_session(&path, Some(&session), Author::Slate)
        .unwrap();

    assert_eq!(
        space.contents(&path),
        support::block("plan-agent-session", "After")
    );
    assert_eq!(s.agent_session(&path), Some(session));
    assert!(support::block("plan-agent-session", "Reads as").contains("agent: claude"));
}

#[test]
fn format_doc_agent_run_folder() {
    let map = support::block("agent-run-folder", "Input");
    let reads = support::block("agent-run-folder", "Reads as");

    assert!(reads.contains("slate: ~/git/personal/slate"));
    assert_eq!(
        project_repo(&map, "slate").as_deref(),
        Some("~/git/personal/slate")
    );
    assert_eq!(project_repo(&map, "aeris"), None);
}

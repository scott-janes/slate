//! Running agents: the command lines slate builds (nothing is run here),
//! the plan's `agent_session:`, where a run starts, finding the CLIs, and
//! the `[agents]` settings. Spaces in temp dirs.

mod support;

use std::path::{Path, PathBuf};

#[cfg(unix)]
use slate_core::agents::find_program;
use slate_core::agents::{
    AgentKind, AgentSession, AgentsSettings, CommandLine, PANEL_NOTE, RunMode, SessionUse,
    StepChoice, T3Output, Terminal, headless_command, interactive_command, panel_prompt,
    project_repo, prompt_for, stream_user_message, terminal_commands, wezterm_list, wezterm_spawn,
    wezterm_start,
};
use slate_core::claude::{ForClaude, SwCommand};
use slate_core::platform::Os;
use slate_core::settings::Settings;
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
        None,
    )
    .unwrap();
    let later = headless_command(
        &settings,
        AgentKind::Claude,
        "x",
        &SessionUse::Resume("abc".into()),
        &cwd(),
        None,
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
        None,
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
fn t3_starts_a_thread_and_sends_to_it_in_its_session() {
    let settings = AgentsSettings {
        t3_provider: "claudeAgent".into(),
        ..AgentsSettings::default()
    };

    let first = headless_command(
        &settings,
        AgentKind::T3,
        "do it",
        &SessionUse::New("th-1".into()),
        &cwd(),
        Some("claude-haiku-5-5"),
    )
    .unwrap();
    let later = headless_command(
        &settings,
        AgentKind::T3,
        "again",
        &SessionUse::Resume("th-1".into()),
        &cwd(),
        None,
    )
    .unwrap();

    assert_eq!(
        first.to_string(),
        "t3 thread start . --provider claudeAgent --model claude-haiku-5-5 'do it' --json",
        "the first run starts the thread with the provider and model"
    );
    assert_eq!(
        first.stdin, None,
        "t3 takes no stdin: the prompt is an argument"
    );
    assert_eq!(first.cwd, cwd());
    assert_eq!(
        later.to_string(),
        "t3 thread send th-1 again --json",
        "a resumed run messages the thread the server minted"
    );
}

#[test]
fn t3_gets_provider_and_model_only_when_the_provider_is_set() {
    let modelled = headless_command(
        &AgentsSettings::default(),
        AgentKind::T3,
        "x",
        &SessionUse::New("th-1".into()),
        &cwd(),
        Some("m"),
    );
    assert_eq!(
        modelled.unwrap_err().to_string(),
        "T3 Code runs the model m only with its provider: set T3 Code's provider in Settings → Agents",
        "t3 needs --provider with --model: a model without one is refused, never dropped"
    );

    let settings = AgentsSettings {
        t3_provider: "codex".into(),
        ..AgentsSettings::default()
    };
    let unmodelled = headless_command(
        &settings,
        AgentKind::T3,
        "x",
        &SessionUse::New("th-1".into()),
        &cwd(),
        None,
    )
    .unwrap();
    assert_eq!(unmodelled.to_string(), "t3 thread start . x --json");
}

#[test]
fn the_model_goes_on_each_agents_headless_command() {
    let settings = AgentsSettings {
        t3_provider: "claudeAgent".into(),
        ..AgentsSettings::default()
    };
    let run = |agent, model| {
        headless_command(
            &settings,
            agent,
            "do it",
            &SessionUse::New("s1".into()),
            &cwd(),
            model,
        )
        .unwrap()
        .to_string()
    };

    assert!(
        run(AgentKind::Claude, Some("sonnet"))
            .ends_with("--permission-prompts none --model sonnet"),
        "Claude appends --model"
    );
    assert_eq!(
        run(AgentKind::Claude, None),
        run(AgentKind::Claude, Some("")),
        "an empty model is no model"
    );
    assert_eq!(
        run(AgentKind::OpenCode, Some("anthropic/claude-sonnet-4")),
        "opencode run --session s1 --format json --model anthropic/claude-sonnet-4 'do it'"
    );
    assert_eq!(
        run(AgentKind::T3, Some("claude-sonnet-5-6")),
        "t3 thread start . --provider claudeAgent --model claude-sonnet-5-6 'do it' --json"
    );
}

#[test]
fn the_interactive_command_takes_the_session_and_the_prompt_or_none() {
    let settings = AgentsSettings::default();
    let line = |agent, prompt, session| {
        interactive_command(&settings, agent, prompt, &session, &cwd(), None)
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
    assert_eq!(
        line(AgentKind::T3, Some("go"), SessionUse::Resume("th-1".into())),
        "t3 thread start . go --json",
        "t3 has no session flag: it has no interactive REPL"
    );
    assert_eq!(
        line(AgentKind::T3, None, SessionUse::Resume("th-1".into())),
        "t3 thread start . --json",
        "without a prompt the prompt word goes"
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
        None,
    )
    .unwrap();
    let none = interactive_command(
        &settings,
        AgentKind::Claude,
        None,
        &SessionUse::Resume("a".into()),
        &cwd(),
        None,
    );

    assert_eq!(run.program, "/opt/bin/claude");
    assert_eq!(&run.args[..3], ["-p", "--model", "opus"]);
    assert_eq!(
        none.unwrap_err().to_string(),
        "the Claude Code command template is empty: set it in Settings → Agents"
    );
}

/// The one command that opens `terminal` on macOS.
fn on_mac(terminal: Terminal, line: &CommandLine) -> CommandLine {
    terminal_commands(Os::Mac, terminal, line, None).unwrap()[0].clone()
}

/// macOS's terminals: `open -na` and AppleScript.
#[test]
fn terminal_runs_open_the_configured_terminal() {
    let settings = AgentsSettings::default();
    let line = interactive_command(
        &settings,
        AgentKind::Claude,
        None,
        &SessionUse::Resume("u1".into()),
        Path::new("/work/my repo"),
        None,
    )
    .unwrap();

    let ghostty = on_mac(Terminal::Ghostty, &line);
    let terminal = on_mac(Terminal::Terminal, &line);
    let iterm = on_mac(Terminal::ITerm, &line);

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
        None,
    )
    .unwrap();
    let wezterm = Path::new("/opt/homebrew/bin/wezterm");

    let list = wezterm_list(wezterm);
    let spawn = wezterm_spawn(Os::Mac, wezterm, &line);
    let start = wezterm_start(Os::Mac, wezterm, &line);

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
        on_mac(Terminal::WezTerm, &line).to_string(),
        "wezterm cli spawn --cwd '/work/my repo' -- claude --resume u1 '/sw:build \"/s/t.md\"'"
    );
}

/// Linux tries the desktop's own terminal, then the common ones, each
/// running the line in a shell that stays open after it.
#[test]
fn linux_terminals_are_tried_in_order() {
    let line = shell_line("/work/my repo");

    let system = terminal_commands(Os::Linux, Terminal::Terminal, &line, Some("TICK-1")).unwrap();
    let ghostty = terminal_commands(Os::Linux, Terminal::Ghostty, &line, None).unwrap();

    let programs: Vec<&str> = system.iter().map(|c| c.program.as_str()).collect();
    assert_eq!(
        programs[..4],
        [
            "xdg-terminal-exec",
            "x-terminal-emulator",
            "gnome-terminal",
            "ptyxis"
        ]
    );
    assert_eq!(
        system[1].args,
        [
            "-e",
            "sh",
            "-c",
            "printf '\\033]0;%s\\007' TICK-1; cd '/work/my repo' && env SLATE_AGENT=claude claude '/sw:build \"a b.md\"'; exec \"${SHELL:-sh}\""
        ]
    );
    assert_eq!(system[2].args[..2], ["--", "sh"]);
    assert_eq!(
        ghostty[0].to_string(),
        "ghostty '--working-directory=/work/my repo' -e env SLATE_AGENT=claude claude '/sw:build \"a b.md\"'"
    );
}

/// The script inside a PowerShell `-EncodedCommand`.
fn decoded(args: &[String]) -> String {
    use base64::Engine;
    let at = args.iter().position(|a| a == "-EncodedCommand").unwrap();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&args[at + 1])
        .unwrap();
    let utf16: Vec<u16> = bytes
        .chunks(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    String::from_utf16(&utf16).unwrap()
}

/// Windows Terminal, else PowerShell's own window, both running an encoded
/// script, so no quoting rule but PowerShell's touches the prompt.
#[test]
fn windows_opens_windows_terminal_or_powershell() {
    let line = shell_line("C:/it's; here");
    let script = "$env:SLATE_AGENT = 'claude'; $Host.UI.RawUI.WindowTitle = 'TICK-1'; Set-Location -LiteralPath 'C:/it''s; here'; & 'claude' '/sw:build \\\"a b.md\\\"'";

    let opened = terminal_commands(Os::Windows, Terminal::Terminal, &line, Some("TICK-1")).unwrap();

    assert_eq!(opened.len(), 2);
    assert_eq!(opened[0].program, "wt.exe");
    assert_eq!(
        opened[0].args[..7],
        [
            "new-tab",
            "--title",
            "TICK-1",
            "--startingDirectory",
            "C:/it's\\; here",
            "powershell.exe",
            "-NoLogo"
        ]
    );
    assert_eq!(decoded(&opened[0].args), script);
    assert_eq!(opened[1].program, "powershell.exe");
    assert_eq!(opened[1].args[..2], ["-NoLogo", "-NoExit"]);
    assert_eq!(decoded(&opened[1].args), script);
    // WezTerm has no `env` program to go through there.
    let wezterm = wezterm_spawn(Os::Windows, Path::new("wezterm"), &line);
    assert_eq!(
        wezterm.args[..6],
        [
            "cli",
            "spawn",
            "--cwd",
            "C:/it's; here",
            "--",
            "powershell.exe"
        ]
    );
}

#[test]
fn a_terminal_the_system_hasnt_got_is_refused_or_replaced() {
    let line = shell_line("/work");

    for (os, terminal) in [
        (Os::Linux, Terminal::ITerm),
        (Os::Windows, Terminal::ITerm),
        (Os::Windows, Terminal::Ghostty),
    ] {
        let refused = terminal_commands(os, terminal, &line, None).unwrap_err();
        assert!(
            refused.to_string().contains("pick another terminal"),
            "{refused}"
        );
        // A config from another machine: the automatic choice.
        let settings = AgentsSettings {
            terminal: Some(terminal),
            ..Default::default()
        };
        assert_eq!(settings.terminal_for(os, false), Terminal::Terminal);
        assert_eq!(settings.terminal_for(os, true), Terminal::WezTerm);
    }
}

/// A run with environment and a quoted prompt, in `cwd`.
fn shell_line(cwd: &str) -> CommandLine {
    CommandLine {
        program: "claude".into(),
        args: vec!["/sw:build \"a b.md\"".into()],
        cwd: cwd.into(),
        env: vec![("SLATE_AGENT".into(), "claude".into())],
        stdin: None,
    }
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
        None,
    )
    .unwrap();
    line.env = vec![
        ("PATH".into(), "/usr/bin:/opt/homebrew/bin".into()),
        ("SLATE_AGENT_SESSION".into(), "u1".into()),
    ];
    let env = "env PATH=/usr/bin:/opt/homebrew/bin SLATE_AGENT_SESSION=u1 claude --resume u1";
    let wezterm = Path::new("wezterm");

    assert_eq!(
        wezterm_spawn(Os::Mac, wezterm, &line).to_string(),
        format!("wezterm cli spawn --cwd /work -- {env}")
    );
    assert_eq!(
        wezterm_start(Os::Mac, wezterm, &line).to_string(),
        format!("wezterm start --cwd /work -- {env}")
    );
    assert_eq!(
        on_mac(Terminal::Ghostty, &line).to_string(),
        format!("open -na Ghostty --args --working-directory=/work -e {env}")
    );
    for terminal in [Terminal::Terminal, Terminal::ITerm] {
        let script = on_mac(terminal, &line).args.join(" ");
        assert!(script.contains(&format!("cd /work && {env}")), "{script}");
    }
}

#[test]
fn the_terminal_defaults_to_wezterm_when_it_is_installed() {
    let mut settings = AgentsSettings::default();
    assert_eq!(settings.terminal, None);
    assert_eq!(settings.terminal_for(Os::Mac, true), Terminal::WezTerm);
    assert_eq!(settings.terminal_for(Os::Mac, false), Terminal::Terminal);

    settings.terminal = Some(Terminal::ITerm);
    assert_eq!(
        settings.terminal_for(Os::Mac, true),
        Terminal::ITerm,
        "a choice is kept"
    );
    assert_eq!(
        Terminal::on(Os::Mac)
            .iter()
            .map(|t| t.label())
            .collect::<Vec<_>>(),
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
        assert_eq!(
            c.default_mode(AgentKind::T3),
            RunMode::Headless,
            "T3 has no interactive REPL: {c:?}"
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

    let bundled = Path::new("/data/.plugin/skills");

    let claude = prompt_for(AgentKind::Claude, &next, &settings, home, None).unwrap();
    let no_skills = prompt_for(AgentKind::OpenCode, &next, &settings, home, None);
    let shipped = prompt_for(AgentKind::OpenCode, &next, &settings, home, Some(bundled)).unwrap();
    settings.sw_skills = "~/git/sw-dev/skills".into();
    let opencode = prompt_for(AgentKind::OpenCode, &next, &settings, home, Some(bundled)).unwrap();
    settings.sw_skills = String::new();
    let t3 = prompt_for(AgentKind::T3, &next, &settings, home, Some(bundled)).unwrap();
    let t3_no_skills = prompt_for(AgentKind::T3, &next, &settings, home, None);
    let panel = panel_prompt(&claude);

    assert_eq!(claude, "/sw:grill \"/s/plans/v1/plan.md\"");
    assert!(
        no_skills
            .unwrap_err()
            .to_string()
            .contains("sw skills folder")
    );
    // A path's `\` on Windows: compare with `/` so the same expectations
    // hold on every platform.
    let slashed = |s: &str| s.replace('\\', "/");
    assert_eq!(
        slashed(&shipped),
        "Read the skill at /data/.plugin/skills/grill/SKILL.md and follow it, \
         with the argument \"/s/plans/v1/plan.md\".",
        "an empty sw skills folder means the skills slate ships"
    );
    assert_eq!(
        slashed(&opencode),
        "Read the skill at /Users/me/git/sw-dev/skills/grill/SKILL.md and follow it, \
         with the argument \"/s/plans/v1/plan.md\".",
        "a filled-in sw skills folder wins"
    );
    assert_eq!(
        t3, shipped,
        "T3 names the SKILL.md too: t3 passes /sw: commands through as plain text"
    );
    assert!(
        t3_no_skills
            .unwrap_err()
            .to_string()
            .starts_with("T3 Code can't find the sw skills"),
        "the error names the agent"
    );
    assert_eq!(
        panel,
        format!("/sw:grill \"/s/plans/v1/plan.md\"\n\n{PANEL_NOTE}"),
        "a panel run is marked, after the command"
    );
    assert!(PANEL_NOTE.starts_with("[slate panel run] "));
    assert!(PANEL_NOTE.contains("wait_for_answers"));
}

#[test]
fn a_stream_message_is_one_json_line() {
    let line = stream_user_message("two\nlines");
    assert!(!line.contains('\n'));
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(v["message"]["content"], "two\nlines");
}

// The plan's agent session (where it is kept: `tests/agent_session.rs`).

#[test]
fn a_session_value_names_its_agent() {
    assert_eq!(
        AgentSession::parse("opencode:ses_9"),
        Some(AgentSession {
            agent: AgentKind::OpenCode,
            id: "ses_9".into()
        })
    );
    assert_eq!(
        AgentSession::parse("t3:th-1"),
        Some(AgentSession {
            agent: AgentKind::T3,
            id: "th-1".into()
        }),
        "a t3 thread id is a session"
    );
    assert_eq!(AgentSession::parse("vim:1"), None);
    assert_eq!(AgentSession::parse("claude:"), None);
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

#[cfg(unix)]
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
    assert_eq!(defaults.t3.headless, "t3 thread start . <prompt> --json");
    assert_eq!(defaults.t3.interactive, "t3 thread start . <prompt> --json");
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

#[test]
fn opencodes_settings_matter_once_it_is_found_or_one_of_them_is_set() {
    let plain = AgentsSettings::default();
    assert!(plain.shows(AgentKind::Claude, false));
    assert!(!plain.shows(AgentKind::OpenCode, false));
    assert!(plain.shows(AgentKind::OpenCode, true));

    let default = AgentsSettings {
        default: AgentKind::OpenCode,
        ..AgentsSettings::default()
    };
    let skills = AgentsSettings {
        sw_skills: "~/work/skills".to_string(),
        ..AgentsSettings::default()
    };
    let mut commands = AgentsSettings::default();
    commands.opencode.headless.push_str(" --model x");
    for set in [default, skills, commands] {
        assert!(set.shows(AgentKind::OpenCode, false), "{set:?}");
    }
}

#[test]
fn t3_settings_show_once_it_is_found_or_one_of_them_is_set() {
    let plain = AgentsSettings::default();
    assert!(!plain.shows(AgentKind::T3, false), "nothing set: hidden");
    assert!(plain.shows(AgentKind::T3, true));
    assert!(
        plain.shows(AgentKind::Claude, false),
        "Claude is always shown"
    );

    let default = AgentsSettings {
        default: AgentKind::T3,
        ..AgentsSettings::default()
    };
    let mut commands = AgentsSettings::default();
    commands.t3.headless.push_str(" --wait");
    let provider = AgentsSettings {
        t3_provider: "claudeAgent".to_string(),
        ..AgentsSettings::default()
    };
    let model = AgentsSettings {
        t3_model: "claude-haiku-5-5".to_string(),
        ..AgentsSettings::default()
    };
    let output = AgentsSettings {
        t3_output: T3Output::Final,
        ..AgentsSettings::default()
    };
    let poll = AgentsSettings {
        t3_poll_secs: 5,
        ..AgentsSettings::default()
    };
    for set in [default, commands, provider, model, output, poll] {
        assert!(set.shows(AgentKind::T3, false), "{set:?}");
    }
}

#[test]
fn each_step_picks_its_agent_and_model() {
    let mut settings = AgentsSettings {
        default: AgentKind::OpenCode,
        claude_model: "sonnet".into(),
        t3_model: "claude-haiku-5-5".into(),
        ..AgentsSettings::default()
    };

    assert_eq!(settings.step_choice("grill"), None, "no row: no override");
    assert_eq!(
        settings.agent_for_step("grill"),
        AgentKind::OpenCode,
        "a step without a row runs the default agent"
    );
    assert_eq!(
        settings.model_for_step("grill"),
        None,
        "OpenCode has no default model set"
    );

    settings.steps.insert(
        "grill".to_string(),
        StepChoice {
            agent: AgentKind::T3,
            model: "claude-sonnet-5-6".to_string(),
        },
    );
    settings.steps.insert(
        "build".to_string(),
        StepChoice {
            agent: AgentKind::Claude,
            model: String::new(),
        },
    );
    assert_eq!(settings.step_choice("grill").unwrap().agent, AgentKind::T3);
    assert_eq!(settings.agent_for_step("grill"), AgentKind::T3);
    assert_eq!(
        settings.model_for_step("grill"),
        Some("claude-sonnet-5-6"),
        "the step's own model wins"
    );
    assert_eq!(settings.agent_for_step("build"), AgentKind::Claude);
    assert_eq!(
        settings.model_for_step("build"),
        Some("sonnet"),
        "a step's empty model falls back to its agent's default"
    );
    assert_eq!(
        settings.model_for_step("spec"),
        None,
        "a step with no row takes the default agent's (unset) model"
    );
    assert_eq!(settings.model_for(AgentKind::T3), Some("claude-haiku-5-5"));
}

#[test]
fn the_new_agents_settings_round_trip_and_old_configs_still_parse() {
    let space = TempSpace::new();
    let config = space.config();
    let file = space.config_dir().join("config.toml");

    // An old config: `[agents]` without the new fields.
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str("\n[agents]\ndefault = \"t3\"\nidle_minutes = 10\n");
    std::fs::write(&file, text).unwrap();
    let old = config.load_settings().unwrap().agents;
    assert_eq!(old.default, AgentKind::T3);
    assert_eq!(old.t3.headless, "t3 thread start . <prompt> --json");
    assert_eq!(old.t3_output, T3Output::Live);
    assert_eq!(old.t3_poll_secs, 1);
    assert!(old.steps.is_empty());

    let mut settings = AgentsSettings {
        claude_model: "sonnet".into(),
        opencode_model: "anthropic/claude-sonnet-4".into(),
        t3_provider: "claudeAgent".into(),
        t3_model: "claude-haiku-5-5".into(),
        t3_output: T3Output::Final,
        t3_poll_secs: 3,
        ..AgentsSettings::default()
    };
    settings.steps.insert(
        "grill".to_string(),
        StepChoice {
            agent: AgentKind::T3,
            model: "claude-sonnet-5-6".to_string(),
        },
    );
    let full = Settings {
        agents: settings.clone(),
        ..Settings::default()
    };
    config.save_settings(&full).unwrap();

    assert_eq!(config.load_settings().unwrap().agents, settings);
}

#[test]
fn a_terminal_runs_model_is_an_interactive_flag_for_claude_and_opencode() {
    let settings = AgentsSettings::default();
    let line = |agent, model| {
        interactive_command(
            &settings,
            agent,
            Some("do it"),
            &SessionUse::New("s1".into()),
            &cwd(),
            model,
        )
        .unwrap()
        .to_string()
    };

    assert_eq!(
        line(AgentKind::Claude, Some("opus")),
        "claude --session-id s1 --model opus 'do it'"
    );
    assert_eq!(
        line(AgentKind::OpenCode, Some("anthropic/claude-sonnet-4")),
        "opencode --session s1 --model anthropic/claude-sonnet-4 --prompt 'do it'"
    );
    assert_eq!(
        line(AgentKind::T3, Some("claude-haiku-5-5")),
        "t3 thread start . 'do it' --json",
        "T3 Code's model is the thread's: never a flag here"
    );
    assert_eq!(
        line(AgentKind::Claude, Some("  ")),
        "claude --session-id s1 'do it'",
        "a blank model is no flag"
    );
}

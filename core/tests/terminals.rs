//! Terminal runs on each system: which terminals there are, the commands
//! that open them, and which one is used (nothing is run here).

use std::path::{Path, PathBuf};

use slate_core::agents::{
    AgentKind, AgentsSettings, CommandLine, SessionUse, Terminal, interactive_command,
    terminal_commands, wezterm_list, wezterm_spawn, wezterm_start,
};
use slate_core::platform::Os;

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

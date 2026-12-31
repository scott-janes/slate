//! The terminals a terminal run opens in, and the command that opens each
//! on each system: AppleScript and `open` on macOS, the desktop's own
//! terminal on Linux, Windows Terminal or a PowerShell window on Windows,
//! WezTerm everywhere. Only builds the commands; the app runs them.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{AgentError, CommandLine, shell_quote};
use crate::platform::Os;

/// The terminal a terminal run opens in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Terminal {
    #[serde(rename = "wezterm")]
    WezTerm,
    /// The system's own: Terminal on macOS, the desktop's on Linux, Windows
    /// Terminal (else a PowerShell window) on Windows.
    #[default]
    Terminal,
    Ghostty,
    #[serde(rename = "iterm")]
    ITerm,
}

impl Terminal {
    /// Those `os` has, as Settings → Agents lists them.
    pub fn on(os: Os) -> &'static [Self] {
        match os {
            Os::Mac => &[Self::WezTerm, Self::Terminal, Self::Ghostty, Self::ITerm],
            Os::Linux => &[Self::WezTerm, Self::Terminal, Self::Ghostty],
            Os::Windows => &[Self::WezTerm, Self::Terminal],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::WezTerm => "WezTerm",
            Self::Terminal => "Terminal",
            Self::Ghostty => "Ghostty",
            Self::ITerm => "iTerm",
        }
    }
}

/// `wezterm cli list --format json`: read-only, and it fails when no
/// WezTerm GUI is running, so it says whether to spawn or start.
pub fn wezterm_list(wezterm: &Path) -> CommandLine {
    CommandLine {
        program: wezterm.display().to_string(),
        args: ["cli", "list", "--format", "json"]
            .map(str::to_string)
            .to_vec(),
        cwd: PathBuf::from("/"),
        env: Vec::new(),
        stdin: None,
    }
}

/// `command`'s words as a terminal on `os` runs them. A terminal starts
/// them in its own environment, not slate's, so the session id and `PATH`
/// go on the command line: through `env K=V …`, or PowerShell on Windows.
fn words_in_terminal(os: Os, command: &CommandLine) -> Vec<String> {
    if os == Os::Windows {
        return powershell(command, None);
    }
    let mut words = Vec::new();
    if !command.env.is_empty() {
        words.push("env".to_string());
        words.extend(command.env.iter().map(|(k, v)| format!("{k}={v}")));
    }
    words.push(command.program.clone());
    words.extend(command.args.iter().cloned());
    words
}

/// PowerShell (the 5.1 every Windows has) running `command` and staying
/// open after it, as the other terminals do. The script goes in encoded, so
/// no other program's quoting rules touch it.
fn powershell(command: &CommandLine, title: Option<&str>) -> Vec<String> {
    use base64::Engine;
    let quote = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let mut script = String::new();
    for (k, v) in &command.env {
        script.push_str(&format!("$env:{k} = {}; ", quote(v)));
    }
    if let Some(title) = title {
        script.push_str(&format!("$Host.UI.RawUI.WindowTitle = {}; ", quote(title)));
    }
    script.push_str(&format!(
        "Set-Location -LiteralPath {}; & {}",
        quote(&command.cwd.display().to_string()),
        quote(&command.program)
    ));
    for arg in &command.args {
        // 5.1 hands a program's quotes on unescaped, and an npm `.cmd`
        // ends its command at a line break.
        let arg = arg.replace("\r\n", " ").replace(['\r', '\n'], " ");
        script.push_str(&format!(" {}", quote(&arg.replace('"', "\\\""))));
    }
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    vec![
        "powershell.exe".to_string(),
        "-NoLogo".to_string(),
        "-NoExit".to_string(),
        "-EncodedCommand".to_string(),
        base64::engine::general_purpose::STANDARD.encode(utf16),
    ]
}

fn wezterm_with(os: Os, wezterm: &Path, first: &[&str], command: &CommandLine) -> CommandLine {
    let mut args: Vec<String> = first.iter().map(|a| a.to_string()).collect();
    args.extend([
        "--cwd".to_string(),
        command.cwd.display().to_string(),
        "--".to_string(),
    ]);
    args.extend(words_in_terminal(os, command));
    opener(&wezterm.display().to_string(), args, command)
}

/// `wezterm cli spawn --cwd <dir> -- <command>`: a new tab in the running
/// WezTerm.
pub fn wezterm_spawn(os: Os, wezterm: &Path, command: &CommandLine) -> CommandLine {
    wezterm_with(os, wezterm, &["cli", "spawn"], command)
}

/// `wezterm start --cwd <dir> -- <command>`: WezTerm isn't running, so this
/// starts it (the process is its GUI: don't wait for it).
pub fn wezterm_start(os: Os, wezterm: &Path, command: &CommandLine) -> CommandLine {
    wezterm_with(os, wezterm, &["start"], command)
}

/// `program args…` opening a terminal for `command`, with its folder and
/// environment.
fn opener(program: &str, args: Vec<String>, command: &CommandLine) -> CommandLine {
    CommandLine {
        program: program.to_string(),
        args,
        cwd: command.cwd.clone(),
        env: command.env.clone(),
        stdin: None,
    }
}

/// Linux's terminals with what comes before the program to run in each: the
/// desktop's own choice first (`xdg-terminal-exec`, Debian's
/// `x-terminal-emulator`), then the common ones.
const LINUX_TERMINALS: [(&str, &[&str]); 11] = [
    ("xdg-terminal-exec", &[]),
    ("x-terminal-emulator", &["-e"]),
    ("gnome-terminal", &["--"]),
    ("ptyxis", &["--"]),
    ("konsole", &["-e"]),
    ("xfce4-terminal", &["-x"]),
    ("kitty", &[]),
    ("alacritty", &["-e"]),
    ("foot", &[]),
    ("ghostty", &["-e"]),
    ("xterm", &["-e"]),
];

/// The commands that open a new `terminal` window on `os`, in
/// `command.cwd`, running `command`: the first whose program is there is
/// the one to run. Its window is titled `title` (a ticket's id); WezTerm's
/// tab is titled after it opens, the app's job, and so is the choice
/// between [`wezterm_spawn`] and [`wezterm_start`].
///
/// Err ([`AgentError::TerminalUnsupported`]) when `os` has no such terminal.
pub fn terminal_commands(
    os: Os,
    terminal: Terminal,
    command: &CommandLine,
    title: Option<&str>,
) -> Result<Vec<CommandLine>, AgentError> {
    if !Terminal::on(os).contains(&terminal) {
        return Err(AgentError::TerminalUnsupported {
            terminal: terminal.label(),
        });
    }
    if terminal == Terminal::WezTerm {
        return Ok(vec![wezterm_spawn(os, Path::new("wezterm"), command)]);
    }
    let cwd = command.cwd.display().to_string();
    if os == Os::Windows {
        let shell = powershell(command, title);
        // `;` starts another tab in Windows Terminal's command line.
        let mut wt = vec!["new-tab".to_string()];
        if let Some(title) = title {
            wt.extend(["--title".to_string(), title.replace(';', "\\;")]);
        }
        wt.extend(["--startingDirectory".to_string(), cwd.replace(';', "\\;")]);
        wt.extend(shell.iter().cloned());
        return Ok(vec![
            opener("wt.exe", wt, command),
            opener(&shell[0], shell[1..].to_vec(), command),
        ]);
    }
    if terminal == Terminal::Ghostty {
        let mut args = vec![format!("--working-directory={cwd}")];
        args.extend(title.map(|t| format!("--title={t}")));
        args.push("-e".to_string());
        args.extend(words_in_terminal(os, command));
        return Ok(vec![if os == Os::Mac {
            args.splice(0..0, ["-na", "Ghostty", "--args"].map(str::to_string));
            opener("open", args, command)
        } else {
            opener("ghostty", args, command)
        }]);
    }
    let titled = title
        .map(|t| format!("printf '\\033]0;%s\\007' {}; ", shell_quote(t)))
        .unwrap_or_default();
    let line = format!(
        "{titled}cd {} && {}",
        shell_quote(&cwd),
        words_in_terminal(os, command)
            .iter()
            .map(|w| shell_quote(w))
            .collect::<Vec<_>>()
            .join(" ")
    );
    if os == Os::Linux {
        // The shell after it keeps the window, as macOS's Terminal does.
        let shell = ["sh", "-c", &format!("{line}; exec \"${{SHELL:-sh}}\"")].map(str::to_string);
        return Ok(LINUX_TERMINALS
            .iter()
            .map(|(program, before)| {
                let args = before.iter().map(|a| a.to_string());
                opener(program, args.chain(shell.clone()).collect(), command)
            })
            .collect());
    }
    let line = line.replace('\\', "\\\\").replace('"', "\\\"");
    let script = match terminal {
        Terminal::ITerm => vec![
            "tell application \"iTerm\"".to_string(),
            "activate".to_string(),
            "set w to (create window with default profile)".to_string(),
            format!("tell current session of w to write text \"{line}\""),
            "end tell".to_string(),
        ],
        _ => vec![
            "tell application \"Terminal\"".to_string(),
            "activate".to_string(),
            format!("do script \"{line}\""),
            "end tell".to_string(),
        ],
    };
    let args = script
        .into_iter()
        .flat_map(|line| ["-e".to_string(), line])
        .collect();
    Ok(vec![opener("osascript", args, command)])
}

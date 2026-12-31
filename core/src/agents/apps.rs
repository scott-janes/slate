//! An agent's own desktop app, for a run or a session that opens there
//! instead of a terminal (`[agents] claude_opens`, `opencode_opens`).
//!
//! A run opens a new session with the prompt typed in, not sent: that is as
//! far as the apps' links go (Claude's `claude://code/new`, OpenCode's
//! `opencode://new-session`). The app makes the session, so slate doesn't
//! know its id. A session slate knows opens by its id: Claude's through
//! `claude --desktop --resume`, OpenCode's by a link. T3 Code always opens
//! in T3 Code (`runs/t3.rs` in the app).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{AgentKind, CommandLine};
use crate::links::encode;
use crate::platform::Os;

/// Where an agent's interactive runs and sessions open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpensIn {
    #[default]
    Terminal,
    /// The agent's own desktop app.
    App,
}

/// The link that opens a new session of `agent` in its app, in `cwd` with
/// `prompt` typed in; `None` for T3 Code.
pub fn app_new_session(agent: AgentKind, prompt: &str, cwd: &Path) -> Option<String> {
    let (prompt, cwd) = (encode(prompt), encode(&cwd.display().to_string()));
    match agent {
        AgentKind::Claude => Some(format!("claude://code/new?q={prompt}&folder={cwd}")),
        AgentKind::OpenCode => Some(format!(
            "opencode://new-session?directory={cwd}&prompt={prompt}"
        )),
        AgentKind::T3 => None,
    }
}

/// How a session slate knows opens in its agent's app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppSession {
    Run(CommandLine),
    Link(String),
}

/// Session `id` of `agent` in its app; `cli` is the agent's CLI. `None`
/// for T3 Code.
pub fn app_session(agent: AgentKind, id: &str, cli: &str, cwd: &Path) -> Option<AppSession> {
    match agent {
        AgentKind::Claude => Some(AppSession::Run(line(
            cli,
            &["--desktop", "--resume", id],
            cwd,
        ))),
        AgentKind::OpenCode => Some(AppSession::Link(format!(
            "opencode://session/{}",
            encode(id)
        ))),
        AgentKind::T3 => None,
    }
}

/// What opens `link`, an app's, on `os`.
pub fn open_link(os: Os, link: &str) -> CommandLine {
    let here = PathBuf::from("/");
    match os {
        Os::Mac => line("open", &[link], &here),
        Os::Linux => line("xdg-open", &[link], &here),
        // `start` is cmd's, which would read the link's `&`.
        Os::Windows => line(
            "rundll32.exe",
            &["url.dll,FileProtocolHandler", link],
            &std::env::temp_dir(),
        ),
    }
}

/// On Linux, what prints the app that opens `link`'s scheme, or nothing
/// when none does (`xdg-open` wouldn't say so).
pub fn link_handler(link: &str) -> CommandLine {
    let scheme = link.split(':').next().unwrap_or_default();
    line(
        "xdg-mime",
        &["query", "default", &format!("x-scheme-handler/{scheme}")],
        Path::new("/"),
    )
}

fn line(program: &str, args: &[&str], cwd: &Path) -> CommandLine {
    CommandLine {
        program: program.to_string(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: cwd.to_path_buf(),
        env: Vec::new(),
        stdin: None,
    }
}

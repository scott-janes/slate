//! Running agent CLIs (Claude Code, OpenCode, T3 Code) from slate: the
//! `[agents]` settings, the command lines slate runs (headless, streamed
//! into the Agent panel, or interactive in a terminal), the one agent session per
//! plan (kept in the run store: `crate::agent_session`), the folder a run
//! starts in (the project's repo from `_config.md`), and finding the CLIs.
//!
//! Nothing here starts a process: the app's process runner does, from the
//! [`CommandLine`]s built here.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::claude::{ForClaude, SwCommand};
use crate::spaces::Space;

mod agent_settings;
pub use agent_settings::{AgentCommands, AgentsSettings, RunModeDefault, StepChoice, T3Output};

/// The frontmatter key an older `plan.md` held its agent session in
/// (moved to the run store by `crate::agent_session`).
pub const SESSION_KEY: &str = "agent_session";

/// What a headless Claude run may use without asking: slate's MCP tools
/// and reading and searching files. Anything else needs the terminal.
pub const CLAUDE_ALLOWED_TOOLS: &str = "mcp__slate,Read,Grep,Glob";

/// The placeholder for the prompt in a command template.
pub const PROMPT: &str = "<prompt>";

/// An agent CLI slate can run.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum AgentKind {
    #[default]
    Claude,
    #[serde(rename = "opencode")]
    OpenCode,
    #[serde(rename = "t3")]
    T3,
}

impl AgentKind {
    pub const ALL: [Self; 3] = [Self::Claude, Self::OpenCode, Self::T3];

    /// The name in settings, frontmatter and over IPC.
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenCode => "opencode",
            Self::T3 => "t3",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::OpenCode => "OpenCode",
            Self::T3 => "T3 Code",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }

    /// The short name in a button: "Grill with Claude".
    pub fn short(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::OpenCode => "OpenCode",
            Self::T3 => "T3",
        }
    }
}

/// The terminal a terminal run opens in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Terminal {
    #[serde(rename = "wezterm")]
    WezTerm,
    #[default]
    Terminal,
    Ghostty,
    #[serde(rename = "iterm")]
    ITerm,
}

impl Terminal {
    /// As Settings → Agents lists them.
    pub const ALL: [Self; 4] = [Self::WezTerm, Self::Terminal, Self::Ghostty, Self::ITerm];

    pub fn label(self) -> &'static str {
        match self {
            Self::WezTerm => "WezTerm",
            Self::Terminal => "Terminal",
            Self::Ghostty => "Ghostty",
            Self::ITerm => "iTerm",
        }
    }
}

/// How a run happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunMode {
    /// No window: output streams into the Agent panel; only the allowed
    /// tools run.
    Headless,
    /// A new terminal window running the interactive command.
    Terminal,
}

impl SwCommand {
    /// Building code needs a person at the keyboard (and tools beyond the
    /// headless allow-list): build and pickup open a terminal; grill, spec,
    /// tickets and triage run headless with Claude. OpenCode always opens
    /// a terminal: `opencode run` has no way to limit its tools to slate's
    /// (no permission flags), so a headless run would allow everything.
    /// T3 Code always runs headless: its CLI has no interactive REPL, and
    /// approvals happen in the T3 Code app.
    pub fn default_mode(self, agent: AgentKind) -> RunMode {
        match (self, agent) {
            (_, AgentKind::T3) => RunMode::Headless,
            (_, AgentKind::OpenCode) | (Self::Build | Self::Pickup, _) => RunMode::Terminal,
            _ => RunMode::Headless,
        }
    }
}

/// A Page's next step as the run buttons show it: from the same mapping as
/// Copy for Claude, so button, palette and keys agree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NextStep {
    /// The sw command (`grill`, `spec`, …).
    pub command: String,
    /// The step in words: "Write spec" (the Board card's run icon).
    pub step: String,
    /// The button: "Build TICK-021" for a ticket, else "<step> with <agent>".
    pub label: String,
    /// What Copy for Claude copies.
    pub copy: String,
    /// The agent that runs it.
    pub agent: AgentKind,
    /// How the step runs by default.
    pub mode: RunMode,
    /// The in-progress guard on the Page (`crate::in_progress`), set by the
    /// app from agent activity: the button is held, or (in progress, no
    /// activity) offers Build anyway.
    pub guard: Option<crate::in_progress::Guard>,
}

impl Space {
    /// The Page at `address`'s next step with `agent` (see [`NextStep`]);
    /// an error when Copy for Claude has nothing for it.
    pub fn next_step(
        &self,
        address: &str,
        agent: AgentKind,
    ) -> Result<NextStep, crate::claude::ForClaudeError> {
        self.next_step_gated(address, agent, &std::collections::BTreeSet::new())
    }

    /// [`Space::next_step`], refusing a Page the review gate holds (one in
    /// `gated`) with `ReviewFirst`, as the Board does.
    pub fn next_step_gated(
        &self,
        address: &str,
        agent: AgentKind,
        gated: &std::collections::BTreeSet<String>,
    ) -> Result<NextStep, crate::claude::ForClaudeError> {
        let next = self.for_claude_gated(address, gated)?;
        let step = next.command.label();
        let ticket = (next.command == SwCommand::Build)
            .then(|| {
                let page = self.read(address).ok()?;
                let card =
                    crate::page_cards::PageCard::read(self.name(), page.path(), page.text())?;
                card.ticket_id
            })
            .flatten();
        Ok(NextStep {
            command: next.command.name().to_string(),
            step: step.to_string(),
            label: match ticket {
                Some(id) => format!("{step} {id}"),
                None => format!("{step} with {}", agent.short()),
            },
            copy: next.to_string(),
            agent,
            mode: next.command.default_mode(agent),
            guard: None,
        })
    }
}

/// A plan's agent session: `claude:<id>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentSession {
    pub agent: AgentKind,
    pub id: String,
}

impl AgentSession {
    pub fn parse(value: &str) -> Option<Self> {
        let (agent, id) = value.trim().split_once(':')?;
        let id = id.trim();
        if id.is_empty() {
            return None;
        }
        Some(Self {
            agent: AgentKind::parse(agent.trim())?,
            id: id.to_string(),
        })
    }
}

impl fmt::Display for AgentSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.agent.name(), self.id)
    }
}

/// Whether a run starts the plan's session or continues it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionUse {
    New(String),
    Resume(String),
}

impl SessionUse {
    pub fn id(&self) -> &str {
        match self {
            Self::New(id) | Self::Resume(id) => id,
        }
    }
}

/// A process to start: the program, its arguments, where, with what extra
/// environment, and for a streamed run the first message for its stdin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandLine {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    /// A stream-json process's first stdin line (the prompt).
    pub stdin: Option<String>,
}

impl fmt::Display for CommandLine {
    /// As a shell would take it, for Settings and the run history.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words: Vec<String> = std::iter::once(&self.program)
            .chain(&self.args)
            .map(|w| shell_quote(w))
            .collect();
        write!(f, "{}", words.join(" "))
    }
}

/// `word` quoted for a POSIX shell when it needs it.
pub fn shell_quote(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:=,@%+".contains(c));
    if plain {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AgentError {
    #[error("the {agent} command template is empty: set it in Settings → Agents")]
    EmptyTemplate { agent: &'static str },
    #[error(
        "{agent} can't find the sw skills: slate's copy of them is missing (restart slate to make it) and no sw skills folder is set in Settings → Agents"
    )]
    NoSkills { agent: &'static str },
    #[error(
        "T3 Code runs the model {model} only with its provider: set T3 Code's provider in Settings → Agents"
    )]
    T3NoProvider { model: String },
    #[error(
        "slate can't open a {terminal} window on this platform yet: run the agent headless instead"
    )]
    TerminalUnsupported { terminal: &'static str },
}

/// A T3 Code run's model needs T3's provider (t3 takes `--provider` and
/// `--model` only as a pair): without one the model would be dropped.
pub fn t3_model_check(settings: &AgentsSettings, model: Option<&str>) -> Result<(), AgentError> {
    match model.map(str::trim).filter(|m| !m.is_empty()) {
        Some(model) if settings.t3_provider.trim().is_empty() => Err(AgentError::T3NoProvider {
            model: model.to_string(),
        }),
        _ => Ok(()),
    }
}

/// The template's words, the prompt word kept as [`PROMPT`].
fn words(template: &str, agent: AgentKind) -> Result<Vec<String>, AgentError> {
    let words: Vec<String> = template.split_whitespace().map(str::to_string).collect();
    if words.is_empty() {
        return Err(AgentError::EmptyTemplate {
            agent: agent.label(),
        });
    }
    Ok(words)
}

/// The skills folder OpenCode follows: the sw skills folder setting when
/// it is filled in (a working copy), else `bundled`, the skills slate ships
/// (its copy's `skills/`, `crate::sw_plugin`); None when neither is there.
pub fn skills_folder(
    settings: &AgentsSettings,
    home: &Path,
    bundled: Option<&Path>,
) -> Option<PathBuf> {
    let skills = settings.sw_skills.trim();
    if skills.is_empty() {
        bundled.map(Path::to_path_buf)
    } else {
        Some(crate::spaces::expand(skills, home))
    }
}

/// The prompt that carries a Page to its next sw step with `agent`:
/// Claude Code runs the plugin's `/sw:<command> "<file>"`; OpenCode and
/// T3 Code don't run Claude Code plugins (t3 passes `/sw:` through to its
/// provider as plain text), so they are told to follow the skill's
/// `SKILL.md` from [`skills_folder`].
pub fn prompt_for(
    agent: AgentKind,
    next: &ForClaude,
    settings: &AgentsSettings,
    home: &Path,
    bundled_skills: Option<&Path>,
) -> Result<String, AgentError> {
    match agent {
        AgentKind::Claude => Ok(next.to_string()),
        AgentKind::OpenCode | AgentKind::T3 => {
            let skill = skills_folder(settings, home, bundled_skills)
                .ok_or(AgentError::NoSkills {
                    agent: agent.label(),
                })?
                .join(next.command.name())
                .join("SKILL.md");
            Ok(format!(
                "Read the skill at {} and follow it, with the argument \"{}\".",
                skill.display(),
                next.file.display()
            ))
        }
    }
}

/// What a run in the Agent panel adds after its prompt. Nobody can reply
/// in chat there and only [`CLAUDE_ALLOWED_TOOLS`] run, so the sw skills
/// (their notebook skill's "slate panel runs" rule, keyed on the leading
/// `[slate panel run]`) ask through a question round and
/// `wait_for_answers`, and use no shell. Terminal runs and Copy for Claude
/// never carry it.
pub const PANEL_NOTE: &str = "[slate panel run] You are running in slate's Agent panel, where nobody can reply in chat: ask the user only through a question round (a grill round Page) and wait_for_answers, never in chat, and use no shell (only slate's MCP tools, Read, Grep and Glob run here).";

/// `prompt` marked as a panel run (see [`PANEL_NOTE`]).
pub fn panel_prompt(prompt: &str) -> String {
    format!("{prompt}\n\n{PANEL_NOTE}")
}

/// A stream-json user message, one line, for a Claude process's stdin.
pub fn stream_user_message(text: &str) -> String {
    serde_json::json!({
        "type": "user",
        "message": { "role": "user", "content": text }
    })
    .to_string()
}

/// The headless command for one run of `agent` with `prompt` and `model`
/// (None: no flag, the agent's or project's default model runs):
///
/// - Claude: the template without the prompt word, plus `--input-format
///   stream-json --output-format stream-json --verbose` (one long-lived
///   process; the prompt goes to stdin, as later messages do),
///   `--session-id <id>` on the plan's first run or `--resume <id>`, and
///   `--allowedTools` [`CLAUDE_ALLOWED_TOOLS`] with `--permission-prompts
///   none` (anything else is refused, never asked); permissions are never
///   skipped. `--model <model>` is appended when there is one.
/// - OpenCode: the template with `--session <id> --format json` and, with
///   a model, `--model <model>`, before the prompt (OpenCode creates a
///   session it doesn't know). Each message is a run of its own;
///   permissions are OpenCode's own (`--auto` is never passed).
/// - T3 Code: no long-lived process and no stdin. The first run is the
///   template (`t3 thread start . <prompt> --json`), whose reply mints
///   the thread id on the server; a resumed run is the template's
///   program with `thread send <id> <prompt> --json` (a send carries no
///   model: the app sets the run's on the thread first, `t3 thread
///   configure`). A new thread gets `--provider <provider> --model <model>`:
///   t3 takes only the pair, so a model without T3's provider is refused
///   ([`t3_model_check`]); with no model the project's default runs.
pub fn headless_command(
    settings: &AgentsSettings,
    agent: AgentKind,
    prompt: &str,
    session: &SessionUse,
    cwd: &Path,
    model: Option<&str>,
) -> Result<CommandLine, AgentError> {
    let model = model.map(str::trim).filter(|m| !m.is_empty());
    let mut words = words(&settings.commands(agent).headless, agent)?;
    if agent == AgentKind::T3 {
        t3_model_check(settings, model)?;
    }
    // T3 resumes a thread by the id the server minted: only the send.
    if let (AgentKind::T3, SessionUse::Resume(id)) = (agent, session) {
        let mut line = vec![words.remove(0), "thread".into(), "send".into()];
        line.extend([id.clone(), prompt.to_string(), "--json".into()]);
        return Ok(command(line, cwd, None));
    }
    let stdin = match agent {
        AgentKind::Claude => {
            words.retain(|w| w != PROMPT);
            words.extend(
                [
                    "--input-format",
                    "stream-json",
                    "--output-format",
                    "stream-json",
                    "--verbose",
                ]
                .map(str::to_string),
            );
            words.extend(claude_session(session));
            words.extend(
                [
                    "--allowedTools",
                    CLAUDE_ALLOWED_TOOLS,
                    "--permission-prompts",
                    "none",
                ]
                .map(str::to_string),
            );
            if let Some(model) = model {
                words.extend(["--model".to_string(), model.to_string()]);
            }
            Some(stream_user_message(prompt))
        }
        AgentKind::OpenCode => {
            let at = words
                .iter()
                .position(|w| w == PROMPT)
                .unwrap_or(words.len());
            let mut inserted = [
                "--session".to_string(),
                session.id().to_string(),
                "--format".to_string(),
                "json".to_string(),
            ]
            .to_vec();
            if let Some(model) = model {
                inserted.extend(["--model".to_string(), model.to_string()]);
            }
            inserted.push(prompt.to_string());
            words.retain(|w| w != PROMPT);
            let at = at.min(words.len());
            words.splice(at..at, inserted);
            None
        }
        AgentKind::T3 => {
            let at = words
                .iter()
                .position(|w| w == PROMPT)
                .unwrap_or(words.len());
            let provider = settings.t3_provider.trim();
            let mut inserted = Vec::new();
            if let Some(model) = model.filter(|_| !provider.is_empty()) {
                inserted.extend([
                    "--provider".to_string(),
                    provider.to_string(),
                    "--model".to_string(),
                    model.to_string(),
                ]);
            }
            inserted.push(prompt.to_string());
            words.retain(|w| w != PROMPT);
            let at = at.min(words.len());
            words.splice(at..at, inserted);
            None
        }
    };
    Ok(command(words, cwd, stdin))
}

/// The interactive command for a terminal: the template with the session
/// flags (Claude `--session-id`/`--resume`, OpenCode `--session`; T3 Code
/// has none — it has no interactive REPL, so `default_mode` keeps its
/// runs headless) and `model` (Claude and OpenCode's `--model`; T3 Code's
/// is the thread's), and the prompt, or without the prompt (and an option
/// just before it) when there is none: Open in terminal takes over the
/// session as it is.
pub fn interactive_command(
    settings: &AgentsSettings,
    agent: AgentKind,
    prompt: Option<&str>,
    session: &SessionUse,
    cwd: &Path,
    model: Option<&str>,
) -> Result<CommandLine, AgentError> {
    let mut words = words(&settings.commands(agent).interactive, agent)?;
    let mut flags = match agent {
        AgentKind::Claude => claude_session(session),
        AgentKind::OpenCode => vec!["--session".to_string(), session.id().to_string()],
        AgentKind::T3 => Vec::new(),
    };
    // T3 Code's model is the thread's (`t3 thread configure`), not a flag
    // on its CLI, so only Claude and OpenCode take `--model` here.
    let model = model.map(str::trim).filter(|m| !m.is_empty());
    if let Some(model) = model
        && matches!(agent, AgentKind::Claude | AgentKind::OpenCode)
    {
        flags.extend(["--model".to_string(), model.to_string()]);
    }
    match words.iter().position(|w| w == PROMPT) {
        Some(at) => match prompt {
            Some(prompt) => {
                words[at] = prompt.to_string();
                let before = if at > 0 && words[at - 1].starts_with('-') {
                    at - 1
                } else {
                    at
                };
                words.splice(before..before, flags);
            }
            None => {
                let from = if at > 0 && words[at - 1].starts_with('-') {
                    at - 1
                } else {
                    at
                };
                words.splice(from..=at, flags);
            }
        },
        None => {
            words.extend(flags);
            words.extend(prompt.map(str::to_string));
        }
    }
    Ok(command(words, cwd, None))
}

fn claude_session(session: &SessionUse) -> Vec<String> {
    match session {
        SessionUse::New(id) => vec!["--session-id".to_string(), id.clone()],
        SessionUse::Resume(id) => vec!["--resume".to_string(), id.clone()],
    }
}

fn command(mut words: Vec<String>, cwd: &Path, stdin: Option<String>) -> CommandLine {
    let program = words.remove(0);
    CommandLine {
        program,
        args: words,
        cwd: cwd.to_path_buf(),
        env: Vec::new(),
        stdin,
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

/// `command`'s words led by `env K=V …` when it has environment: a
/// terminal starts it in its own environment, not slate's, so the session
/// id and `PATH` must be on the command line.
fn words_with_env(command: &CommandLine) -> Vec<String> {
    let mut words = Vec::new();
    if !command.env.is_empty() {
        words.push("env".to_string());
        words.extend(command.env.iter().map(|(k, v)| format!("{k}={v}")));
    }
    words.push(command.program.clone());
    words.extend(command.args.iter().cloned());
    words
}

fn wezterm_with(wezterm: &Path, first: &[&str], command: &CommandLine) -> CommandLine {
    let mut args: Vec<String> = first.iter().map(|a| a.to_string()).collect();
    args.extend([
        "--cwd".to_string(),
        command.cwd.display().to_string(),
        "--".to_string(),
    ]);
    args.extend(words_with_env(command));
    CommandLine {
        program: wezterm.display().to_string(),
        args,
        cwd: command.cwd.clone(),
        env: command.env.clone(),
        stdin: None,
    }
}

/// `wezterm cli spawn --cwd <dir> -- <command>`: a new tab in the running
/// WezTerm.
pub fn wezterm_spawn(wezterm: &Path, command: &CommandLine) -> CommandLine {
    wezterm_with(wezterm, &["cli", "spawn"], command)
}

/// `wezterm start --cwd <dir> -- <command>`: WezTerm isn't running, so this
/// starts it (the process is its GUI: don't wait for it).
pub fn wezterm_start(wezterm: &Path, command: &CommandLine) -> CommandLine {
    wezterm_with(wezterm, &["start"], command)
}

/// The command that opens a new `terminal` window in `command.cwd`
/// running `command` (Ghostty through `open -na`, iTerm and Terminal
/// through AppleScript, WezTerm as a tab in the running one: see
/// [`wezterm_spawn`] and [`wezterm_start`] for the app's choice).
///
/// Err ([`AgentError::TerminalUnsupported`]) when this platform can't open
/// one at all yet (Windows: headless runs never come through here).
pub fn terminal_command(
    terminal: Terminal,
    command: &CommandLine,
) -> Result<CommandLine, AgentError> {
    terminal_command_titled(terminal, command, None)
}

/// [`terminal_command`] with the window titled `title` (a ticket's id):
/// Ghostty's `--title`; Terminal and iTerm by the title escape printed
/// first. (WezTerm's tab is titled after it opens: the app's job.)
pub fn terminal_command_titled(
    terminal: Terminal,
    command: &CommandLine,
    title: Option<&str>,
) -> Result<CommandLine, AgentError> {
    if let Some(problem) = launch_error(terminal) {
        return Err(problem);
    }
    let titled = title
        .map(|t| format!("printf '\\033]0;%s\\007' {}; ", shell_quote(t)))
        .unwrap_or_default();
    let line = format!(
        "{titled}cd {} && {}",
        shell_quote(&command.cwd.display().to_string()),
        words_with_env(command)
            .iter()
            .map(|w| shell_quote(w))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let applescript = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let (program, args) = match terminal {
        Terminal::WezTerm => return Ok(wezterm_spawn(Path::new("wezterm"), command)),
        Terminal::Ghostty => {
            let mut args: Vec<String> = [
                "-na",
                "Ghostty",
                "--args",
                &format!("--working-directory={}", command.cwd.display()),
            ]
            .map(str::to_string)
            .to_vec();
            if let Some(t) = title {
                args.push(format!("--title={t}"));
            }
            args.push("-e".to_string());
            args.extend(words_with_env(command));
            ("open".to_string(), args)
        }
        Terminal::ITerm => (
            "osascript".to_string(),
            vec![
                "-e".to_string(),
                "tell application \"iTerm\"".to_string(),
                "-e".to_string(),
                "activate".to_string(),
                "-e".to_string(),
                "set w to (create window with default profile)".to_string(),
                "-e".to_string(),
                format!(
                    "tell current session of w to write text \"{}\"",
                    applescript(&line)
                ),
                "-e".to_string(),
                "end tell".to_string(),
            ],
        ),
        Terminal::Terminal => (
            "osascript".to_string(),
            vec![
                "-e".to_string(),
                "tell application \"Terminal\"".to_string(),
                "-e".to_string(),
                "activate".to_string(),
                "-e".to_string(),
                format!("do script \"{}\"", applescript(&line)),
                "-e".to_string(),
                "end tell".to_string(),
            ],
        ),
    };
    Ok(CommandLine {
        program,
        args,
        cwd: command.cwd.clone(),
        env: command.env.clone(),
        stdin: None,
    })
}

/// Why a terminal run can't be started here, when it can't: Windows has
/// no `open` or AppleScript for Ghostty, Terminal and iTerm yet, so slate
/// refuses those runs with this instead of running a command that can't
/// work (WezTerm works everywhere; headless runs never come through here).
#[cfg(windows)]
fn launch_error(terminal: Terminal) -> Option<AgentError> {
    match terminal {
        Terminal::WezTerm => None,
        Terminal::Terminal | Terminal::Ghostty | Terminal::ITerm => {
            Some(AgentError::TerminalUnsupported {
                terminal: terminal.label(),
            })
        }
    }
}

/// See [`launch_error`]: on macOS and Linux every terminal is built as it
/// always was.
#[cfg(not(windows))]
fn launch_error(_terminal: Terminal) -> Option<AgentError> {
    None
}

/// Folders GUI apps on macOS don't have on their `PATH` but CLIs live in.
pub fn extra_bin_dirs(home: &Path) -> Vec<PathBuf> {
    vec![
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        home.join(".local/bin"),
        home.join(".claude/local"),
        home.join(".opencode/bin"),
    ]
}

/// The executable `program` in the `PATH`-style list `path`, then in
/// `extra`. A `program` with a `/` is taken as a path.
pub fn find_program(program: &str, path: &str, extra: &[PathBuf]) -> Option<PathBuf> {
    let executable = |file: &Path| file.is_file() && executable_bit(file);
    if program.contains('/') {
        let file = PathBuf::from(program);
        return executable(&file).then_some(file);
    }
    std::env::split_paths(path)
        .chain(extra.iter().cloned())
        .map(|dir| dir.join(program))
        .find(|file| executable(file))
}

/// Whether the file may be run: its executable bit on Unix. Windows has
/// no such bit, so any file there counts (finding `claude.exe` for a
/// `claude` is the port's own work).
#[cfg(unix)]
fn executable_bit(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(file).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

/// See [`executable_bit`]: Windows has no executable bit to read.
#[cfg(not(unix))]
fn executable_bit(_file: &Path) -> bool {
    true
}

/// `PATH` for a child process: `path` with `extra` after it (without
/// repeats), so a CLI found in one of them can find its own tools.
pub fn child_path(path: &str, extra: &[PathBuf]) -> String {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(path).collect();
    for dir in extra {
        if !dirs.contains(dir) {
            dirs.push(dir.clone());
        }
    }
    std::env::join_paths(dirs)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string())
}

/// A fresh random UUID (v4), for a new agent session.
pub fn new_session_id() -> String {
    use std::hash::{BuildHasher, RandomState};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut bytes = [0u8; 16];
    for (i, chunk) in bytes.chunks_mut(8).enumerate() {
        let n = RandomState::new().hash_one((COUNTER.fetch_add(1, Ordering::Relaxed), i));
        chunk.copy_from_slice(&n.to_le_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

impl Space {
    /// The `plan.md` of the deepest plan folder holding the Page at
    /// `path` (the Page itself when it is one), if any.
    pub fn plan_of(&self, path: &str) -> Option<String> {
        let mut folder = path.rsplit_once('/').map_or("", |(f, _)| f);
        loop {
            let plan = if folder.is_empty() {
                "plan.md".to_string()
            } else {
                format!("{folder}/plan.md")
            };
            if self.path().join(&plan).is_file() {
                return Some(plan);
            }
            if folder.is_empty() {
                return None;
            }
            folder = folder.rsplit_once('/').map_or("", |(f, _)| f);
        }
    }

    /// Where an agent run on the Page at `path` starts: the repo of the
    /// Page's project in the Space's `_config.md` project map (the row
    /// whose `Slug` is the project, its `Repo path` with `~/` as `home`)
    /// when that folder exists, else the Space's folder. The project is
    /// the Page's `projects/<slug>/` folder, else its frontmatter
    /// `project:`.
    pub fn agent_cwd(&self, path: &str, home: &Path) -> PathBuf {
        self.project_repo(path, home)
            .map(|(_, dir)| dir)
            .unwrap_or_else(|| self.path().to_path_buf())
    }
}

/// The `Repo path` of `slug`'s row in a `_config.md` project map: the
/// first markdown table with a column whose header contains "repo" and
/// one named "slug".
pub fn project_repo(map: &str, slug: &str) -> Option<String> {
    crate::repo_status::project_row(map, slug).map(|row| row.repo)
}

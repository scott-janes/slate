//! Running agent CLIs (Claude Code, OpenCode) from slate: the `[agents]`
//! settings, the command lines slate runs (headless, streamed into the
//! Agent panel, or interactive in a terminal), the one agent session per
//! plan (`agent_session:` in the plan's frontmatter), the folder a run
//! starts in (the project's repo from `_config.md`), and finding the CLIs.
//!
//! Nothing here starts a process: the app's process runner does, from the
//! [`CommandLine`]s built here.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::claude::{ForClaude, SwCommand};
use crate::format::Document;
use crate::pages::{Author, PageError, Written};
use crate::spaces::Space;

/// The frontmatter key on `plan.md` holding the plan's agent session.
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
}

impl AgentKind {
    pub const ALL: [Self; 2] = [Self::Claude, Self::OpenCode];

    /// The name in settings, frontmatter and over IPC.
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenCode => "opencode",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::OpenCode => "OpenCode",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }
}

/// The terminal a terminal run opens in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Terminal {
    #[default]
    Terminal,
    Ghostty,
    #[serde(rename = "iterm")]
    ITerm,
}

/// One agent's command templates: words split on spaces, with
/// [`PROMPT`] where the prompt goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentCommands {
    pub headless: String,
    pub interactive: String,
}

/// `[agents]` in config.toml.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentsSettings {
    /// The agent `SPC a a` (and ⌘↵) runs.
    pub default: AgentKind,
    /// A live session's process ends after this many idle minutes.
    pub idle_minutes: u32,
    /// Where terminal runs open.
    pub terminal: Terminal,
    /// The sw plugin's `skills/` folder, for agents that can't run `/sw:`
    /// commands (OpenCode): their prompt names the skill's `SKILL.md`.
    pub sw_skills: String,
    pub claude: AgentCommands,
    pub opencode: AgentCommands,
}

impl Default for AgentsSettings {
    fn default() -> Self {
        Self {
            default: AgentKind::Claude,
            idle_minutes: 30,
            terminal: Terminal::Terminal,
            sw_skills: String::new(),
            claude: AgentCommands {
                headless: "claude -p <prompt>".to_string(),
                interactive: "claude <prompt>".to_string(),
            },
            opencode: AgentCommands {
                headless: "opencode run <prompt>".to_string(),
                interactive: "opencode --prompt <prompt>".to_string(),
            },
        }
    }
}

impl AgentsSettings {
    pub fn commands(&self, agent: AgentKind) -> &AgentCommands {
        match agent {
            AgentKind::Claude => &self.claude,
            AgentKind::OpenCode => &self.opencode,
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
    /// tickets and triage run headless.
    pub fn default_mode(self) -> RunMode {
        match self {
            Self::Build | Self::Pickup => RunMode::Terminal,
            _ => RunMode::Headless,
        }
    }
}

/// A plan's agent session: `agent_session: claude:<id>`.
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
        "OpenCode can't run the sw plugin's /sw: commands: set the sw skills folder in Settings → Agents so its prompt can name the skill's SKILL.md"
    )]
    NoSkills,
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

/// The prompt that carries a Page to its next sw step with `agent`:
/// Claude Code runs the plugin's `/sw:<command> "<file>"`; OpenCode
/// doesn't load Claude Code plugins, so it is told to follow the skill's
/// `SKILL.md` from the sw skills folder.
pub fn prompt_for(
    agent: AgentKind,
    next: &ForClaude,
    settings: &AgentsSettings,
    home: &Path,
) -> Result<String, AgentError> {
    match agent {
        AgentKind::Claude => Ok(next.to_string()),
        AgentKind::OpenCode => {
            let skills = settings.sw_skills.trim();
            if skills.is_empty() {
                return Err(AgentError::NoSkills);
            }
            let skill = crate::spaces::expand(skills, home)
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

/// The prompt "Send answers" sends: the grill skill again on the plan.
pub fn send_answers_prompt(
    agent: AgentKind,
    plan_file: &Path,
    settings: &AgentsSettings,
    home: &Path,
) -> Result<String, AgentError> {
    prompt_for(
        agent,
        &ForClaude {
            command: SwCommand::Grill,
            file: plan_file.to_path_buf(),
        },
        settings,
        home,
    )
}

/// A stream-json user message, one line, for a Claude process's stdin.
pub fn stream_user_message(text: &str) -> String {
    serde_json::json!({
        "type": "user",
        "message": { "role": "user", "content": text }
    })
    .to_string()
}

/// The headless command for one run of `agent` with `prompt`:
///
/// - Claude: the template without the prompt word, plus `--input-format
///   stream-json --output-format stream-json --verbose` (one long-lived
///   process; the prompt goes to stdin, as later messages do),
///   `--session-id <id>` on the plan's first run or `--resume <id>`, and
///   `--allowedTools` [`CLAUDE_ALLOWED_TOOLS`] with `--permission-prompts
///   none` (anything else is refused, never asked); permissions are never
///   skipped.
/// - OpenCode: the template with `--session <id> --format json` before
///   the prompt (OpenCode creates a session it doesn't know). Each message
///   is a run of its own; permissions are OpenCode's own (`--auto` is never
///   passed).
pub fn headless_command(
    settings: &AgentsSettings,
    agent: AgentKind,
    prompt: &str,
    session: &SessionUse,
    cwd: &Path,
) -> Result<CommandLine, AgentError> {
    let mut words = words(&settings.commands(agent).headless, agent)?;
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
            Some(stream_user_message(prompt))
        }
        AgentKind::OpenCode => {
            let at = words
                .iter()
                .position(|w| w == PROMPT)
                .unwrap_or(words.len());
            let inserted = [
                "--session".to_string(),
                session.id().to_string(),
                "--format".to_string(),
                "json".to_string(),
                prompt.to_string(),
            ];
            words.retain(|w| w != PROMPT);
            let at = at.min(words.len());
            words.splice(at..at, inserted);
            None
        }
    };
    Ok(command(words, cwd, stdin))
}

/// The interactive command for a terminal: the template with the session
/// flags (Claude `--session-id`/`--resume`, OpenCode `--session`) and the
/// prompt, or without the prompt (and an option just before it) when there
/// is none: Open in terminal takes over the session as it is.
pub fn interactive_command(
    settings: &AgentsSettings,
    agent: AgentKind,
    prompt: Option<&str>,
    session: &SessionUse,
    cwd: &Path,
) -> Result<CommandLine, AgentError> {
    let mut words = words(&settings.commands(agent).interactive, agent)?;
    let session_words = match agent {
        AgentKind::Claude => claude_session(session),
        AgentKind::OpenCode => vec!["--session".to_string(), session.id().to_string()],
    };
    match words.iter().position(|w| w == PROMPT) {
        Some(at) => match prompt {
            Some(prompt) => {
                words[at] = prompt.to_string();
                let before = if at > 0 && words[at - 1].starts_with('-') {
                    at - 1
                } else {
                    at
                };
                words.splice(before..before, session_words);
            }
            None => {
                let from = if at > 0 && words[at - 1].starts_with('-') {
                    at - 1
                } else {
                    at
                };
                words.splice(from..=at, session_words);
            }
        },
        None => {
            words.extend(session_words);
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

/// The command that opens a new `terminal` window in `command.cwd`
/// running `command` (Ghostty through `open -na`, iTerm and Terminal
/// through AppleScript).
pub fn terminal_command(terminal: Terminal, command: &CommandLine) -> CommandLine {
    let line = format!(
        "cd {} && {}",
        shell_quote(&command.cwd.display().to_string()),
        command
    );
    let applescript = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let (program, args) = match terminal {
        Terminal::Ghostty => {
            let mut args: Vec<String> = [
                "-na",
                "Ghostty",
                "--args",
                &format!("--working-directory={}", command.cwd.display()),
                "-e",
                &command.program,
            ]
            .map(str::to_string)
            .to_vec();
            args.extend(command.args.iter().cloned());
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
    CommandLine {
        program,
        args,
        cwd: command.cwd.clone(),
        env: command.env.clone(),
        stdin: None,
    }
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
    let executable = |file: &Path| {
        use std::os::unix::fs::PermissionsExt;
        file.is_file() && std::fs::metadata(file).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        let file = PathBuf::from(program);
        return executable(&file).then_some(file);
    }
    std::env::split_paths(path)
        .chain(extra.iter().cloned())
        .map(|dir| dir.join(program))
        .find(|file| executable(file))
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

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error("`{page}` isn't in a plan (a folder holding a plan.md)")]
    NoPlan { page: String },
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

    /// The agent session of the plan holding the Page at `path`.
    pub fn agent_session(&self, path: &str) -> Option<AgentSession> {
        let plan = self.plan_of(path)?;
        let page = self.read(&plan).ok()?;
        page.document()
            .value(SESSION_KEY)
            .and_then(AgentSession::parse)
    }

    /// Sets (or with `None` removes) `agent_session:` on the plan holding
    /// the Page at `path`. Only that frontmatter line changes.
    pub fn set_agent_session(
        &self,
        path: &str,
        session: Option<&AgentSession>,
        by: Author,
    ) -> Result<Written, SessionError> {
        let plan = self.plan_of(path).ok_or_else(|| SessionError::NoPlan {
            page: path.to_string(),
        })?;
        let page = self.read(&plan)?;
        let mut doc = Document::parse(page.text());
        match session {
            Some(s) => doc.set(SESSION_KEY, &s.to_string()),
            None => doc.remove(SESSION_KEY),
        }
        Ok(self.write(&plan, doc.as_str(), by)?)
    }

    /// Where an agent run on the Page at `path` starts: the repo of the
    /// Page's project in the Space's `_config.md` project map (the row
    /// whose `Slug` is the project, its `Repo path` with `~/` as `home`)
    /// when that folder exists, else the Space's folder. The project is
    /// the Page's `projects/<slug>/` folder, else its frontmatter
    /// `project:`.
    pub fn agent_cwd(&self, path: &str, home: &Path) -> PathBuf {
        let project = ["projects/", "Projects/"]
            .iter()
            .find_map(|prefix| path.strip_prefix(prefix)?.split_once('/').map(|(p, _)| p))
            .map(str::to_string)
            .or_else(|| {
                let page = self.read(path).ok()?;
                page.document().value("project").map(str::to_string)
            });
        let repo = project.and_then(|slug| {
            let map = std::fs::read_to_string(self.path().join("_config.md")).ok()?;
            project_repo(&map, &slug)
        });
        repo.map(|r| crate::spaces::expand(&r, home))
            .filter(|dir| dir.is_dir())
            .unwrap_or_else(|| self.path().to_path_buf())
    }
}

/// The `Repo path` of `slug`'s row in a `_config.md` project map: the
/// first markdown table with a column whose header contains "repo" and
/// one named "slug".
pub fn project_repo(map: &str, slug: &str) -> Option<String> {
    let cells = |line: &str| -> Vec<String> {
        line.trim()
            .trim_matches('|')
            .split('|')
            .map(|c| c.trim().trim_matches('`').to_string())
            .collect()
    };
    let mut lines = map.lines().filter(|l| l.trim_start().starts_with('|'));
    let header = cells(lines.next()?);
    let repo = header
        .iter()
        .position(|h| h.to_lowercase().contains("repo"))?;
    let slug_col = header.iter().position(|h| h.eq_ignore_ascii_case("slug"))?;
    lines
        .map(cells)
        .filter(|row| !row.iter().all(|c| c.chars().all(|ch| "-: ".contains(ch))))
        .find(|row| row.get(slug_col).is_some_and(|s| s == slug))
        .and_then(|row| row.get(repo).cloned())
        .filter(|r| !r.is_empty())
}

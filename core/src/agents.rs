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

use crate::claude::{AskTour, ForClaude, SwCommand};
use crate::spaces::Space;

mod agent_settings;
mod apps;
mod terminals;
mod tour_writer;
pub use crate::platform::{child_path, extra_bin_dirs, find_program};
pub use agent_settings::{AgentCommands, AgentsSettings, RunModeDefault, StepChoice, T3Output};
pub use apps::{AppSession, OpensIn, app_new_session, app_session, link_handler, open_link};
pub use terminals::{Terminal, terminal_commands, wezterm_list, wezterm_spawn, wezterm_start};
pub use tour_writer::{TOUR_STEP, tour_answer, tour_command};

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

/// How a run happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunMode {
    /// No window: output streams into the Agent panel; only the allowed
    /// tools run.
    Headless,
    /// A new terminal window running the interactive command.
    Terminal,
    /// A new session in the agent's own app, the prompt typed in ([`OpensIn`]).
    App,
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
/// Copy for agent, so button, palette and keys agree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NextStep {
    /// The sw command (`grill`, `spec`, …).
    pub command: String,
    /// The step in words: "Write spec" (the Board card's run icon).
    pub step: String,
    /// The button: "Build TICK-021" for a ticket, else "<step> with <agent>".
    pub label: String,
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
    /// an error when Copy for agent has nothing for it.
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
    #[error("there is no {terminal} on this system: pick another terminal in Settings → Agents")]
    TerminalUnsupported { terminal: &'static str },
}

/// The provider and model a T3 Code run asks for: `model` names its own
/// provider (`codex: gpt-5.2`, as Settings' picker saves a step's), else
/// it runs on T3's provider setting (empty when that isn't set).
pub fn t3_pair<'a>(settings: &'a AgentsSettings, model: &'a str) -> (&'a str, &'a str) {
    match model.split_once(": ") {
        Some((provider, model)) => (provider.trim(), model.trim()),
        None => (settings.t3_provider.trim(), model.trim()),
    }
}

/// A T3 Code run's model needs a provider (t3 takes `--provider` and
/// `--model` only as a pair): without one the model would be dropped.
pub fn t3_model_check(settings: &AgentsSettings, model: Option<&str>) -> Result<(), AgentError> {
    match model.map(str::trim).filter(|m| !m.is_empty()) {
        Some(model) if t3_pair(settings, model).0.is_empty() => Err(AgentError::T3NoProvider {
            model: model.to_string(),
        }),
        _ => Ok(()),
    }
}

/// The template's words, the prompt word kept as [`PROMPT`].
fn words(template: &str, agent: AgentKind) -> Result<Vec<String>, AgentError> {
    let words = crate::platform::split_words(template);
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
    prompt_with(
        agent,
        next,
        &next.file.display().to_string(),
        settings,
        home,
        bundled_skills,
    )
}

/// [`prompt_for`] with the Page named as `page`, in any way the sw skills
/// take one: Copy for agent gives its `slate://` link.
pub fn prompt_with(
    agent: AgentKind,
    next: &ForClaude,
    page: &str,
    settings: &AgentsSettings,
    home: &Path,
    bundled_skills: Option<&Path>,
) -> Result<String, AgentError> {
    match agent {
        AgentKind::Claude => Ok(format!(
            "/sw:{} {}",
            next.command.name(),
            next.arguments(page)
        )),
        AgentKind::OpenCode | AgentKind::T3 => {
            let skill = skills_folder(settings, home, bundled_skills)
                .ok_or(AgentError::NoSkills {
                    agent: agent.label(),
                })?
                .join(next.command.name())
                .join("SKILL.md");
            Ok(format!(
                "Read the skill at {} and follow it, with the argument{} {}.",
                skill.display(),
                if next.review.is_some() || next.tour != AskTour::Nothing {
                    "s"
                } else {
                    ""
                },
                next.arguments(page)
            ))
        }
    }
}

/// What a headless run adds after its prompt (T3 Code's is [`T3_NOTE`]).
/// Nobody can reply in chat in the Agent panel and only
/// [`CLAUDE_ALLOWED_TOOLS`] run there, so the sw skills
/// (their notebook skill's "slate panel runs" rule, keyed on the leading
/// `[slate panel run]`) ask through a question round and
/// `wait_for_answers`, and use no shell. Terminal runs and Copy for agent
/// never carry it.
pub const PANEL_NOTE: &str = "[slate panel run] You are running in slate's Agent panel, where nobody can reply in chat: ask the user only through a question round (a grill round Page) and wait_for_answers, never in chat, and use no shell (only slate's MCP tools, Read, Grep and Glob run here).";

/// [`PANEL_NOTE`] for a T3 Code run, whose tools slate doesn't limit: a
/// build there needs the shell, so it says so (a resumed thread may hold an
/// older prompt that forbade it) and leaves out `[slate panel run]`, which
/// the skills' no-shell rule is keyed on.
pub const T3_NOTE: &str = "slate started this T3 Code thread. Put any question you would ask in chat in a question round (a grill round Page) and wait for it with wait_for_answers, so it shows in slate. Your tools work as usual, the shell too, under T3 Code's own permissions.";

/// `agent`'s headless `prompt` with its note: [`T3_NOTE`] for T3 Code,
/// else [`PANEL_NOTE`].
pub fn panel_prompt(agent: AgentKind, prompt: &str) -> String {
    let note = match agent {
        AgentKind::T3 => T3_NOTE,
        AgentKind::Claude | AgentKind::OpenCode => PANEL_NOTE,
    };
    format!("{prompt}\n\n{note}")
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
            let mut inserted = Vec::new();
            if let Some((provider, model)) = model.map(|m| t3_pair(settings, m)) {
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

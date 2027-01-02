//! Another model than the builder's, asked to write a code review's tour
//! (`[agents] steps`, [`TOUR_STEP`]): who that is, its command line
//! ([`tour_command`]) and what it answered ([`tour_answer`]). What it reads
//! was written by others, so it can only answer: Claude Code runs with no
//! tool, no MCP server, no hook, plugin or skill, and no session, whatever
//! the user's settings or command template say. An agent that can't be
//! started like that is refused.

use std::path::Path;

use serde::Deserialize;

use super::{AgentKind, AgentsSettings, CommandLine, StepChoice};

/// Its key in `[agents] steps`. Unlike a sw step's, no row means the agent
/// that built the change, not the default agent.
pub const TOUR_STEP: &str = "tour";

/// What makes an answer all that can come of it.
const ONLY_ANSWERS: [&str; 10] = [
    "--tools",
    "",
    "--strict-mcp-config",
    "--safe-mode",
    "--disable-slash-commands",
    "--no-session-persistence",
    "--permission-mode",
    "dontAsk",
    "--output-format",
    "json",
];
/// The most of what a program says of a failure that is shown, in characters.
const SAID: usize = 200;

impl AgentsSettings {
    /// Who writes tours; none: the agent that built the change.
    pub fn tour_writer(&self) -> Option<&StepChoice> {
        self.step_choice(TOUR_STEP)
    }
}

/// Asks Claude Code at `program` (the user's template isn't used: it may
/// allow tools) the `prompt`, which goes to its stdin, in the folder `cwd`.
/// Without a `model` its own default runs. Any other `agent` is refused.
pub fn tour_command(
    agent: AgentKind,
    program: &Path,
    model: Option<&str>,
    cwd: &Path,
    prompt: String,
) -> Result<CommandLine, String> {
    if agent != AgentKind::Claude {
        return Err(format!(
            "slate can't be sure that {} runs without tools, so it never writes a tour: pick Claude Code in Settings → Agents → Steps",
            agent.label()
        ));
    }
    let mut args = vec!["-p".to_string()];
    if let Some(model) = model {
        args.extend(["--model".to_string(), model.to_string()]);
    }
    args.extend(ONLY_ANSWERS.map(str::to_string));
    Ok(CommandLine {
        program: program.display().to_string(),
        args,
        cwd: cwd.to_path_buf(),
        env: Vec::new(),
        stdin: Some(prompt),
    })
}

/// Claude Code's `--output-format json`, as far as it matters here.
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    is_error: bool,
    #[serde(default)]
    subtype: String,
    #[serde(default)]
    result: String,
    api_error_status: Option<u16>,
}

/// What `model` answered, from what the program wrote (`out`, and the last
/// line of its `log`), or why there is no answer.
pub fn tour_answer(out: &str, log: &str, model: Option<&str>) -> Result<String, String> {
    let Ok(answer) = serde_json::from_str::<Answer>(out.trim()) else {
        return Err(match said(log) {
            said if said.is_empty() => "Claude Code ended without an answer".to_string(),
            said => format!("Claude Code ended without an answer: {said}"),
        });
    };
    if !answer.is_error && answer.subtype == "success" {
        return Ok(answer.result);
    }
    let said = match said(&answer.result) {
        said if said.is_empty() => answer.subtype,
        said => said,
    };
    Err(match answer.api_error_status {
        Some(404) => format!(
            "Claude Code can't use the model {}: pick another in Settings → Agents → Steps",
            model.unwrap_or("it runs by default")
        ),
        Some(429) => format!("Claude Code's limit is reached: {said}"),
        _ => format!("Claude Code stopped: {said}"),
    })
}

/// The first line of `text`, short enough for a toast.
fn said(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty());
    let line = line.unwrap_or_default().chars();
    line.filter(|c| !c.is_control()).take(SAID).collect()
}

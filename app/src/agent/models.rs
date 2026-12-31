//! Settings → Agents' model pickers: what `agent_model_options` answers —
//! the models to choose from for each agent. Claude Code has no list
//! command, so its aliases are slate's own list; OpenCode answers
//! `opencode models`; T3 Code's providers and their models are found by
//! `t3_models`. Nothing here starts a run: only `output` reads.

use std::path::{Path, PathBuf};

use serde::Serialize;
use slate_core::agents::{AgentKind, AgentsSettings, CommandLine, find_program};
use slate_core::platform::split_words;

use super::t3_models::{local_t3_providers, t3_options};
use super::*;

/// Claude Code's model aliases (`claude --model`): it has no list command.
pub const CLAUDE_MODELS: [&str; 9] = [
    "default",
    "best",
    "fable",
    "sonnet",
    "opus",
    "haiku",
    "sonnet[1m]",
    "opus[1m]",
    "opusplan",
];

/// Where [`ModelOptions::options`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelSource {
    /// Slate's own list (Claude's aliases).
    Static,
    /// The CLI answered (`opencode models`).
    Cli,
    /// Found for T3 Code: its providers and their models (`t3_models`).
    Probe,
    /// Nothing to list (the CLI isn't installed, it failed, …); the
    /// picker falls back to a text field.
    Unavailable,
}

/// One model a picker offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelOption {
    /// What is saved: a model id; T3 Code's is `provider: model`, and one
    /// ending in `: ` is a provider whose model the user types.
    pub value: String,
    /// What the picker shows.
    pub label: String,
}

impl ModelOption {
    /// A model shown by its id.
    fn plain(id: impl Into<String>) -> Self {
        let value = id.into();
        Self {
            label: value.clone(),
            value,
        }
    }
}

/// What `agent_model_options` answers: the models to pick from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelOptions {
    pub agent: AgentKind,
    pub options: Vec<ModelOption>,
    pub source: ModelSource,
    /// Why there are none, or what the list can't say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl ModelOptions {
    fn unavailable(agent: AgentKind, note: impl Into<String>) -> Self {
        Self {
            agent,
            options: Vec::new(),
            source: ModelSource::Unavailable,
            note: Some(note.into()),
        }
    }
}

/// The program the agent's headless template starts (`opencode`, `t3`),
/// when it is on the PATH or in the usual folders.
fn cli_program(
    settings: &AgentsSettings,
    agent: AgentKind,
    path: &str,
    extra: &[PathBuf],
) -> Option<PathBuf> {
    let words = split_words(&settings.commands(agent).headless);
    let program = words.first().map_or(agent.name(), String::as_str);
    find_program(program, path, extra)
}

/// `agent`'s model options for Settings → Agents (see the module doc).
pub fn model_options(
    agent: AgentKind,
    settings: &AgentsSettings,
    home: &Path,
    path: &str,
    extra: &[PathBuf],
    runner: &dyn ProcessRunner,
) -> ModelOptions {
    match agent {
        AgentKind::Claude => ModelOptions {
            agent,
            options: CLAUDE_MODELS
                .iter()
                .map(|m| ModelOption::plain(*m))
                .collect(),
            source: ModelSource::Static,
            note: Some("Claude Code has no list command; full model ids work too".to_string()),
        },
        AgentKind::OpenCode => {
            let Some(cli) = cli_program(settings, agent, path, extra) else {
                return ModelOptions::unavailable(
                    agent,
                    "OpenCode isn't installed (no `opencode` on the PATH): see Settings → Agents",
                );
            };
            match runner.output(&list_command(&cli, "models", home, path)) {
                Ok((0, out)) => {
                    let options = parse_models(&out);
                    if options.is_empty() {
                        ModelOptions::unavailable(
                            agent,
                            "`opencode models` listed no models: type a model id (provider/model)",
                        )
                    } else {
                        ModelOptions {
                            agent,
                            options: options.into_iter().map(ModelOption::plain).collect(),
                            source: ModelSource::Cli,
                            note: None,
                        }
                    }
                }
                Ok((code, out)) => ModelOptions::unavailable(
                    agent,
                    format!(
                        "`opencode models` failed ({code}): {} — type a model id (provider/model)",
                        out.trim().lines().next().unwrap_or("no output")
                    ),
                ),
                Err(e) => ModelOptions::unavailable(
                    agent,
                    format!("{e} — type a model id (provider/model)"),
                ),
            }
        }
        AgentKind::T3 => {
            if cli_program(settings, agent, path, extra).is_none() {
                return ModelOptions::unavailable(
                    agent,
                    "T3 Code isn't installed (no `t3` on the PATH): see Settings → Agents",
                );
            }
            match local_t3_providers(home, path, extra, runner) {
                Ok(providers) => t3_options(&providers),
                Err(why) => ModelOptions::unavailable(agent, why),
            }
        }
    }
}

/// `cli <arg>` in the home folder: a CLI listing its models.
pub(super) fn list_command(cli: &Path, arg: &str, home: &Path, path: &str) -> CommandLine {
    CommandLine {
        program: cli.display().to_string(),
        args: vec![arg.to_string()],
        cwd: home.to_path_buf(),
        env: vec![("PATH".to_string(), path.to_string())],
        stdin: None,
    }
}

/// `opencode models`' lines: the first word of each line that names a
/// `provider/model`, in order, without repeats.
pub(super) fn parse_models(out: &str) -> Vec<String> {
    let mut seen = Vec::new();
    for word in out.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let first = word.split_whitespace().next().unwrap_or(word);
        if first.contains('/') && !first.starts_with('#') && !seen.iter().any(|s| s == first) {
            seen.push(first.to_string());
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::fake::FakeRunner;

    fn values(options: &ModelOptions) -> Vec<&str> {
        options.options.iter().map(|o| o.value.as_str()).collect()
    }

    /// A PATH directory holding `names` as executable stubs.
    fn bin(root: &Path, names: &[&str]) -> (PathBuf, String) {
        let dir = root.join("bin");
        std::fs::create_dir_all(&dir).unwrap();
        for name in names {
            crate::agent::fake::cli_stub(&dir, name);
        }
        let path = dir.display().to_string();
        (dir, path)
    }

    fn answer(runner: &FakeRunner, key: &str, code: i32, out: &str) {
        runner
            .answers
            .lock()
            .unwrap()
            .insert(key.to_string(), (code, out.to_string()));
    }

    #[test]
    fn claude_offers_its_aliases_as_slate_static_list() {
        let fake = FakeRunner::default();
        let options = model_options(
            AgentKind::Claude,
            &AgentsSettings::default(),
            Path::new("/nowhere"),
            "/usr/bin",
            &[],
            &fake,
        );

        assert_eq!(options.source, ModelSource::Static);
        assert_eq!(
            values(&options),
            [
                "default",
                "best",
                "fable",
                "sonnet",
                "opus",
                "haiku",
                "sonnet[1m]",
                "opus[1m]",
                "opusplan"
            ]
        );
        assert!(
            options
                .note
                .as_deref()
                .is_some_and(|n| n.contains("no list command")),
            "{options:?}"
        );
        assert!(fake.outputs.lock().unwrap().is_empty(), "no CLI for static");
    }

    #[test]
    fn opencodes_models_come_from_its_models_command() {
        let root = tempfile::TempDir::new().unwrap();
        bin(root.path(), &["opencode"]);
        let fake = FakeRunner::default();
        answer(
            &fake,
            "models",
            0,
            "anthropic/claude-sonnet-4-5\nsome junk line\nopenai/gpt-5\nanthropic/claude-sonnet-4-5\n",
        );

        let options = model_options(
            AgentKind::OpenCode,
            &AgentsSettings::default(),
            root.path(),
            &root.path().join("bin").display().to_string(),
            &[],
            &fake,
        );

        assert_eq!(options.source, ModelSource::Cli);
        assert_eq!(
            values(&options),
            ["anthropic/claude-sonnet-4-5", "openai/gpt-5"],
            "only provider/model lines, in order, without repeats"
        );
        assert_eq!(options.note, None);
    }

    #[test]
    fn a_missing_or_failing_cli_says_why_and_the_picker_can_still_type() {
        let root = tempfile::TempDir::new().unwrap();
        let (_, empty) = bin(root.path(), &[]);
        let fake = FakeRunner::default();

        let missing = model_options(
            AgentKind::OpenCode,
            &AgentsSettings::default(),
            root.path(),
            &empty,
            &[],
            &fake,
        );
        assert_eq!(missing.source, ModelSource::Unavailable);
        assert!(
            missing
                .note
                .as_deref()
                .is_some_and(|n| n.contains("isn't installed")),
            "{missing:?}"
        );

        bin(root.path(), &["opencode"]);
        answer(&fake, "models", 1, "provider exploded\n");
        let failed = model_options(
            AgentKind::OpenCode,
            &AgentsSettings::default(),
            root.path(),
            &root.path().join("bin").display().to_string(),
            &[],
            &fake,
        );
        assert_eq!(failed.source, ModelSource::Unavailable);
        assert!(
            failed
                .note
                .as_deref()
                .is_some_and(|n| n.contains("provider exploded")),
            "{failed:?}"
        );
        assert!(failed.options.is_empty());
    }
}

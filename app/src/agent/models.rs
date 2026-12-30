//! Settings → Agents' model pickers: what `agent_model_options` answers —
//! the models to choose from for each agent. Claude Code has no list
//! command, so its aliases are slate's own list; OpenCode answers
//! `opencode models`; T3 Code keeps its model ids inside a registered
//! project (its CLI only reveals them when a run starts there), so slate
//! lists the providers it found and asks for the model id as free text.
//! Nothing here starts a run: only `output` reads.

use std::path::{Path, PathBuf};

use serde::Serialize;
use slate_core::agents::{AgentKind, AgentsSettings, CommandLine, find_program};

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
    /// Probed from T3 Code's own files (its providers).
    Probe,
    /// Nothing to list (the CLI isn't installed, it failed, …); the
    /// picker falls back to a text field.
    Unavailable,
}

/// What `agent_model_options` answers: the models to pick from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelOptions {
    pub agent: AgentKind,
    pub options: Vec<String>,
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
    let program = settings
        .commands(agent)
        .headless
        .split_whitespace()
        .next()
        .unwrap_or_else(|| agent.name());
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
            options: CLAUDE_MODELS.iter().map(|m| (*m).to_string()).collect(),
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
            let line = CommandLine {
                program: cli.display().to_string(),
                args: vec!["models".to_string()],
                cwd: home.to_path_buf(),
                env: vec![("PATH".to_string(), path.to_string())],
                stdin: None,
            };
            match runner.output(&line) {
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
                            options,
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
        AgentKind::T3 => t3_options(agent, settings, home, path, extra),
    }
}

/// `opencode models`' lines: the first word of each line that names a
/// `provider/model`, in order, without repeats.
fn parse_models(out: &str) -> Vec<String> {
    let mut seen = Vec::new();
    for word in out.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let first = word.split_whitespace().next().unwrap_or(word);
        if first.contains('/') && !first.starts_with('#') && !seen.iter().any(|s| s == first) {
            seen.push(first.to_string());
        }
    }
    seen
}

/// T3 Code's providers from its `settings.json` (`providerInstances`).
/// Its model ids live inside a registered project — the CLI refuses a
/// run before it would say them — so slate lists the providers and asks
/// for the model id as free text.
fn t3_options(
    agent: AgentKind,
    settings: &AgentsSettings,
    home: &Path,
    path: &str,
    extra: &[PathBuf],
) -> ModelOptions {
    let Some(cli) = cli_program(settings, agent, path, extra) else {
        return ModelOptions::unavailable(
            agent,
            "T3 Code isn't installed (no `t3` on the PATH): see Settings → Agents",
        );
    };
    let _ = cli;
    let file = home.join(".t3/userdata/settings.json");
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) => {
            return ModelOptions::unavailable(
                agent,
                format!(
                    "can't read {}: {e} — type the provider and model id",
                    file.display()
                ),
            );
        }
    };
    let providers: Vec<String> = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| {
            v["providerInstances"]
                .as_object()
                .map(|m| m.keys().cloned().collect())
        })
        .unwrap_or_default();
    if providers.is_empty() {
        return ModelOptions::unavailable(
            agent,
            "T3 Code has no providers yet: sign in to one in T3 Code, then type provider and model here",
        );
    }
    ModelOptions {
        agent,
        options: providers,
        source: ModelSource::Probe,
        note: Some(
            "T3 Code keeps its model ids inside a registered project, so slate can't list them: pick a provider, then type its model id (from T3 Code's model picker)"
                .to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::fake::FakeRunner;
    use std::os::unix::fs::PermissionsExt;

    /// A PATH directory holding `names` as executable stubs.
    fn bin(root: &Path, names: &[&str]) -> (PathBuf, String) {
        let dir = root.join("bin");
        std::fs::create_dir_all(&dir).unwrap();
        for name in names {
            let file = dir.join(name);
            std::fs::write(&file, "#!/bin/sh\nexit 1\n").unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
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
            options.options,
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
            options.options,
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

    #[test]
    fn t3_lists_the_providers_it_found_and_asks_for_the_model() {
        let root = tempfile::TempDir::new().unwrap();
        bin(root.path(), &["t3"]);
        let userdata = root.path().join(".t3/userdata");
        std::fs::create_dir_all(&userdata).unwrap();
        std::fs::write(
            userdata.join("settings.json"),
            "{\"providerInstances\":{\"claudeAgent\":{},\"codex\":{}}}",
        )
        .unwrap();
        let fake = FakeRunner::default();

        let found = model_options(
            AgentKind::T3,
            &AgentsSettings::default(),
            root.path(),
            &root.path().join("bin").display().to_string(),
            &[],
            &fake,
        );
        assert_eq!(found.source, ModelSource::Probe);
        assert_eq!(found.options, ["claudeAgent", "codex"]);
        assert!(
            found
                .note
                .as_deref()
                .is_some_and(|n| n.contains("registered project")),
            "{found:?}"
        );
        assert!(
            fake.outputs.lock().unwrap().is_empty(),
            "a probe never starts a thread"
        );

        let bare = tempfile::TempDir::new().unwrap();
        bin(bare.path(), &["t3"]);
        let no_settings = model_options(
            AgentKind::T3,
            &AgentsSettings::default(),
            bare.path(),
            &bare.path().join("bin").display().to_string(),
            &[],
            &fake,
        );
        assert_eq!(no_settings.source, ModelSource::Unavailable);
        assert!(
            no_settings
                .note
                .as_deref()
                .is_some_and(|n| n.contains("can't read")),
            "{no_settings:?}"
        );
    }
}

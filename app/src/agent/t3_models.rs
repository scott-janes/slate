//! T3 Code's providers and their models, for Settings' pickers. Two halves:
//! [`local_t3_providers`] reads what this computer's T3 Code has, and
//! [`t3_options`] turns any such list into picker options.
//!
//! T3's CLI has no command that lists models, so they come from:
//! - the providers: `providerInstances` in T3's `settings.json`, each on
//!   or off by T3's own rule, less the models hidden there;
//! - Claude's, Codex's and any other provider's models T3 publishes: its
//!   cached `model-manifest.json` (T3 refreshes it from its repository);
//! - OpenCode's and Pi's: their own CLIs, which T3 asks too.
//!
//! Both files are T3's own and may change shape: read only, every part
//! optional, and a provider with no list is still offered, its model typed.

use std::path::{Path, PathBuf};

use serde_json::Value;
use slate_core::agents::{AgentKind, find_program};

use super::models::{list_command, parse_models};
use super::*;

/// A provider set up in T3 Code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct T3Provider {
    /// The instance id `--provider` takes (`claudeAgent`, `codex_work`).
    pub id: String,
    pub name: String,
    /// Empty when they can't be listed.
    pub models: Vec<T3Model>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct T3Model {
    /// The slug `--model` takes.
    pub id: String,
    pub name: String,
}

/// The drivers T3 leaves off until the user turns them on.
const OFF_BY_DEFAULT: [&str; 7] = [
    "cursor",
    "fx",
    "kiro",
    "muse",
    "pi",
    "opencode",
    "antigravity",
];

/// The providers this computer's T3 Code has set up, by id, or
/// why there are none.
pub(super) fn local_t3_providers(
    home: &Path,
    path: &str,
    extra: &[PathBuf],
    runner: &dyn ProcessRunner,
) -> Result<Vec<T3Provider>, String> {
    let userdata = home.join(".t3/userdata");
    let file = userdata.join("settings.json");
    let text = std::fs::read_to_string(&file).map_err(|e| {
        format!(
            "can't read {}: {e} — type the provider and model (codex: gpt-5.2)",
            file.display()
        )
    })?;
    let settings: Value = serde_json::from_str(&text).unwrap_or_default();
    let manifest: Value = std::fs::read_to_string(userdata.join("model-manifest.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();

    let mut providers = Vec::new();
    for (id, instance) in settings["providerInstances"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let driver = instance["driver"].as_str().unwrap_or(id);
        if !enabled(driver, instance) {
            continue;
        }
        let ask = |program: &str, arg: &str| {
            let program = instance["config"]["binaryPath"]
                .as_str()
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .unwrap_or(program);
            let cli = find_program(program, path, extra)?;
            let (code, out) = runner.output(&list_command(&cli, arg, home, path)).ok()?;
            (code == 0).then_some(out)
        };
        let mut models = match driver {
            "opencode" => named(parse_models(&ask("opencode", "models").unwrap_or_default())),
            "pi" => named(parse_pi_models(
                &ask("pi", "--list-models").unwrap_or_default(),
            )),
            _ => manifest_models(&manifest["manifest"]["providers"][driver]["models"]),
        };
        models.extend(custom_models(&instance["config"]["customModels"]));
        let hidden = &settings["providerModelPreferences"][id]["hiddenModels"];
        let mut seen = std::collections::HashSet::new();
        models.retain(|m| {
            !hidden
                .as_array()
                .is_some_and(|h| h.iter().any(|h| h.as_str() == Some(&m.id)))
                && seen.insert(m.id.clone())
        });
        providers.push(T3Provider {
            id: id.clone(),
            name: instance["displayName"]
                .as_str()
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| driver_name(driver))
                .to_string(),
            models,
        });
    }
    if providers.is_empty() {
        return Err(
            "T3 Code has no providers set up yet: turn one on in T3 Code's Settings → Providers, or type the provider and model here (codex: gpt-5.2)"
                .to_string(),
        );
    }
    Ok(providers)
}

/// Whether T3 runs this instance (its `resolveProviderInstanceEnabled`).
fn enabled(driver: &str, instance: &Value) -> bool {
    let own = instance["enabled"].as_bool();
    let config = instance["config"]["enabled"].as_bool();
    driver != "grok"
        && own != Some(false)
        && config != Some(false)
        && own
            .or(config)
            .unwrap_or_else(|| !OFF_BY_DEFAULT.contains(&driver))
}

/// A driver's name as T3 Code shows it; one slate doesn't know, its id.
fn driver_name(driver: &str) -> &str {
    match driver {
        "claudeAgent" => "Claude",
        "codex" => "Codex",
        "opencode" => "OpenCode",
        "pi" => "Pi",
        "cursor" => "Cursor",
        "antigravity" => "Antigravity",
        other => other,
    }
}

/// The manifest's models for one driver: the current ones first.
fn manifest_models(models: &Value) -> Vec<T3Model> {
    let mut found: Vec<(bool, T3Model)> = models
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| Some((m["status"].as_str() == Some("legacy"), model(m)?)))
        .collect();
    found.sort_by_key(|(legacy, _)| *legacy);
    found.into_iter().map(|(_, m)| m).collect()
}

/// The models the user added in T3 Code: ids, or a slug with a name.
fn custom_models(models: &Value) -> Vec<T3Model> {
    let listed = models.as_array().into_iter().flatten();
    listed
        .filter_map(|m| match m.as_str() {
            Some(id) => named(vec![id.trim().to_string()]).pop(),
            None => model(m),
        })
        .filter(|m| !m.id.is_empty())
        .collect()
}

fn model(m: &Value) -> Option<T3Model> {
    let id = m["slug"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    Some(T3Model {
        id: id.to_string(),
        name: m["name"].as_str().unwrap_or(id).to_string(),
    })
}

/// Models known only by id.
fn named(ids: Vec<String>) -> Vec<T3Model> {
    ids.into_iter()
        .map(|id| T3Model {
            name: id.clone(),
            id,
        })
        .collect()
}

/// `pi --list-models`' table: `provider/model` from its first two columns,
/// under a `provider  model  …` heading (anything before it isn't a model).
fn parse_pi_models(out: &str) -> Vec<String> {
    out.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .skip_while(|words| !words.starts_with(&["provider", "model"]))
        .skip(1)
        .filter(|words| words.len() > 2)
        .map(|words| format!("{}/{}", words[0], words[1]))
        .collect()
}

/// The picker's options for a list of providers, wherever it came from:
/// each model as "Claude → Opus 5.6", and a provider whose models can't be
/// listed as one option that asks for its model.
pub(super) fn t3_options(providers: &[T3Provider]) -> ModelOptions {
    let mut options = Vec::new();
    let mut unlisted = Vec::new();
    for provider in providers {
        let T3Provider { id, name, models } = provider;
        // Two accounts of one provider are told apart by their ids.
        let shown = if providers.iter().filter(|p| p.name == *name).count() > 1 {
            format!("{name} ({id})")
        } else {
            name.clone()
        };
        for model in models {
            let short = model
                .name
                .strip_prefix(name.as_str())
                .and_then(|rest| rest.strip_prefix(' '))
                .unwrap_or(&model.name);
            options.push(ModelOption {
                value: format!("{id}: {}", model.id),
                label: format!("{shown} → {short}"),
            });
        }
        if models.is_empty() {
            options.push(ModelOption {
                value: format!("{id}: "),
                label: format!("{shown} → type a model id…"),
            });
            unlisted.push(shown);
        }
    }
    ModelOptions {
        agent: AgentKind::T3,
        options,
        source: ModelSource::Probe,
        note: (!unlisted.is_empty()).then(|| {
            format!(
                "slate found no models for {}: type the id T3 Code's model picker shows",
                unlisted.join(", ")
            )
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::fake::{FakeRunner, cli_stub};
    use slate_core::agents::AgentsSettings;

    /// A home whose T3 Code has these files, with `names` on the PATH.
    fn home(settings: &str, manifest: Option<&str>, names: &[&str]) -> tempfile::TempDir {
        let root = tempfile::TempDir::new().unwrap();
        for name in names {
            cli_stub(&root.path().join("bin"), name);
        }
        let userdata = root.path().join(".t3/userdata");
        std::fs::create_dir_all(&userdata).unwrap();
        std::fs::write(userdata.join("settings.json"), settings).unwrap();
        if let Some(manifest) = manifest {
            std::fs::write(userdata.join("model-manifest.json"), manifest).unwrap();
        }
        root
    }

    fn found(root: &tempfile::TempDir, fake: &FakeRunner) -> ModelOptions {
        model_options(
            AgentKind::T3,
            &AgentsSettings::default(),
            root.path(),
            &root.path().join("bin").display().to_string(),
            &[],
            fake,
        )
    }

    fn pairs(options: &ModelOptions) -> Vec<(&str, &str)> {
        let each = options.options.iter();
        each.map(|o| (o.value.as_str(), o.label.as_str())).collect()
    }

    const MANIFEST: &str = r#"{"fetchedAtMs": 1, "manifest": {"version": 1, "providers": {
        "claudeAgent": {"models": [
            {"slug": "claude-opus-4-8", "name": "Claude Opus 4.8", "status": "legacy"},
            {"slug": "claude-opus-5-6", "name": "Claude Opus 5.6", "status": "current"},
            {"slug": "claude-haiku-5-5", "name": "Claude Haiku 5.5", "status": "current"}]},
        "codex": {"models": [{"slug": "gpt-6.2-sol", "name": "GPT-6.2 Sol", "status": "current"}]},
        "antigravity": {"models": [{"slug": "gemini-4-argon", "name": "Gemini 4 Argon", "status": "current"}]}
    }}}"#;

    #[test]
    fn every_provider_set_up_in_t3_offers_its_models() {
        let root = home(
            r#"{"providerInstances": {
                "claudeAgent": {"driver": "claudeAgent", "enabled": true},
                "codex": {"driver": "codex", "config": {"customModels": ["my-codex", {"slug": "gpt-x", "name": "GPT X"}]}},
                "opencode": {"driver": "opencode", "enabled": true},
                "pi": {"driver": "pi", "enabled": true},
                "antigravity": {"driver": "antigravity"},
                "cursor": {"driver": "cursor", "enabled": false}
            }, "providerModelPreferences": {
                "claudeAgent": {"hiddenModels": ["claude-haiku-5-5"]},
                "pi": {"hiddenModels": ["opencode-go/kimi-k3"]}
            }}"#,
            Some(MANIFEST),
            &["t3", "opencode", "pi"],
        );
        let fake = FakeRunner::default();
        for (command, out) in [
            (" models", "openai/gpt-5\n"),
            (
                "--list-models",
                "Update available\nprovider     model    context  max-out\nopencode-go  glm-5.4  1M  131.1K\nopencode-go  kimi-k3  1M  131.1K\n",
            ),
        ] {
            let answer = (0, out.to_string());
            fake.answers.lock().unwrap().insert(command.into(), answer);
        }

        let options = found(&root, &fake);

        assert_eq!(options.source, ModelSource::Probe);
        assert_eq!(options.note, None);
        let mut got = pairs(&options);
        got.sort_by_key(|(value, _)| value.split(':').next().unwrap().to_string());
        assert_eq!(
            got,
            [
                ("claudeAgent: claude-opus-5-6", "Claude → Opus 5.6"),
                ("claudeAgent: claude-opus-4-8", "Claude → Opus 4.8"),
                ("codex: gpt-6.2-sol", "Codex → GPT-6.2 Sol"),
                ("codex: my-codex", "Codex → my-codex"),
                ("codex: gpt-x", "Codex → GPT X"),
                ("opencode: openai/gpt-5", "OpenCode → openai/gpt-5"),
                ("pi: opencode-go/glm-5.4", "Pi → opencode-go/glm-5.4"),
            ],
            "the current models first; none that is hidden, or whose provider is off"
        );
        let asked: Vec<String> = fake
            .outputs
            .lock()
            .unwrap()
            .iter()
            .map(|c| c.args.join(" "))
            .collect();
        assert_eq!(asked.len(), 2, "only the two lists, no thread: {asked:?}");
    }

    #[test]
    fn a_provider_with_no_list_is_offered_with_its_model_to_type() {
        // T3 has never fetched its manifest, and a driver slate doesn't know.
        let root = home(
            r#"{"providerInstances": {"claudeAgent": {}, "newone": {"driver": "newone"}}}"#,
            None,
            &["t3"],
        );
        let options = found(&root, &FakeRunner::default());
        assert_eq!(options.source, ModelSource::Probe);
        assert_eq!(
            pairs(&options),
            [
                ("claudeAgent: ", "Claude → type a model id…"),
                ("newone: ", "newone → type a model id…"),
            ]
        );
        assert_eq!(
            options.note.as_deref(),
            Some(
                "slate found no models for Claude, newone: type the id T3 Code's model picker shows"
            )
        );

        // A manifest in another shape is no list either, not an error.
        let root = home(
            r#"{"providerInstances": {"codex": {"driver": "codex"}}}"#,
            Some(r#"{"manifest": {"providers": {"codex": {"models": {"a": 1}}}}}"#),
            &["t3"],
        );
        assert_eq!(
            pairs(&found(&root, &FakeRunner::default())),
            [("codex: ", "Codex → type a model id…")]
        );
    }

    #[test]
    fn two_accounts_of_one_provider_are_told_apart() {
        let account = |id: &str| T3Provider {
            id: id.into(),
            name: "Claude".into(),
            models: vec![T3Model {
                id: "claude-opus-5-6".into(),
                name: "Claude Opus 5.6".into(),
            }],
        };
        assert_eq!(
            pairs(&t3_options(&[
                account("claudeAgent"),
                account("claude_work")
            ])),
            [
                (
                    "claudeAgent: claude-opus-5-6",
                    "Claude (claudeAgent) → Opus 5.6"
                ),
                (
                    "claude_work: claude-opus-5-6",
                    "Claude (claude_work) → Opus 5.6"
                ),
            ]
        );
    }

    #[test]
    fn t3_without_settings_or_providers_says_why() {
        let fake = FakeRunner::default();
        for (settings, why) in [
            (None, "can't read"),
            (Some("{}"), "no providers set up"),
            (Some("not json"), "no providers set up"),
        ] {
            let root = home(settings.unwrap_or(""), None, &["t3"]);
            if settings.is_none() {
                std::fs::remove_file(root.path().join(".t3/userdata/settings.json")).unwrap();
            }
            let options = found(&root, &fake);
            assert_eq!(options.source, ModelSource::Unavailable);
            assert!(
                options.note.as_deref().unwrap().contains(why),
                "{options:?}"
            );
        }
    }
}

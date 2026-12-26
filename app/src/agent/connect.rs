//! Settings → Agents → Connect: is each agent set up for slate?

use std::path::{Path, PathBuf};

use serde::Serialize;
use slate_core::agents::{AgentKind, AgentsSettings, CommandLine};

use super::*;

/// One check, with how to fix it when it fails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    /// `cli`, `mcp` or `skills`.
    pub id: &'static str,
    pub label: &'static str,
    pub ok: bool,
    pub detail: String,
    /// What fixes it, when it isn't ok.
    pub fix: Option<Fix>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fix {
    /// The exact command (or commands, one per line).
    pub command: String,
    /// slate can run it (after the user confirms); otherwise it is shown to copy.
    pub runnable: bool,
    /// For a config file edit: the change, as a diff.
    pub diff: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConnectStatus {
    pub agent: AgentKind,
    pub checks: Vec<Check>,
}

/// What detection needs to know about this machine.
pub struct ConnectEnv<'a> {
    pub home: &'a Path,
    /// The `slate` to register as the MCP server.
    pub slate: &'a Path,
    /// The agent's CLI, if found.
    pub cli: Option<PathBuf>,
    pub settings: &'a AgentsSettings,
    pub path: &'a str,
    /// The skills slate ships (its copy's `skills/`), when the copy exists.
    pub bundled_skills: Option<PathBuf>,
    /// Why slate couldn't make that copy on start, if it couldn't.
    pub copy_error: Option<String>,
}

/// The sw plugin's marketplace folder (its clone of agentic-workflow): the
/// sw skills folder as given, less a trailing `/skills`; None when it isn't set.
fn marketplace(settings: &AgentsSettings) -> Option<String> {
    let skills = settings.sw_skills.trim().trim_end_matches('/');
    (!skills.is_empty()).then(|| skills.strip_suffix("/skills").unwrap_or(skills).to_string())
}

/// Stands in for the clone's folder in a fix while the sw skills folder is unset.
const NO_CLONE: &str = "<your agentic-workflow clone>";

/// The command registering slate's MCP server with Claude Code.
pub fn claude_mcp_add(cli: &Path, slate: &Path) -> CommandLine {
    CommandLine {
        program: cli.display().to_string(),
        args: [
            "mcp",
            "add",
            "--scope",
            "user",
            "slate",
            "--",
            &slate.display().to_string(),
            "mcp",
        ]
        .map(str::to_string)
        .to_vec(),
        cwd: PathBuf::from("/"),
        env: Vec::new(),
        stdin: None,
    }
}

fn plain(cli: &Path, args: &[&str], env: &ConnectEnv) -> CommandLine {
    CommandLine {
        program: cli.display().to_string(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: env.home.to_path_buf(),
        env: vec![("PATH".to_string(), env.path.to_string())],
        stdin: None,
    }
}

/// OpenCode's global config file.
pub fn opencode_config(home: &Path) -> PathBuf {
    home.join(".config/opencode/opencode.json")
}

/// Detects whether `agent` is set up: its CLI (path and `--version`),
/// slate's MCP server (Claude: `claude mcp get slate`; OpenCode: its
/// config file), and the sw skills (Claude: `claude plugin list --json`;
/// OpenCode: the sw skills folder, else the skills slate ships). Read-only.
pub fn connect_status(
    agent: AgentKind,
    runner: &dyn ProcessRunner,
    env: &ConnectEnv,
) -> ConnectStatus {
    let mut checks = Vec::new();
    let Some(cli) = env.cli.clone() else {
        checks.push(Check {
            id: "cli",
            label: "CLI found",
            ok: false,
            detail: format!("no `{}` on the PATH or in the usual folders", agent.name()),
            fix: Some(Fix {
                command: match agent {
                    AgentKind::Claude => "brew install --cask claude-code".to_string(),
                    AgentKind::OpenCode => "brew install sst/tap/opencode".to_string(),
                },
                runnable: false,
                diff: None,
                note: "Install it in a terminal, then Check again.".to_string(),
            }),
        });
        return ConnectStatus { agent, checks };
    };
    let version = runner
        .output(&plain(&cli, &["--version"], env))
        .map(|(_, out)| out.lines().next().unwrap_or("").trim().to_string())
        .unwrap_or_else(|e| e);
    checks.push(Check {
        id: "cli",
        label: "CLI found",
        ok: true,
        detail: format!("{} ({version})", cli.display()),
        fix: None,
    });
    match agent {
        AgentKind::Claude => {
            let mcp = runner.output(&plain(&cli, &["mcp", "get", "slate"], env));
            let ok = matches!(mcp, Ok((0, _)));
            checks.push(Check {
                id: "mcp",
                label: "slate MCP connected",
                ok,
                detail: if ok {
                    "`slate` is in Claude Code's MCP servers".to_string()
                } else {
                    "Claude Code has no `slate` MCP server".to_string()
                },
                fix: (!ok).then(|| Fix {
                    command: claude_mcp_add(&cli, env.slate).to_string(),
                    runnable: true,
                    diff: None,
                    note: "Adds slate for every project (user scope).".to_string(),
                }),
            });
            let plugins = runner.output(&plain(&cli, &["plugin", "list", "--json"], env));
            let ok = matches!(&plugins, Ok((0, out)) if out.contains("\"sw@"));
            let market = marketplace(env.settings);
            let note = if market.is_some() {
                "These run inside Claude Code: copy them into a Claude session."
            } else {
                "These run inside Claude Code: copy them into a Claude session. To fill in the folder, set the sw skills folder below."
            };
            let market = market.unwrap_or_else(|| NO_CLONE.to_string());
            checks.push(Check {
                id: "skills",
                label: "sw skills available",
                ok,
                detail: if ok {
                    "the sw plugin is installed".to_string()
                } else {
                    "the sw plugin isn't installed".to_string()
                },
                fix: (!ok).then(|| Fix {
                    command: format!(
                        "/plugin marketplace add {market}\n/plugin install sw@agentic-workflow"
                    ),
                    runnable: false,
                    diff: None,
                    note: note.to_string(),
                }),
            });
        }
        AgentKind::OpenCode => {
            let file = opencode_config(env.home);
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let ok = serde_json::from_str::<serde_json::Value>(&text)
                .is_ok_and(|v| v["mcp"]["slate"].is_object());
            let fix = if ok {
                None
            } else {
                Some(match opencode_mcp_edit(&text, env.slate) {
                    Ok((_, diff)) => Fix {
                        command: format!("add `slate` to the `mcp` of {}", file.display()),
                        runnable: true,
                        diff: Some(diff),
                        note: "slate backs the file up beside it first.".to_string(),
                    },
                    Err(e) => Fix {
                        command: format!(
                            "opencode mcp add --global slate -- {} mcp",
                            env.slate.display()
                        ),
                        runnable: false,
                        diff: None,
                        note: e,
                    },
                })
            };
            checks.push(Check {
                id: "mcp",
                label: "slate MCP connected",
                ok,
                detail: if ok {
                    format!("`slate` is in {}", file.display())
                } else {
                    format!("no `slate` MCP server in {}", file.display())
                },
                fix,
            });
            let set = !env.settings.sw_skills.trim().is_empty();
            let dir = slate_core::agents::skills_folder(
                env.settings,
                env.home,
                env.bundled_skills.as_deref(),
            );
            let ok = dir
                .as_ref()
                .is_some_and(|dir| dir.join("grill/SKILL.md").is_file());
            checks.push(Check {
                id: "skills",
                label: "sw skills available",
                ok,
                detail: match (&dir, ok, set) {
                    (Some(dir), true, true) => {
                        format!("OpenCode follows the SKILL.md files in {}", dir.display())
                    }
                    (Some(dir), true, false) => format!(
                        "OpenCode follows the SKILL.md files slate ships, in {}",
                        dir.display()
                    ),
                    (Some(dir), false, _) => format!("no grill/SKILL.md in {}", dir.display()),
                    (None, _, _) => match &env.copy_error {
                        Some(e) => format!("slate couldn't copy its sw skills on start ({e}): set the sw skills folder below"),
                        None => "slate's copy of its sw skills is missing: restart slate to make it, or set the sw skills folder below".to_string(),
                    },
                },
                // Empty setting: slate ships the skills, no clone to name.
                fix: (!ok && set).then(|| Fix {
                    command: match marketplace(env.settings) {
                        Some(clone) => format!("{clone}/skills"),
                        None => format!("{NO_CLONE}/skills"),
                    },
                    runnable: false,
                    diff: None,
                    note: "Set this as the sw skills folder below.".to_string(),
                }),
            });
        }
    }
    ConnectStatus { agent, checks }
}

/// OpenCode's config `text` with slate's MCP server added under `mcp`,
/// changing nothing else, and the change as a diff. Refused when the file
/// isn't plain JSON (e.g. has comments).
pub fn opencode_mcp_edit(text: &str, slate: &Path) -> Result<(String, String), String> {
    let source = if text.trim().is_empty() { "{}\n" } else { text };
    let parsed: serde_json::Value = serde_json::from_str(source).map_err(|e| {
        format!("OpenCode's config isn't plain JSON ({e}): add slate with this command instead")
    })?;
    let entry = format!(
        "\"slate\": {{ \"type\": \"local\", \"command\": [{}, \"mcp\"], \"enabled\": true }}",
        serde_json::Value::String(slate.display().to_string())
    );
    let new = if parsed["mcp"].is_object() {
        let at = source
            .find("\"mcp\"")
            .and_then(|i| source[i..].find('{').map(|j| i + j + 1))
            .ok_or("can't find `mcp` in OpenCode's config")?;
        let empty = parsed["mcp"].as_object().is_some_and(|m| m.is_empty());
        let sep = if empty { "" } else { "," };
        format!("{}\n    {entry}{sep}{}", &source[..at], &source[at..])
    } else {
        let at = source
            .find('{')
            .ok_or("OpenCode's config isn't a JSON object")?
            + 1;
        let empty = parsed.as_object().is_some_and(|m| m.is_empty());
        let sep = if empty { "" } else { "," };
        format!(
            "{}\n  \"mcp\": {{\n    {entry}\n  }}{sep}{}",
            &source[..at],
            &source[at..]
        )
    };
    let check: serde_json::Value =
        serde_json::from_str(&new).map_err(|e| format!("the edited config wouldn't parse: {e}"))?;
    if !check["mcp"]["slate"].is_object() {
        return Err("the edit didn't add slate".to_string());
    }
    Ok((new.clone(), slate_core::diff::marked(source, &new)))
}

/// Writes `new` as `file`, first copying the old file to
/// `<file>.slate-backup-<now>`. Returns the backup.
pub fn write_with_backup(file: &Path, new: &str, now: i64) -> Result<Option<PathBuf>, String> {
    let backup = if file.exists() {
        let backup = PathBuf::from(format!("{}.slate-backup-{now}", file.display()));
        std::fs::copy(file, &backup)
            .map_err(|e| format!("can't back up {}: {e}", file.display()))?;
        Some(backup)
    } else {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        None
    };
    std::fs::write(file, new).map_err(|e| format!("can't write {}: {e}", file.display()))?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::fake::FakeRunner;

    // Connect.

    fn connect_env<'a>(home: &'a Path, settings: &'a AgentsSettings) -> ConnectEnv<'a> {
        ConnectEnv {
            home,
            slate: Path::new("/Users/me/.local/bin/slate"),
            cli: Some(PathBuf::from("/opt/homebrew/bin/claude")),
            settings,
            path: "/usr/bin",
            bundled_skills: None,
            copy_error: None,
        }
    }

    #[test]
    fn claude_detection_reads_mcp_get_and_plugin_list() {
        let fake = FakeRunner::default();
        fake.answers
            .lock()
            .unwrap()
            .insert("--version".into(), (0, "2.1.0 (Claude Code)\n".into()));
        fake.answers
            .lock()
            .unwrap()
            .insert("mcp get slate".into(), (1, "No MCP server found".into()));
        fake.answers.lock().unwrap().insert(
            "plugin list --json".into(),
            (0, "[{\"id\":\"sw@agentic-workflow\"}]".into()),
        );
        let settings = AgentsSettings::default();
        let home = tempfile::TempDir::new().unwrap();

        let status = connect_status(
            AgentKind::Claude,
            &fake,
            &connect_env(home.path(), &settings),
        );

        let rows: Vec<(&str, bool)> = status.checks.iter().map(|c| (c.id, c.ok)).collect();
        assert_eq!(rows, [("cli", true), ("mcp", false), ("skills", true)]);
        assert_eq!(
            status.checks[0].detail,
            "/opt/homebrew/bin/claude (2.1.0 (Claude Code))"
        );
        let fix = status.checks[1].fix.as_ref().unwrap();
        assert_eq!(
            fix.command,
            "/opt/homebrew/bin/claude mcp add --scope user slate -- /Users/me/.local/bin/slate mcp"
        );
        assert!(fix.runnable);
        let ran: Vec<String> = fake
            .outputs
            .lock()
            .unwrap()
            .iter()
            .map(|c| c.to_string())
            .collect();
        assert_eq!(
            ran,
            [
                "/opt/homebrew/bin/claude --version",
                "/opt/homebrew/bin/claude mcp get slate",
                "/opt/homebrew/bin/claude plugin list --json"
            ],
            "detection only reads"
        );
    }

    #[test]
    fn the_sw_plugin_fix_is_shown_to_copy_into_claude_code() {
        let fake = FakeRunner::default();
        fake.answers
            .lock()
            .unwrap()
            .insert("plugin list --json".into(), (0, "[]".into()));
        let settings = AgentsSettings::default();
        let home = tempfile::TempDir::new().unwrap();

        let status = connect_status(
            AgentKind::Claude,
            &fake,
            &connect_env(home.path(), &settings),
        );

        let fix = status.checks[2].fix.as_ref().unwrap();
        assert_eq!(
            fix.command,
            "/plugin marketplace add <your agentic-workflow clone>\n/plugin install sw@agentic-workflow"
        );
        assert!(fix.note.contains("set the sw skills folder"), "{fix:?}");
        assert!(!fix.runnable);
    }

    #[test]
    fn the_sw_plugin_fix_uses_the_sw_skills_folder_as_given() {
        let fake = FakeRunner::default();
        fake.answers
            .lock()
            .unwrap()
            .insert("plugin list --json".into(), (0, "[]".into()));
        let home = tempfile::TempDir::new().unwrap();
        let fix_for = |skills: &str| {
            let settings = AgentsSettings {
                sw_skills: skills.into(),
                ..AgentsSettings::default()
            };
            let status = connect_status(
                AgentKind::Claude,
                &fake,
                &connect_env(home.path(), &settings),
            );
            status.checks[2].fix.as_ref().unwrap().command.clone()
        };

        assert_eq!(
            fix_for("~/code/aw/skills/"),
            "/plugin marketplace add ~/code/aw\n/plugin install sw@agentic-workflow"
        );
        assert_eq!(
            fix_for("~/code/aw"),
            "/plugin marketplace add ~/code/aw\n/plugin install sw@agentic-workflow"
        );
    }

    #[test]
    fn no_cli_is_one_failed_row() {
        let fake = FakeRunner::default();
        let settings = AgentsSettings::default();
        let home = tempfile::TempDir::new().unwrap();
        let mut env = connect_env(home.path(), &settings);
        env.cli = None;

        let status = connect_status(AgentKind::OpenCode, &fake, &env);

        assert_eq!(status.checks.len(), 1);
        assert!(!status.checks[0].ok);
        assert!(fake.outputs.lock().unwrap().is_empty());
    }

    #[test]
    fn opencode_detection_reads_its_config_and_the_skills_folder() {
        let fake = FakeRunner::default();
        let home = tempfile::TempDir::new().unwrap();
        let config = opencode_config(home.path());
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(&config, "{\n  \"theme\": \"x\",\n  \"mcp\": {\n    \"other\": { \"type\": \"remote\" }\n  }\n}\n").unwrap();
        std::fs::create_dir_all(home.path().join("aw/skills/grill")).unwrap();
        std::fs::write(home.path().join("aw/skills/grill/SKILL.md"), "x").unwrap();
        let settings = AgentsSettings {
            sw_skills: "~/aw/skills".into(),
            ..AgentsSettings::default()
        };

        let status = connect_status(
            AgentKind::OpenCode,
            &fake,
            &connect_env(home.path(), &settings),
        );

        let rows: Vec<(&str, bool)> = status.checks.iter().map(|c| (c.id, c.ok)).collect();
        assert_eq!(rows, [("cli", true), ("mcp", false), ("skills", true)]);
        let fix = status.checks[1].fix.as_ref().unwrap();
        assert!(fix.runnable);
        assert!(
            fix.diff
                .as_ref()
                .unwrap()
                .contains("+     \"slate\": { \"type\": \"local\""),
            "{fix:?}"
        );
        assert_eq!(
            std::fs::read_to_string(&config).unwrap(),
            "{\n  \"theme\": \"x\",\n  \"mcp\": {\n    \"other\": { \"type\": \"remote\" }\n  }\n}\n",
            "detection writes nothing"
        );
    }

    #[test]
    fn opencode_uses_the_skills_slate_ships_when_the_folder_is_empty() {
        let fake = FakeRunner::default();
        let home = tempfile::TempDir::new().unwrap();
        let shipped = home.path().join("data/.plugin/skills");
        let settings = AgentsSettings::default();
        let skills_row = |bundled: Option<PathBuf>| {
            let mut env = connect_env(home.path(), &settings);
            env.bundled_skills = bundled;
            let status = connect_status(AgentKind::OpenCode, &fake, &env);
            status
                .checks
                .into_iter()
                .find(|c| c.id == "skills")
                .unwrap()
        };

        let neither = skills_row(None);
        std::fs::create_dir_all(shipped.join("grill")).unwrap();
        std::fs::write(shipped.join("grill/SKILL.md"), "x").unwrap();
        let ok = skills_row(Some(shipped.clone()));

        assert!(!neither.ok);
        assert!(neither.detail.contains("restart slate"), "{neither:?}");
        assert_eq!(
            neither.fix, None,
            "no clone to point at: slate ships the skills"
        );
        assert!(ok.ok, "{ok:?}");
        assert_eq!(
            ok.detail,
            format!(
                "OpenCode follows the SKILL.md files slate ships, in {}",
                shipped.display()
            )
        );
        assert_eq!(ok.fix, None);
    }

    #[test]
    fn a_copy_that_failed_on_start_says_why() {
        let fake = FakeRunner::default();
        let home = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let mut env = connect_env(home.path(), &settings);
        env.copy_error = Some("Permission denied (os error 13)".to_string());

        let status = connect_status(AgentKind::OpenCode, &fake, &env);
        let row = status
            .checks
            .into_iter()
            .find(|c| c.id == "skills")
            .unwrap();

        assert!(!row.ok);
        assert_eq!(
            row.detail,
            "slate couldn't copy its sw skills on start (Permission denied (os error 13)): set the sw skills folder below"
        );
    }

    #[test]
    fn the_opencode_edit_adds_only_slate_and_backs_the_file_up() {
        let slate = Path::new("/Users/me/.local/bin/slate");
        let with_mcp = "{\n  \"mcp\": {\n    \"other\": {}\n  },\n  \"theme\": \"x\"\n}\n";
        let without = "{\n  \"theme\": \"x\"\n}\n";

        let (a, diff) = opencode_mcp_edit(with_mcp, slate).unwrap();
        let (b, _) = opencode_mcp_edit(without, slate).unwrap();
        let (c, _) = opencode_mcp_edit("", slate).unwrap();
        let comments = opencode_mcp_edit("{ // no\n}", slate);

        for text in [&a, &b, &c] {
            let v: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(
                v["mcp"]["slate"],
                serde_json::json!({ "type": "local", "command": ["/Users/me/.local/bin/slate", "mcp"], "enabled": true })
            );
        }
        let v: serde_json::Value = serde_json::from_str(&a).unwrap();
        assert_eq!(v["mcp"]["other"], serde_json::json!({}));
        assert_eq!(v["theme"], "x");
        assert_eq!(diff.lines().filter(|l| l.starts_with("+ ")).count(), 1);
        assert_eq!(diff.lines().filter(|l| l.starts_with("- ")).count(), 0);
        assert!(comments.is_err());

        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("opencode.json");
        std::fs::write(&file, without).unwrap();
        let backup = write_with_backup(&file, &b, 42).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), without);
        assert_eq!(backup.file_name().unwrap(), "opencode.json.slate-backup-42");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), b);
    }
}

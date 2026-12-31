//! Settings → Agents → Connect: is each agent set up for slate?

use std::path::{Path, PathBuf};

use serde::Serialize;
use slate_core::agents::{AgentKind, AgentsSettings, CommandLine};
use slate_core::platform::Os;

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
    /// The extra CLI folders (where T3 Code's sw skills' Claude Code
    /// lives when `PATH` hasn't got it).
    pub extra: Vec<PathBuf>,
    /// The sw plugin slate ships and its copy (OpenCode's skills, Claude
    /// Code's Install).
    pub sw_plugin: slate_core::sw_plugin::SwPlugin,
    /// Why slate couldn't make that copy on start, if it couldn't.
    pub copy_error: Option<String>,
}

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

pub(super) fn plain(cli: &Path, args: &[&str], env: &ConnectEnv) -> CommandLine {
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

/// How to install `agent`'s CLI on `os`, as its own docs say (copied, never
/// run by slate).
pub fn install_command(os: Os, agent: AgentKind) -> &'static str {
    match (os, agent) {
        (Os::Mac, AgentKind::Claude) => "brew install --cask claude-code",
        (Os::Mac, AgentKind::OpenCode) => "brew install sst/tap/opencode",
        (Os::Mac, AgentKind::T3) => "brew install --cask t3-code",
        (Os::Linux, AgentKind::Claude) => "curl -fsSL https://claude.ai/install.sh | bash",
        (Os::Linux, AgentKind::OpenCode) => "curl -fsSL https://opencode.ai/install | bash",
        (Os::Linux, AgentKind::T3) => "xdg-open https://github.com/pingdotgg/t3code/releases",
        (Os::Windows, AgentKind::Claude) => "irm https://claude.ai/install.ps1 | iex",
        (Os::Windows, AgentKind::OpenCode) => "npm install -g opencode-ai",
        (Os::Windows, AgentKind::T3) => "winget install T3Tools.T3Code",
    }
}

/// Detects whether `agent` is set up: its CLI (path and `--version`),
/// slate's MCP server (Claude: `claude mcp get slate`; OpenCode: its
/// config file; T3 Code: its `settings.json`), whether T3 Code's server
/// is running, and the sw skills (Claude: `claude plugin list --json`;
/// OpenCode: the sw skills folder, else the skills slate ships; T3 Code
/// reaches them through Claude Code's plugins). Read-only.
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
                command: install_command(Os::HERE, agent).to_string(),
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
            checks.push(super::sw_check(&cli, env, plugins));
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
                env.sw_plugin.skills().as_deref(),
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
                    (Some(dir), false, _) => format!("no grill/SKILL.md in {}: fix the sw skills folder below, or clear it to use the skills slate ships", dir.display()),
                    (None, _, _) => match &env.copy_error {
                        Some(e) => format!("slate couldn't copy its sw skills on start ({e}): set the sw skills folder below"),
                        None => "slate's copy of its sw skills is missing: restart slate to make it, or set the sw skills folder below".to_string(),
                    },
                },
                // The setting below is the fix: nothing to run or copy.
                fix: None,
            });
        }
        AgentKind::T3 => {
            // The server answers `t3 thread show` either way; only the
            // wording says whether it is running.
            let probe = runner.output(&plain(
                &cli,
                &["thread", "show", "slate-connect-probe", "--json"],
                env,
            ));
            let text = match probe {
                Ok((_, out)) => out,
                Err(e) => e,
            };
            let down = text.contains(SERVER_DOWN);
            checks.push(Check {
                id: "server",
                label: "T3 Code server running",
                ok: !down,
                detail: if down {
                    "the T3 Code server isn't running".to_string()
                } else {
                    "the T3 Code server answered `t3 thread show`".to_string()
                },
                fix: down.then(|| Fix {
                    command: "t3 serve".to_string(),
                    runnable: false,
                    diff: None,
                    note: "Start T3 Code (or run `t3 service install` for the background service), then Check again.".to_string(),
                }),
            });
            let file = t3_config(env.home);
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let ok =
                serde_json::from_str::<serde_json::Value>(&text).is_ok_and(|v| t3_has_slate(&v));
            let fix = if ok {
                None
            } else {
                Some(match t3_mcp_edit(&text, env.slate) {
                    Ok((_, diff)) => Fix {
                        command: format!("add `slate` to the `mcpServers` of {}", file.display()),
                        runnable: true,
                        diff: Some(diff),
                        note: "slate backs the file up beside it first.".to_string(),
                    },
                    Err(e) => Fix {
                        command: format!(
                            "edit {} and set \"slate\": {{ \"transport\": {{ \"type\": \"stdio\", \"command\": \"{}\", \"args\": [\"mcp\"] }} }} under `mcpServers`",
                            file.display(),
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
            // T3 Code has no skills of its own: its Claude provider loads
            // them from Claude Code's config, so this is Claude's check.
            let claude = slate_core::agents::find_program("claude", env.path, &env.extra);
            match claude {
                Some(claude) => {
                    let listed = runner.output(&plain(&claude, &["plugin", "list", "--json"], env));
                    checks.push(super::sw_check(&claude, env, listed));
                }
                None => checks.push(Check {
                    id: "skills",
                    label: "sw skills available",
                    ok: false,
                    detail: "sw skills reach T3 Code through Claude Code's plugins, and Claude Code isn't installed"
                        .to_string(),
                    fix: Some(Fix {
                        command: install_command(Os::HERE, AgentKind::Claude).to_string(),
                        runnable: false,
                        diff: None,
                        note: "Install it in a terminal, then Check again.".to_string(),
                    }),
                }),
            }
        }
    }
    ConnectStatus { agent, checks }
}

/// T3 Code's server being down: what `t3 thread show` says (its
/// `ThreadServerNotRunningError`).
const SERVER_DOWN: &str = "No running T3 Code server";

/// T3 Code's global config file.
pub fn t3_config(home: &Path) -> PathBuf {
    home.join(".t3/userdata/settings.json")
}

/// Whether T3 Code's settings `v` have slate's MCP server in T3's own
/// shape: `mcpServers.slate.transport`, a stdio command.
fn t3_has_slate(v: &serde_json::Value) -> bool {
    let transport = &v["mcpServers"]["slate"]["transport"];
    transport["type"] == "stdio" && transport["command"].is_string()
}

/// T3 Code's `settings.json` `text` with slate's MCP server added under
/// `mcpServers` in T3's shape (`{ "transport": { "type": "stdio",
/// "command", "args" } }`), changing nothing else, and the change as a
/// diff. Refused when the file isn't plain JSON (e.g. has comments), or
/// already has a `slate` entry in another shape (it is fixed by hand).
pub fn t3_mcp_edit(text: &str, slate: &Path) -> Result<(String, String), String> {
    let source = if text.trim().is_empty() {
        "{\n}\n"
    } else {
        text
    };
    let parsed: serde_json::Value = serde_json::from_str(source).map_err(|e| {
        format!("T3 Code's settings aren't plain JSON ({e}): add slate to them by hand")
    })?;
    if !parsed["mcpServers"]["slate"].is_null() {
        return Err(
            "T3 Code's settings have a `slate` MCP server T3 can't read: replace it by hand"
                .to_string(),
        );
    }
    let entry = format!(
        "\"slate\": {{ \"transport\": {{ \"type\": \"stdio\", \"command\": {}, \"args\": [\"mcp\"] }} }}",
        serde_json::Value::String(slate.display().to_string())
    );
    let new = if parsed["mcpServers"].is_object() {
        let at = source
            .find("\"mcpServers\"")
            .and_then(|i| source[i..].find('{').map(|j| i + j + 1))
            .ok_or("can't find `mcpServers` in T3 Code's settings")?;
        let empty = parsed["mcpServers"]
            .as_object()
            .is_some_and(|m| m.is_empty());
        let sep = if empty { "" } else { "," };
        format!("{}\n    {entry}{sep}{}", &source[..at], &source[at..])
    } else {
        let at = source
            .find('{')
            .ok_or("T3 Code's settings aren't a JSON object")?
            + 1;
        let empty = parsed.as_object().is_some_and(|m| m.is_empty());
        let sep = if empty { "" } else { "," };
        format!(
            "{}\n  \"mcpServers\": {{\n    {entry}\n  }}{sep}{}",
            &source[..at],
            &source[at..]
        )
    };
    let check: serde_json::Value = serde_json::from_str(&new)
        .map_err(|e| format!("the edited settings wouldn't parse: {e}"))?;
    if !t3_has_slate(&check) {
        return Err("the edit didn't add slate".to_string());
    }
    Ok((new.clone(), slate_core::diff::marked(source, &new)))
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
            extra: Vec::new(),
            sw_plugin: slate_core::sw_plugin::SwPlugin::new(None, home.join("data/.plugin")),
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
        assert_eq!(rows, [("cli", true), ("mcp", false), ("skills", false)]);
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
        let shipped = home.path().join("data/.plugin").join("skills");
        let settings = AgentsSettings::default();
        let skills_row = || {
            let env = connect_env(home.path(), &settings);
            let status = connect_status(AgentKind::OpenCode, &fake, &env);
            status
                .checks
                .into_iter()
                .find(|c| c.id == "skills")
                .unwrap()
        };

        let neither = skills_row();
        std::fs::create_dir_all(shipped.join("grill")).unwrap();
        std::fs::write(shipped.join("grill/SKILL.md"), "x").unwrap();
        let ok = skills_row();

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
    fn a_filled_in_folder_with_no_skills_says_to_fix_or_clear_it() {
        let fake = FakeRunner::default();
        let home = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings {
            sw_skills: "/nowhere/skills".into(),
            ..AgentsSettings::default()
        };

        let status = connect_status(
            AgentKind::OpenCode,
            &fake,
            &connect_env(home.path(), &settings),
        );
        let row = status
            .checks
            .into_iter()
            .find(|c| c.id == "skills")
            .unwrap();

        assert!(!row.ok);
        assert_eq!(
            row.detail,
            "no grill/SKILL.md in /nowhere/skills: fix the sw skills folder below, or clear it to use the skills slate ships"
        );
        assert_eq!(row.fix, None, "the setting is the fix: no clone to name");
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

    // T3 Code.

    fn t3_env<'a>(home: &'a Path, settings: &'a AgentsSettings) -> ConnectEnv<'a> {
        let mut env = connect_env(home, settings);
        env.cli = Some(PathBuf::from("/opt/homebrew/bin/t3"));
        env
    }

    fn answer(fake: &FakeRunner, key: &str, code: i32, out: &str) {
        fake.answers
            .lock()
            .unwrap()
            .insert(key.into(), (code, out.into()));
    }

    #[test]
    fn t3_detection_probes_the_server_reads_settings_and_skips_plugin_list_without_claude() {
        let fake = FakeRunner::default();
        answer(&fake, "--version", 0, "t3 v0.1.17\n");
        answer(
            &fake,
            "show slate-connect-probe --json",
            1,
            "Thread slate-connect-probe is no longer available.\n",
        );
        let settings = AgentsSettings::default();
        let home = tempfile::TempDir::new().unwrap();
        let file = t3_config(home.path());
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let with_slate = "{\n  \"mcpServers\": {\n    \"slate\": { \"transport\": { \"type\": \"stdio\", \"command\": \"/Users/me/.local/bin/slate\", \"args\": [\"mcp\"] } }\n  },\n  \"theme\": \"x\"\n}\n";
        std::fs::write(&file, with_slate).unwrap();

        let status = connect_status(AgentKind::T3, &fake, &t3_env(home.path(), &settings));

        let rows: Vec<(&str, bool)> = status.checks.iter().map(|c| (c.id, c.ok)).collect();
        assert_eq!(
            rows,
            [
                ("cli", true),
                ("server", true),
                ("mcp", true),
                ("skills", false)
            ]
        );
        assert_eq!(
            status.checks[1].detail,
            "the T3 Code server answered `t3 thread show`"
        );
        assert_eq!(
            status.checks[2].detail,
            format!("`slate` is in {}", file.display())
        );
        let skills = &status.checks[3];
        assert_eq!(
            skills.detail,
            "sw skills reach T3 Code through Claude Code's plugins, and Claude Code isn't installed"
        );
        let fix = skills.fix.as_ref().unwrap();
        assert_eq!(fix.command, install_command(Os::HERE, AgentKind::Claude));
        assert!(!fix.runnable);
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
                "/opt/homebrew/bin/t3 --version",
                "/opt/homebrew/bin/t3 thread show slate-connect-probe --json"
            ],
            "no claude: no plugin list; detection only reads"
        );
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            with_slate,
            "detection writes nothing"
        );
    }

    #[test]
    fn a_stopped_t3_server_says_to_start_it_and_still_offers_the_mcp_edit() {
        let fake = FakeRunner::default();
        answer(&fake, "--version", 0, "t3 v0.1.17\n");
        answer(
            &fake,
            "show slate-connect-probe --json",
            1,
            "No running T3 Code server uses /home/me/.t3. Start T3 Code, then retry.\n",
        );
        let settings = AgentsSettings::default();
        let home = tempfile::TempDir::new().unwrap();

        let status = connect_status(AgentKind::T3, &fake, &t3_env(home.path(), &settings));

        let rows: Vec<(&str, bool)> = status.checks.iter().map(|c| (c.id, c.ok)).collect();
        assert_eq!(
            rows,
            [
                ("cli", true),
                ("server", false),
                ("mcp", false),
                ("skills", false)
            ]
        );
        let server = &status.checks[1];
        assert_eq!(server.detail, "the T3 Code server isn't running");
        let fix = server.fix.as_ref().unwrap();
        assert_eq!(fix.command, "t3 serve");
        assert!(!fix.runnable, "a long-running server: copy it");
        assert!(fix.note.contains("background service"), "{}", fix.note);
        let mcp_fix = status.checks[2].fix.as_ref().unwrap();
        assert!(mcp_fix.runnable, "the settings.json edit is runnable");
        assert!(mcp_fix.diff.is_some());
    }

    #[test]
    fn the_t3_edit_adds_only_slate_and_backs_the_file_up() {
        let slate = Path::new("/Users/me/.local/bin/slate");
        let with_servers = "{\n  \"mcpServers\": {\n    \"other\": { \"command\": \"x\" }\n  },\n  \"theme\": \"x\"\n}\n";
        let without = "{\n  \"theme\": \"x\"\n}\n";

        let (a, diff) = t3_mcp_edit(with_servers, slate).unwrap();
        let (b, _) = t3_mcp_edit(without, slate).unwrap();
        let (c, _) = t3_mcp_edit("", slate).unwrap();
        let comments = t3_mcp_edit("{ // no\n}", slate);
        let old_shape = t3_mcp_edit(
            "{ \"mcpServers\": { \"slate\": { \"command\": \"x\" } } }",
            slate,
        );
        assert!(
            old_shape.is_err(),
            "an unreadable slate entry is fixed by hand"
        );

        for text in [&a, &b, &c] {
            let v: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(
                v["mcpServers"]["slate"],
                serde_json::json!({ "transport": {
                    "type": "stdio",
                    "command": "/Users/me/.local/bin/slate",
                    "args": ["mcp"]
                } }),
                "T3 Code's own shape for a server"
            );
        }
        let v: serde_json::Value = serde_json::from_str(&a).unwrap();
        assert_eq!(
            v["mcpServers"]["other"],
            serde_json::json!({ "command": "x" })
        );
        assert_eq!(v["theme"], "x");
        assert_eq!(diff.lines().filter(|l| l.starts_with("+ ")).count(), 1);
        assert_eq!(diff.lines().filter(|l| l.starts_with("- ")).count(), 0);
        assert!(comments.is_err());

        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("settings.json");
        std::fs::write(&file, without).unwrap();
        let backup = write_with_backup(&file, &b, 42).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), without);
        assert_eq!(backup.file_name().unwrap(), "settings.json.slate-backup-42");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), b);
    }

    #[test]
    fn t3_skills_are_checked_through_claudes_plugins_when_claude_is_installed() {
        let fake = FakeRunner::default();
        answer(&fake, "--version", 0, "t3 v0.1.17\n");
        answer(
            &fake,
            "show slate-connect-probe --json",
            1,
            "Thread slate-connect-probe is no longer available.\n",
        );
        answer(
            &fake,
            "plugin list --json",
            0,
            "[{\"id\":\"sw@agentic-workflow\"}]\n",
        );
        let settings = AgentsSettings::default();
        let home = tempfile::TempDir::new().unwrap();
        let bin = home.path().join("bin");
        crate::agent::fake::cli_stub(&bin, "claude");
        let mut env = t3_env(home.path(), &settings);
        let path = bin.display().to_string();
        env.path = &path;
        // Quoted on Windows, where the path has backslashes.
        let bin = slate_core::agents::shell_quote(&path)
            .trim_end_matches('\'')
            .to_string();

        let status = connect_status(AgentKind::T3, &fake, &env);

        let skills = status
            .checks
            .iter()
            .find(|c| c.id == "skills")
            .expect("a skills row");
        assert_eq!(skills.label, "sw skills available");
        let ran: Vec<String> = fake
            .outputs
            .lock()
            .unwrap()
            .iter()
            .map(|c| c.to_string())
            .collect();
        assert!(
            ran.iter()
                .any(|c| c.starts_with(&bin) && c.ends_with(" plugin list --json")),
            "{ran:?}"
        );
    }
}

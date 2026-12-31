//! `slate connect`: Settings → Agents → Connect (`crate::agent::connect`)
//! for a computer with no app. It looks at each agent installed here and
//! runs the fixes slate has: its MCP server, its sw skills.

use slate_core::agents::AgentKind;
use slate_core::spaces::SpacesConfig;

use crate::agent::{AgentEnv, ProcessRunner, connect_fix, connect_status, slate_path};

/// Claude Code first: T3 Code gets its skills from it.
const AGENTS: [AgentKind; 3] = [AgentKind::Claude, AgentKind::T3, AgentKind::OpenCode];

/// Connects slate to every agent found, saying each step to `say`. What
/// slate can't fix is said with the command to run; a fix that fails is an
/// error, once the rest are done.
pub fn connect(
    config: &SpacesConfig,
    runner: &dyn ProcessRunner,
    say: &mut dyn FnMut(&str),
) -> Result<(), String> {
    connect_in(config, &AgentEnv::from_config(config), runner, say)
}

fn connect_in(
    config: &SpacesConfig,
    env: &AgentEnv,
    runner: &dyn ProcessRunner,
    say: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let settings = config.load_settings().map_err(|e| e.to_string())?.agents;
    env.sw_plugin
        .refresh()
        .map_err(|e| format!("can't copy slate's skills: {e}"))?;
    let (slate, path) = (slate_path(&env.home), env.child_path());
    let status = |agent| {
        let cli = env.find(&settings, agent);
        connect_status(
            agent,
            runner,
            &env.connect_env(&settings, &slate, &path, cli),
        )
    };
    let (mut found, mut failed) = (false, false);
    for agent in AGENTS {
        if env.find(&settings, agent).is_none() {
            say(&format!("{}: not installed here", agent.label()));
            continue;
        }
        found = true;
        say(&format!("{}:", agent.label()));
        for check in status(agent).checks {
            let Some(fix) = check.fix.filter(|_| !check.ok) else {
                let mark = if check.ok { "ok  " } else { "no  " };
                say(&format!("  {mark}{}: {}", check.label, check.detail));
                continue;
            };
            if !fix.runnable {
                say(&format!("  no  {}: {}", check.label, check.detail));
                say(&format!("      {}: {}", fix.note, fix.command));
                continue;
            }
            match connect_fix(runner, env, &settings, agent, check.id) {
                Ok(()) => say(&format!("  done {}", check.label)),
                Err(e) => {
                    failed = true;
                    say(&format!("  failed {}: {e}", check.label));
                }
            }
        }
    }
    if !found {
        return Err("no agent is installed here: install Claude Code, T3 Code or OpenCode, then run `slate connect` again".to_string());
    }
    if failed {
        return Err("not everything could be connected (see above)".to_string());
    }
    say("Start new agent sessions to use slate in them.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::fake::{FakeRunner, cli_stub};
    use std::path::Path;

    fn env(root: &Path) -> AgentEnv {
        AgentEnv {
            home: root.join("home"),
            path: root.join("bin").display().to_string(),
            extra: Vec::new(),
            sw_plugin: slate_core::sw_plugin::SwPlugin::new(None, root.join("data/.plugin")),
            sw_plugin_error: None,
        }
    }

    fn config(root: &Path) -> SpacesConfig {
        SpacesConfig::new(root.join("config"), root.join("home"))
            .with_cache_root(root.join("cache"))
            .with_data_root(root.join("data"))
    }

    #[test]
    fn t3_code_gets_slate_in_its_settings_and_the_rest_is_said() {
        let dir = tempfile::TempDir::new().unwrap();
        cli_stub(&dir.path().join("bin"), "t3");
        let mut lines = Vec::new();

        connect_in(
            &config(dir.path()),
            &env(dir.path()),
            &FakeRunner::default(),
            &mut |l| lines.push(l.to_string()),
        )
        .unwrap();

        let file = dir.path().join("home/.t3/userdata/settings.json");
        let text = std::fs::read_to_string(file).unwrap();
        let settings: serde_json::Value = serde_json::from_str(&text).unwrap();
        let slate = &settings["mcpServers"]["slate"]["transport"];
        assert_eq!(slate["args"], serde_json::json!(["mcp"]));
        assert_eq!(lines[0], "Claude Code: not installed here");
        assert_eq!(lines[1], "T3 Code:");
        assert!(
            lines.contains(&"  done slate MCP connected".to_string()),
            "{lines:#?}"
        );
        assert!(
            lines.contains(&"OpenCode: not installed here".to_string()),
            "{lines:#?}"
        );
    }

    #[test]
    fn with_no_agent_it_says_so() {
        let dir = tempfile::TempDir::new().unwrap();

        let err = connect_in(
            &config(dir.path()),
            &env(dir.path()),
            &FakeRunner::default(),
            &mut |_| {},
        )
        .unwrap_err();

        assert!(err.starts_with("no agent is installed here"), "{err}");
    }
}

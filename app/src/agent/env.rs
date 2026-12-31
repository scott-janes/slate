//! Where the agents are on this computer ([`AgentEnv`]), the `slate` they
//! are given, and Connect's fixes ([`connect_fix`]), for the app and `slate
//! connect` alike.

use std::path::{Path, PathBuf};

use slate_core::agents::{AgentKind, AgentsSettings};
use slate_core::platform::{Os, split_words};
use slate_core::spaces::SpacesConfig;

use super::*;

/// Where agent CLIs are looked for: the app's `PATH` and the usual folders
/// GUI apps don't have on it.
#[derive(Debug, Clone)]
pub struct AgentEnv {
    pub home: PathBuf,
    /// The app's `PATH`.
    pub path: String,
    pub extra: Vec<PathBuf>,
    /// The sw plugin slate ships and slate's copy of it, the folder agents
    /// are given (`slate_core::sw_plugin`).
    pub sw_plugin: slate_core::sw_plugin::SwPlugin,
    /// Why refreshing the copy failed on start, if it did (Connect says).
    pub sw_plugin_error: Option<String>,
}

/// The repo's `plugin/`: the bundle of a dev build (and of the tests). A
/// release build never falls back to the checkout it was built from.
#[cfg(debug_assertions)]
const REPO_PLUGIN: Option<&str> = Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../plugin"));
#[cfg(not(debug_assertions))]
const REPO_PLUGIN: Option<&str> = None;

/// The sw plugin built into this slate, where each system's installer puts
/// it from the running binary: slate.app's `Contents/Resources/plugin`,
/// `lib/slate/plugin` beside Linux's `bin` (an AppImage's too), `plugin`
/// beside `slate.exe`; else `repo` (the repo's `plugin/`, dev builds only).
/// None when none of them has a `.claude-plugin/plugin.json`.
pub fn bundled_plugin(exe: Option<&Path>, repo: Option<&Path>) -> Option<PathBuf> {
    let bin = exe.and_then(Path::parent);
    let above = bin.and_then(Path::parent);
    [
        above.map(|contents| contents.join("Resources/plugin")),
        above.map(|usr| usr.join("lib/slate/plugin")),
        bin.map(|dir| dir.join("plugin")),
        repo.map(Path::to_path_buf),
    ]
    .into_iter()
    .flatten()
    .find(|dir| dir.join(".claude-plugin/plugin.json").is_file())
}

impl AgentEnv {
    pub fn from_config(config: &SpacesConfig) -> Self {
        let home = config.home().to_path_buf();
        Self {
            extra: slate_core::agents::extra_bin_dirs(&home),
            path: std::env::var("PATH").unwrap_or_default(),
            sw_plugin: slate_core::sw_plugin::SwPlugin::new(
                bundled_plugin(
                    std::env::current_exe().ok().as_deref(),
                    REPO_PLUGIN.map(Path::new),
                ),
                config.dirs().sw_plugin_dir(),
            ),
            sw_plugin_error: None,
            home,
        }
    }

    /// `agent`'s CLI (its template's program), if found.
    pub fn find(&self, settings: &AgentsSettings, agent: AgentKind) -> Option<PathBuf> {
        let program = split_words(&settings.commands(agent).headless)
            .into_iter()
            .next()
            .unwrap_or_else(|| agent.name().to_string());
        slate_core::agents::find_program(&program, &self.path, &self.extra)
    }

    /// WezTerm's CLI, if installed.
    pub fn wezterm(&self) -> Option<PathBuf> {
        slate_core::agents::find_program("wezterm", &self.path, &self.extra)
    }

    /// Where terminal runs open: the one chosen, else WezTerm when it is
    /// installed, else Terminal.
    pub fn terminal(&self, settings: &AgentsSettings) -> slate_core::agents::Terminal {
        settings.terminal_for(Os::HERE, self.wezterm().is_some())
    }

    /// `PATH` for a child.
    pub fn child_path(&self) -> String {
        slate_core::agents::child_path(&self.path, &self.extra)
    }

    /// What Connect's detection and fixes know about this machine.
    pub fn connect_env<'a>(
        &'a self,
        settings: &'a AgentsSettings,
        slate: &'a Path,
        path: &'a str,
        cli: Option<PathBuf>,
    ) -> ConnectEnv<'a> {
        ConnectEnv {
            home: &self.home,
            slate,
            cli,
            settings,
            path,
            extra: self.extra.clone(),
            sw_plugin: self.sw_plugin.clone(),
            copy_error: self.sw_plugin_error.clone(),
        }
    }
}

/// The `slate` to register as an MCP server: `~/.local/bin/slate` (what
/// `make install` links) when it is there, else this binary, or the
/// AppImage it runs from (its own path is gone once slate quits).
pub fn slate_path(home: &std::path::Path) -> PathBuf {
    // On Windows it is a script an MCP client can't start (`launcher`).
    let linked = home.join(".local/bin/slate");
    if Os::HERE != Os::Windows && linked.exists() {
        return linked;
    }
    if let Some(image) = std::env::var_os("APPIMAGE").filter(|i| !i.is_empty()) {
        return PathBuf::from(image);
    }
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("slate"))
}

/// Runs the fix for `agent`'s check `check` ([`Check::id`]), or
/// `skills-reinstall` (the sw row's Reinstall): what Connect's button and
/// `slate connect` do. A check with no fix slate can run is an error.
pub fn connect_fix(
    runner: &dyn ProcessRunner,
    env: &AgentEnv,
    settings: &AgentsSettings,
    agent: AgentKind,
    check: &str,
) -> Result<(), String> {
    let slate = slate_path(&env.home);
    let path = env.child_path();
    let now = slate_core::presence::now_seconds();
    match (agent, check) {
        (AgentKind::Claude, "mcp") => {
            let cli = env
                .find(settings, agent)
                .ok_or("Claude Code isn't installed")?;
            let mut add = claude_mcp_add(&cli, &slate);
            add.env = vec![("PATH".to_string(), path)];
            let (code, out) = runner.output(&add)?;
            if code != 0 {
                return Err(format!("`{add}` failed: {}", out.trim()));
            }
            Ok(())
        }
        (AgentKind::OpenCode, "mcp") => {
            let file = opencode_config(&env.home);
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let (new, _) = opencode_mcp_edit(&text, &slate)?;
            write_with_backup(&file, &new, now).map(drop)
        }
        (AgentKind::T3, "mcp") => {
            let file = t3_config(&env.home);
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let (new, _) = t3_mcp_edit(&text, &slate)?;
            write_with_backup(&file, &new, now).map(drop)
        }
        (AgentKind::Claude | AgentKind::T3, "skills" | "skills-reinstall") => {
            let claude = match agent {
                AgentKind::Claude => env.find(settings, agent),
                // T3 Code's skills are Claude Code's plugins: same fix.
                _ => slate_core::agents::find_program("claude", &env.path, &env.extra),
            }
            .ok_or("Claude Code isn't installed")?;
            let connect = env.connect_env(settings, &slate, &path, Some(claude.clone()));
            if check == "skills" {
                sw_fix(runner, &claude, &connect)
            } else {
                sw_reinstall(runner, &claude, &connect)
            }
        }
        _ => Err(format!(
            "slate can't fix `{check}` for {}: copy the command shown",
            agent.label()
        )),
    }
}

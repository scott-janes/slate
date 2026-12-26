//! The sw plugin in Claude Code: what `claude plugin list --json` says is
//! installed, Connect's "sw skills available" row, and its Install, which
//! registers slate's copy of the plugin (`slate_core::sw_plugin`) as the
//! `slate` marketplace and installs `sw@slate` from it.
//!
//! `claude plugin marketplace add` repoints a `slate` marketplace that
//! already points elsewhere (the repo's `plugin/`, say), keeping what was
//! installed from it, and `plugin install` of an installed plugin is a
//! no-op: so Install only has to uninstall the old `sw@agentic-workflow`
//! (which fails when it isn't installed in that scope) before them.

use std::path::{Path, PathBuf};

use slate_core::agents::CommandLine;

use super::*;

/// The plugin slate ships, as Claude Code names it.
pub const SW_SLATE: &str = "sw@slate";
/// The plugin from the retired agentic-workflow marketplace.
pub const SW_OLD: &str = "sw@agentic-workflow";

/// What `claude plugin list --json` says about the sw plugin.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SwInstalled {
    /// `sw@slate`, when installed: its version and the folder it loads from
    /// (`readFromFolder`, for a folder marketplace).
    pub slate: Option<(String, Option<PathBuf>)>,
    /// The scopes the old `sw@agentic-workflow` is installed in.
    pub old: Vec<String>,
}

/// Reads `claude plugin list --json` (an array of `{id, version, scope,
/// readFromFolder?, …}`).
pub fn sw_installed(json: &str) -> Result<SwInstalled, String> {
    let list: Vec<serde_json::Value> = serde_json::from_str(json)
        .map_err(|e| format!("`claude plugin list --json` isn't a list: {e}"))?;
    let mut found = SwInstalled::default();
    for plugin in &list {
        match plugin["id"].as_str() {
            Some(SW_SLATE) => {
                found.slate = Some((
                    plugin["version"].as_str().unwrap_or("unknown").to_string(),
                    plugin["readFromFolder"].as_str().map(PathBuf::from),
                ))
            }
            Some(SW_OLD) => found
                .old
                .push(plugin["scope"].as_str().unwrap_or("user").to_string()),
            _ => {}
        }
    }
    Ok(found)
}

/// Whether `a` and `b` are the same folder.
fn same_dir(a: &Path, b: &Path) -> bool {
    a == b
        || matches!(
            (a.canonicalize(), b.canonicalize()),
            (Ok(a), Ok(b)) if a == b
        )
}

/// What Install runs, in order: the old plugin uninstalled from each scope
/// it is in, slate's copy added as the `slate` marketplace (repointing one
/// that is elsewhere), then `sw@slate` installed.
pub fn sw_install_commands(cli: &Path, env: &ConnectEnv, found: &SwInstalled) -> Vec<CommandLine> {
    let copy = env.sw_plugin.copy_dir().display().to_string();
    let mut commands: Vec<CommandLine> = found
        .old
        .iter()
        .map(|scope| plain(cli, &["plugin", "uninstall", SW_OLD, "--scope", scope], env))
        .collect();
    commands.push(plain(cli, &["plugin", "marketplace", "add", &copy], env));
    commands.push(plain(cli, &["plugin", "install", SW_SLATE], env));
    commands
}

/// Connect's "sw skills available" row for Claude Code, from what
/// `claude plugin list --json` answered. Ok only when `sw@slate` loads from
/// slate's copy and the old plugin is gone; otherwise the fix is Install.
pub fn sw_check(cli: &Path, env: &ConnectEnv, listed: Result<(i32, String), String>) -> Check {
    let found = match listed {
        Ok((0, out)) => sw_installed(&out),
        Ok((_, out)) => Err(format!("`claude plugin list` failed: {}", out.trim())),
        Err(e) => Err(e),
    };
    let (ok, detail, found) = match found {
        Err(e) => (false, e, SwInstalled::default()),
        Ok(found) => {
            let copy = env.sw_plugin.copy_dir();
            let detail = match (&found.slate, found.old.is_empty()) {
                (Some((_, Some(from))), _) if !same_dir(from, copy) => {
                    format!("{SW_SLATE} loads from {}, not slate's copy", from.display())
                }
                (Some((version, _)), true) => format!("{SW_SLATE} {version} is installed"),
                (Some(_), false) => {
                    format!("the old {SW_OLD} is installed too: /sw: commands would load twice")
                }
                (None, false) => format!("only the old {SW_OLD} is installed"),
                (None, true) => "the sw plugin isn't installed".to_string(),
            };
            let ok = found.old.is_empty()
                && matches!(&found.slate, Some((_, from)) if from.as_deref().is_none_or(|f| same_dir(f, copy)));
            (ok, detail, found)
        }
    };
    Check {
        id: "skills",
        label: "sw skills available",
        ok,
        detail,
        fix: (!ok).then(|| Fix {
            command: sw_install_commands(cli, env, &found)
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
            runnable: true,
            diff: None,
            note: "Install: slate copies its sw plugin first, then runs these. Restart open Claude sessions to load the /sw: commands.".to_string(),
        }),
    }
}

/// Install: refreshes slate's copy, reads what is installed now, then runs
/// [`sw_install_commands`] in order, stopping at the first that fails (the
/// error names it, with its output).
pub fn sw_install(runner: &dyn ProcessRunner, cli: &Path, env: &ConnectEnv) -> Result<(), String> {
    env.sw_plugin.refresh().map_err(|e| {
        format!(
            "slate couldn't copy its sw plugin to {}: {e}",
            env.sw_plugin.copy_dir().display()
        )
    })?;
    let found = match runner.output(&plain(cli, &["plugin", "list", "--json"], env))? {
        (0, out) => sw_installed(&out)?,
        (_, out) => return Err(format!("`claude plugin list` failed: {}", out.trim())),
    };
    for command in sw_install_commands(cli, env, &found) {
        let (code, out) = runner.output(&command)?;
        if code != 0 {
            return Err(format!("`{command}` failed: {}", out.trim()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::fake::FakeRunner;
    use slate_core::agents::AgentsSettings;
    use slate_core::sw_plugin::SwPlugin;

    const CLI: &str = "/opt/homebrew/bin/claude";

    /// A Connect env whose copy is `<root>/data/.plugin`, bundled from
    /// `<root>/bundle` (version 0.1.0).
    fn env<'a>(root: &'a Path, settings: &'a AgentsSettings) -> ConnectEnv<'a> {
        let bundle = root.join("bundle");
        std::fs::create_dir_all(bundle.join(".claude-plugin")).unwrap();
        std::fs::create_dir_all(bundle.join("skills/grill")).unwrap();
        std::fs::write(
            bundle.join(".claude-plugin/plugin.json"),
            "{ \"name\": \"sw\", \"version\": \"0.1.0\" }",
        )
        .unwrap();
        std::fs::write(bundle.join("skills/grill/SKILL.md"), "grill").unwrap();
        ConnectEnv {
            home: root,
            slate: Path::new("/Users/me/.local/bin/slate"),
            cli: Some(PathBuf::from(CLI)),
            settings,
            path: "/usr/bin",
            sw_plugin: SwPlugin::new(Some(bundle), root.join("data/.plugin")),
            copy_error: None,
        }
    }

    fn listing(fake: &FakeRunner, json: &str) {
        fake.answers
            .lock()
            .unwrap()
            .insert("plugin list --json".into(), (0, json.into()));
    }

    fn ran(fake: &FakeRunner) -> Vec<String> {
        fake.outputs
            .lock()
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn reads_sw_at_slate_and_the_old_plugin_from_plugin_list() {
        let json = r#"[
            {"id":"sw@slate","version":"0.1.0","scope":"user","enabled":true,"readFromFolder":"/data/.plugin","folderVersion":"0.1.0"},
            {"id":"sw@agentic-workflow","version":"0.3.0","scope":"project"},
            {"id":"cc-plugin-verbs@builtin","version":"unknown","scope":"user"}
        ]"#;

        assert_eq!(
            sw_installed(json).unwrap(),
            SwInstalled {
                slate: Some(("0.1.0".into(), Some(PathBuf::from("/data/.plugin")))),
                old: vec!["project".into()],
            }
        );
        assert_eq!(sw_installed("[]").unwrap(), SwInstalled::default());
        assert!(sw_installed("No plugins").is_err());
    }

    #[test]
    fn not_installed_and_old_only_both_offer_a_runnable_install() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let copy = root.path().join("data/.plugin");
        let check = |json: &str| sw_check(Path::new(CLI), &env, Ok((0, json.into())));

        let none = check("[]");
        let old = check(r#"[{"id":"sw@agentic-workflow","version":"0.3.0","scope":"user"}]"#);

        assert!(!none.ok);
        assert_eq!(none.detail, "the sw plugin isn't installed");
        let fix = none.fix.unwrap();
        assert!(fix.runnable);
        assert_eq!(
            fix.command,
            format!(
                "{CLI} plugin marketplace add {}\n{CLI} plugin install sw@slate",
                copy.display()
            )
        );
        assert!(
            fix.note.contains("Restart open Claude sessions"),
            "{}",
            fix.note
        );
        assert!(!old.ok);
        assert_eq!(old.detail, "only the old sw@agentic-workflow is installed");
        assert_eq!(
            old.fix.unwrap().command,
            format!(
                "{CLI} plugin uninstall sw@agentic-workflow --scope user\n{CLI} plugin marketplace add {}\n{CLI} plugin install sw@slate",
                copy.display()
            )
        );
    }

    #[test]
    fn sw_at_slate_from_slates_copy_is_ok_and_from_elsewhere_is_not() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let copy = root.path().join("data/.plugin");
        let from = |folder: &Path| {
            format!(
                r#"[{{"id":"sw@slate","version":"0.1.0","scope":"user","readFromFolder":"{}"}}]"#,
                folder.display()
            )
        };

        let ours = sw_check(Path::new(CLI), &env, Ok((0, from(&copy))));
        let repo = sw_check(
            Path::new(CLI),
            &env,
            Ok((0, from(Path::new("/Users/me/git/slate/plugin")))),
        );

        assert!(ours.ok);
        assert_eq!(ours.detail, "sw@slate 0.1.0 is installed");
        assert_eq!(ours.fix, None);
        assert!(!repo.ok);
        assert_eq!(
            repo.detail,
            "sw@slate loads from /Users/me/git/slate/plugin, not slate's copy"
        );
        assert!(
            repo.fix
                .unwrap()
                .command
                .contains(&format!("plugin marketplace add {}", copy.display()))
        );
    }

    #[test]
    fn install_refreshes_the_copy_then_runs_the_commands_in_order() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let copy = root.path().join("data/.plugin");
        let fake = FakeRunner::default();
        listing(
            &fake,
            r#"[{"id":"sw@agentic-workflow","version":"0.3.0","scope":"user"}]"#,
        );

        sw_install(&fake, Path::new(CLI), &env).unwrap();

        assert!(
            copy.join("skills/grill/SKILL.md").is_file(),
            "the copy is made first"
        );
        assert_eq!(
            ran(&fake),
            [
                format!("{CLI} plugin list --json"),
                format!("{CLI} plugin uninstall sw@agentic-workflow --scope user"),
                format!("{CLI} plugin marketplace add {}", copy.display()),
                format!("{CLI} plugin install sw@slate"),
            ]
        );
    }

    #[test]
    fn install_skips_the_uninstall_when_the_old_plugin_is_not_there() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let fake = FakeRunner::default();
        listing(&fake, "[]");

        sw_install(&fake, Path::new(CLI), &env).unwrap();

        assert!(
            !ran(&fake).iter().any(|c| c.contains("uninstall")),
            "{:?}",
            ran(&fake)
        );
    }

    #[test]
    fn a_failing_command_stops_install_and_says_which() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let copy = root.path().join("data/.plugin");
        let fake = FakeRunner::default();
        listing(&fake, "[]");
        fake.answers.lock().unwrap().insert(
            format!("marketplace add {}", copy.display()),
            (1, "✘ Failed to add marketplace\n".into()),
        );

        let err = sw_install(&fake, Path::new(CLI), &env).unwrap_err();

        assert_eq!(
            err,
            format!(
                "`{CLI} plugin marketplace add {}` failed: ✘ Failed to add marketplace",
                copy.display()
            )
        );
        assert!(
            !ran(&fake).iter().any(|c| c.ends_with("install sw@slate")),
            "nothing runs after the failure"
        );
    }
}

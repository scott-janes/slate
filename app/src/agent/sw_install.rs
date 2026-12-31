//! The sw plugin in Claude Code: what `claude plugin list --json` says is
//! installed, Connect's "sw skills available" row and its fix (`sw_fix`):
//! **Install**, which registers slate's copy of the plugin
//! (`slate_core::sw_plugin`) as the `slate` marketplace and installs
//! `sw@slate` from it, or **Update**, when only the version differs from
//! the one slate carries; **Reinstall** (`sw_reinstall`), which copies the
//! plugin over slate's copy whatever the versions, then runs Update (or the
//! fix the row needs); and what slate says on start (`sw_start_notice`,
//! only ever about an Update, as the row would offer it).
//!
//! What the real CLI does (Claude Code 2.1.352): `plugin marketplace add`
//! repoints a `slate` marketplace that already points elsewhere (the repo's
//! `plugin/`, say), keeping what was installed from it (`marketplace remove`
//! would uninstall it and delete its data); `plugin install` of an
//! installed plugin is a no-op; `plugin uninstall` fails when the plugin
//! isn't installed in that scope, and a project-scope install (listed from
//! anywhere, with its `projectPath`) uninstalls only from its project
//! folder. So Install uninstalls the old `sw@agentic-workflow` where it is,
//! then adds and installs. After the copy's `plugin.json` version changes,
//! `plugin list` keeps the old `version` until `plugin marketplace update
//! slate` and `plugin update sw@slate` have run: Update is those two.

use std::path::{Path, PathBuf};

use slate_core::agents::CommandLine;

use super::*;

/// The plugin slate ships, as Claude Code names it.
pub const SW_SLATE: &str = "sw@slate";
/// The plugin from the retired agentic-workflow marketplace.
pub const SW_OLD: &str = "sw@agentic-workflow";

/// `sw@slate` as installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwSlate {
    /// None when the listing gives none (or `unknown`).
    pub version: Option<String>,
    /// The folder it loads from (`readFromFolder`, for a folder marketplace).
    pub from: Option<PathBuf>,
}

/// One install of the old `sw@agentic-workflow`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldInstall {
    /// `user`, `project` or `local`.
    pub scope: String,
    /// The project it is installed in (`projectPath`), for project and
    /// local scope.
    pub project: Option<PathBuf>,
}

/// What `claude plugin list --json` says about the sw plugin.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SwInstalled {
    pub slate: Option<SwSlate>,
    /// The old plugin's installs slate can remove (managed ones it can't
    /// are left out).
    pub old: Vec<OldInstall>,
}

/// Reads `claude plugin list --json` (an array of `{id, version, scope,
/// readFromFolder?, projectPath?, …}`).
pub fn sw_installed(json: &str) -> Result<SwInstalled, String> {
    let list: Vec<serde_json::Value> = serde_json::from_str(json)
        .map_err(|e| format!("`claude plugin list --json` isn't a list: {e}"))?;
    let mut found = SwInstalled::default();
    for plugin in &list {
        let scope = plugin["scope"].as_str().unwrap_or("user");
        match plugin["id"].as_str() {
            Some(SW_SLATE) => {
                found.slate = Some(SwSlate {
                    version: plugin["version"]
                        .as_str()
                        .filter(|v| *v != "unknown")
                        .map(str::to_string),
                    from: plugin["readFromFolder"].as_str().map(PathBuf::from),
                })
            }
            Some(SW_OLD) if scope != "managed" => found.old.push(OldInstall {
                scope: scope.to_string(),
                project: plugin["projectPath"].as_str().map(PathBuf::from),
            }),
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
/// it is in (from its project folder, for a project install), slate's copy
/// added as the `slate` marketplace (repointing one that is elsewhere),
/// then `sw@slate` installed.
pub fn sw_install_commands(cli: &Path, env: &ConnectEnv, found: &SwInstalled) -> Vec<CommandLine> {
    let copy = env.sw_plugin.copy_dir().display().to_string();
    let mut commands: Vec<CommandLine> = found
        .old
        .iter()
        .map(|old| {
            let mut line = plain(
                cli,
                &["plugin", "uninstall", SW_OLD, "--scope", &old.scope],
                env,
            );
            if let Some(project) = &old.project {
                line.cwd = project.clone();
            }
            line
        })
        .collect();
    commands.push(plain(cli, &["plugin", "marketplace", "add", &copy], env));
    commands.push(plain(cli, &["plugin", "install", SW_SLATE], env));
    commands
}

/// `command` as the fix shows it: with `cd <folder> &&` when it runs
/// somewhere other than home.
fn shown(command: &CommandLine, env: &ConnectEnv) -> String {
    if command.cwd == env.home {
        command.to_string()
    } else {
        format!(
            "cd {} && {command}",
            slate_core::agents::shell_quote(&command.cwd.display().to_string())
        )
    }
}

/// What the sw row's fix does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SwAction {
    Install,
    Update,
}

/// The sw row's state: the fix it needs (None when ok) and what it says.
fn assess(env: &ConnectEnv, found: &SwInstalled) -> (Option<SwAction>, String) {
    let copy = env.sw_plugin.copy_dir();
    let foreign = found
        .slate
        .as_ref()
        .and_then(|s| s.from.as_deref())
        .filter(|from| !same_dir(from, copy));
    match (&found.slate, foreign, found.old.is_empty()) {
        (Some(_), Some(from), _) => (
            Some(SwAction::Install),
            format!("{SW_SLATE} loads from {}, not slate's copy", from.display()),
        ),
        (Some(_), None, false) => (
            Some(SwAction::Install),
            format!("the old {SW_OLD} is installed too: /sw: commands would load twice"),
        ),
        (Some(slate), None, true) => match (&slate.version, env.sw_plugin.version()) {
            (Some(version), Some(carries)) if *version != carries => (
                Some(SwAction::Update),
                format!("sw {version} installed, slate carries {carries}"),
            ),
            (Some(version), _) => (None, format!("{SW_SLATE} {version} is installed")),
            (None, _) => (None, format!("{SW_SLATE} is installed")),
        },
        (None, _, false) => (
            Some(SwAction::Install),
            format!("only the old {SW_OLD} is installed"),
        ),
        (None, _, true) => (
            Some(SwAction::Install),
            "the sw plugin isn't installed".to_string(),
        ),
    }
}

/// What `action` runs: [`sw_install_commands`], or for Update the `slate`
/// marketplace re-read and `sw@slate` updated to the copy's version.
fn commands(
    action: SwAction,
    cli: &Path,
    env: &ConnectEnv,
    found: &SwInstalled,
) -> Vec<CommandLine> {
    match action {
        SwAction::Install => sw_install_commands(cli, env, found),
        SwAction::Update => vec![
            plain(cli, &["plugin", "marketplace", "update", "slate"], env),
            plain(cli, &["plugin", "update", SW_SLATE], env),
        ],
    }
}

/// Connect's "sw skills available" row for Claude Code, from what
/// `claude plugin list --json` answered. Ok only when `sw@slate` is
/// installed at the version slate carries, from slate's copy when it loads
/// from a folder, and the old plugin is gone. Otherwise the fix is Install,
/// or Update when only the version differs.
pub fn sw_check(cli: &Path, env: &ConnectEnv, listed: Result<(i32, String), String>) -> Check {
    let found = match listed {
        Ok((0, out)) => sw_installed(&out),
        Ok((_, out)) => Err(format!("`claude plugin list` failed: {}", out.trim())),
        Err(e) => Err(e),
    };
    let (action, detail, found) = match found {
        Err(e) => (Some(SwAction::Install), e, SwInstalled::default()),
        Ok(found) => {
            let (action, detail) = assess(env, &found);
            (action, detail, found)
        }
    };
    Check {
        id: "skills",
        label: "sw skills available",
        ok: action.is_none(),
        detail,
        fix: action.map(|action| Fix {
            command: commands(action, cli, env, &found)
                .iter()
                .map(|c| shown(c, env))
                .collect::<Vec<_>>()
                .join("\n"),
            runnable: true,
            diff: None,
            note: match action {
                SwAction::Install => "Install: slate copies its sw plugin first and reads what is installed again, then runs these. Restart open Claude sessions to load the /sw: commands.",
                SwAction::Update => "Update: slate refreshes its copy of the sw plugin first, then runs these. Restart open Claude sessions to load the new skills.",
            }
            .to_string(),
        }),
    }
}

/// The sw row's fix: refreshes slate's copy, reads what is installed now,
/// then runs Install's or Update's commands in order, stopping at the
/// first that fails (the error names it, with its output). Nothing to do
/// is Ok.
pub fn sw_fix(runner: &dyn ProcessRunner, cli: &Path, env: &ConnectEnv) -> Result<(), String> {
    fix_with(runner, cli, env, false)
}

/// Connect's Reinstall on the sw row: copies slate's sw plugin over its
/// copy whatever the versions (so skills edited without a version bump
/// arrive), then runs the fix the row needs, or Update when it needs none.
pub fn sw_reinstall(
    runner: &dyn ProcessRunner,
    cli: &Path,
    env: &ConnectEnv,
) -> Result<(), String> {
    fix_with(runner, cli, env, true)
}

/// [`sw_fix`], or with `reinstall` [`sw_reinstall`].
fn fix_with(
    runner: &dyn ProcessRunner,
    cli: &Path,
    env: &ConnectEnv,
    reinstall: bool,
) -> Result<(), String> {
    let copy = env.sw_plugin.copy_dir();
    let copied = if reinstall {
        env.sw_plugin.reinstall()
    } else {
        env.sw_plugin.refresh()
    };
    copied.map_err(|e| {
        format!(
            "slate couldn't copy its sw plugin to {}: {e}",
            copy.display()
        )
    })?;
    if env.sw_plugin.skills().is_none() {
        return Err(format!(
            "slate has no copy of its sw plugin to install ({} is missing): reinstall slate",
            copy.display()
        ));
    }
    let found = match runner.output(&plain(cli, &["plugin", "list", "--json"], env))? {
        (0, out) => sw_installed(&out)?,
        (_, out) => return Err(format!("`claude plugin list` failed: {}", out.trim())),
    };
    let action = match assess(env, &found).0 {
        Some(action) => action,
        None if reinstall => SwAction::Update,
        None => return Ok(()),
    };
    for command in commands(action, cli, env, &found) {
        let (code, out) = runner.output(&command)?;
        if code != 0 {
            return Err(format!("`{}` failed: {}", shown(&command, env), out.trim()));
        }
    }
    Ok(())
}

/// What slate says on start about the sw plugin in Claude Code: only that
/// `sw@slate` is at another version than slate carries, when the row's fix
/// would be Update (pointing at it). Not installed, from elsewhere or
/// beside the old plugin (Connect shows Install), no CLI, or a failed
/// listing say nothing.
pub fn sw_start_notice(runner: &dyn ProcessRunner, env: &ConnectEnv) -> Option<String> {
    let cli = env.cli.as_deref()?;
    let (0, out) = runner
        .output(&plain(cli, &["plugin", "list", "--json"], env))
        .ok()?
    else {
        return None;
    };
    let found = sw_installed(&out).ok()?;
    if assess(env, &found).0 != Some(SwAction::Update) {
        return None;
    }
    let installed = found.slate?.version?;
    let carries = env.sw_plugin.version()?;
    Some(format!(
        "sw plugin {installed} installed, slate carries {carries}: Settings → Agents → Update"
    ))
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
            extra: Vec::new(),
            sw_plugin: SwPlugin::new(Some(bundle), root.join("data/.plugin")),
            copy_error: None,
        }
    }

    /// `path` as it is in a command slate shows or runs.
    fn quoted(path: &Path) -> String {
        slate_core::agents::shell_quote(&path.display().to_string())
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
                slate: Some(SwSlate {
                    version: Some("0.1.0".into()),
                    from: Some(PathBuf::from("/data/.plugin")),
                }),
                old: vec![OldInstall {
                    scope: "project".into(),
                    project: None,
                }],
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
                quoted(&copy)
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
                quoted(&copy)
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
                r#"[{{"id":"sw@slate","version":"0.1.0","scope":"user","readFromFolder":{:?}}}]"#,
                folder.display().to_string()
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
                .contains(&format!("plugin marketplace add {}", quoted(&copy)))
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

        sw_fix(&fake, Path::new(CLI), &env).unwrap();

        assert!(
            copy.join("skills/grill/SKILL.md").is_file(),
            "the copy is made first"
        );
        assert_eq!(
            ran(&fake),
            [
                format!("{CLI} plugin list --json"),
                format!("{CLI} plugin uninstall sw@agentic-workflow --scope user"),
                format!("{CLI} plugin marketplace add {}", quoted(&copy)),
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

        sw_fix(&fake, Path::new(CLI), &env).unwrap();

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
            format!("marketplace add {}", quoted(&copy)),
            (1, "✘ Failed to add marketplace\n".into()),
        );

        let err = sw_fix(&fake, Path::new(CLI), &env).unwrap_err();

        assert_eq!(
            err,
            format!(
                "`{CLI} plugin marketplace add {}` failed: ✘ Failed to add marketplace",
                quoted(&copy)
            )
        );
        assert!(
            !ran(&fake).iter().any(|c| c.ends_with("install sw@slate")),
            "nothing runs after the failure"
        );
    }

    #[test]
    fn a_project_install_of_the_old_plugin_is_uninstalled_from_its_project() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let json = r#"[
            {"id":"sw@agentic-workflow","version":"0.3.0","scope":"project","projectPath":"/Users/me/work/app"},
            {"id":"sw@agentic-workflow","version":"0.3.0","scope":"managed"}
        ]"#;
        let fake = FakeRunner::default();
        listing(&fake, json);

        let fix = sw_check(Path::new(CLI), &env, Ok((0, json.into())))
            .fix
            .unwrap();
        sw_fix(&fake, Path::new(CLI), &env).unwrap();

        assert_eq!(
            fix.command.lines().next().unwrap(),
            format!(
                "cd /Users/me/work/app && {CLI} plugin uninstall sw@agentic-workflow --scope project"
            ),
            "a managed install can't be removed, so it isn't tried"
        );
        let uninstall = fake.outputs.lock().unwrap()[1].clone();
        assert_eq!(uninstall.cwd, PathBuf::from("/Users/me/work/app"));
        assert_eq!(ran(&fake).len(), 4, "{:?}", ran(&fake));
    }

    #[test]
    fn rows_for_both_plugins_a_failed_list_and_a_non_folder_install() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let check = |listed: Result<(i32, String), String>| sw_check(Path::new(CLI), &env, listed);

        let both = check(Ok((
            0,
            r#"[{"id":"sw@slate","version":"0.1.0","scope":"user"},{"id":"sw@agentic-workflow","version":"0.3.0","scope":"user"}]"#.into(),
        )));
        let failed = check(Ok((1, "Error: not logged in\n".into())));
        let unfolded = check(Ok((
            0,
            r#"[{"id":"sw@slate","version":"0.1.0","scope":"user"}]"#.into(),
        )));

        assert!(!both.ok);
        assert_eq!(
            both.detail,
            "the old sw@agentic-workflow is installed too: /sw: commands would load twice"
        );
        assert!(!failed.ok);
        assert_eq!(
            failed.detail,
            "`claude plugin list` failed: Error: not logged in"
        );
        assert!(failed.fix.unwrap().runnable);
        assert!(
            unfolded.ok,
            "no readFromFolder: nothing says it's elsewhere"
        );
    }

    #[test]
    fn install_with_no_copy_says_so_and_runs_nothing() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let mut env = env(root.path(), &settings);
        env.sw_plugin = SwPlugin::new(None, root.path().join("data/.plugin"));
        let fake = FakeRunner::default();

        let err = sw_fix(&fake, Path::new(CLI), &env).unwrap_err();

        assert_eq!(
            err,
            format!(
                "slate has no copy of its sw plugin to install ({} is missing): reinstall slate",
                root.path().join("data/.plugin").display()
            )
        );
        assert!(ran(&fake).is_empty());
    }

    /// `sw@slate` at `version`, loading from `root`'s copy.
    fn ours(root: &Path, version: &str) -> String {
        format!(
            r#"[{{"id":"sw@slate","version":"{version}","scope":"user","readFromFolder":{:?}}}]"#,
            root.join("data/.plugin").display().to_string()
        )
    }

    #[test]
    fn another_version_offers_update_and_the_bundled_one_is_ok() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);

        let old = sw_check(Path::new(CLI), &env, Ok((0, ours(root.path(), "0.0.9"))));
        let same = sw_check(Path::new(CLI), &env, Ok((0, ours(root.path(), "0.1.0"))));

        assert!(!old.ok);
        assert_eq!(old.detail, "sw 0.0.9 installed, slate carries 0.1.0");
        let fix = old.fix.unwrap();
        assert!(fix.runnable);
        assert_eq!(
            fix.command,
            format!("{CLI} plugin marketplace update slate\n{CLI} plugin update sw@slate")
        );
        assert!(fix.note.starts_with("Update:"), "{}", fix.note);
        assert!(
            fix.note.contains("Restart open Claude sessions"),
            "{}",
            fix.note
        );
        assert!(same.ok, "{same:?}");
    }

    #[test]
    fn update_refreshes_the_copy_then_updates_the_marketplace_and_the_plugin() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let fake = FakeRunner::default();
        listing(&fake, &ours(root.path(), "0.0.9"));

        sw_fix(&fake, Path::new(CLI), &env).unwrap();

        assert!(
            root.path()
                .join("data/.plugin/skills/grill/SKILL.md")
                .is_file()
        );
        assert_eq!(
            ran(&fake),
            [
                format!("{CLI} plugin list --json"),
                format!("{CLI} plugin marketplace update slate"),
                format!("{CLI} plugin update sw@slate"),
            ]
        );
    }

    #[test]
    fn reinstall_recopies_at_the_same_version_then_updates_the_plugin() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let skill = root.path().join("data/.plugin/skills/grill/SKILL.md");
        env.sw_plugin.refresh().unwrap();
        // The bundle's skill edited without a version bump.
        std::fs::write(
            root.path().join("bundle/skills/grill/SKILL.md"),
            "grill edited",
        )
        .unwrap();
        let fake = FakeRunner::default();
        listing(&fake, &ours(root.path(), "0.1.0"));

        sw_reinstall(&fake, Path::new(CLI), &env).unwrap();

        assert_eq!(std::fs::read_to_string(&skill).unwrap(), "grill edited");
        assert_eq!(
            ran(&fake),
            [
                format!("{CLI} plugin list --json"),
                format!("{CLI} plugin marketplace update slate"),
                format!("{CLI} plugin update sw@slate"),
            ]
        );
    }

    #[test]
    fn reinstall_when_not_installed_installs() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let fake = FakeRunner::default();
        listing(&fake, "[]");

        sw_reinstall(&fake, Path::new(CLI), &env).unwrap();

        let ran = ran(&fake);
        assert!(
            ran.iter().any(|c| c.contains("plugin install sw@slate")),
            "{ran:?}"
        );
    }

    #[test]
    fn a_failing_update_step_stops_it_and_says_which() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let fake = FakeRunner::default();
        listing(&fake, &ours(root.path(), "0.0.9"));
        fake.answers.lock().unwrap().insert(
            "marketplace update slate".into(),
            (1, "✘ Marketplace not found\n".into()),
        );

        let err = sw_fix(&fake, Path::new(CLI), &env).unwrap_err();

        assert_eq!(
            err,
            format!("`{CLI} plugin marketplace update slate` failed: ✘ Marketplace not found")
        );
        assert!(!ran(&fake).iter().any(|c| c.ends_with("update sw@slate")));
    }

    #[test]
    fn the_start_notice_is_only_for_another_version() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let notice = |json: &str| {
            let fake = FakeRunner::default();
            listing(&fake, json);
            sw_start_notice(&fake, &env)
        };

        assert_eq!(
            notice(&ours(root.path(), "0.0.9")),
            Some(
                "sw plugin 0.0.9 installed, slate carries 0.1.0: Settings → Agents → Update"
                    .to_string()
            )
        );
        assert_eq!(notice(&ours(root.path(), "0.1.0")), None);
        assert_eq!(
            notice("[]"),
            None,
            "not installed: Connect says so, no toast"
        );
        let foreign = r#"[{"id":"sw@slate","version":"0.0.9","scope":"user","readFromFolder":"/Users/me/git/slate/plugin"}]"#;
        assert_eq!(
            notice(foreign),
            None,
            "Connect offers Install there, not Update"
        );
        let mut no_cli = super::tests::env(root.path(), &settings);
        no_cli.cli = None;
        assert_eq!(sw_start_notice(&FakeRunner::default(), &no_cli), None);
    }

    #[test]
    fn the_fix_with_nothing_to_do_only_looks() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);
        let fake = FakeRunner::default();
        listing(&fake, &ours(root.path(), "0.1.0"));

        sw_fix(&fake, Path::new(CLI), &env).unwrap();

        assert_eq!(ran(&fake), [format!("{CLI} plugin list --json")]);
    }

    #[test]
    fn a_listing_with_no_version_offers_no_update() {
        let root = tempfile::TempDir::new().unwrap();
        let settings = AgentsSettings::default();
        let env = env(root.path(), &settings);

        let row = sw_check(Path::new(CLI), &env, Ok((0, ours(root.path(), "unknown"))));

        assert!(row.ok, "{row:?}");
        assert_eq!(row.detail, "sw@slate is installed");
    }
}

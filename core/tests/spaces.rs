//! Spaces config through slate-core's public API, on temp dirs only.

mod support;

use std::path::PathBuf;

use slate_core::spaces::{McpAccess, SpacesConfig};
use support::TempSpace;

fn env() -> TempSpace {
    TempSpace::empty()
}

fn config(env: &TempSpace) -> SpacesConfig {
    env.config()
}

#[test]
fn without_a_config_file_chalk_in_home_is_the_only_and_default_space() {
    let env = env();

    let spaces = config(&env).load().unwrap();

    let names: Vec<&str> = spaces.list().iter().map(|s| s.name()).collect();
    assert_eq!(names, ["chalk"]);
    assert_eq!(spaces.default_space().name(), "chalk");
    assert_eq!(spaces.default_space().path(), env.home().join("chalk"));
    assert!(
        !env.config_dir().exists(),
        "loading must not create the config dir"
    );
}

fn write_config(env: &TempSpace, toml: &str) {
    std::fs::create_dir_all(env.config_dir()).unwrap();
    std::fs::write(env.config_dir().join("config.toml"), toml).unwrap();
}

#[test]
fn reads_spaces_from_config_toml_with_the_flagged_default() {
    let env = env();
    write_config(
        &env,
        r#"
[[space]]
name = "chalk"
path = "~/chalk"

[[space]]
name = "work"
path = "/Volumes/work/notes"
default = true
"#,
    );

    let spaces = config(&env).load().unwrap();

    let listed: Vec<(&str, PathBuf, bool)> = spaces
        .list()
        .iter()
        .map(|s| (s.name(), s.path().to_path_buf(), s.is_default()))
        .collect();
    assert_eq!(
        listed,
        [
            ("chalk", env.home().join("chalk"), false),
            ("work", PathBuf::from("/Volumes/work/notes"), true),
        ]
    );
    assert_eq!(spaces.default_space().name(), "work");
}

#[test]
fn with_no_default_flag_the_first_space_is_the_default() {
    let env = env();
    write_config(
        &env,
        r#"
[[space]]
name = "notes"
path = "~/notes"

[[space]]
name = "work"
path = "~/work"
"#,
    );

    let spaces = config(&env).load().unwrap();

    assert_eq!(spaces.default_space().name(), "notes");
    assert!(spaces.list()[0].is_default());
}

fn load_error(env: &TempSpace, toml: &str) -> String {
    write_config(env, toml);
    config(env).load().unwrap_err().to_string()
}

#[test]
fn a_config_that_is_not_toml_is_an_error_naming_the_file() {
    let env = env();

    let message = load_error(&env, "[[space]\nname = ");

    assert!(message.contains("config.toml"), "{message}");
    assert!(message.contains("isn't valid TOML"), "{message}");
}

#[test]
fn a_config_with_no_spaces_gives_the_built_in_chalk() {
    // The config file also holds the app settings, so it can exist with no
    // `[[space]]` (the user changed a setting but never added a Space).
    for toml in ["", "[appearance]\ntheme = \"catppuccin-mocha\"\n"] {
        let env = env();
        write_config(&env, toml);

        let spaces = config(&env).load().unwrap();

        let names: Vec<&str> = spaces.list().iter().map(|s| s.name()).collect();
        assert_eq!(names, ["chalk"], "config: {toml:?}");
        assert_eq!(spaces.default_space().path(), env.home().join("chalk"));
    }
}

#[test]
fn two_default_spaces_is_an_error_naming_both() {
    let env = env();

    let message = load_error(
        &env,
        r#"
[[space]]
name = "chalk"
path = "~/chalk"
default = true

[[space]]
name = "work"
path = "~/work"
default = true
"#,
    );

    assert!(message.contains("more than one default"), "{message}");
    assert!(message.contains("chalk, work"), "{message}");
}

#[test]
fn a_repeated_space_name_is_an_error() {
    let env = env();

    let message = load_error(
        &env,
        r#"
[[space]]
name = "chalk"
path = "~/chalk"

[[space]]
name = "chalk"
path = "~/other"
"#,
    );

    assert!(message.contains("`chalk` is listed twice"), "{message}");
}

#[test]
fn space_names_must_be_valid_in_slate_links() {
    let env = env();

    for bad in ["Work", "my notes", "page", "open", "-x", ""] {
        let message = load_error(
            &env,
            &format!("[[space]]\nname = \"{bad}\"\npath = \"~/x\"\n"),
        );
        assert!(
            message.contains("isn't a valid Space name"),
            "{bad}: {message}"
        );
    }
}

#[test]
fn an_added_space_is_saved_and_loads_back_as_the_new_default() {
    let env = env();
    let config = config(&env);
    let mut spaces = config.load().unwrap();

    spaces.add("work", "~/git/work/notes", true).unwrap();
    config.save(&spaces).unwrap();
    let reloaded = config.load().unwrap();

    let listed: Vec<(&str, PathBuf, bool)> = reloaded
        .list()
        .iter()
        .map(|s| (s.name(), s.path().to_path_buf(), s.is_default()))
        .collect();
    assert_eq!(
        listed,
        [
            ("chalk", env.home().join("chalk"), false),
            ("work", env.home().join("git/work/notes"), true),
        ]
    );
}

#[test]
fn saved_paths_keep_the_tilde_so_the_file_stays_hand_editable() {
    let env = env();
    let config = config(&env);
    let spaces = config.load().unwrap();

    config.save(&spaces).unwrap();

    let written = std::fs::read_to_string(env.config_dir().join("config.toml")).unwrap();
    assert!(written.contains("path = \"~/chalk\""), "{written}");
}

#[test]
fn adding_a_space_with_a_taken_or_invalid_name_fails_and_changes_nothing() {
    let env = env();
    let mut spaces = config(&env).load().unwrap();

    let taken = spaces.add("chalk", "~/elsewhere", false).unwrap_err();
    let invalid = spaces.add("My Notes", "~/notes", false).unwrap_err();

    assert!(
        taken.to_string().contains("`chalk` is listed twice"),
        "{taken}"
    );
    assert!(
        invalid.to_string().contains("isn't a valid Space name"),
        "{invalid}"
    );
    let names: Vec<&str> = spaces.list().iter().map(|s| s.name()).collect();
    assert_eq!(names, ["chalk"]);
}

#[test]
fn mcp_access_is_read_write_unless_a_space_says_read_only() {
    let env = env();
    write_config(
        &env,
        r#"
[[space]]
name = "chalk"
path = "~/chalk"

[[space]]
name = "work"
path = "~/work"
mcp = "read-only"

[[space]]
name = "scratch"
path = "~/scratch"
mcp = "read-write"
"#,
    );

    let spaces = config(&env).load().unwrap();

    let access: Vec<(&str, McpAccess)> = spaces
        .list()
        .iter()
        .map(|s| (s.name(), s.mcp_access()))
        .collect();
    assert_eq!(
        access,
        [
            ("chalk", McpAccess::ReadWrite),
            ("work", McpAccess::ReadOnly),
            ("scratch", McpAccess::ReadWrite),
        ]
    );
}

#[test]
fn an_unknown_mcp_access_is_an_error_naming_the_valid_values() {
    let env = env();

    let message = load_error(
        &env,
        "[[space]]\nname = \"chalk\"\npath = \"~/chalk\"\nmcp = \"none\"\n",
    );

    assert!(message.contains("config.toml"), "{message}");
    assert!(
        message.contains("read-write") && message.contains("read-only"),
        "{message}"
    );
}

#[test]
fn saving_keeps_a_read_only_space_and_leaves_the_default_unwritten() {
    let env = env();
    write_config(
        &env,
        "[[space]]\nname = \"work\"\npath = \"~/work\"\nmcp = \"read-only\"\n",
    );
    let config = config(&env);
    let mut spaces = config.load().unwrap();

    spaces.add("chalk", "~/chalk", false).unwrap();
    config.save(&spaces).unwrap();

    let written = std::fs::read_to_string(env.config_dir().join("config.toml")).unwrap();
    assert_eq!(written.matches("mcp = ").count(), 1, "{written}");
    assert!(written.contains("mcp = \"read-only\""), "{written}");
    let reloaded = config.load().unwrap();
    assert_eq!(
        reloaded.get(Some("work")).unwrap().mcp_access(),
        McpAccess::ReadOnly
    );
}

// Creating a Space's folder, adding a folder as a Space, cache folders and
// MCP access changes (TICK-008).

#[test]
fn a_missing_space_folder_is_created_and_git_initialised_when_asked() {
    let env = env();
    let spaces = config(&env).load().unwrap();
    let chalk = spaces.default_space();
    assert!(!chalk.exists());

    chalk.create().unwrap();

    assert!(chalk.exists());
    assert!(env.home().join("chalk/.git").is_dir());
    let inside = std::process::Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(env.home().join("chalk"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&inside.stdout), "true\n");
}

#[test]
fn creating_a_space_that_exists_keeps_its_files_and_its_repo() {
    let env = env();
    let spaces = config(&env).load().unwrap();
    let chalk = spaces.default_space();
    chalk.create().unwrap();
    std::fs::write(env.home().join("chalk/a.md"), "# A\n").unwrap();
    std::fs::write(env.home().join("chalk/.git/marker"), "kept").unwrap();

    chalk.create().unwrap();

    assert_eq!(
        std::fs::read_to_string(env.home().join("chalk/a.md")).unwrap(),
        "# A\n"
    );
    assert!(env.home().join("chalk/.git/marker").exists());
}

#[test]
fn a_space_that_cannot_be_created_is_an_error_naming_its_folder() {
    let env = env();
    std::fs::create_dir_all(env.home()).unwrap();
    std::fs::write(env.home().join("chalk"), "a file, not a folder").unwrap();
    let spaces = config(&env).load().unwrap();

    let err = spaces.default_space().create().unwrap_err().to_string();

    assert!(err.contains("chalk"), "{err}");
    assert!(err.starts_with("can't create the Space `chalk`"), "{err}");
}

#[test]
fn adding_a_folder_saves_it_with_its_home_path_as_a_tilde() {
    let env = env();
    let folder = env.home().join("git/work-notes");
    std::fs::create_dir_all(&folder).unwrap();

    let spaces = config(&env).add_space("work", &folder).unwrap();

    let names: Vec<&str> = spaces.list().iter().map(|s| s.name()).collect();
    assert_eq!(names, ["chalk", "work"]);
    assert_eq!(spaces.default_space().name(), "chalk");
    let written = std::fs::read_to_string(env.config_dir().join("config.toml")).unwrap();
    assert_eq!(
        written,
        "[[space]]\nname = \"chalk\"\npath = \"~/chalk\"\ndefault = true\n\n\
         [[space]]\nname = \"work\"\npath = \"~/git/work-notes\"\n"
    );
    let reloaded = config(&env).load().unwrap();
    assert_eq!(reloaded.get(Some("work")).unwrap().path(), folder);
}

#[test]
fn adding_a_folder_outside_home_saves_its_full_path() {
    let env = env();
    let folder = env.root().join("elsewhere");
    std::fs::create_dir_all(&folder).unwrap();

    config(&env).add_space("elsewhere", &folder).unwrap();

    let reloaded = config(&env).load().unwrap();
    assert_eq!(reloaded.get(Some("elsewhere")).unwrap().path(), folder);
}

#[test]
fn adding_a_space_is_refused_for_a_bad_name_a_missing_folder_or_a_folder_already_a_space() {
    let env = env();
    let folder = env.home().join("notes");
    std::fs::create_dir_all(&folder).unwrap();
    config(&env).add_space("notes", &folder).unwrap();
    let before = std::fs::read_to_string(env.config_dir().join("config.toml")).unwrap();

    let refused = [
        config(&env).add_space("page", &folder),
        config(&env).add_space("Notes Two", &env.home()),
        config(&env).add_space("chalk", &env.home()),
        config(&env).add_space("gone", &env.home().join("gone")),
        config(&env).add_space("again", &folder),
    ]
    .map(|r| r.unwrap_err().to_string());

    assert!(
        refused[0].contains("isn't a valid Space name"),
        "{}",
        refused[0]
    );
    assert!(
        refused[1].contains("isn't a valid Space name"),
        "{}",
        refused[1]
    );
    assert!(
        refused[2].contains("`chalk` is listed twice"),
        "{}",
        refused[2]
    );
    assert_eq!(
        refused[3],
        format!("{} isn't a folder", env.home().join("gone").display())
    );
    assert_eq!(
        refused[4],
        format!("{} is already the Space `notes`", folder.display())
    );
    let after = std::fs::read_to_string(env.config_dir().join("config.toml")).unwrap();
    assert_eq!(after, before);
}

#[test]
fn each_space_has_its_own_cache_folder_created_on_asking() {
    let env = env();
    let config = config(&env);
    let spaces = config.load().unwrap();

    let cache = config.cache_dir(spaces.default_space()).unwrap();

    assert_eq!(cache, support::cache_root(&env.home()).join("chalk"));
    assert!(cache.is_dir());
}

#[test]
fn the_cache_root_can_be_moved() {
    let env = env();
    let config = config(&env).with_cache_root(env.root().join("cache"));
    let spaces = config.load().unwrap();

    let cache = config.cache_dir(spaces.default_space()).unwrap();

    assert_eq!(cache, env.root().join("cache/chalk"));
    assert!(cache.is_dir());
    assert!(!env.home().join("Library").exists());
}

#[test]
fn changing_a_spaces_mcp_access_saves_only_that_space() {
    let env = env();
    write_config(
        &env,
        "[[space]]\nname = \"chalk\"\npath = \"~/chalk\"\n\n\
         [[space]]\nname = \"work\"\npath = \"~/work\"\n",
    );

    let spaces = config(&env)
        .set_mcp_access("work", McpAccess::ReadOnly)
        .unwrap();

    assert_eq!(
        spaces.get(Some("work")).unwrap().mcp_access(),
        McpAccess::ReadOnly
    );
    let written = std::fs::read_to_string(env.config_dir().join("config.toml")).unwrap();
    assert_eq!(
        written,
        "[[space]]\nname = \"chalk\"\npath = \"~/chalk\"\ndefault = true\n\n\
         [[space]]\nname = \"work\"\npath = \"~/work\"\nmcp = \"read-only\"\n"
    );

    config(&env)
        .set_mcp_access("work", McpAccess::ReadWrite)
        .unwrap();
    let written = std::fs::read_to_string(env.config_dir().join("config.toml")).unwrap();
    assert!(!written.contains("mcp"), "{written}");
}

#[test]
fn changing_mcp_access_of_an_unknown_space_is_an_error() {
    let env = env();

    let err = config(&env)
        .set_mcp_access("work", McpAccess::ReadOnly)
        .unwrap_err()
        .to_string();

    assert_eq!(err, "no Space named `work`; the Spaces are: chalk");
    assert!(!env.config_dir().exists());
}

#[test]
fn a_conflicts_losing_side_is_kept_in_the_spaces_data_folder() {
    let env = TempSpace::with(&["notes"]);
    let config = env.config().with_data_root(env.root().join("data"));
    let spaces = config.load().unwrap();
    let space = spaces.get(None).unwrap();
    let at: jiff::civil::DateTime = "2026-12-24T13:05:09".parse().unwrap();

    let first = config
        .keep_conflict(space, "plans/a.md", "# mine\n", at)
        .unwrap();
    let second = config
        .keep_conflict(space, "plans/a.md", "# theirs\n", at)
        .unwrap();

    assert_eq!(
        first,
        env.root()
            .join("data/notes/conflicts/plans/a.2026-12-24T13-05-09.md")
    );
    assert_eq!(
        second,
        env.root()
            .join("data/notes/conflicts/plans/a.2026-12-24T13-05-09-2.md")
    );
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "# mine\n");
    assert_eq!(std::fs::read_to_string(&second).unwrap(), "# theirs\n");
}

#[test]
fn a_conflict_copy_needs_a_page_path() {
    let env = TempSpace::with(&["notes"]);
    let config = env.config().with_data_root(env.root().join("data"));
    let spaces = config.load().unwrap();
    let at: jiff::civil::DateTime = "2026-12-24T13:05:09".parse().unwrap();

    let err = config
        .keep_conflict(spaces.get(None).unwrap(), "../escape.md", "x", at)
        .unwrap_err();

    assert!(err.to_string().contains("`..`"), "{err}");
}

#[test]
fn deleting_a_page_to_the_trash_keeps_a_copy_in_the_data_folder_first() {
    let env = TempSpace::with(&["notes"]);
    env.put("plans/a.md", "# A\n");
    env.put("plans/b.md", "# B\n");
    let config = env.config().with_data_root(env.root().join("data"));
    let spaces = config.load().unwrap();
    let space = spaces.get(None).unwrap();
    let at: jiff::civil::DateTime = "2026-12-24T13:05:09".parse().unwrap();

    let trashed = config.trash_page(space, "plans/a.md", at).unwrap();

    assert_eq!(trashed.path.as_str(), "plans/a.md");
    assert_eq!(
        trashed.copy,
        env.root()
            .join("data/notes/trash/plans/a.2026-12-24T13-05-09.md")
    );
    assert_eq!(std::fs::read_to_string(&trashed.copy).unwrap(), "# A\n");
    assert_eq!(space.pages().unwrap(), ["plans/b.md"]);
}

#[test]
fn trashing_a_page_that_is_not_there_keeps_nothing() {
    let env = TempSpace::with(&["notes"]);
    let config = env.config().with_data_root(env.root().join("data"));
    let spaces = config.load().unwrap();
    let at: jiff::civil::DateTime = "2026-12-24T13:05:09".parse().unwrap();

    let err = config
        .trash_page(spaces.get(None).unwrap(), "plans/gone.md", at)
        .unwrap_err();

    assert!(err.to_string().contains("plans/gone.md"), "{err}");
    assert!(!env.root().join("data/notes/trash").exists());
}

/// A computer with no config yet.
fn new_computer(env: &TempSpace) -> SpacesConfig {
    SpacesConfig::new(env.root().join("new config"), env.home())
}

#[test]
fn a_new_computers_first_space_is_the_only_one() {
    let env = TempSpace::new();
    let folder = env.home().join("work");
    std::fs::create_dir_all(&folder).unwrap();

    new_computer(&env)
        .check_space_here("work", &folder)
        .unwrap();
    let spaces = new_computer(&env).add_space_here("work", &folder).unwrap();

    let names: Vec<_> = spaces
        .list()
        .iter()
        .map(|s| (s.name(), s.is_default()))
        .collect();
    assert_eq!(names, [("work", true)]);
    let saved = new_computer(&env).load().unwrap();
    assert_eq!(saved.list(), spaces.list());

    // A second comes after it.
    let more = env.home().join("more");
    std::fs::create_dir_all(&more).unwrap();
    let spaces = new_computer(&env).add_space_here("more", &more).unwrap();
    let names: Vec<_> = spaces.list().iter().map(|s| s.name()).collect();
    assert_eq!(names, ["work", "more"]);
}

#[test]
fn a_built_in_space_in_use_stays_when_another_is_added_here() {
    let env = TempSpace::new();
    std::fs::create_dir_all(env.home().join("chalk")).unwrap();
    let folder = env.home().join("work");
    std::fs::create_dir_all(&folder).unwrap();

    let spaces = new_computer(&env).add_space_here("work", &folder).unwrap();

    let names: Vec<_> = spaces.list().iter().map(|s| s.name()).collect();
    assert_eq!(names, ["chalk", "work"]);
}

#[test]
fn a_new_computers_first_space_can_be_chalk_itself() {
    let env = TempSpace::new();
    let folder = env.home().join("chalk");
    new_computer(&env)
        .check_space_here("chalk", &folder)
        .unwrap();
    // It has come since.
    std::fs::create_dir_all(&folder).unwrap();

    let spaces = new_computer(&env).add_space_here("chalk", &folder).unwrap();

    let names: Vec<_> = spaces.list().iter().map(|s| s.name()).collect();
    assert_eq!(names, ["chalk"]);
}

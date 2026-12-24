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

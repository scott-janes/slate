//! Finding and starting programs on each system.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use slate_core::platform::{Os, find_program, outside_appimage, split_words, with_program};

#[test]
fn on_windows_a_program_is_found_by_its_extensions() {
    let pathext = ".COM;.EXE;.BAT;.CMD";

    assert_eq!(Os::Linux.program_files("claude", pathext), ["claude"]);
    // Not the extensionless shell script npm puts beside `claude.cmd`.
    assert_eq!(
        Os::Windows.program_files("claude", pathext),
        ["claude.com", "claude.exe", "claude.bat", "claude.cmd"]
    );
    assert_eq!(Os::Windows.program_files("wt.EXE", pathext), ["wt.EXE"]);
    // A dot in the name isn't an extension.
    assert_eq!(Os::Windows.program_files("v1.2", ".EXE"), ["v1.2.exe"]);
}

/// git is on every machine that runs these tests.
#[test]
fn a_program_on_the_real_path_is_found() {
    let path = std::env::var("PATH").unwrap();
    let git = find_program("git", &path, &[]).expect("git is installed");
    assert_eq!(find_program(git.to_str().unwrap(), "", &[]), Some(git));
}

#[test]
fn an_appimages_own_paths_are_kept_from_other_programs() {
    let var =
        |name: &str, dirs: &[&str]| (OsString::from(name), std::env::join_paths(dirs).unwrap());
    let app = "/tmp/.mount_slate";

    let changed = outside_appimage(
        OsStr::new(app),
        [
            var("PATH", &["/tmp/.mount_slate/usr/bin", "/usr/bin"]),
            var("GTK_PATH", &["/tmp/.mount_slate/usr/lib/gtk-3.0"]),
            var("HOME", &["/home/me"]),
        ],
    );

    assert_eq!(
        changed,
        [
            ("PATH".into(), Some("/usr/bin".into())),
            ("GTK_PATH".into(), None),
        ]
    );
}

#[test]
fn a_command_template_keeps_a_quoted_path_with_spaces_whole() {
    let template = with_program(
        "claude -p <prompt>",
        Path::new("C:/Program Files/c/claude.exe"),
    );

    assert_eq!(template, "\"C:/Program Files/c/claude.exe\" -p <prompt>");
    assert_eq!(
        split_words(&template),
        ["C:/Program Files/c/claude.exe", "-p", "<prompt>"]
    );
    assert_eq!(split_words("  a  \"\" b"), ["a", "", "b"]);
}

#[test]
fn a_title_makes_a_file_name_the_system_allows() {
    let title = "..What: a/b\\c <really>?";
    assert_eq!(Os::Linux.file_name(title), "What: a-b-c <really>?");
    assert_eq!(Os::Mac.file_name(title), "What: a-b-c <really>?");
    assert_eq!(Os::Windows.file_name(title), "What- a-b-c -really--");
}

#[test]
fn a_file_is_replaced_by_a_rename_and_by_a_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("a.json");
    std::fs::write(&to, "old").unwrap();
    std::fs::write(dir.path().join("b"), "renamed").unwrap();

    slate_core::platform::replace_file(&dir.path().join("b"), &to).unwrap();
    assert_eq!(std::fs::read_to_string(&to).unwrap(), "renamed");

    let temp = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
    std::fs::write(temp.path(), "persisted").unwrap();
    slate_core::platform::persist(temp, &to).unwrap();
    assert_eq!(std::fs::read_to_string(&to).unwrap(), "persisted");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

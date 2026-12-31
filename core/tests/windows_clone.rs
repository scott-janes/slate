//! A Space cloned with the user's own git on Windows, whose Pages that git
//! wrote as CRLF (`core.autocrlf=true`, its default there): slate sees no
//! changes in them, syncs them, and commits only the lines that changed.

mod support;

use std::path::Path;

use slate_core::history::By;
use slate_core::pages::Author;
use slate_core::spaces::Space;
use support::TempSpace;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// `mac` with its Pages as LF, and `windows`, cloned as Git for Windows does.
fn computers() -> TempSpace {
    let env = TempSpace::with(&["mac", "windows"]);
    let url = env.root().join("remote.git").display().to_string();
    git(
        env.root(),
        &["init", "--quiet", "--bare", "-b", "main", &url],
    );
    env.put("a.md", "# A\none\ntwo\n");
    env.put("b.md", "# B\n");
    git(&env.dir(), &["init", "--quiet", "-b", "main"]);
    git(&env.dir(), &["remote", "add", "origin", &url]);
    let mac = space(&env, "mac");
    mac.commit_pages(&["a.md".into(), "b.md".into()], By::You)
        .unwrap();
    mac.sync().unwrap();
    std::fs::remove_dir(env.dir_of("windows")).unwrap();
    let as_windows = ["-c", "core.autocrlf=true", "-c", "core.safecrlf=true"];
    let clone = ["clone", "--quiet", &url, "windows"];
    git(env.root(), &[&as_windows[..], &clone].concat());
    for setting in ["core.autocrlf", "core.safecrlf"] {
        git(&env.dir_of("windows"), &["config", setting, "true"]);
    }
    assert_eq!(env.contents_in("windows", "a.md"), "# A\r\none\r\ntwo\r\n");
    env
}

fn space(env: &TempSpace, name: &str) -> Space {
    env.spaces().get(Some(name)).unwrap().clone()
}

#[test]
fn nothing_is_changed_in_it_and_it_takes_what_comes() {
    let env = computers();
    let (mac, windows) = (space(&env, "mac"), space(&env, "windows"));
    assert_eq!(windows.git_state().unwrap().uncommitted, 0);

    env.put("a.md", "# A\none\n2\n");
    mac.commit_pages(&["a.md".into()], By::You).unwrap();
    mac.sync().unwrap();
    windows.sync().unwrap();

    assert_eq!(env.contents_in("windows", "a.md"), "# A\none\n2\n");
    assert_eq!(windows.git_state().unwrap().uncommitted, 0);
}

#[test]
fn an_edit_in_it_commits_only_the_lines_that_changed() {
    let env = computers();
    let windows = space(&env, "windows");
    let page = windows.read("a.md").unwrap();
    let edited = page.text().replace("two", "2");
    windows.write("a.md", &edited, Author::User).unwrap();

    let commit = windows
        .commit_pages(&["a.md".into()], By::You)
        .unwrap()
        .unwrap();

    let diff = windows.commit_diff("a.md", &commit.hash).unwrap();
    assert_eq!(diff.after, "# A\none\n2\n");
    assert_eq!(diff.hunks.len(), 1);
    assert_eq!(diff.hunks[0].old, ["two\n"]);
    assert_eq!(windows.git_state().unwrap().uncommitted, 0);
    // The file is as it was written, and the other computer gets LF.
    assert_eq!(env.contents_in("windows", "a.md"), "# A\r\none\r\n2\r\n");
    windows.sync().unwrap();
    space(&env, "mac").sync().unwrap();
    assert_eq!(env.contents("a.md"), "# A\none\n2\n");
}

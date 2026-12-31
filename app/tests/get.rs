//! `slate get` run as a server's user would, with the config, home, cache
//! and data in temp dirs: from any git remote, and from slate's Forgejo on
//! the same computer (a stand-in `docker` and `ssh`, the script run by the
//! real `sh`). From another server over real SSH: `src/app/tests/own_server.rs`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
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
    String::from_utf8(out.stdout).unwrap()
}

/// A computer with nothing on it, and `repos/slate/notes.git` with one Page.
struct Computer {
    dir: tempfile::TempDir,
}

impl Computer {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::create_dir_all(root.join("bin")).unwrap();
        let first = root.join("first");
        std::fs::create_dir_all(&first).unwrap();
        git(&first, &["init", "--quiet", "--initial-branch=main"]);
        std::fs::write(first.join("a.md"), "# A\n").unwrap();
        git(&first, &["add", "-A"]);
        git(&first, &["commit", "--quiet", "-m", "Start"]);
        let bare = root.join("repos/slate/notes.git");
        git(
            root,
            &[
                "clone",
                "--quiet",
                "--bare",
                "first",
                bare.to_str().unwrap(),
            ],
        );
        Self { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// The remote, as git takes it on every system.
    fn url(&self) -> String {
        let bare = self.path("repos/slate/notes.git");
        bare.display().to_string().replace('\\', "/")
    }

    fn get(&self, args: &[&str]) -> Output {
        let mut path = vec![self.path("bin")];
        path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        Command::new(env!("CARGO_BIN_EXE_slate"))
            .arg("get")
            .args(args)
            .env("PATH", std::env::join_paths(path).unwrap())
            .env("ROOT", self.dir.path())
            .env("HOME", self.path("home"))
            .env("SLATE_CONFIG_DIR", self.path("config"))
            .env("SLATE_CACHE_DIR", self.path("cache"))
            .env("SLATE_DATA_DIR", self.path("data"))
            .env_remove("GIT_SSH_COMMAND")
            .env_remove("GIT_SSH")
            .output()
            .expect("run slate get")
    }

    fn config(&self) -> String {
        std::fs::read_to_string(self.path("config/config.toml")).unwrap()
    }
}

/// Whether the config has `line`.
fn has(config: &str, line: &str) -> bool {
    config.lines().any(|l| l.trim() == line)
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn a_space_comes_from_a_git_remote_and_syncs_by_itself() {
    let here = Computer::new();
    let url = here.url();
    let to = here.path("srv/notes");

    let got = here.get(&["notes", "--from", &url, "--to", to.to_str().unwrap()]);

    assert!(got.status.success(), "{}", stderr(&got));
    assert_eq!(std::fs::read_to_string(to.join("a.md")).unwrap(), "# A\n");
    let config = here.config();
    // The only Space, with no `chalk` that isn't there.
    assert_eq!(config.matches("[[space]]").count(), 1, "{}", config);
    assert!(has(&config, "name = \"notes\""), "{}", config);
    assert!(has(&config, "auto_sync_spaces = [\"notes\"]"), "{}", config);
    // The slate with no app has `slate mcp` do the syncing.
    let without_app = !cfg!(feature = "desktop");
    assert!(
        has(&config, &format!("sync_without_app = {without_app}")),
        "{}",
        config
    );
    assert!(stdout(&got).contains("slate connect"), "{}", stdout(&got));

    // Again: it is here already, and nothing is listed twice.
    let again = here.get(&["notes"]);
    assert!(again.status.success(), "{}", stderr(&again));
    assert!(
        stdout(&again).starts_with("notes is already here, in "),
        "{}",
        stdout(&again)
    );
    let config = here.config();
    assert!(has(&config, "auto_sync_spaces = [\"notes\"]"), "{}", config);
}

#[test]
fn a_space_called_chalk_comes_to_a_new_computer() {
    let here = Computer::new();
    let url = here.url();

    let got = here.get(&["chalk", "--from", &url]);

    assert!(got.status.success(), "{}", stderr(&got));
    assert!(here.path("home/chalk/a.md").exists());
    let config = here.config();
    assert_eq!(config.matches("[[space]]").count(), 1, "{config}");
    assert!(has(&config, "name = \"chalk\""), "{config}");
}

#[test]
fn a_remote_that_is_not_there_leaves_nothing_behind() {
    let here = Computer::new();

    let got = here.get(&["notes", "--from", "file:///nowhere/notes.git"]);

    assert!(!got.status.success());
    assert!(!here.path("home/notes").exists());
    assert!(!here.path("config/config.toml").exists());
}

#[test]
fn what_was_typed_wrong_shows_the_usage() {
    let here = Computer::new();

    let got = here.get(&["notes", "--form", "nas"]);

    assert_eq!(got.status.code(), Some(2));
    let said = stderr(&got);
    assert!(
        said.starts_with("slate get: unknown option --form"),
        "{said}"
    );
    assert!(said.contains("slate get <space>"), "{said}");
}

/// Forgejo in this computer's own Docker.
#[cfg(unix)]
mod here {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Forgejo running, its SSH on port 2222.
    const RUNNING: &str = r#"
case "$1 $2" in
  "port slate-forgejo") [ "$3" = 22/tcp ] && echo "0.0.0.0:2222" || echo "127.0.0.1:3000" ;;
  "exec slate-forgejo") [ "$3" = cat ] && echo "ssh-ed25519 AAAAhost root@box"; exit 0 ;;
  "exec -i") echo "$*" >"$ROOT/asked"; cat >/dev/null ;;
esac"#;

    /// Runs what git asks of `git@localhost` on this computer's `repos`.
    const SSH: &str = r#"
echo "$*" >"$ROOT/ssh"
for last; do :; done
program=${last%% *}
path=${last#* }
path=${path#\'}
exec "$program" "$ROOT/repos${path%\'}""#;

    fn program(here: &Computer, name: &str, body: &str) {
        let file = here.path("bin").join(name);
        std::fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn a_space_comes_from_forgejo_on_the_same_computer() {
        let here = Computer::new();
        program(&here, "docker", RUNNING);
        program(&here, "ssh", SSH);

        let got = here.get(&["notes"]);

        assert!(got.status.success(), "{}\n{}", stdout(&got), stderr(&got));
        let folder = here.path("home/notes");
        assert_eq!(
            std::fs::read_to_string(folder.join("a.md")).unwrap(),
            "# A\n"
        );
        assert_eq!(
            git(&folder, &["remote", "get-url", "origin"]),
            "ssh://git@localhost:2222/slate/notes.git\n"
        );
        let hosts = std::fs::read_to_string(here.path("data/.server/known_hosts")).unwrap();
        assert_eq!(hosts, "[localhost]:2222 ssh-ed25519 AAAAhost\n");
        let asked = std::fs::read_to_string(here.path("asked")).unwrap();
        assert!(asked.contains("WANT=get"), "{asked}");
        let ssh = std::fs::read_to_string(here.path("ssh")).unwrap();
        assert!(ssh.contains("StrictHostKeyChecking=yes"), "{ssh}");
    }

    #[test]
    fn with_no_forgejo_here_it_says_how_to_name_the_server() {
        let here = Computer::new();
        program(&here, "docker", "[ \"$1 $2\" != 'container inspect' ]");

        let got = here.get(&["notes"]);

        assert!(!got.status.success());
        let said = stderr(&got);
        assert!(
            said.contains("slate hasn't been set up on this server yet"),
            "{said}"
        );
        assert!(
            said.contains("slate get notes --from <its address>"),
            "{said}"
        );
        assert!(!here.path("home/notes").exists());
    }
}

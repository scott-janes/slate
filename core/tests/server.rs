//! "Set up my server" (`slate_core::server`): addresses, this computer's
//! files, the upload against a real bare repository, and the server's script
//! run by a real `sh` with a stand-in `docker`. The whole of it over real
//! SSH is in the app's tests (`own_server.rs`).

mod support;

use slate_core::runner::Ran;
use slate_core::server::{Address, Ask, KeyPair, ServerFiles, Shell, upload};
use slate_core::spaces::Space;
use support::TempSpace;

const HOST_KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIHostKeyOfTheServer";
const MY_KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMyKeyMyKeyMyKey1";

fn git(dir: &std::path::Path, args: &[&str]) -> String {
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
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A server that answers the script with `stdout`.
struct Says(String);

impl Shell for Says {
    fn run(&self, _: &str, line: &mut dyn FnMut(&str)) -> Result<Ran, String> {
        self.0.lines().for_each(line);
        Ok(Ran {
            stdout: self.0.clone(),
            ..Ran::default()
        })
    }
}

fn ready() -> Says {
    Says(format!(
        "slate-step: Starting Forgejo\nslate-host-key: {HOST_KEY}\nslate-ready: 2222\n"
    ))
}

/// Uploads `space` to `shell`'s server, `nas.local`; the steps, or why not.
fn send(env: &TempSpace, space: &Space, shell: &dyn Shell) -> Result<Vec<String>, String> {
    let files = ServerFiles::new(env.root().join("server"));
    let at = Address::parse("nas.local").unwrap();
    let mut steps = Vec::new();
    let ask = Ask {
        at: &at,
        shell,
        files: &files,
        public_key: MY_KEY,
        computer: "my-laptop",
    };
    upload(space, &ask, false, &mut |s| steps.push(s.to_string()))
        .map(|()| steps)
        .map_err(|e| e.to_string())
}

/// The Space `notes` as a repository whose git finds the server's `notes`
/// in the bare repository `<root>/remote.git`.
fn space_with_server(env: &TempSpace) -> Space {
    let remote = env.root().join("remote.git");
    git(
        env.root(),
        &["init", "--quiet", "--bare", remote.to_str().unwrap()],
    );
    git(&env.dir(), &["init", "--quiet", "--initial-branch=main"]);
    let key = format!("url.{}.insteadOf", remote.display());
    git(
        &env.dir(),
        &["config", &key, "ssh://git@nas.local:2222/slate/notes.git"],
    );
    env.spaces().get(None).unwrap().clone()
}

#[test]
fn addresses() {
    let parsed = |text: &str| Address::parse(text).map(|a| (a.host, a.port)).ok();
    let is = |host: &str, port| Some((host.to_string(), port));
    assert_eq!(parsed(" NAS.local "), is("nas.local", 22));
    assert_eq!(parsed("10.0.0.5:2022"), is("10.0.0.5", 2022));
    assert_eq!(parsed("[fd00::1]:2022"), is("fd00::1", 2022));
    assert_eq!(parsed("fd00::1"), is("fd00::1", 22));
    for bad in [
        "",
        "me@nas",
        "nas:",
        "nas:0",
        "nas:x",
        "-oProxyCommand=x",
        "a b",
        "[nas]x",
        "ssh://nas",
    ] {
        assert_eq!(parsed(bad), None, "{bad}");
    }
    assert_eq!(
        Address::parse("[fd00::1]").unwrap().to_string(),
        "[fd00::1]:22"
    );
}

#[test]
fn the_key_is_made_once_and_only_the_user_can_read_it() {
    let env = TempSpace::new();
    let files = ServerFiles::new(env.root().join("server"));
    let pair = || {
        Ok(KeyPair {
            private: "PRIVATE\n".into(),
            public: MY_KEY.into(),
        })
    };

    assert_eq!(files.public_key(pair).unwrap(), MY_KEY);
    let again = files.public_key(|| Err("made twice".into())).unwrap();

    assert_eq!(again, MY_KEY);
    let key = env.root().join("server/id_ed25519");
    assert_eq!(std::fs::read_to_string(&key).unwrap(), "PRIVATE\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&key).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn a_trusted_server_is_remembered_by_address_and_port() {
    let env = TempSpace::new();
    let files = ServerFiles::new(env.root().join("server"));
    let (nas, other) = (
        Address::parse("nas").unwrap(),
        Address::parse("nas:2022").unwrap(),
    );
    assert_eq!(files.trusted(&nas), None);

    files.trust(&nas, "SHA256:one").unwrap();
    files.trust(&other, "SHA256:two").unwrap();
    files.trust(&nas, "SHA256:three").unwrap();

    assert_eq!(files.trusted(&nas).as_deref(), Some("SHA256:three"));
    assert_eq!(files.trusted(&other).as_deref(), Some("SHA256:two"));
}

#[test]
fn upload_sends_everything_and_leaves_the_space_syncing() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n");
    env.put(".gitignore", "secret.md\n");
    env.put("secret.md", "no\n");
    let space = space_with_server(&env);

    let steps = send(&env, &space, &ready()).unwrap();

    assert_eq!(steps, ["Starting Forgejo", "Uploading your notes"]);
    let remote = env.root().join("remote.git");
    assert_eq!(
        git(&remote, &["ls-tree", "-r", "--name-only", "main"]),
        ".gitignore\na.md"
    );
    assert_eq!(
        git(&env.dir(), &["config", "remote.origin.url"]),
        "ssh://git@nas.local:2222/slate/notes.git"
    );
    assert!(space.has_upstream());
    assert_eq!(space.ahead_behind().unwrap(), (0, 0));
    let hosts = std::fs::read_to_string(env.root().join("server/known_hosts")).unwrap();
    assert_eq!(hosts, format!("[nas.local]:2222 {HOST_KEY}\n"));

    // Set up again: nothing new to say, and still one line for the server.
    send(&env, &space, &ready()).unwrap();
    let hosts = std::fs::read_to_string(env.root().join("server/known_hosts")).unwrap();
    assert_eq!(hosts.lines().count(), 1);
}

#[test]
fn an_empty_space_can_be_uploaded_too() {
    let env = TempSpace::new();
    let space = space_with_server(&env);

    send(&env, &space, &ready()).unwrap();

    assert!(space.has_upstream());
}

#[test]
fn other_notes_of_the_same_name_on_the_server_are_left_alone() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n");
    let space = space_with_server(&env);
    let other = env.root().join("other");
    std::fs::create_dir(&other).unwrap();
    git(&other, &["init", "--quiet", "--initial-branch=main"]);
    git(
        &other,
        &["commit", "--quiet", "--allow-empty", "-m", "Other"],
    );
    let remote = env.root().join("remote.git");
    git(
        &other,
        &["push", "--quiet", remote.to_str().unwrap(), "main"],
    );

    let err = send(&env, &space, &ready()).unwrap_err();

    assert!(
        err.starts_with("the server already has a Space called notes with other notes"),
        "{err}"
    );
    assert_eq!(git(&remote, &["log", "--format=%s", "main"]), "Other");
    assert!(!space.has_remote(), "the Space is as it was");
}

/// Another computer's notes, on the server already.
fn on_the_server(env: &TempSpace) {
    let mac = env.root().join("mac");
    std::fs::create_dir(&mac).unwrap();
    git(&mac, &["init", "--quiet", "--initial-branch=main"]);
    std::fs::write(mac.join("plan.md"), "# From the Mac\n").unwrap();
    git(&mac, &["add", "-A"]);
    git(&mac, &["commit", "--quiet", "-m", "Notes"]);
    let remote = env.root().join("remote.git");
    git(&mac, &["push", "--quiet", remote.to_str().unwrap(), "main"]);
}

#[test]
fn an_empty_space_takes_the_notes_the_server_has() {
    let env = TempSpace::new();
    let space = space_with_server(&env);
    // A new computer's git may call the first branch something else.
    git(&env.dir(), &["symbolic-ref", "HEAD", "refs/heads/master"]);
    on_the_server(&env);

    send(&env, &space, &ready()).unwrap();

    assert_eq!(env.contents("plan.md"), "# From the Mac\n");
    assert_eq!(space.ahead_behind().unwrap(), (0, 0));
    let remote = env.root().join("remote.git");
    assert_eq!(
        git(&remote, &["branch", "--format=%(refname:short)"]),
        "main"
    );
}

#[test]
fn the_servers_link_set_by_hand_is_no_other_remote() {
    let env = TempSpace::new();
    let space = space_with_server(&env);
    on_the_server(&env);
    let url = "ssh://git@NAS.local:2222/slate/notes.git";
    git(&env.dir(), &["remote", "add", "origin", url]);

    send(&env, &space, &ready()).unwrap();

    assert_eq!(env.contents("plan.md"), "# From the Mac\n");
}

#[test]
fn a_space_that_syncs_elsewhere_or_sits_in_a_bigger_repo_is_refused_first() {
    struct Never;
    impl Shell for Never {
        fn run(&self, _: &str, _: &mut dyn FnMut(&str)) -> Result<Ran, String> {
            panic!("the server was asked")
        }
    }
    let env = TempSpace::new();
    let space = env.spaces().get(None).unwrap().clone();
    git(&env.dir(), &["init", "--quiet"]);
    git(
        &env.dir(),
        &["remote", "add", "origin", "https://example.com/n.git"],
    );
    let err = send(&env, &space, &Never).unwrap_err();
    assert!(
        err.starts_with("this Space already syncs with https://example.com/n.git"),
        "{err}"
    );

    let env = TempSpace::new();
    let space = env.spaces().get(None).unwrap().clone();
    git(env.root(), &["init", "--quiet"]);
    let err = send(&env, &space, &Never).unwrap_err();
    assert!(
        err.starts_with("this Space is a folder inside a bigger git repository"),
        "{err}"
    );
}

#[test]
fn what_the_server_says_is_wrong_is_the_error() {
    let env = TempSpace::new();
    let space = space_with_server(&env);

    let err = send(&env, &space, &Says("slate-error: No Docker.\n".into())).unwrap_err();
    assert_eq!(err, "No Docker.");
    let err = send(&env, &space, &Says(String::new())).unwrap_err();
    assert_eq!(err, "Setting up the server failed: it gave no answer");
}

/// The script itself, run by `sh` with a `docker` that writes down what it
/// was asked and plays a server's part.
#[cfg(unix)]
mod script {
    use super::*;
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Stdio};

    /// `sh` with `<root>/bin` first on its PATH.
    struct Sh<'a>(&'a TempSpace);

    impl Shell for Sh<'_> {
        fn run(&self, script: &str, line: &mut dyn FnMut(&str)) -> Result<Ran, String> {
            let bin = self.0.root().join("bin");
            let mut child = Command::new("sh")
                .arg("-s")
                .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
                .env("ROOT", self.0.root())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(script.as_bytes()).unwrap();
            drop(stdin);
            let out = child.wait_with_output().unwrap();
            let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
            stdout.lines().for_each(line);
            Ok(Ran {
                code: out.status.code().unwrap_or(-1),
                stdout,
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            })
        }
    }

    /// Puts the program `docker` on the server.
    fn docker(env: &TempSpace, body: &str) {
        let bin = env.root().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let mut programs = vec![("docker", body)];
        // Never the machine's own sudo.
        programs.push(("sudo", "exit 1"));
        for (name, body) in programs {
            let file = bin.join(name);
            std::fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    fn asked(env: &TempSpace) -> String {
        std::fs::read_to_string(env.root().join("asked")).unwrap_or_default()
    }

    /// A Docker with nothing in it yet, where port 2222 is taken.
    const FRESH: &str = r#"
echo "$*" >>"$ROOT/asked"
case "$1 $2" in
  "container inspect") [ -e "$ROOT/up" ] ;;
  "run -d")
    case "$*" in
      *" 2222:22 "*) echo "Bind for 0.0.0.0:2222 failed: port is already allocated" >&2; exit 125 ;;
    esac
    touch "$ROOT/up" ;;
  "port slate-forgejo") [ "$3" = 22/tcp ] && echo "0.0.0.0:2223" || echo "127.0.0.1:3000" ;;
  "exec slate-forgejo") [ "$3" = cat ] && echo "ssh-ed25519 AAAAhost root@box"; exit 0 ;;
  "exec -i") cat >/dev/null ;;
esac"#;

    #[test]
    fn a_fresh_server_gets_forgejo_on_a_free_port_with_its_web_page_kept_in() {
        let env = TempSpace::new();
        let space = space_with_server(&env);
        docker(&env, FRESH);
        // The remote is on the port the server gave: 2223.
        let key = format!("url.{}.insteadOf", env.root().join("remote.git").display());
        git(
            &env.dir(),
            &["config", &key, "ssh://git@nas.local:2223/slate/notes.git"],
        );

        let steps = send(&env, &space, &Sh(&env)).unwrap();

        assert_eq!(
            steps,
            [
                "Downloading Forgejo (a few minutes the first time)",
                "Starting Forgejo",
                "Waiting for Forgejo",
                "Preparing notes",
                "Uploading your notes",
            ]
        );
        let asked = asked(&env);
        assert!(
            asked.contains("-p 2223:22 -p 127.0.0.1:3000:3000 "),
            "{asked}"
        );
        assert!(asked.contains("REPO=notes"), "{asked}");
        let hosts = std::fs::read_to_string(env.root().join("server/known_hosts")).unwrap();
        assert_eq!(hosts, "[nas.local]:2223 ssh-ed25519 AAAAhost\n");
    }

    #[test]
    fn a_server_without_a_usable_docker_says_what_to_do() {
        let env = TempSpace::new();
        let space = space_with_server(&env);

        docker(
            &env,
            "echo 'permission denied while trying to connect' >&2; exit 1",
        );
        let err = send(&env, &space, &Sh(&env)).unwrap_err();
        assert!(err.contains("isn't allowed to use Docker"), "{err}");
        assert!(err.contains("sudo usermod -aG docker"), "{err}");

        docker(
            &env,
            "echo 'Cannot connect to the Docker daemon' >&2; exit 1",
        );
        let err = send(&env, &space, &Sh(&env)).unwrap_err();
        assert_eq!(
            err,
            "Docker isn't running on the server: Cannot connect to the Docker daemon"
        );
    }

    #[test]
    fn getting_a_space_never_sets_a_server_up() {
        let env = TempSpace::new();
        docker(&env, FRESH);
        let files = ServerFiles::new(env.root().join("server"));
        let at = Address::parse("nas.local").unwrap();
        let ask = Ask {
            at: &at,
            shell: &Sh(&env),
            files: &files,
            public_key: MY_KEY,
            computer: "my-laptop",
        };
        let folder = env.root().join("new");

        let err = slate_core::server::get(&folder, "notes", &ask, &mut |_| {}).unwrap_err();

        assert!(
            err.to_string()
                .starts_with("slate hasn't been set up on this server yet")
        );
        assert!(!folder.exists());
        assert!(!asked(&env).contains("run -d"));
    }
}

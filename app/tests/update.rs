//! `slate update` and `slate mcp`'s own updating, run as a server's user
//! would: the real binary in a temp home as the install script puts it, and
//! releases on a local web server, signed with a throwaway key. The app's
//! slate only says how it is updated.

use std::process::Command;

/// The app's: nothing is asked of anyone, on any system.
#[cfg(feature = "desktop")]
#[test]
fn the_apps_slate_says_how_it_is_updated() {
    let dir = tempfile::tempdir().unwrap();
    for args in [&["update"][..], &["update", "--check"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_slate"))
            .args(args)
            .env("SLATE_CONFIG_DIR", dir.path().join("config"))
            .env("HOME", dir.path().join("home"))
            .env("SLATE_CACHE_DIR", dir.path().join("cache"))
            .env("SLATE_DATA_DIR", dir.path().join("data"))
            .env("SLATE_UPDATE_URL", "http://127.0.0.1:1/latest.json")
            .output()
            .unwrap();
        assert!(!out.status.success());
        let said = String::from_utf8(out.stderr).unwrap();
        assert!(said.contains("built from its source"), "{said}");
    }
}

#[cfg(all(not(feature = "desktop"), target_os = "linux"))]
mod server {
    use super::Command;
    use base64::Engine;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Output, Stdio};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const HERE: &str = env!("CARGO_PKG_VERSION");

    fn encode(text: String) -> String {
        base64::engine::general_purpose::STANDARD.encode(text)
    }

    /// A server with this slate on it, and a web server of its own.
    struct Server {
        dir: tempfile::TempDir,
        key: minisign::KeyPair,
        address: String,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl Server {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let web = dir.path().join("web");
            let slate = dir.path().join("home/.local/lib/slate");
            let bin = dir.path().join("home/.local/bin");
            for made in [&web, &slate.join("plugin"), &bin] {
                std::fs::create_dir_all(made).unwrap();
            }
            std::fs::copy(env!("CARGO_BIN_EXE_slate"), slate.join("slate")).unwrap();
            std::os::unix::fs::symlink(slate.join("slate"), bin.join("slate")).unwrap();

            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", listener.local_addr().unwrap());
            let asked = Arc::new(Mutex::new(Vec::new()));
            let seen = asked.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let mut stream = stream.unwrap();
                    let mut line = String::new();
                    let mut read = BufReader::new(stream.try_clone().unwrap());
                    read.read_line(&mut line).unwrap();
                    let mut header = String::new();
                    while read.read_line(&mut header).unwrap() > 2 {
                        header.clear();
                    }
                    let name = line.split(' ').nth(1).unwrap().trim_start_matches('/');
                    seen.lock().unwrap().push(name.to_string());
                    let (status, body) = match std::fs::read(web.join(name)) {
                        Ok(body) => ("200 OK", body),
                        Err(_) => ("404 Not Found", Vec::new()),
                    };
                    let head = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(head.as_bytes());
                    let _ = stream.write_all(&body);
                }
            });
            Self {
                dir,
                // What Tauri's keys are.
                key: minisign::KeyPair::generate_unencrypted_keypair(
                    minisign::KeyAlgorithm::Ed25519,
                )
                .unwrap(),
                address,
                asked,
            }
        }

        fn home(&self) -> PathBuf {
            self.dir.path().join("home")
        }

        /// A release whose slate is a script saying its version, signed for `signed`.
        fn publish(&self, version: &str, signed: &str) {
            let made = tempfile::tempdir().unwrap();
            let slate = made.path().join("slate");
            std::fs::create_dir_all(slate.join("plugin")).unwrap();
            let program = slate.join("slate");
            std::fs::write(&program, format!("#!/bin/sh\necho 'slate {version}'\n")).unwrap();
            std::fs::set_permissions(
                &program,
                std::os::unix::fs::PermissionsExt::from_mode(0o755),
            )
            .unwrap();
            let web = self.dir.path().join("web");
            let packed = Command::new("tar")
                .arg("-czf")
                .arg(web.join("slate.tar.gz"))
                .arg("-C")
                .arg(made.path())
                .arg("slate")
                .status()
                .unwrap();
            assert!(packed.success());
            let bytes = std::fs::read(web.join("slate.tar.gz")).unwrap();
            let comment = format!("timestamp:1\tfile:slate.tar.gz\tversion:{signed}");
            let signature =
                minisign::sign(None, &self.key.sk, &bytes[..], Some(&comment), None).unwrap();
            let list = serde_json::json!({
                "version": version,
                "platforms": { slate_core::update::server_platform(): {
                    "url": format!("{}/slate.tar.gz", self.address),
                    "signature": encode(signature.into_string()),
                }}
            });
            std::fs::write(web.join("latest.json"), list.to_string()).unwrap();
        }

        fn command(&self, program: &Path, args: &[&str]) -> Command {
            let mut command = Command::new(program);
            command
                .args(args)
                .env("HOME", self.home())
                .env("SLATE_CONFIG_DIR", self.dir.path().join("config"))
                .env("SLATE_CACHE_DIR", self.dir.path().join("cache"))
                .env("SLATE_DATA_DIR", self.dir.path().join("data"))
                .env("SLATE_UPDATE_URL", format!("{}/latest.json", self.address))
                .env(
                    "SLATE_UPDATE_KEY",
                    encode(self.key.pk.to_box().unwrap().into_string()),
                )
                // The web server is this computer.
                .env("no_proxy", "127.0.0.1");
            command
        }

        fn slate(&self, args: &[&str]) -> Output {
            self.command(&self.home().join(".local/bin/slate"), args)
                .output()
                .unwrap()
        }

        fn version(&self) -> String {
            let out = Command::new(self.home().join(".local/bin/slate"))
                .arg("--version")
                .output()
                .unwrap();
            text(&out.stdout)
        }

        /// A `slate mcp` session, with its stdin held open.
        fn session(&self) -> Child {
            self.command(&self.home().join(".local/bin/slate"), &["mcp"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        }

        /// Waits until the installed slate says `version`.
        fn becomes(&self, version: &str) {
            let from = Instant::now();
            while self.version() != format!("slate {version}\n") {
                assert!(from.elapsed() < Duration::from_secs(30), "no update came");
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }

    fn text(bytes: &[u8]) -> String {
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    /// Asks an open session to start, and gives its answer: the first line
    /// it printed.
    fn starts(session: &mut Child) -> String {
        let hello = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#;
        writeln!(session.stdin.as_mut().unwrap(), "{hello}").unwrap();
        let mut line = String::new();
        BufReader::new(session.stdout.as_mut().unwrap())
            .read_line(&mut line)
            .unwrap();
        line
    }

    #[test]
    fn update_says_what_it_does_and_installs_the_newest() {
        let server = Server::new();
        server.publish("99.0.0", "99.0.0");

        let check = server.slate(&["update", "--check"]);
        assert!(check.status.success(), "{check:?}");
        assert_eq!(
            text(&check.stdout),
            format!(
                "slate 99.0.0 is out (this is {HERE}). What's new: https://github.com/scott-janes/slate/releases/tag/v99.0.0\n`slate update` installs it\n"
            )
        );
        assert_eq!(server.version(), format!("slate {HERE}\n"));

        let update = server.slate(&["update"]);
        assert!(update.status.success(), "{update:?}");
        assert!(text(&update.stdout).contains("Installed slate 99.0.0 in "));
        assert_eq!(server.version(), "slate 99.0.0\n");
    }

    #[test]
    fn the_newest_says_so() {
        let server = Server::new();
        server.publish(HERE, HERE);

        let out = server.slate(&["update"]);

        assert!(out.status.success(), "{out:?}");
        assert_eq!(text(&out.stdout), format!("slate {HERE} is the newest\n"));
    }

    #[test]
    fn a_file_signed_for_another_version_is_refused() {
        let server = Server::new();
        server.publish("99.0.0", "0.1.0");

        let out = server.slate(&["update"]);

        assert!(!out.status.success());
        let said = text(&out.stderr);
        assert!(said.contains("isn't signed as slate 99.0.0"), "{said}");
        assert!(said.contains(&format!("slate {HERE} is still installed")));
        assert_eq!(server.version(), format!("slate {HERE}\n"));
    }

    #[test]
    fn a_slate_the_script_did_not_install_is_left_alone() {
        let server = Server::new();
        server.publish("99.0.0", "99.0.0");

        let out = server
            .command(Path::new(env!("CARGO_BIN_EXE_slate")), &["update"])
            .output()
            .unwrap();

        assert!(!out.status.success());
        let said = text(&out.stderr);
        assert!(said.contains("the install script didn't put"), "{said}");
        assert_eq!(server.version(), format!("slate {HERE}\n"));
    }

    #[test]
    fn sessions_update_it_for_the_next_one_without_a_word_on_stdout() {
        let server = Server::new();
        server.publish("99.0.0", "99.0.0");

        let mut sessions = [server.session(), server.session()];
        for session in &mut sessions {
            let answer = starts(session);
            assert!(answer.starts_with(r#"{"jsonrpc""#), "{answer}");
            assert!(answer.contains(HERE), "{answer}");
        }
        server.becomes("99.0.0");

        let mut logs = String::new();
        for mut session in sessions {
            // Gives the log its line, then ends the session.
            std::thread::sleep(Duration::from_millis(500));
            drop(session.stdin.take());
            let mut rest = String::new();
            session
                .stdout
                .take()
                .unwrap()
                .read_to_string(&mut rest)
                .unwrap();
            assert_eq!(rest, "");
            let done = session.wait_with_output().unwrap();
            assert!(done.status.success());
            logs += &text(&done.stderr);
        }
        let line = "slate mcp: installed slate 99.0.0, for the next session";
        assert_eq!(logs.matches(line).count(), 1, "{logs}");
        let asked = server.asked.lock().unwrap().clone();
        assert_eq!(asked, ["latest.json", "slate.tar.gz"]);
    }

    #[test]
    fn a_session_that_ends_at_once_still_updates() {
        let server = Server::new();
        server.publish("99.0.0", "99.0.0");

        let mut session = server.session();
        starts(&mut session);
        session.kill().unwrap();
        session.wait().unwrap();

        server.becomes("99.0.0");
    }

    #[test]
    fn turned_off_or_not_the_scripts_a_session_asks_no_one() {
        let server = Server::new();
        server.publish("99.0.0", "99.0.0");
        let own = Path::new(env!("CARGO_BIN_EXE_slate"));
        let not_the_scripts = server
            .command(own, &["mcp"])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(text(&not_the_scripts.stdout), "");

        let config = server.dir.path().join("config");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(
            config.join("config.toml"),
            "[updates]\ninstall_without_app = false\n",
        )
        .unwrap();
        let mut session = server.session();
        starts(&mut session);
        std::thread::sleep(Duration::from_millis(500));
        drop(session.stdin.take());
        session.wait().unwrap();

        assert_eq!(server.asked.lock().unwrap().len(), 0);
        assert_eq!(server.version(), format!("slate {HERE}\n"));
    }
}

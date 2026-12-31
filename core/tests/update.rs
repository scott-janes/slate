//! Updating slate (`update.rs`): versions, when to look, signatures (made
//! with throwaway keys), how each kind of app is updated, and a server's
//! slate replaced in a temp home. `curl` is answered from a folder; `tar`
//! and the downloaded slate (a script) are run for real.

use std::path::Path;

use base64::Engine;
use slate_core::launcher;
use slate_core::platform::Os;
use slate_core::update::{
    AppBuild, AppInstall, Closing, PUBLIC_KEY, Package, Release, Version, due, other_slates, verify,
};

/// A key of the test's own.
struct Key(minisign::KeyPair);

fn encode(text: String) -> String {
    base64::engine::general_purpose::STANDARD.encode(text)
}

impl Key {
    fn new() -> Self {
        // What Tauri's keys are.
        let alg = minisign::KeyAlgorithm::Ed25519;
        Self(minisign::KeyPair::generate_unencrypted_keypair(alg).unwrap())
    }

    fn public(&self) -> String {
        encode(self.0.pk.to_box().unwrap().into_string())
    }

    /// As `tauri signer sign` signs, with the trusted comment `comment`.
    fn sign(&self, bytes: &[u8], comment: &str) -> String {
        let signed = minisign::sign(None, &self.0.sk, bytes, Some(comment), None).unwrap();
        encode(signed.into_string())
    }
}

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

#[test]
fn versions_compare_by_number_and_nothing_else_is_one() {
    assert!(v("0.10.0") > v("0.9.9"));
    assert!(v("1.0.0") > v("0.99.99"));
    assert_eq!(v("v0.4.1"), v("0.4.1"));
    assert_eq!(v("v0.4.1").to_string(), "0.4.1");
    assert_eq!(
        v("0.4.1").page(),
        "https://github.com/scott-janes/slate/releases/tag/v0.4.1"
    );
    for bad in [
        "",
        "0.4",
        "0.4.1.2",
        "0.4.x",
        "0.4.1-beta",
        "0..1",
        "+1.0.0",
    ] {
        assert_eq!(Version::parse(bad), None, "{bad}");
    }
}

#[test]
fn a_look_is_due_once_a_day() {
    let now = 1_800_000_000;
    assert!(due(None, now));
    assert!(!due(Some(now - 86_399), now));
    assert!(due(Some(now - 86_400), now));
    // The clock was ahead when it last looked.
    assert!(due(Some(now + 5), now));
}

#[test]
fn a_file_signed_for_the_version_is_taken_and_any_other_refused() {
    let key = Key::new();
    let comment = "timestamp:1800000000\tfile:slate.tar.gz\tversion:0.4.1";
    let good = key.sign(b"slate", comment);
    let check = |bytes: &[u8], signature: &str, key: &str, version: &str| {
        verify(bytes, signature, key, v(version)).map_err(|e| e.to_string())
    };

    assert_eq!(check(b"slate", &good, &key.public(), "0.4.1"), Ok(()));

    let changed = check(b"slaty", &good, &key.public(), "0.4.1").unwrap_err();
    assert!(changed.contains("isn't signed as slate 0.4.1"), "{changed}");
    let missing = check(b"slate", "", &key.public(), "0.4.1").unwrap_err();
    assert!(missing.contains("it has no signature"), "{missing}");
    assert!(check(b"slate", "nonsense", &key.public(), "0.4.1").is_err());
    // Another key's, and slate's own real key, which signed none of this.
    assert!(check(b"slate", &good, &Key::new().public(), "0.4.1").is_err());
    let real = check(b"slate", &good, PUBLIC_KEY, "0.4.1").unwrap_err();
    assert!(!real.contains("can't be read"), "{real}");
    // An older release's file under a new version's name.
    let old = check(b"slate", &good, &key.public(), "0.5.0").unwrap_err();
    assert!(old.contains("it is signed as 0.4.1"), "{old}");
    let unnamed = key.sign(b"slate", "timestamp:1800000000\tfile:slate.tar.gz");
    let unnamed = check(b"slate", &unnamed, &key.public(), "0.4.1").unwrap_err();
    assert!(unnamed.contains("names no version"), "{unnamed}");
}

#[test]
fn a_release_lists_a_file_per_platform() {
    let release = Release::parse(
        r#"{"version": "0.4.1", "platforms": {"linux-x86_64": {"url": "https://x/a", "signature": "s"}}}"#,
    )
    .unwrap();

    assert_eq!(release.version, v("0.4.1"));
    assert_eq!(release.file("linux-x86_64").unwrap().url, "https://x/a");
    let none = release.file("darwin-x86_64").unwrap_err().to_string();
    assert_eq!(
        none,
        "slate 0.4.1 has no build for this computer (darwin-x86_64)"
    );
    assert!(Release::parse("<html>").is_err());
    assert!(Release::parse(r#"{"version": "soon", "platforms": {}}"#).is_err());
}

#[test]
fn only_a_released_app_that_can_replace_itself_does() {
    let build =
        |released, os, package, exe: &'static str, appimage: Option<&'static str>, writable| {
            AppInstall::of(&AppBuild {
                released,
                os,
                package,
                exe: Path::new(exe),
                appimage: appimage.map(Path::new),
                writable,
            })
        };
    let app = "/Applications/slate.app/Contents/MacOS/slate";
    let image = Some("/home/me/slate.AppImage");
    let mounted = "/tmp/.mount_slate/usr/bin/slate";
    use AppInstall::*;
    use Package::*;

    assert_eq!(build(true, Os::Mac, App, app, None, false), Itself);
    assert_eq!(
        build(true, Os::Windows, Nsis, "slate.exe", None, true),
        Itself
    );
    assert_eq!(
        build(true, Os::Linux, AppImage, mounted, image, true),
        Itself
    );
    assert_eq!(
        build(true, Os::Linux, Package::Deb, "/usr/bin/slate", None, false),
        AppInstall::Deb
    );
    // A .deb's slate started from an AppImage's terminal.
    assert_eq!(
        build(true, Os::Linux, Package::Deb, "/usr/bin/slate", image, true),
        AppInstall::Deb
    );
    // `make install`, `make app`, `make dev`.
    assert_eq!(build(false, Os::Mac, App, app, None, true), Built);
    assert_eq!(
        build(false, Os::Linux, AppImage, mounted, image, true),
        Built
    );
    // Run from the disk image, or where macOS moved it.
    assert_eq!(
        build(
            true,
            Os::Mac,
            App,
            "/Volumes/slate/slate.app/Contents/MacOS/slate",
            None,
            true
        ),
        Stuck
    );
    assert_eq!(
        build(true, Os::Linux, AppImage, mounted, image, false),
        Stuck
    );
    assert_eq!(
        build(true, Os::Windows, Other, "slate.exe", None, true),
        Stuck
    );
}

#[test]
fn a_restart_says_what_it_closes() {
    let closing = |runs, followed, others| {
        Closing {
            runs,
            followed,
            others,
        }
        .warning()
    };

    assert_eq!(closing(0, 0, Some(0)), None);
    assert_eq!(
        closing(1, 0, Some(0)).unwrap(),
        "An agent run is under way. Restarting stops it; Run goes on in the same session."
    );
    assert_eq!(
        closing(0, 2, Some(1)).unwrap(),
        "2 runs in T3 Code go on there, but slate stops following them. An agent is using slate (slate mcp), which the installer closes: it has no slate until you restart its session."
    );
    assert!(closing(0, 0, None).unwrap().contains("couldn't see"));
}

#[test]
fn other_slates_are_counted_from_tasklist() {
    let list = "\"slate.exe\",\"4312\",\"Console\",\"1\",\"85,120 K\"\r\n\"slate.exe\",\"9001\",\"Console\",\"1\",\"12,004 K\"\r\n\"slate.exe\",\"9002\",\"Console\",\"1\",\"12,004 K\"\r\n";
    assert_eq!(other_slates(list, 4312), 2);
    assert_eq!(
        other_slates(
            "INFO: No tasks are running which match the specified criteria.\r\n",
            1
        ),
        0
    );
}

/// An update puts the new app where the old one was, so `~/.local/bin/slate`
/// and the MCP servers registered by it still start slate.
#[cfg(unix)]
#[test]
fn the_launcher_still_starts_an_app_that_was_replaced_where_it_is() {
    let home = tempfile::tempdir().unwrap();
    for (os, file) in [
        (Os::Mac, "slate.app/Contents/MacOS/slate"),
        (Os::Linux, "slate.AppImage"),
    ] {
        let exe = home.path().join(file);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "old").unwrap();
        let _ = std::fs::remove_file(home.path().join(".local/bin/slate"));
        launcher::install(os, home.path(), &exe).unwrap();

        std::fs::remove_file(&exe).unwrap();
        std::fs::write(&exe, "new").unwrap();

        let link = home.path().join(".local/bin/slate");
        assert_eq!(std::fs::read_to_string(link).unwrap(), "new", "{file}");
    }
}

/// `~/.local/lib/slate`, as the install script makes it.
#[cfg(target_os = "linux")]
mod server {
    use super::{Key, v};
    use slate_core::dirs::Dirs;
    use slate_core::runner::{CommandRunner, Ran, SystemRunner};
    use slate_core::update::{
        AutoUpdate, Checked, Release, ServerInstall, Source, check, server_platform,
    };
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::Mutex;

    const NOW: i64 = 1_800_000_000;

    /// The web: `https://web/<name>` is the file `<name>` in `dir`.
    struct Web {
        dir: PathBuf,
        /// The downloader installed here.
        has: &'static str,
        asked: Mutex<Vec<String>>,
    }

    impl CommandRunner for Web {
        fn run(&self, program: &str, args: &[&str], cwd: &Path) -> Result<Ran, String> {
            if !["curl", "wget"].contains(&program) {
                return SystemRunner::default().run(program, args, cwd);
            }
            if program != self.has {
                return Err(format!("`{program}` isn't installed"));
            }
            let after = |flag: &str| args[args.iter().position(|a| *a == flag).unwrap() + 1];
            let name = after("--").strip_prefix("https://web/").unwrap();
            self.asked.lock().unwrap().push(name.to_string());
            let to = after(if program == "curl" { "-o" } else { "-O" });
            Ok(match std::fs::copy(self.dir.join(name), to) {
                Ok(_) => Ran::default(),
                Err(_) => Ran {
                    code: 22,
                    stderr: "curl: (22) error: 404\n".to_string(),
                    ..Ran::default()
                },
            })
        }
    }

    struct Server {
        dir: tempfile::TempDir,
        key: Key,
        web: Web,
    }

    impl Server {
        /// A server with slate 0.3.1 on it.
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let web = Web {
                dir: dir.path().join("web"),
                has: "curl",
                asked: Mutex::default(),
            };
            std::fs::create_dir_all(&web.dir).unwrap();
            let bin = dir.path().join("home/.local/bin");
            std::fs::create_dir_all(&bin).unwrap();
            let server = Self {
                dir,
                key: Key::new(),
                web,
            };
            server.build(&server.home().join(".local/lib"), "0.3.1");
            std::os::unix::fs::symlink(server.program(), bin.join("slate")).unwrap();
            server
        }

        fn home(&self) -> PathBuf {
            self.dir.path().join("home")
        }

        fn program(&self) -> PathBuf {
            self.home().join(".local/lib/slate/slate")
        }

        /// A stand-in slate in `dir/slate` that says it is `version`.
        fn build(&self, dir: &Path, version: &str) {
            let slate = dir.join("slate");
            std::fs::create_dir_all(slate.join("plugin")).unwrap();
            let program = slate.join("slate");
            std::fs::write(&program, format!("#!/bin/sh\necho 'slate {version}'\n")).unwrap();
            std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
        }

        /// Puts a release `version` on the web, its slate saying `says`, with
        /// the signature `sign` makes of it.
        fn publish(&self, version: &str, says: &str, sign: impl Fn(&[u8]) -> String) {
            let made = tempfile::tempdir().unwrap();
            self.build(made.path(), says);
            let file = self.web.dir.join("slate.tar.gz");
            let packed = Command::new("tar")
                .arg("-czf")
                .arg(&file)
                .arg("-C")
                .arg(made.path())
                .arg("slate")
                .status()
                .unwrap();
            assert!(packed.success());
            let signature = sign(&std::fs::read(&file).unwrap());
            let list = serde_json::json!({
                "version": version,
                "platforms": {
                    server_platform(): { "url": "https://web/slate.tar.gz", "signature": signature }
                }
            });
            std::fs::write(self.web.dir.join("latest.json"), list.to_string()).unwrap();
        }

        fn signed(&self, version: &str) -> impl Fn(&[u8]) -> String {
            let comment = format!("timestamp:1\tfile:slate.tar.gz\tversion:{version}");
            move |bytes| self.key.sign(bytes, &comment)
        }

        fn source(&self) -> Source {
            Source {
                latest: "https://web/latest.json".to_string(),
                key: self.key.public(),
            }
        }

        fn install(&self) -> ServerInstall {
            ServerInstall::find(&self.home(), &self.program()).expect("the script's install")
        }

        /// `slate update`: what was refused, if it was.
        fn update(&self) -> Result<(), String> {
            let release = match check(&self.source(), v("0.3.1"), &self.web) {
                Ok(Checked::Newer(release)) => release,
                Ok(Checked::Newest) => return Err("newest".to_string()),
                Err(e) => return Err(e.to_string()),
            };
            self.install()
                .install(&self.source(), &release, &self.web)
                .map_err(|e| e.to_string())
        }

        fn auto(&self, now: i64) -> Result<AutoUpdate, String> {
            let dirs = Dirs::under_home(&self.home());
            self.install()
                .auto_update(&self.source(), &dirs, v("0.3.1"), now, &self.web)
                .map_err(|e| e.to_string())
        }

        /// What `slate --version` says, by the link.
        fn says(&self) -> String {
            let out = Command::new(self.home().join(".local/bin/slate"))
                .output()
                .unwrap();
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        }

        /// What is in `~/.local/lib` beside the lock.
        fn left(&self) -> Vec<String> {
            std::fs::read_dir(self.home().join(".local/lib"))
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .filter(|n| n != "slate" && n != ".slate-update.lock")
                .collect()
        }
    }

    #[test]
    fn a_signed_newer_release_is_swapped_in() {
        for has in ["curl", "wget"] {
            let mut server = Server::new();
            server.web.has = has;
            server.publish("0.4.0", "0.4.0", server.signed("0.4.0"));

            assert_eq!(server.update(), Ok(()), "{has}");

            assert_eq!(server.says(), "slate 0.4.0");
            assert!(server.home().join(".local/lib/slate/plugin").is_dir());
            assert_eq!(server.left(), Vec::<String>::new());
        }
    }

    #[test]
    fn a_download_that_is_not_signed_for_it_changes_nothing() {
        let server = Server::new();
        let other = Key::new();
        let refused = [
            (String::new(), "it has no signature"),
            (other.sign(b"else", "version:0.4.0"), "0.4.0"),
        ];
        for (signature, why) in refused {
            server.publish("0.4.0", "0.4.0", |_| signature.clone());
            let e = server.update().unwrap_err();
            assert!(e.contains("isn't signed as slate 0.4.0"), "{e}");
            assert!(e.contains(why), "{e}");
        }
        // An older slate, truly signed, listed as a newer one.
        server.publish("0.4.0", "0.2.0", server.signed("0.2.0"));
        let e = server.update().unwrap_err();
        assert!(e.contains("it is signed as 0.2.0"), "{e}");

        assert_eq!(server.says(), "slate 0.3.1");
        assert_eq!(server.left(), Vec::<String>::new());
    }

    #[test]
    fn a_download_that_does_not_run_here_changes_nothing() {
        let server = Server::new();
        server.publish("0.4.0", "0.3.9", server.signed("0.4.0"));

        let e = server.update().unwrap_err();

        assert!(e.contains("doesn't work here"), "{e}");
        assert_eq!(server.says(), "slate 0.3.1");
        assert_eq!(server.left(), Vec::<String>::new());
    }

    #[test]
    fn the_same_or_an_older_release_is_not_an_update() {
        let server = Server::new();
        for version in ["0.3.1", "0.3.0"] {
            server.publish(version, version, server.signed(version));
            assert_eq!(server.update(), Err("newest".to_string()), "{version}");
        }
    }

    #[test]
    fn offline_is_said_with_the_address() {
        let server = Server::new();

        let e = server.update().unwrap_err();

        assert_eq!(
            e,
            "couldn't download https://web/latest.json: curl: (22) error: 404"
        );
    }

    #[test]
    fn a_list_from_the_web_cannot_send_slate_to_a_file() {
        let server = Server::new();
        let json = format!(
            r#"{{"version": "0.4.0", "platforms": {{"{}": {{"url": "file:///etc/passwd", "signature": "x"}}}}}}"#,
            server_platform()
        );
        let release = Release::parse(&json).unwrap();

        let e = server
            .install()
            .install(&server.source(), &release, &server.web)
            .unwrap_err();

        assert!(e.to_string().contains("not https"), "{e}");
    }

    #[test]
    fn only_the_scripts_own_install_is_found() {
        let server = Server::new();
        let link = server.home().join(".local/bin/slate");
        // Started by the link, as people and agents do.
        assert!(ServerInstall::find(&server.home(), &link).is_some());
        // Another slate, started by its own path.
        let other = server.dir.path().join("other");
        server.build(&other, "0.3.1");
        assert!(ServerInstall::find(&server.home(), &other.join("slate/slate")).is_none());
        // The command is something else's now.
        std::fs::remove_file(&link).unwrap();
        std::fs::write(&link, "mine").unwrap();
        assert!(ServerInstall::find(&server.home(), &server.program()).is_none());
    }

    #[test]
    fn a_session_updates_at_most_once_a_day() {
        let server = Server::new();
        // Offline: that was today's look.
        assert!(server.auto(NOW).is_err());
        server.publish("0.4.0", "0.4.0", server.signed("0.4.0"));
        assert_eq!(server.auto(NOW + 3600), Ok(AutoUpdate::Nothing));
        assert_eq!(server.says(), "slate 0.3.1");

        let next = server.auto(NOW + 86_400);

        assert_eq!(next, Ok(AutoUpdate::Installed(v("0.4.0"))));
        assert_eq!(server.says(), "slate 0.4.0");
        assert_eq!(server.web.asked.lock().unwrap().len(), 3);
    }

    #[test]
    fn sessions_that_start_together_update_once() {
        let server = Server::new();
        server.publish("0.4.0", "0.4.0", server.signed("0.4.0"));

        let done: Vec<_> = std::thread::scope(|s| {
            let started: Vec<_> = (0..4).map(|_| s.spawn(|| server.auto(NOW))).collect();
            started.into_iter().map(|t| t.join().unwrap()).collect()
        });

        let installed = done
            .iter()
            .filter(|d| **d == Ok(AutoUpdate::Installed(v("0.4.0"))))
            .count();
        assert_eq!(installed, 1, "{done:?}");
        assert!(done.iter().all(Result::is_ok), "{done:?}");
        assert_eq!(server.web.asked.lock().unwrap().len(), 2);
        assert_eq!(server.says(), "slate 0.4.0");
        assert_eq!(server.left(), Vec::<String>::new());
    }

    #[test]
    fn what_a_killed_update_left_is_cleared() {
        let server = Server::new();
        let left = server.home().join(".local/lib/.slate-update.abc");
        std::fs::create_dir_all(left.join("slate")).unwrap();
        server.publish("0.4.0", "0.4.0", server.signed("0.4.0"));

        server.update().unwrap();

        assert_eq!(server.left(), Vec::<String>::new());
    }
}

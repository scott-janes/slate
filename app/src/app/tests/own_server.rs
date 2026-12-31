//! "Set up my server" over real SSH: an SSH server in this process that
//! answers the set-up script as a server with Forgejo would, and serves the
//! repositories to the system's own `ssh` and git with the key it was given.

use super::*;
use russh::keys::{Algorithm, HashAlg, PrivateKey, PublicKey};
use russh::server::{self, Auth, Msg, Session, VerifiedPublicKey};
use russh::{Channel, ChannelId};
use std::collections::HashMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const PASSWORD: &str = "hunter2";

/// What the server has: the repositories' folder, and the keys let in.
struct Box_ {
    repos: PathBuf,
    port: u16,
    host_key: String,
    keys: Mutex<Vec<PublicKey>>,
}

struct Client {
    server: Arc<Box_>,
    channels: HashMap<ChannelId, Channel<Msg>>,
}

/// The value the script's `name='…'` line sets.
fn set(script: &str, name: &str) -> String {
    script
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{name}='"))?.strip_suffix('\''))
        .unwrap()
        .to_string()
}

impl Box_ {
    /// The set-up script's answer.
    fn answer(&self, script: &str) -> String {
        let repo = self.repos.join(format!("{}.git", set(script, "REPO")));
        if !repo.exists() {
            if set(script, "WANT") == "get" {
                return "slate-error: The server has no Space called that.\n".to_string();
            }
            let made = std::process::Command::new("git")
                .args(["init", "--quiet", "--bare"])
                .arg(&repo)
                .status()
                .unwrap();
            assert!(made.success());
        }
        let key = PublicKey::from_openssh(&set(script, "KEY")).unwrap();
        self.keys.locked().push(key);
        format!(
            "slate-step: Starting Forgejo\nslate-host-key: {}\nslate-ready: {}\n",
            self.host_key, self.port
        )
    }
}

impl server::Handler for Client {
    type Error = russh::Error;

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        Ok(match (user, password) {
            ("me", PASSWORD) => Auth::Accept,
            _ => Auth::reject(),
        })
    }

    async fn auth_publickey(
        &mut self,
        user: &str,
        key: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        let keys = self.server.keys.locked();
        let known = keys
            .iter()
            .any(|k| k.key_data() == key.public_key.key_data());
        Ok(match user == "git" && known {
            true => Auth::Accept,
            false => Auth::reject(),
        })
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channels.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    async fn exec_request(
        &mut self,
        id: ChannelId,
        command: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let command = String::from_utf8_lossy(command).into_owned();
        let channel = self.channels.remove(&id).unwrap();
        let handle = session.handle();
        let server = self.server.clone();
        session.channel_success(id)?;
        tokio::spawn(async move {
            let (mut from, mut to) = tokio::io::split(channel.into_stream());
            let code = if command == "sh -s" {
                let mut script = String::new();
                from.read_to_string(&mut script).await.unwrap();
                to.write_all(server.answer(&script).as_bytes())
                    .await
                    .unwrap();
                0
            } else {
                // `git-receive-pack '/slate/notes.git'`, as git asks.
                let (program, path) = command.split_once(' ').unwrap();
                let name = path.trim_matches('\'').strip_prefix("/slate/").unwrap();
                let mut git = tokio::process::Command::new("git")
                    .arg(program.strip_prefix("git-").unwrap())
                    .arg(server.repos.join(name))
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::piped())
                    .spawn()
                    .unwrap();
                let (mut stdin, mut stdout) =
                    (git.stdin.take().unwrap(), git.stdout.take().unwrap());
                let feeding = tokio::spawn(async move {
                    let _ = tokio::io::copy(&mut from, &mut stdin).await;
                });
                tokio::io::copy(&mut stdout, &mut to).await.unwrap();
                let status = git.wait().await.unwrap();
                feeding.abort();
                status.code().unwrap_or(1) as u32
            };
            let _ = handle.exit_status_request(id, code).await;
            let _ = handle.eof(id).await;
            let _ = handle.close(id).await;
        });
        Ok(())
    }
}

/// A server on a free port of this computer: its address, its fingerprint.
fn serve(root: &std::path::Path) -> (String, String) {
    let key = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap();
    let print = key.public_key().fingerprint(HashAlg::Sha256).to_string();
    let host_key = key.public_key().to_openssh().unwrap();
    let repos = root.join("server's repos");
    std::fs::create_dir_all(&repos).unwrap();
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            tell.send(port).unwrap();
            let server = Arc::new(Box_ {
                repos,
                port,
                host_key,
                keys: Mutex::default(),
            });
            let mut config = server::Config::default();
            config.keys = vec![key];
            config.auth_rejection_time = std::time::Duration::from_millis(10);
            let config = Arc::new(config);
            loop {
                let (socket, _) = listener.accept().await.unwrap();
                let client = Client {
                    server: server.clone(),
                    channels: HashMap::new(),
                };
                let config = config.clone();
                tokio::spawn(async move {
                    if let Ok(running) = server::run_stream(config, socket, client).await {
                        let _ = running.await;
                    }
                });
            }
        });
    });
    (format!("127.0.0.1:{}", told.recv().unwrap()), print)
}

fn login(address: &str, password: &str, fingerprint: &str) -> ServerLogin {
    ServerLogin {
        address: address.to_string(),
        user: "me".to_string(),
        password: password.to_string(),
        fingerprint: fingerprint.to_string(),
    }
}

#[test]
fn a_space_goes_to_the_server_and_comes_down_on_another_computer() {
    let dir = tempfile::TempDir::new().unwrap();
    let (address, print) = serve(dir.path());
    there_and_back(dir.path(), &address, "me", PASSWORD, &print);
}

/// The same with a real server: Forgejo in its Docker. Not run by default:
/// `SLATE_TEST_SERVER='<address> <user> <password>'`, with a server to spare
/// (docs/testing.md).
#[test]
#[ignore = "needs a server with Docker"]
fn a_real_server_is_set_up() {
    let given = std::env::var("SLATE_TEST_SERVER").unwrap();
    let mut given = given.split(' ');
    let mut next = || given.next().unwrap().to_string();
    let (address, user, password) = (next(), next(), next());
    let dir = tempfile::TempDir::new().unwrap();
    let config = config_with_space(dir.path());
    let print = server_key(&config, &address).unwrap().fingerprint;
    there_and_back(dir.path(), &address, &user, &password, &print);
}

/// Uploads a Space, gets it on "another computer", and syncs both ways.
fn there_and_back(root: &std::path::Path, address: &str, user: &str, password: &str, print: &str) {
    let me = || ServerLogin {
        user: user.to_string(),
        ..login(address, password, print)
    };
    // A space and a quote in the path to slate's key and known hosts.
    let config = config_with_space(root).with_data_root(root.join("it's data"));

    let key = server_key(&config, address).unwrap();
    assert_eq!((key.fingerprint.as_str(), key.trusted), (print, None));

    let mut steps = Vec::new();
    let mut step = |s: &str| steps.push(s.to_string());
    let syncs = Syncs::default();
    upload_to_server(&config, &syncs, "notes", me(), false, &mut step).unwrap();

    println!("{steps:#?}");
    assert!(steps.contains(&"Starting Forgejo".to_string()));
    assert_eq!(steps.last().unwrap(), "Uploading your notes");
    let known = server_key(&config, address).unwrap().trusted;
    assert_eq!(known.as_deref(), Some(print));
    let info = notes(&config).history_info().unwrap();
    assert!(info.repo && info.remote && info.upstream);

    // Another computer: no config yet, so the built-in `chalk`, no folder.
    let other = SpacesConfig::new(root.join("new/config"), root.join("new/home"))
        .with_cache_root(root.join("new/cache"))
        .with_data_root(root.join("new/data"));
    get_from_server(&other, "chalk", "notes", me(), &mut |_| {}).unwrap();
    let view = space(&other, "chalk", None, AppMode::Today).unwrap();
    assert_eq!(view.pages, ["b.md", "plans/a.md"]);

    // And from its Settings, beside the Spaces it has.
    let folder = root.join("new/home/more");
    let spaces = get_new_from_server(&other, "more", &folder, "notes", me(), &mut |_| {}).unwrap();
    assert_eq!(spaces.last().unwrap().name, "more");
    assert!(folder.join("plans/a.md").exists());

    // From here on it is a plain sync, both ways.
    std::fs::write(root.join("new/home/chalk/c.md"), "# C\n").unwrap();
    let theirs = WindowSpace::new(&other, "chalk", None);
    theirs
        .with(|s| s.commit_pages(&["c.md".into()], By::You).map_err(message))
        .unwrap();
    assert!(Syncs::default().sync(&other, "chalk").unwrap().pushed);
    assert!(syncs.sync(&config, "notes").unwrap().pulled);
    assert!(root.join("notes/c.md").exists());
}

#[test]
fn a_wrong_password_or_another_server_gets_nowhere() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    let (address, print) = serve(root);
    let config = config_with_space(root);
    let send = |login| {
        upload_to_server(
            &config,
            &Syncs::default(),
            "notes",
            login,
            false,
            &mut |_| {},
        )
        .unwrap_err()
    };

    let err = send(login(&address, "wrong", &print));
    assert_eq!(
        err,
        format!("{address} didn't accept that username and password")
    );

    let err = send(login(&address, PASSWORD, "SHA256:other"));
    assert!(err.contains("another fingerprint"), "{err}");

    // No password: the user's keys, and there are none in this home.
    let err = send(login(&address, "", &print));
    assert!(err.contains("didn't accept an SSH key of yours"), "{err}");

    let err = server_key(&config, "me@nas").unwrap_err();
    assert!(err.starts_with("`me@nas` isn't a server address"), "{err}");
}

/// Someone at a terminal, who says yes and types `PASSWORD`.
#[derive(Default)]
struct Typing(Vec<String>);

impl crate::get::Asked for Typing {
    fn say(&mut self, line: &str) {
        self.0.push(line.to_string());
    }
    fn yes(&mut self, question: &str) -> Result<bool, String> {
        self.0.push(format!("yes to {question}"));
        Ok(true)
    }
    fn password(&mut self, question: &str) -> Result<String, String> {
        self.0.push(question.to_string());
        Ok(PASSWORD.to_string())
    }
}

#[test]
fn slate_get_brings_a_space_from_a_server_and_asks_about_it_once() {
    let dir = tempfile::TempDir::new().unwrap();
    let root = dir.path();
    let (address, print) = serve(root);
    let first = config_with_space(root);
    let syncs = Syncs::default();
    let me = login(&address, PASSWORD, &print);
    upload_to_server(&first, &syncs, "notes", me, false, &mut |_| {}).unwrap();
    let new = SpacesConfig::new(root.join("new/config"), root.join("new/home"))
        .with_cache_root(root.join("new/cache"))
        .with_data_root(root.join("new/data"));
    let get = |folder: &str| {
        let folder = root.join(folder).display().to_string();
        let from = format!("me@{address}");
        let args = ["notes", "--from", &from, "--to", &folder].map(str::to_string);
        let mut typing = Typing::default();
        let want = crate::get::Want::parse(&args).unwrap();
        crate::get::get(&new, &want, &mut typing).map(|()| typing.0)
    };

    let said = get("new/notes").unwrap();

    assert_eq!(
        said[0],
        format!("yes to {address} shows the fingerprint {print}. Is it your server?")
    );
    assert!(said[1].starts_with(&format!("Password of me on {address}")));
    assert!(root.join("new/notes/b.md").exists());
    let spaces = new.load().unwrap();
    assert_eq!(spaces.default_space().name(), "notes");
    assert_eq!(
        new.load_settings().unwrap().history.auto_sync_spaces,
        ["notes"]
    );

    // The server is known now; the folder went, and comes back.
    std::fs::rename(root.join("new/notes"), root.join("new/gone")).unwrap();
    let said = get("new/notes").unwrap();
    assert!(said[0].starts_with("Password of me on "), "{said:#?}");
    assert!(root.join("new/notes/b.md").exists());
}

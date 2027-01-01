//! "Set up my server": a Space synced through a Forgejo that slate starts in
//! Docker on the user's own server. [`upload`] sets the server up and sends
//! the Space there; [`get`] brings it to another computer.
//!
//! The server's side is one script (`server/setup.sh`), run there through a
//! [`Shell`] (the app's is SSH). It can be run again: it keeps what it finds.
//! This computer's side is [`ServerFiles`]: a key of slate's own, the host
//! keys of the servers it has met, and each repository's `core.sshCommand`
//! using the two, so nothing in the user's `~/.ssh` is read or changed. The
//! key can write to the repositories of this computer's Spaces, no others.
//! The user's password is the [`Shell`]'s alone; nothing here sees it.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::history::HistoryError;
use crate::runner::Ran;
use crate::spaces::Space;

const SETUP: &str = include_str!("server/setup.sh");

/// A shell on the server.
pub trait Shell {
    /// Runs `script` with `sh` to its end, calling `line` with each line of
    /// its stdout as it comes. `Err` when the server can't be asked.
    fn run(&self, script: &str, line: &mut dyn FnMut(&str)) -> Result<Ran, String>;
}

#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error(
        "`{0}` isn't a server address: give its name or IP address, with :port if its SSH isn't on 22"
    )]
    BadAddress(String),
    #[error("`{0}` can't be a Space's name on the server")]
    BadName(String),
    /// The script said what is wrong, or the shell did.
    #[error("{0}")]
    Server(String),
    #[error(
        "the server is set up, but this computer can't reach its port {port}: open port {port} in the server's firewall (or forward it on the router), then try again"
    )]
    PortClosed { port: u16 },
    #[error("can't write {}: {problem}", file.display())]
    File { file: PathBuf, problem: String },
    #[error(transparent)]
    History(#[from] HistoryError),
}

/// A server's SSH address, as typed: `nas.local`, `10.0.0.5:2022`, `[fd00::1]:22`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// Lower case, no brackets.
    pub host: String,
    pub port: u16,
}

impl Address {
    pub fn parse(typed: &str) -> Result<Self, ServerError> {
        let bad = || ServerError::BadAddress(typed.trim().to_string());
        let text = typed.trim();
        let (host, port) = if let Some(rest) = text.strip_prefix('[') {
            let (host, after) = rest.split_once(']').ok_or_else(bad)?;
            match after {
                "" => (host, None),
                _ => (host, Some(after.strip_prefix(':').ok_or_else(bad)?)),
            }
        } else {
            match text.split_once(':') {
                // More than one colon: a bare IPv6 address.
                Some((_, rest)) if rest.contains(':') => (text, None),
                Some((host, port)) => (host, Some(port)),
                None => (text, None),
            }
        };
        let port = match port {
            Some(port) => port.parse().ok().filter(|p| *p != 0).ok_or_else(bad)?,
            None => 22,
        };
        let v6 = host.contains(':');
        let named = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
        let fits = if v6 {
            host.parse::<std::net::Ipv6Addr>().is_ok()
        } else {
            !host.is_empty() && !host.starts_with('-') && host.chars().all(named)
        };
        if !fits {
            return Err(bad());
        }
        Ok(Self {
            host: host.to_ascii_lowercase(),
            port,
        })
    }

    /// The host as a URL has it: IPv6 in brackets.
    fn url_host(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        }
    }
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.url_host(), self.port)
    }
}

/// What slate keeps on this computer for its servers, in `<data root>/.server`.
#[derive(Debug, Clone)]
pub struct ServerFiles {
    dir: PathBuf,
}

/// A new key pair, as OpenSSH writes them.
pub struct KeyPair {
    pub private: String,
    /// `ssh-ed25519 AAAA…`, no comment.
    pub public: String,
}

impl ServerFiles {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn key(&self) -> PathBuf {
        self.dir.join("id_ed25519")
    }

    fn known_hosts(&self) -> PathBuf {
        self.dir.join("known_hosts")
    }

    /// This computer's public key, making the pair with `make` the first time.
    pub fn public_key(
        &self,
        make: impl FnOnce() -> Result<KeyPair, String>,
    ) -> Result<String, ServerError> {
        let public = self.key().with_extension("pub");
        if self.key().is_file()
            && let Ok(key) = std::fs::read_to_string(&public)
        {
            return Ok(key.trim().to_string());
        }
        let pair = make().map_err(ServerError::Server)?;
        self.write(&self.key(), &pair.private)?;
        self.write(&public, &format!("{}\n", pair.public))?;
        Ok(pair.public)
    }

    /// The fingerprint `at`'s SSH had when it was last trusted.
    pub fn trusted(&self, at: &Address) -> Option<String> {
        let text = std::fs::read_to_string(self.dir.join("servers")).ok()?;
        let at = at.to_string();
        text.lines()
            .filter_map(|l| l.split_once(' '))
            .find(|(host, _)| *host == at)
            .map(|(_, print)| print.to_string())
    }

    /// Remembers that the user trusts `fingerprint` as `at`'s.
    pub fn trust(&self, at: &Address, fingerprint: &str) -> Result<(), ServerError> {
        self.set_line(&self.dir.join("servers"), &at.to_string(), fingerprint)
    }

    /// Replaces the line of `file` starting with the word `first`.
    fn set_line(&self, file: &Path, first: &str, rest: &str) -> Result<(), ServerError> {
        let before = std::fs::read_to_string(file).unwrap_or_default();
        let mut text: String = before
            .lines()
            .filter(|l| l.split(' ').next() != Some(first))
            .map(|l| format!("{l}\n"))
            .collect();
        text.push_str(&format!("{first} {rest}\n"));
        self.write(file, &text)
    }

    /// Writes `file` whole, readable by the user only.
    fn write(&self, file: &Path, text: &str) -> Result<(), ServerError> {
        let write = || {
            std::fs::create_dir_all(&self.dir)?;
            // A temp file is made 0600 on Unix, and keeps it when renamed.
            let mut temp = tempfile::NamedTempFile::new_in(&self.dir)?;
            temp.write_all(text.as_bytes())?;
            crate::durable::sync_file(temp.as_file())?;
            crate::platform::persist(temp, file)?;
            crate::durable::sync_folder(&self.dir);
            Ok(())
        };
        write().map_err(|e: std::io::Error| ServerError::File {
            file: file.to_path_buf(),
            problem: e.to_string(),
        })
    }

    /// git's `core.sshCommand` for slate's servers: slate's key and known
    /// hosts, never asking anything. git runs it with `sh`, on Windows too,
    /// where `/` works in a path and `\` wouldn't.
    pub fn ssh_command(&self) -> String {
        let path = |p: PathBuf| {
            let p = p.display().to_string();
            if cfg!(windows) {
                p.replace('\\', "/")
            } else {
                p
            }
        };
        format!(
            "ssh -i {} -o IdentitiesOnly=yes -o {} -o StrictHostKeyChecking=yes -o BatchMode=yes -o ConnectTimeout=15",
            quoted(&path(self.key())),
            quoted(&format!(
                "UserKnownHostsFile=\"{}\"",
                path(self.known_hosts())
            )),
        )
    }
}

/// `text` as one word for `sh`.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The Space `name` as a repository's name on the server.
fn repo_name(name: &str) -> Result<&str, ServerError> {
    let name = name.trim();
    let fits = !name.is_empty()
        && name.len() <= 100
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !name.ends_with(".git")
        && !name.ends_with(".wiki")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if fits {
        Ok(name)
    } else {
        Err(ServerError::BadName(name.to_string()))
    }
}

/// What to ask of a server.
pub struct Ask<'a> {
    pub at: &'a Address,
    pub shell: &'a dyn Shell,
    pub files: &'a ServerFiles,
    /// This computer's key ([`ServerFiles::public_key`]).
    pub public_key: &'a str,
    /// This computer's name, for the key's title in Forgejo.
    pub computer: &'a str,
}

impl Ask<'_> {
    /// Runs the script for the repository `repo`; its URL.
    fn run(
        &self,
        want: &str,
        repo: &str,
        open_web: bool,
        step: &mut dyn FnMut(&str),
    ) -> Result<(String, u16), ServerError> {
        // The end of the key tells two computers of one name apart: Forgejo
        // wants each title once.
        let plain = |c: &char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
        let computer: String = self.computer.chars().filter(plain).take(40).collect();
        let tail: String = self.public_key.chars().rev().take(8).collect::<String>();
        let tail: String = tail
            .chars()
            .rev()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        let script = format!(
            "WANT={}\nREPO={}\nKEY={}\nTITLE={}\nWEB={}\n{SETUP}",
            quoted(want),
            quoted(repo),
            quoted(self.public_key),
            quoted(&format!("{computer} {tail}")),
            if open_web { "open" } else { "" },
        );
        let ran = self
            .shell
            .run(&script, &mut |line| {
                if let Some(text) = line.strip_prefix("slate-step: ") {
                    step(text);
                }
            })
            .map_err(ServerError::Server)?;
        let said = |key: &str| ran.stdout.lines().rev().find_map(|l| l.strip_prefix(key));
        if let Some(problem) = said("slate-error: ") {
            return Err(ServerError::Server(problem.trim().to_string()));
        }
        let port = said("slate-ready: ").and_then(|p| p.trim().parse::<u16>().ok());
        let (Some(port), Some(host_key), true) = (port, said("slate-host-key: "), ran.ok()) else {
            let why = ran.stderr.lines().last().unwrap_or("it gave no answer");
            return Err(ServerError::Server(format!(
                "Setting up the server failed: {why}"
            )));
        };
        // As OpenSSH looks it up: the bare host on 22, else `[host]:port`.
        let host = match port {
            22 => self.at.host.clone(),
            _ => format!("[{}]:{port}", self.at.host),
        };
        self.files
            .set_line(&self.files.known_hosts(), &host, host_key.trim())?;
        let host = self.at.url_host();
        Ok((format!("ssh://git@{host}:{port}/slate/{repo}.git"), port))
    }
}

/// An unreachable remote, just after its server answered: a closed port.
fn port_closed(port: u16) -> impl Fn(HistoryError) -> ServerError {
    move |e| match e.is_unreachable() {
        true => ServerError::PortClosed { port },
        false => ServerError::History(e),
    }
}

/// Sets the server up for `space`, makes the server its remote and uploads
/// it: everything in the folder but what `.gitignore` leaves out. Refuses a
/// Space that syncs with something else, or is inside a bigger repository,
/// before the server is touched. `step` hears how it goes.
pub fn upload(
    space: &Space,
    ask: &Ask<'_>,
    open_web: bool,
    step: &mut dyn FnMut(&str),
) -> Result<(), ServerError> {
    let repo = repo_name(space.name())?;
    space.check_own_server(&ask.at.url_host())?;
    let (url, port) = ask.run("create", repo, open_web, step)?;
    step("Uploading your notes");
    space
        .upload_to_own_server(&url, &ask.files.ssh_command())
        .map_err(port_closed(port))
}

/// Brings the Space the server calls `name` to `folder`, which isn't there
/// yet (or is empty).
pub fn get(
    folder: &Path,
    name: &str,
    ask: &Ask<'_>,
    step: &mut dyn FnMut(&str),
) -> Result<(), ServerError> {
    let repo = repo_name(name)?;
    let (url, port) = ask.run("get", repo, false, step)?;
    step("Getting your notes");
    Space::clone_with(folder, &url, Some(&ask.files.ssh_command())).map_err(port_closed(port))
}

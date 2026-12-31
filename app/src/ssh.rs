//! slate's SSH client, for "Set up my server" (`slate_core::server`): a
//! server's fingerprint, to show before anything is sent to it
//! ([`fingerprint`]), and [`Ssh`], the shell the set-up script runs in. The
//! password is given to the server the user confirmed and to nothing else:
//! it is never written down, and never in an error. git's own SSH, for the
//! syncs, is the system's `ssh` with slate's key ([`new_key`]).

use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::client::{self, AuthResult, Handle, KeyboardInteractiveAuthResponse};
use russh::keys::ssh_key::LineEnding;
use russh::keys::{Algorithm, HashAlg, PrivateKey, PrivateKeyWithHashAlg};
use russh::{ChannelMsg, MethodKind};
use slate_core::runner::Ran;
use slate_core::server::{Address, KeyPair, Shell};
use slate_core::sync::Locked;

/// How long the server gets to answer, and to let us in.
const ANSWER: Duration = Duration::from_secs(20);
/// How long the script may take: it can download Forgejo.
const SCRIPT: Duration = Duration::from_secs(30 * 60);

/// Takes a server with the fingerprint `wanted`, noting the one it `seen`.
struct Known {
    wanted: Option<String>,
    seen: Arc<Mutex<Option<String>>>,
}

impl client::Handler for Known {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        use russh::keys::PublicKeyOrCertificate as Server;
        let print = match server {
            Server::PublicKey { key, .. } => key.fingerprint(HashAlg::Sha256),
            Server::Certificate(cert) => cert.public_key().fingerprint(HashAlg::Sha256),
        }
        .to_string();
        let same = self.wanted.as_ref() == Some(&print);
        *self.seen.locked() = Some(print);
        Ok(same)
    }
}

/// Runs `work` to its end on this thread, which mustn't be an async one.
fn block_on<T>(work: impl Future<Output = Result<T, String>>) -> Result<T, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(work)
}

/// Connects to `at`, going on only if its fingerprint is `wanted`. Its
/// fingerprint comes back either way.
async fn connect(
    at: &Address,
    wanted: Option<&str>,
) -> Result<(Option<Handle<Known>>, String), String> {
    let seen = Arc::new(Mutex::new(None));
    let known = Known {
        wanted: wanted.map(str::to_string),
        seen: seen.clone(),
    };
    let mut config = client::Config::default();
    config.keepalive_interval = Some(Duration::from_secs(20));
    let connecting = client::connect(Arc::new(config), (at.host.as_str(), at.port), known);
    let connected = tokio::time::timeout(ANSWER, connecting).await;
    let print = seen.locked().take();
    match (connected, print) {
        (Ok(Ok(session)), Some(print)) => Ok((Some(session), print)),
        (Ok(Err(russh::Error::UnknownKey)), Some(print)) => Ok((None, print)),
        (Ok(Err(e)), _) => Err(format!("Can't connect to {at}: {e}")),
        _ => Err(format!(
            "Can't connect to {at}: no answer. Check the address, and that SSH is on there"
        )),
    }
}

/// The fingerprint `at`'s SSH shows now (`SHA256:…`). Nothing is sent to it.
pub fn fingerprint(at: &Address) -> Result<String, String> {
    block_on(async { connect(at, None).await.map(|(_, print)| print) })
}

/// A new key pair for this computer.
pub fn new_key() -> Result<KeyPair, String> {
    let made = || {
        let key = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519)?;
        Ok::<_, russh::keys::ssh_key::Error>(KeyPair {
            private: key.to_openssh(LineEnding::LF)?.to_string(),
            public: key.public_key().to_openssh()?,
        })
    };
    made().map_err(|e| format!("can't make a key: {e}"))
}

/// A login on a server.
pub struct Ssh {
    pub at: Address,
    pub user: String,
    /// Empty: the user's own keys in `<home>/.ssh` are tried instead.
    pub password: String,
    /// The fingerprint the user confirmed; no other server gets a word.
    pub fingerprint: String,
    pub home: PathBuf,
}

impl Ssh {
    async fn log_in(&self) -> Result<Handle<Known>, String> {
        let (session, print) = connect(&self.at, Some(&self.fingerprint)).await?;
        let Some(mut session) = session else {
            return Err(format!(
                "{} now answers with another fingerprint ({print}): nothing was sent to it",
                self.at
            ));
        };
        let let_in = async {
            if self.password.is_empty() {
                self.by_key(&mut session).await
            } else {
                self.by_password(&mut session).await
            }
        };
        tokio::time::timeout(ANSWER, let_in)
            .await
            .map_err(|_| format!("{} didn't answer the login", self.at))??;
        Ok(session)
    }

    async fn by_password(&self, session: &mut Handle<Known>) -> Result<(), String> {
        let failed = |e: russh::Error| format!("Logging in to {} failed: {e}", self.at);
        let remaining = match session
            .authenticate_password(&self.user, &self.password)
            .await
            .map_err(failed)?
        {
            AuthResult::Success => return Ok(()),
            AuthResult::Failure {
                remaining_methods, ..
            } => remaining_methods,
        };
        // Some servers take a password only as the answer to a question.
        if remaining.contains(&MethodKind::KeyboardInteractive) {
            let mut answer = session
                .authenticate_keyboard_interactive_start(&self.user, None)
                .await
                .map_err(failed)?;
            // The password once, then nothing to say (some ask zero questions
            // last). A second question, a code say, we can't answer.
            let mut asked = 0;
            while let KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } = &answer {
                asked += prompts.len();
                if asked > 1 {
                    return Err(format!(
                        "{} asks for more than a password, which slate can't answer. Leave the password empty to use your SSH key",
                        self.at
                    ));
                }
                let said = prompts.iter().map(|_| self.password.clone()).collect();
                answer = session
                    .authenticate_keyboard_interactive_respond(said)
                    .await
                    .map_err(failed)?;
            }
            if matches!(answer, KeyboardInteractiveAuthResponse::Success) {
                return Ok(());
            }
        } else if !remaining.contains(&MethodKind::Password) {
            return Err(format!(
                "{} doesn't take passwords. Leave the password empty to use your SSH key",
                self.at
            ));
        }
        Err(format!(
            "{} didn't accept that username and password",
            self.at
        ))
    }

    async fn by_key(&self, session: &mut Handle<Known>) -> Result<(), String> {
        let failed = |e: russh::Error| format!("Logging in to {} failed: {e}", self.at);
        for name in ["id_ed25519", "id_ecdsa", "id_rsa"] {
            // One with a passphrase doesn't load, and is passed over.
            let file = self.home.join(".ssh").join(name);
            let Ok(key) = russh::keys::load_secret_key(file, None) else {
                continue;
            };
            let hash = session.best_supported_rsa_hash().await.map_err(failed)?;
            let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash.flatten());
            let tried = session
                .authenticate_publickey(&self.user, key)
                .await
                .map_err(failed)?;
            if tried.success() {
                return Ok(());
            }
        }
        Err(format!(
            "{} didn't accept an SSH key of yours. Type the password instead (a key with a passphrase can't be used here)",
            self.at
        ))
    }

    async fn script(&self, script: &str, line: &mut dyn FnMut(&str)) -> Result<Ran, String> {
        let failed = |e: russh::Error| format!("The connection to {} failed: {e}", self.at);
        let session = self.log_in().await?;
        let mut channel = session.channel_open_session().await.map_err(failed)?;
        channel.exec(true, "sh -s").await.map_err(failed)?;
        channel.data(script.as_bytes()).await.map_err(failed)?;
        channel.eof().await.map_err(failed)?;
        let (mut stdout, mut stderr, mut code) = (Vec::new(), Vec::new(), None);
        // How much of stdout `line` has had.
        let mut told = 0;
        while let Some(message) = channel.wait().await {
            match message {
                ChannelMsg::Data { data } => {
                    stdout.extend_from_slice(&data);
                    while let Some(end) = stdout[told..].iter().position(|b| *b == b'\n') {
                        line(&String::from_utf8_lossy(&stdout[told..told + end]));
                        told += end + 1;
                    }
                }
                ChannelMsg::ExtendedData { data, .. } => stderr.extend_from_slice(&data),
                ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
                _ => {}
            }
        }
        let code = code.ok_or_else(|| format!("The connection to {} was lost", self.at))?;
        Ok(Ran {
            code: i32::try_from(code).unwrap_or(-1),
            stdout: String::from_utf8_lossy(&stdout).into_owned(),
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
        })
    }
}

impl Shell for Ssh {
    fn run(&self, script: &str, line: &mut dyn FnMut(&str)) -> Result<Ran, String> {
        block_on(async {
            tokio::time::timeout(SCRIPT, self.script(script, line))
                .await
                .map_err(|_| format!("{} took too long", self.at))?
        })
    }
}

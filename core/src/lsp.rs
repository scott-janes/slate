//! Language servers, for hover and go to definition in a code review: which
//! one a file has and how it is started (`lsp/table.rs`), talking to one over
//! its stdio (`lsp/client.rs`, its messages `lsp/framing.rs`), what a hover
//! says (`lsp/hover.rs`), where a definition is (`lsp/definition.rs`), and
//! here [`Servers`], those running for the code reviews that are open: one per
//! checkout, commit and server, started when a review opens and stopped when
//! the last review using it closes, or when nobody has asked it anything for a
//! while ([`Servers::stop_idle`]): the next question then starts it again.
//!
//! A program only ever comes from the built-in table or the user's own
//! `config.toml`, never from a Page or a repository. A server answers about
//! the files of the change as they are at the review's last commit (that text
//! comes from git), and about those its definitions led to; the rest of the
//! repository it reads from the checkout.

mod client;
mod definition;
mod framing;
mod hover;
mod table;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::code_diff::{self, CodeDiffError, Sha};
use crate::code_review::ReviewHead;
use crate::runner::CommandRunner;
use crate::sync::Locked;
use crate::worktrees::canonical;
use client::Client;

pub use client::LspError;
pub use definition::Definition;
pub use hover::HoverPart;
pub use table::{Found, Launch, Programs, ServerRow, ServerSettings, find, rows, server_of};

/// How long the servers in a checkout get to be gone ([`Servers::leave`]).
const GONE: Duration = Duration::from_secs(10);

/// How long a server gets before it counts as not answering.
#[derive(Debug, Clone, Copy)]
pub struct Patience {
    /// To start (`initialize`).
    pub start: Duration,
    /// To answer a question.
    pub answer: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            start: Duration::from_secs(30),
            answer: Duration::from_secs(10),
        }
    }
}

/// A place in a file as the UI has it: `line` from 1, `column` from 0 in
/// UTF-16 units, which is what both JavaScript and the protocol count in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

/// What hover can do in a code review that opened.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CodeServers {
    /// The change's files a server answers for.
    pub paths: Vec<String>,
    /// The servers it would need that aren't on this computer.
    pub missing: Vec<MissingServer>,
    /// The commit (shortened) no checkout is at, so the servers that are
    /// here for the change can't start.
    pub no_checkout: Option<String>,
    /// Why slate couldn't make one.
    pub no_checkout_why: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissingServer {
    pub name: &'static str,
    /// The program that wasn't found: the server's own, or the user's.
    pub program: String,
    /// The extensions it is for.
    pub extensions: Vec<&'static str>,
}

/// Why a definition can't be shown.
#[derive(Debug, thiserror::Error)]
pub enum DefinitionError {
    #[error(transparent)]
    Server(#[from] LspError),
    /// Its file can't be read, or has no text to show.
    #[error(transparent)]
    File(#[from] CodeDiffError),
}

/// A server's process: the same for every review at that commit there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    checkout: PathBuf,
    head: String,
    launch: Launch,
}

/// A file a server can be asked about.
#[derive(Clone)]
struct Source {
    key: Key,
    language: &'static str,
    text: Arc<str>,
}

#[derive(Default)]
struct Running {
    /// The windows whose open review uses it.
    holders: BTreeSet<String>,
    client: Option<Arc<Client>>,
    /// It ended by itself once, and was started again.
    restarted: bool,
    /// When it was last asked something, in seconds.
    asked: i64,
}

#[derive(Default)]
struct State {
    /// How often each window opened or closed a review: a slow opening that
    /// another has overtaken starts nothing.
    turns: HashMap<String, u64>,
    /// The files of each window's open review, and those opened from it.
    files: HashMap<String, HashMap<String, Source>>,
    running: HashMap<Key, Running>,
    /// Those being stopped, politely: quitting doesn't wait for that.
    stopping: Vec<Weak<Client>>,
    /// Servers that ended twice, and what is said of them, until slate quits.
    given_up: HashMap<Launch, String>,
    quit: bool,
}

/// The time now, in seconds since the epoch.
pub type Now = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The language servers of every window's open code review.
pub struct Servers {
    patience: Patience,
    now: Now,
    state: Mutex<State>,
}

impl Default for Servers {
    fn default() -> Self {
        Self::new(Patience::default(), Arc::new(crate::presence::now_seconds))
    }
}

/// Whether a server would run for `code`, had it a checkout: one of its files
/// has one that is on this computer and not off.
pub fn has_server(
    code: &ReviewHead,
    settings: &BTreeMap<String, ServerSettings>,
    programs: &Programs,
) -> bool {
    let servers = code.files.iter().filter_map(|(path, _)| server_of(path));
    let servers: HashSet<_> = servers.map(|(server, _)| server).collect();
    servers
        .into_iter()
        .any(|s| matches!(find(s, settings, programs, None), Found::At(_)))
}

impl State {
    /// Stops `clients` in the background.
    fn stop(&mut self, clients: Vec<Arc<Client>>) {
        self.stopping.retain(|c| c.strong_count() > 0);
        self.stopping.extend(clients.iter().map(Arc::downgrade));
        for client in clients {
            std::thread::spawn(move || client.stop());
        }
    }
}

impl Servers {
    pub fn new(patience: Patience, now: Now) -> Self {
        Self {
            patience,
            now,
            state: Mutex::default(),
        }
    }

    /// Notes that window `holder` is opening a review, before the slow part
    /// of that; what [`Servers::open`] is then given.
    pub fn turn(&self, holder: &str) -> u64 {
        let mut state = self.state.locked();
        let turn = state.turns.entry(holder.to_string()).or_default();
        *turn += 1;
        *turn
    }

    /// Window `holder` shows `code`: starts the servers its files have, in
    /// the background, and stops those only its last review used.
    pub fn open(
        self: &Arc<Self>,
        holder: &str,
        turn: u64,
        code: &ReviewHead,
        settings: &BTreeMap<String, ServerSettings>,
        programs: &Programs,
    ) -> CodeServers {
        let mut found = HashMap::new();
        let mut files = HashMap::new();
        let mut out = CodeServers::default();
        for (path, text) in &code.files {
            let Some((server, language)) = server_of(path) else {
                continue;
            };
            let found = found
                .entry(server.name)
                .or_insert_with(|| find(server, settings, programs, code.checkout.as_deref()));
            match found {
                Found::Off => {}
                Found::Missing { program } => {
                    if !out.missing.iter().any(|m| m.name == server.name) {
                        out.missing.push(MissingServer {
                            name: server.name,
                            program: program.clone(),
                            extensions: server.extensions().collect(),
                        });
                    }
                }
                Found::At(launch) => {
                    let Some(checkout) = &code.checkout else {
                        out.no_checkout = Sha::parse(&code.head).map(|s| s.short().to_string());
                        continue;
                    };
                    if !client::is_inside(checkout, path) {
                        continue;
                    }
                    let key = Key {
                        checkout: checkout.clone(),
                        head: code.head.clone(),
                        launch: launch.clone(),
                    };
                    let source = Source {
                        key,
                        language,
                        text: text.as_str().into(),
                    };
                    files.insert(path.clone(), source);
                    out.paths.push(path.clone());
                }
            }
        }
        for key in self.replace(holder, turn, files) {
            let servers = self.clone();
            // What is wrong with it is said when it is first asked.
            std::thread::spawn(move || servers.ask(&key, |_| Ok(())));
        }
        out
    }

    /// Window `holder` shows no code review any more (or has closed).
    pub fn close(self: &Arc<Self>, holder: &str) {
        let turn = self.turn(holder);
        self.replace(holder, turn, HashMap::new());
    }

    /// Makes `files` the ones `holder` asks about; the servers that are new.
    /// Those nobody uses any more are stopped in the background.
    fn replace(&self, holder: &str, turn: u64, files: HashMap<String, Source>) -> Vec<Key> {
        let mut state = self.state.locked();
        if state.quit || state.turns.get(holder) != Some(&turn) {
            return Vec::new();
        }
        let wanted: HashSet<Key> = files.values().map(|s| s.key.clone()).collect();
        state.files.insert(holder.to_string(), files);
        let mut unused = Vec::new();
        state.running.retain(|key, running| {
            if !wanted.contains(key) {
                running.holders.remove(holder);
            }
            if running.holders.is_empty() {
                unused.extend(running.client.take());
            }
            !running.holders.is_empty()
        });
        let mut new = Vec::new();
        for key in wanted {
            let running = state.running.entry(key.clone()).or_default();
            running.holders.insert(holder.to_string());
            // Also one stopped for being idle.
            if running.client.is_none() {
                new.push(key);
            }
        }
        state.stop(unused);
        new
    }

    /// Stops those nobody has asked anything for `minutes`; the next question
    /// starts one again. How many.
    pub fn stop_idle(&self, minutes: u32) -> usize {
        let now = (self.now)();
        let mut state = self.state.locked();
        let mut idle = Vec::new();
        for running in state.running.values_mut() {
            let due = now - running.asked >= i64::from(minutes) * 60;
            // Another holder of it is a question still waiting for its answer.
            let free = |c: &Arc<Client>| Arc::strong_count(c) == 1;
            if due && running.client.as_ref().is_some_and(free) {
                idle.extend(running.client.take());
            }
        }
        let stopped = idle.len();
        state.stop(idle);
        stopped
    }

    /// Ends every server in `checkout`, which is about to be removed, and
    /// forgets the files windows could ask them about. Returns once they are
    /// gone; false when they aren't in time.
    pub fn leave(&self, checkout: &Path) -> bool {
        let checkout = canonical(checkout);
        let inside = |dir: &Path| canonical(dir) == checkout;
        let mut ending = {
            let mut state = self.state.locked();
            for files in state.files.values_mut() {
                files.retain(|_, source| !inside(&source.key.checkout));
            }
            let mut ending: Vec<_> = state.stopping.iter().filter_map(Weak::upgrade).collect();
            state.running.retain(|key, running| {
                let leaves = inside(&key.checkout);
                if leaves {
                    ending.extend(running.client.take());
                }
                !leaves
            });
            ending
        };
        ending.retain(|client| inside(&client.root));
        let (done, ended) = mpsc::channel::<()>();
        for client in ending {
            let done = done.clone();
            std::thread::spawn(move || {
                client.stop();
                drop(done);
            });
        }
        drop(done);
        // Nothing is sent: it is over when every thread has dropped its end.
        ended.recv_timeout(GONE) == Err(RecvTimeoutError::Disconnected)
    }

    /// What is at `at` of the file at `path` in the review window `holder`
    /// shows; nothing for a file that is neither one of its change's nor
    /// was opened from it.
    pub fn hover(
        &self,
        holder: &str,
        path: &str,
        at: Position,
    ) -> Result<Vec<HoverPart>, LspError> {
        let said = self.ask_in(holder, path, |client, uri| client.hover(uri, at))?;
        Ok(said.map(|(_, s)| hover::parts(&s)).unwrap_or_default())
    }

    /// Where what is at `at` of that file is defined: the first place of the
    /// server's that is a file of the repository at the review's last commit,
    /// with its text there. `holder` can then ask about that file too, when it
    /// is the same server's.
    pub fn definition(
        &self,
        holder: &str,
        path: &str,
        at: Position,
        runner: &dyn CommandRunner,
    ) -> Result<Definition, DefinitionError> {
        let said = self.ask_in(holder, path, |client, uri| client.definition(uri, at))?;
        let Some((key, said)) = said else {
            return Ok(Definition::Unknown);
        };
        let Some(head) = Sha::parse(&key.head) else {
            return Ok(Definition::Unknown);
        };
        let places = definition::places(&said);
        for (uri, at) in &places {
            let Some(path) = definition::path_in(&key.checkout, uri) else {
                continue;
            };
            let text = match code_diff::text_at(runner, &key.checkout, &head, &path) {
                Ok(text) => text,
                // In the checkout, but not the repository's: an installed package.
                Err(CodeDiffError::NoFile { .. }) => continue,
                Err(e) => return Err(e.into()),
            };
            return Ok(Definition::Here {
                answers: self.add(holder, &key, &path, &text),
                path,
                line: at.line,
                column: at.column,
                text,
            });
        }
        Ok(match places.is_empty() {
            true => Definition::Unknown,
            false => Definition::Outside,
        })
    }

    /// Lets `holder` ask `key`'s server about one more file; whether it can
    /// ask some server about it.
    fn add(&self, holder: &str, key: &Key, path: &str, text: &str) -> bool {
        let mut state = self.state.locked();
        // Else the review was closed meanwhile.
        let Some(files) = state
            .files
            .get_mut(holder)
            .filter(|files| files.values().any(|s| s.key == *key))
        else {
            return false;
        };
        if let Some((server, language)) = server_of(path)
            && server.name == key.launch.server.name
        {
            files.entry(path.to_string()).or_insert_with(|| Source {
                key: key.clone(),
                language,
                text: text.into(),
            });
        }
        files.contains_key(path)
    }

    /// Asks the server of the file at `path` of `holder`'s review about it,
    /// by its URI. `None`: it isn't one of the files it can ask about, or as
    /// [`Servers::ask`].
    fn ask_in(
        &self,
        holder: &str,
        path: &str,
        question: impl Fn(&Client, &str) -> Result<Value, LspError>,
    ) -> Result<Option<(Key, Value)>, LspError> {
        let source = {
            let state = self.state.locked();
            state.files.get(holder).and_then(|f| f.get(path)).cloned()
        };
        let Some(Source {
            key,
            language,
            text,
        }) = source
        else {
            return Ok(None);
        };
        let uri = client::file_uri(&key.checkout, path);
        let said = self.ask(&key, |client| {
            client.did_open(&uri, language, &text)?;
            question(client, &uri)
        })?;
        Ok(said.map(|said| (key, said)))
    }

    /// Asks a server that is wanted, starting it if it isn't running. One
    /// that ends is started again once; then it is given up. `None`: it has
    /// nothing to say (yet), or the review was closed meanwhile.
    fn ask<T>(
        &self,
        key: &Key,
        question: impl Fn(&Client) -> Result<T, LspError>,
    ) -> Result<Option<T>, LspError> {
        loop {
            let client = {
                let mut state = self.state.locked();
                if let Some(why) = state.given_up.get(&key.launch) {
                    return Err(LspError::GivenUp(why.clone()));
                }
                let Some(running) = state.running.get_mut(key) else {
                    return Ok(None);
                };
                running.asked = (self.now)();
                match &running.client {
                    Some(client) => client.clone(),
                    // Removed since: that is no fault of the server's.
                    None if !key.checkout.is_dir() => return Ok(None),
                    None => match Client::start(&key.launch, &key.checkout, self.patience) {
                        Ok(client) => running.client.insert(Arc::new(client)).clone(),
                        Err(why) => return Err(give_up(&mut state, key, &why)),
                    },
                }
            };
            let why = match client.ready().and_then(|()| question(&client)) {
                Ok(answer) => return Ok(Some(answer)),
                Err(LspError::Ended(why)) => why,
                Err(LspError::GivenUp(why)) => return Err(LspError::GivenUp(why)),
                Err(LspError::Slow | LspError::Refused(_)) => return Ok(None),
            };
            client.kill();
            let mut state = self.state.locked();
            // Else it was stopped, or another question saw it end first.
            if let Some(running) = state.running.get_mut(key)
                && running
                    .client
                    .as_ref()
                    .is_some_and(|c| Arc::ptr_eq(c, &client))
            {
                running.client = None;
                if running.restarted {
                    return Err(give_up(&mut state, key, &why));
                }
                running.restarted = true;
            }
        }
    }

    /// Ends every server; none is started after. For when slate quits.
    pub fn stop_all(&self) {
        let (running, stopping) = {
            let mut state = self.state.locked();
            state.quit = true;
            state.files.clear();
            (
                std::mem::take(&mut state.running),
                std::mem::take(&mut state.stopping),
            )
        };
        for client in stopping.iter().filter_map(Weak::upgrade) {
            client.kill();
        }
        std::thread::scope(|scope| {
            for client in running.into_values().filter_map(|r| r.client) {
                scope.spawn(move || client.stop());
            }
        });
    }
}

fn give_up(state: &mut State, key: &Key, why: &str) -> LspError {
    let extensions: Vec<String> = key
        .launch
        .server
        .extensions()
        .map(|e| format!(".{e}"))
        .collect();
    let said = format!(
        "{} doesn't run, so there is no hover or definition in {} files until slate restarts: {why}",
        key.launch.server.name,
        extensions.join(", ")
    );
    state.given_up.insert(key.launch.clone(), said.clone());
    LspError::GivenUp(said)
}

/// Whether `dir` is the checkout at `checkout`, or in it.
fn is_under(dir: &Path, checkout: &Path) -> bool {
    canonical(dir).starts_with(canonical(checkout))
}

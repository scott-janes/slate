//! Which language server a file has, by its extension, and how it is
//! started: the built-in table, with what the user says in
//! `[code_review.servers.<name>]` of their `config.toml` over it. That file is
//! this computer's own and never syncs, so no Page, Space or repository can
//! name a program. slate installs none: a program is looked for on the `PATH`
//! and in the folders it is usually in.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::is_under;
use crate::platform;

/// One server of the table.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Server {
    /// Its name in the settings, and its program's.
    pub name: &'static str,
    args: &'static [&'static str],
    /// Each extension and the protocol's id of its language.
    languages: &'static [(&'static str, &'static str)],
}

static SERVERS: [Server; 5] = [
    Server {
        name: "rust-analyzer",
        args: &[],
        languages: &[("rs", "rust")],
    },
    Server {
        name: "typescript-language-server",
        args: &["--stdio"],
        languages: &[
            ("ts", "typescript"),
            ("tsx", "typescriptreact"),
            ("js", "javascript"),
            ("jsx", "javascriptreact"),
            ("mjs", "javascript"),
            ("cjs", "javascript"),
            ("mts", "typescript"),
            ("cts", "typescript"),
        ],
    },
    Server {
        name: "svelteserver",
        args: &["--stdio"],
        languages: &[("svelte", "svelte")],
    },
    Server {
        name: "gopls",
        args: &[],
        languages: &[("go", "go")],
    },
    Server {
        name: "pyright-langserver",
        args: &["--stdio"],
        languages: &[("py", "python")],
    },
];

/// What the user says about a server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerSettings {
    /// Its program and arguments, split at spaces outside double quotes;
    /// empty: the built-in ones.
    pub command: String,
    pub off: bool,
}

/// The server and the language id of the file at `path`.
pub fn server_of(path: &str) -> Option<(&'static Server, &'static str)> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (_, extension) = name.rsplit_once('.')?;
    let extension = extension.to_ascii_lowercase();
    SERVERS.iter().find_map(|server| {
        let language = server.languages.iter().find(|(e, _)| *e == extension)?;
        Some((server, language.1))
    })
}

/// Where programs are looked for.
#[derive(Debug, Clone)]
pub struct Programs {
    pub home: PathBuf,
    /// The app's `PATH`.
    pub path: String,
    /// The folders a GUI app often hasn't got on it.
    pub extra: Vec<PathBuf>,
}

impl Programs {
    /// Every folder a program may come from: never one relative to where
    /// slate runs, one in `checkout`, whose files the review is about, or a
    /// project's own `node_modules`.
    fn dirs(&self, checkout: Option<&Path>) -> Vec<PathBuf> {
        // Where `rustup component add` and `go install` put theirs.
        let own = [".cargo/bin", "go/bin"].map(|dir| self.home.join(dir));
        std::env::split_paths(&self.path)
            .chain(self.extra.iter().cloned())
            .chain(own)
            .filter(|dir| dir.components().all(|c| c.as_os_str() != "node_modules"))
            .filter(|dir| dir.is_absolute() && !checkout.is_some_and(|c| is_under(dir, c)))
            // One with the list's own separator in its name can't be in it.
            .filter(|dir| std::env::join_paths([dir]).is_ok())
            .collect()
    }
}

/// A server as it is started.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Launch {
    pub server: &'static Server,
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Its `PATH`: a server starts programs of its own (`node`, `cargo`),
    /// from the same folders.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Off,
    /// The program that isn't there.
    Missing {
        program: String,
    },
    At(Launch),
}

/// How `server` is started for `checkout`.
pub fn find(
    server: &'static Server,
    settings: &BTreeMap<String, ServerSettings>,
    programs: &Programs,
    checkout: Option<&Path>,
) -> Found {
    if settings.get(server.name).is_some_and(|set| set.off) {
        return Found::Off;
    }
    locate(server, settings, programs, checkout)
}

/// [`find`], whether it is off or not.
fn locate(
    server: &'static Server,
    settings: &BTreeMap<String, ServerSettings>,
    programs: &Programs,
    checkout: Option<&Path>,
) -> Found {
    let command = settings.get(server.name).map_or("", |set| &set.command);
    let mut words = platform::split_words(command).into_iter();
    let (program, args) = match words.next().filter(|p| !p.is_empty()) {
        Some(program) => (program, words.collect()),
        None => (
            server.name.to_string(),
            server.args.iter().map(ToString::to_string).collect(),
        ),
    };
    let path = std::env::join_paths(programs.dirs(checkout))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let named = crate::spaces::expand(&program, &programs.home);
    // A path of the user's own is taken as it is, if it is a whole one.
    let found = platform::find_program(&named.to_string_lossy(), &path, &[])
        .filter(|found| found.is_absolute());
    match found {
        Some(program) => Found::At(Launch {
            server,
            program,
            args,
            path,
        }),
        None => Found::Missing { program },
    }
}

/// A server as Settings lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerRow {
    pub name: &'static str,
    pub extensions: Vec<&'static str>,
    /// The built-in command.
    pub command: String,
    /// The program it would start, when it is on this computer, also while
    /// the server is off.
    pub found: Option<String>,
}

pub fn rows(settings: &BTreeMap<String, ServerSettings>, programs: &Programs) -> Vec<ServerRow> {
    let row = |server: &'static Server| ServerRow {
        name: server.name,
        extensions: server.extensions().collect(),
        command: [&[server.name], server.args].concat().join(" "),
        found: match locate(server, settings, programs, None) {
            Found::At(launch) => Some(launch.program.display().to_string()),
            _ => None,
        },
    };
    SERVERS.iter().map(row).collect()
}

impl Server {
    pub fn extensions(&self) -> impl Iterator<Item = &'static str> + use<> {
        self.languages.iter().map(|(extension, _)| *extension)
    }
}

impl Launch {
    /// The server's `initializationOptions`: nothing the repository brings
    /// along is run or loaded, where the server has a switch for it.
    pub(super) fn options(&self) -> Value {
        match self.server.name {
            "rust-analyzer" => json!({
                "cargo": { "buildScripts": { "enable": false } },
                "procMacro": { "enable": false },
                "checkOnSave": false,
            }),
            // It would take the repository's own TypeScript before the one
            // installed beside it.
            "typescript-language-server" => match self.tsserver() {
                Some(path) => json!({ "tsserver": { "path": path } }),
                None => Value::Null,
            },
            // Else it runs the repository's `svelte.config.js`.
            "svelteserver" => json!({ "isTrusted": false }),
            _ => Value::Null,
        }
    }

    /// The `tsserver.js` installed beside the program.
    fn tsserver(&self) -> Option<PathBuf> {
        let real = self.program.canonicalize().ok()?;
        let beside = |program: &Path| {
            program
                .ancestors()
                .skip(1)
                .map(|dir| dir.join("node_modules/typescript/lib/tsserver.js"))
                .find(|file| file.is_file())
        };
        beside(&real).or_else(|| beside(&self.program))
    }
}

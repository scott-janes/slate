//! What differs between macOS, Linux and Windows when slate starts other
//! programs: where CLIs live ([`find_program`], [`extra_bin_dirs`]), how one
//! is started without a console window flashing up ([`command`]), and an
//! AppImage's own environment kept out of it. Also what differs in files:
//! names ([`Os::file_name`]) and replacing one ([`replace_file`],
//! [`persist`]). [`Os`] is passed in where a
//! test should cover another system than the one it runs on.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Duration;

use tempfile::NamedTempFile;

/// The desktop systems slate runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Mac,
    Linux,
    Windows,
}

impl Os {
    /// The one this slate is built for (Linux stands for the other Unixes).
    pub const HERE: Self = if cfg!(target_os = "macos") {
        Self::Mac
    } else if cfg!(windows) {
        Self::Windows
    } else {
        Self::Linux
    };

    /// The file names that are the program `name`, best first: the name
    /// itself, and on Windows the name with each of `pathext`'s extensions
    /// (npm puts a `claude` shell script beside the `claude.cmd` that runs).
    pub fn program_files(self, name: &str, pathext: &str) -> Vec<String> {
        if self != Self::Windows {
            return vec![name.to_string()];
        }
        let extensions: Vec<&str> = pathext.split(';').filter(|e| e.len() > 1).collect();
        let lower = name.to_ascii_lowercase();
        if extensions
            .iter()
            .any(|e| lower.ends_with(&e.to_ascii_lowercase()))
        {
            return vec![name.to_string()];
        }
        extensions
            .iter()
            .map(|e| format!("{name}{}", e.to_ascii_lowercase()))
            .collect()
    }

    /// `title` as a file name: `/` and `\` become `-`, and on Windows so
    /// does what it allows in no file name; leading dots go.
    pub fn file_name(self, title: &str) -> String {
        let refused = |c: char| {
            matches!(c, '/' | '\\')
                || self == Os::Windows
                    && (c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        };
        title
            .replace(refused, "-")
            .trim_start_matches('.')
            .trim()
            .to_string()
    }

    /// Folders under `home` and beyond that CLIs are installed in but a GUI
    /// app often hasn't got on its `PATH`.
    pub fn extra_bin_dirs(self, home: &Path) -> Vec<PathBuf> {
        let system: &[&str] = match self {
            Self::Mac => &["/opt/homebrew/bin", "/usr/local/bin"],
            Self::Linux => &[
                "/usr/local/bin",
                "/home/linuxbrew/.linuxbrew/bin",
                "/snap/bin",
            ],
            Self::Windows => &["C:/Program Files/Git/cmd", "C:/Program Files/WezTerm"],
        };
        let own: &[&str] = match self {
            Self::Mac | Self::Linux => &[
                ".local/bin",
                ".claude/local",
                ".opencode/bin",
                ".npm-global/bin",
                ".bun/bin",
            ],
            Self::Windows => &[
                ".local/bin",
                "AppData/Roaming/npm",
                "AppData/Local/Microsoft/WinGet/Links",
                "AppData/Local/Microsoft/WindowsApps",
                "scoop/shims",
                ".opencode/bin",
                ".bun/bin",
            ],
        };
        system
            .iter()
            .map(PathBuf::from)
            .chain(own.iter().map(|dir| home.join(dir)))
            .collect()
    }
}

/// [`Os::extra_bin_dirs`] of this system.
pub fn extra_bin_dirs(home: &Path) -> Vec<PathBuf> {
    Os::HERE.extra_bin_dirs(home)
}

/// The executable `program` in the `PATH`-style list `path`, then in
/// `extra`. A `program` with a separator in it is taken as a path.
pub fn find_program(program: &str, path: &str, extra: &[PathBuf]) -> Option<PathBuf> {
    let pathext = std::env::var("PATHEXT").unwrap_or_default();
    let pathext = if pathext.is_empty() {
        ".COM;.EXE;.BAT;.CMD"
    } else {
        &pathext
    };
    let files = Os::HERE.program_files(program, pathext);
    let executable = |file: &PathBuf| file.is_file() && executable_bit(file);
    if program.contains(std::path::is_separator) {
        return files.iter().map(PathBuf::from).find(executable);
    }
    std::env::split_paths(path)
        .chain(extra.iter().cloned())
        .flat_map(|dir| files.iter().map(move |f| dir.join(f)).collect::<Vec<_>>())
        .find(executable)
}

/// Whether the file may be run: its executable bit on Unix. Windows has no
/// such bit: the extension ([`Os::program_files`]) says it.
#[cfg(unix)]
fn executable_bit(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(file).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable_bit(_file: &Path) -> bool {
    true
}

/// `PATH` for a child process: `path` with `extra` after it (without
/// repeats), so a CLI found in one of them can find its own tools.
pub fn child_path(path: &str, extra: &[PathBuf]) -> String {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(path).collect();
    for dir in extra {
        if !dirs.contains(dir) {
            dirs.push(dir.clone());
        }
    }
    std::env::join_paths(dirs)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string())
}

/// A command for `program`, as slate starts every one: on Windows without a
/// console window of its own, and from an AppImage without the variables
/// that point into it ([`outside_appimage`]).
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if Os::HERE == Os::Linux
        && let Some(appdir) = std::env::var_os("APPDIR").filter(|d| !d.is_empty())
    {
        for (name, value) in outside_appimage(&appdir, std::env::vars_os()) {
            match value {
                Some(value) => cmd.env(name, value),
                None => cmd.env_remove(name),
            };
        }
    }
    cmd
}

/// Ends `child` and, on Windows, what it started: a batch file's `node`
/// lives on there without its parent.
pub fn kill(child: &mut Child) {
    #[cfg(windows)]
    {
        let _ = command("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .output();
    }
    let _ = child.kill();
}

/// Gives `command` a group of its own where there are such, so that
/// [`kill_group`] ends what it starts too.
pub fn own_group(command: &mut Command) {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    #[cfg(not(unix))]
    let _ = command;
}

/// Ends `child`, started with [`own_group`], and what it started. It must not
/// have been waited for: until then its group's id is its own.
pub fn kill_group(child: &mut Child) {
    #[cfg(unix)]
    if let Some(group) = rustix::process::Pid::from_raw(child.id().cast_signed()) {
        let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
    }
    kill(child);
}

/// What a program outside the AppImage mounted at `appdir` needs changed in
/// `vars`: an AppImage points GTK, GSettings and the search paths at its own
/// libraries, which the system's programs (a terminal, git) can't use. Each
/// variable naming `appdir`, without those entries (`None`: nothing left).
pub fn outside_appimage(
    appdir: &OsStr,
    vars: impl IntoIterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, Option<OsString>)> {
    vars.into_iter()
        .filter_map(|(name, value)| {
            let entries: Vec<PathBuf> = std::env::split_paths(&value).collect();
            let kept: Vec<&PathBuf> = entries.iter().filter(|e| !e.starts_with(appdir)).collect();
            if kept.len() == entries.len() {
                return None;
            }
            let value = std::env::join_paths(&kept)
                .ok()
                .filter(|_| !kept.is_empty());
            Some((name, value))
        })
        .collect()
}

/// The words of a command template: split at spaces, except inside double
/// quotes (`"C:/Program Files/x/claude.exe" -p <prompt>`).
pub fn split_words(template: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut started, mut quoted) = (false, false);
    for c in template.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                }
                started = false;
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

/// `template` with its program replaced by the one at `program`, quoted so
/// that [`split_words`] reads it back whole.
pub fn with_program(template: &str, program: &Path) -> String {
    std::iter::once(program.display().to_string())
        .chain(split_words(template).into_iter().skip(1))
        .map(|w| {
            if w.is_empty() || w.contains(char::is_whitespace) {
                format!("\"{w}\"")
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// How often, and how long apart, replacing a file is tried again on
/// Windows: under a second in all.
const REPLACE_TRIES: u32 = 40;
const REPLACE_WAIT: Duration = Duration::from_millis(20);

/// `replace`, again while Windows says access is denied: it refuses to
/// replace a file another program (or thread) has open or is replacing
/// right then, a virus scanner say.
fn while_busy(mut replace: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let mut tries = if cfg!(windows) { REPLACE_TRIES } else { 0 };
    loop {
        match replace() {
            Err(e) if tries > 0 && e.kind() == io::ErrorKind::PermissionDenied => {
                tries -= 1;
                std::thread::sleep(REPLACE_WAIT);
            }
            done => return done,
        }
    }
}

/// Renames the file `from` to `to`, replacing what is there.
pub fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    while_busy(|| std::fs::rename(from, to))
}

/// This computer's name as its system has it, if it says: macOS's Computer
/// Name, else the host name, without a `.local`.
pub fn computer_name() -> Option<String> {
    let name = match Os::HERE {
        Os::Windows => std::env::var("COMPUTERNAME").ok(),
        Os::Mac => {
            let said = command("scutil").args(["--get", "ComputerName"]).output();
            said.ok()
                .filter(|out| out.status.success())
                .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        }
        Os::Linux => ["/proc/sys/kernel/hostname", "/etc/hostname"]
            .iter()
            .find_map(|file| std::fs::read_to_string(file).ok()),
    }?;
    let name = name.trim().trim_end_matches(".local").to_string();
    (!name.is_empty() && name != "localhost").then_some(name)
}

/// Puts the temp file at `to`, replacing what is there. It isn't synced
/// here: what must survive a power cut is before (`durable`).
pub fn persist(temp: NamedTempFile, to: &Path) -> io::Result<()> {
    let mut temp = Some(temp);
    while_busy(|| {
        let Some(file) = temp.take() else {
            return Ok(());
        };
        file.persist(to).map(drop).map_err(|e| {
            temp = Some(e.file);
            e.error
        })
    })
}

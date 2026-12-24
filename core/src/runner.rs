//! Running other programs (`git`, `gh`) for the repo status: the seam tests
//! fake. [`SystemRunner`] runs them for real; tests wrap it to run git in
//! temp repositories and answer `gh` themselves, so no test ever talks to
//! GitHub.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What a finished program left: its exit code and its output.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ran {
    /// The exit code (`-1` when killed by a signal).
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Ran {
    pub fn ok(&self) -> bool {
        self.code == 0
    }
}

/// Runs a program to the end in a folder.
pub trait CommandRunner: Send + Sync {
    /// Runs `program` with `args` in `cwd`. `Err` when it can't be started
    /// (not installed, say); a program that ran and failed is `Ok` with its
    /// exit code.
    fn run(&self, program: &str, args: &[&str], cwd: &Path) -> Result<Ran, String>;
}

/// The real runner. Programs are looked for on `PATH`, then in `extra`
/// (the folders a GUI app on macOS isn't given: Homebrew's and so on). Git
/// never takes the index lock from under the user's own git, and neither
/// git nor gh ever prompts.
#[derive(Debug, Clone, Default)]
pub struct SystemRunner {
    extra: Vec<PathBuf>,
}

impl SystemRunner {
    pub fn new(extra: Vec<PathBuf>) -> Self {
        Self { extra }
    }
}

impl CommandRunner for SystemRunner {
    fn run(&self, program: &str, args: &[&str], cwd: &Path) -> Result<Ran, String> {
        let path = std::env::var("PATH").unwrap_or_default();
        let found = crate::agents::find_program(program, &path, &self.extra)
            .ok_or_else(|| format!("`{program}` isn't installed (or isn't on the PATH)"))?;
        let out = Command::new(found)
            .args(args)
            .current_dir(cwd)
            .env("PATH", crate::agents::child_path(&path, &self.extra))
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .output()
            .map_err(|e| format!("can't run {program}: {e}"))?;
        Ok(Ran {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

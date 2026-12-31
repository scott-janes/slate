//! A Space's history: slate commits Pages a quiet period after their last
//! change ([`AutoCommit`]), each commit's subject saying who changed them
//! (`slate: 2 pages` for you, `slate (claude): 1 page` for `slate mcp`,
//! `slate (outside): …` for changes the app saw come from elsewhere), with
//! the paths in the body. Per Page: its history ([`Space::page_history`]),
//! its text at a commit, a commit's diff, a restore, and who last changed
//! each line ([`Space::page_blame`]). The Space's remote and sync are in
//! `history/remote.rs`, and the projects kept out of it, each with a
//! history of its own, in `history/private.rs`.
//!
//! Everything runs the `git` CLI in the Space's folder (which may be a
//! folder inside a bigger repository). Auto-commits skip hooks and signing
//! (they happen without you), and use `slate <slate@localhost>` only when
//! the repository has no identity configured.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use serde::Serialize;

use crate::diff::{self, Hunk};
use crate::pages::{Author, PageError, PagePath, Written};
use crate::spaces::Space;

mod own_server;
mod private;
mod remote;
pub(crate) use private::NOT_MOVES;
pub use private::ProjectPrivacy;
pub(crate) use remote::Arrival;
pub use remote::{PullOutcome, SyncOutcome};

/// The quiet period after a Page's last change before it is committed.
pub const DEFAULT_QUIET: Duration = Duration::from_secs(60);

/// Who made a change, as slate's commit subjects say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    /// You, in slate (`slate: …`).
    You,
    /// Claude (or another agent) through `slate mcp` (`slate (claude): …`).
    Claude,
    /// Anything else: another editor, git, a commit slate didn't make.
    Outside,
}

impl By {
    /// The prefix of slate's commit subjects for changes by this.
    pub fn prefix(self) -> &'static str {
        match self {
            Self::You => "slate",
            Self::Claude => "slate (claude)",
            Self::Outside => "slate (outside)",
        }
    }

    /// Who a commit is by, from its subject.
    pub fn of_subject(subject: &str) -> Self {
        if subject.starts_with("slate: ") {
            Self::You
        } else if subject.starts_with("slate (claude): ") {
            Self::Claude
        } else {
            Self::Outside
        }
    }
}

/// One commit in a Page's history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Commit {
    pub hash: String,
    /// The abbreviated hash, e.g. `a5bed79`.
    pub short: String,
    pub by: By,
    /// The commit's author name, as git has it.
    pub author: String,
    pub subject: String,
    /// Seconds since the Unix epoch.
    pub time: i64,
}

/// A commit in the Space's log, with the Pages it changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogEntry {
    #[serde(flatten)]
    pub commit: Commit,
    pub pages: Vec<String>,
}

/// Who last changed one line of a Page, outside slate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LineBlame {
    /// 1-based, in the Page as it is on disk.
    pub line: usize,
    pub by: By,
    /// `Claude` for slate (claude) commits, else the author's name.
    pub who: String,
    pub time: i64,
    pub short: String,
}

/// A commit's change to one Page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitDiff {
    pub commit: Commit,
    pub before: String,
    pub after: String,
    pub hunks: Vec<Hunk>,
}

#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    #[error("`{}` isn't in a git repository", .0.display())]
    NotARepo(PathBuf),
    #[error("git {args} failed: {problem}")]
    Git { args: String, problem: String },
    #[error(
        "these Pages have uncommitted edits: {pages}. Commit or stash them, then migrate again; nothing was changed"
    )]
    Uncommitted { pages: String },
    #[error("no commit `{0}` changes this Page")]
    NoSuchCommit(String),
    #[error("`{0}` isn't a commit hash")]
    BadHash(String),
    #[error("there is no hunk {0} to review: the Page changed, look again")]
    NoHunk(usize),
    #[error("can't keep what you reviewed in {}: {problem}", file.display())]
    Store { file: PathBuf, problem: String },
    #[error(
        "the branch has no upstream on a remote: add a remote and push, or clone the Space, first"
    )]
    NoUpstream,
    #[error(
        "local and remote both changed: this branch is {ahead} commit(s) ahead and {behind} behind; merge or rebase them, then pull again"
    )]
    Diverged { ahead: u32, behind: u32 },
    #[error(
        "{pages} changed in the same place here and on another computer, so slate didn't choose: run `git merge` in the Space's folder, keep what you want, commit it, then sync again"
    )]
    Conflict { pages: String },
    #[error("that's not a remote URL: {problem}")]
    BadUrl { problem: String },
    #[error("can't clone into {}: {problem}", folder.display())]
    Clone { folder: PathBuf, problem: String },
    #[error("this Space has no remote to sync with")]
    NoRemote,
    #[error("there is no project `{0}` in projects/")]
    NoProject(String),
    #[error(
        "this Space is a folder inside a bigger git repository, which would go to the server whole: sync that repository instead"
    )]
    InsideRepo,
    #[error(
        "this Space already syncs with {url}: to move it to your own server, run `git remote remove origin` in its folder first"
    )]
    OtherRemote { url: String },
    #[error(
        "the server already has a Space called {space} with other notes in it: get that one from the server, or give this Space another name"
    )]
    OtherNotes { space: String },
    #[error("`git {command}` had no answer from the remote in {seconds} seconds")]
    TimedOut { command: String, seconds: u64 },
    #[error(transparent)]
    Page(#[from] PageError),
}

impl HistoryError {
    /// A Page that is still being edited stood in the way: the next sync,
    /// after it is committed, takes it.
    pub fn is_passing(&self) -> bool {
        matches!(self, Self::Git { problem, .. }
            if problem.contains("Your local changes to the following files would be overwritten"))
    }

    /// The remote couldn't be reached (offline, its host down or unknown),
    /// as opposed to reached and refusing: nothing is wrong with the Space,
    /// and trying again later may work.
    pub fn is_unreachable(&self) -> bool {
        const SAID: [&str; 9] = [
            "Could not resolve host",
            "Couldn't connect to server",
            "Failed to connect",
            "Connection refused",
            "Connection timed out",
            "Connection reset",
            "Operation timed out",
            "Network is unreachable",
            "No route to host",
        ];
        match self {
            Self::TimedOut { .. } => true,
            Self::Git { problem, .. } => SAID.iter().any(|said| problem.contains(said)),
            _ => false,
        }
    }
}

/// Runs git in `dir`, never taking the index lock from under the user's
/// own git and never running a repository's fsmonitor. Paths after `--`
/// are literal (a Page named `*.md` is that Page, not a glob).
/// A `git` command in `dir` with slate's settings (no fsmonitor, no
/// optional locks or prompts, literal pathspecs), not yet run.
fn git_cmd(dir: &Path) -> Command {
    let mut cmd = crate::platform::command("git");
    // Pages are LF text in the history, and a checkout by slate leaves them
    // so. One the user's own Windows git made has them as CRLF: `input`
    // reads those as the LF they are, or every Page there would be changed.
    cmd.args(["-c", "core.fsmonitor=false", "-c", "core.autocrlf=input"])
        // ... even where the user's git refuses to convert a file.
        .args(["-c", "core.safecrlf=false"])
        .current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LITERAL_PATHSPECS", "1")
        // Its messages untranslated: some are read (`is_unreachable`).
        .env("LANGUAGE", "en");
    cmd
}

fn git(dir: &Path, args: &[&str]) -> Result<Output, HistoryError> {
    git_cmd(dir)
        .args(args)
        .output()
        .map_err(|e| HistoryError::Git {
            args: args.join(" "),
            problem: e.to_string(),
        })
}

/// How long a write waits, in all, for another git's `index.lock` to go.
const INDEX_LOCK_WAIT: Duration = Duration::from_secs(3);

/// Git's output, or its error.
fn git_ok(dir: &Path, args: &[&str]) -> Result<String, HistoryError> {
    said(args, git(dir, args)?)
}

/// What git with `args` printed, or its error.
fn said(args: &[&str], out: Output) -> Result<String, HistoryError> {
    if !out.status.success() {
        return Err(HistoryError::Git {
            args: args.join(" "),
            problem: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// [`git_ok`] for a command that takes the index lock: while another git
/// holds `index.lock`, it tries again for up to [`INDEX_LOCK_WAIT`].
fn git_locking(dir: &Path, args: &[&str]) -> Result<String, HistoryError> {
    locking(|| git_ok(dir, args))
}

/// Runs `git`, a command that takes the index lock, as [`git_locking`] does.
fn locking(git: impl Fn() -> Result<String, HistoryError>) -> Result<String, HistoryError> {
    let start = std::time::Instant::now();
    let mut pause = Duration::from_millis(50);
    loop {
        match git() {
            Err(HistoryError::Git { problem, .. })
                if problem.contains("index.lock") && start.elapsed() < INDEX_LOCK_WAIT =>
            {
                std::thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(400));
            }
            result => return result,
        }
    }
}

/// `hash` when it is a commit hash (4 to 64 hex digits), so it can't be
/// read as an option or a revision expression.
fn checked_hash(hash: &str) -> Result<&str, HistoryError> {
    if (4..=64).contains(&hash.len()) && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(hash)
    } else {
        Err(HistoryError::BadHash(hash.to_string()))
    }
}

/// `N page(s)`.
fn pages(n: usize) -> String {
    if n == 1 {
        "1 page".to_string()
    } else {
        format!("{n} pages")
    }
}

impl Space {
    /// Whether the Space's folder is in a git repository.
    pub fn is_repo(&self) -> bool {
        git(self.path(), &["rev-parse", "--is-inside-work-tree"])
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn repo(&self) -> Result<&Path, HistoryError> {
        if self.is_repo() {
            Ok(self.path())
        } else {
            Err(HistoryError::NotARepo(self.path().to_path_buf()))
        }
    }

    /// Commits the Pages at `paths` (Space-relative) that changed since the
    /// last commit, as changed `by`: `slate: N pages` with the paths in the
    /// body. Only those paths go in, whatever else is staged. `None` when
    /// none of them changed.
    pub fn commit_pages(&self, paths: &[String], by: By) -> Result<Option<Commit>, HistoryError> {
        self.commit_with(paths, by, None)
    }

    /// Commits the Pages at `paths` that changed, as `commit_pages` does,
    /// with the subject `subject`.
    pub(crate) fn commit_as(
        &self,
        paths: &[String],
        by: By,
        subject: &str,
    ) -> Result<Option<Commit>, HistoryError> {
        self.commit_with(paths, by, Some(subject.to_string()))
    }

    /// Commits `paths` with `subject` (else `<prefix>: N pages`).
    fn commit_with(
        &self,
        paths: &[String],
        by: By,
        subject: Option<String>,
    ) -> Result<Option<Commit>, HistoryError> {
        let (paths, private) = self.by_repo(paths);
        let mut made = None;
        for (repo, paths) in private {
            made = repo
                .space
                .commit_with(&paths, by, subject.clone())?
                .or(made);
        }
        if paths.is_empty() {
            return Ok(made);
        }
        let dir = self.repo()?;
        let changed = self.uncommitted(&paths)?;
        if changed.is_empty() {
            return Ok(made);
        }
        let mut add = vec!["add", "-A", "--"];
        add.extend(changed.iter().map(String::as_str));
        git_locking(dir, &add)?;
        let subject =
            subject.unwrap_or_else(|| format!("{}: {}", by.prefix(), pages(changed.len())));
        let body = changed.join("\n");
        let identity = self.identity()?;
        let mut commit: Vec<&str> = identity.iter().map(String::as_str).collect();
        commit.extend([
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--no-verify",
            "-m",
            &subject,
            "-m",
            &body,
            "--",
        ]);
        commit.extend(changed.iter().map(String::as_str));
        git_locking(dir, &commit)?;
        Ok(self.log(&["-1"], None)?.into_iter().next())
    }

    /// Those of the Pages at `paths` (Space-relative) that differ from the
    /// last commit (edited, new or removed), sorted.
    pub(crate) fn uncommitted(&self, paths: &[String]) -> Result<Vec<String>, HistoryError> {
        let (paths, private) = self.by_repo(paths);
        let mut changed: Vec<String> = Vec::new();
        for (repo, paths) in private {
            let inside = repo.space.uncommitted(&paths)?;
            changed.extend(inside.iter().map(|p| format!("{}{p}", repo.prefix)));
        }
        if paths.is_empty() {
            return Ok(changed);
        }
        let dir = self.repo()?;
        let mut args = vec![
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--",
        ];
        args.extend(paths.iter().map(String::as_str));
        let status = git_ok(dir, &args)?;
        let prefix = git_ok(dir, &["rev-parse", "--show-prefix"])?;
        let prefix = prefix.trim_end();
        let mut entries = status.split('\0').filter(|e| !e.is_empty());
        while let Some(entry) = entries.next() {
            let (code, path) = entry.split_at(entry.len().min(3));
            if code.starts_with('R') || code.starts_with('C') {
                entries.next();
            }
            let path = path.strip_prefix(prefix).unwrap_or(path).to_string();
            if paths.contains(&path) && !changed.contains(&path) {
                changed.push(path);
            }
        }
        changed.sort();
        Ok(changed)
    }

    /// The migrations' guard (`slate migrate-status`, `migrate-sessions`):
    /// none of the Pages at `paths` may have uncommitted edits, so the
    /// migration's commit never takes in the user's own. Outside git, all pass.
    pub(crate) fn refuse_uncommitted(&self, paths: &[String]) -> Result<(), HistoryError> {
        if !self.is_repo() {
            return Ok(());
        }
        let dirty = self.uncommitted(paths)?;
        if dirty.is_empty() {
            return Ok(());
        }
        Err(HistoryError::Uncommitted {
            pages: dirty.join(", "),
        })
    }

    /// `-c user.name=… -c user.email=…` when the repository has no identity.
    fn identity(&self) -> Result<Vec<String>, HistoryError> {
        let has = |key: &str| {
            git(self.path(), &["config", key])
                .map(|o| o.status.success() && !o.stdout.trim_ascii().is_empty())
                .unwrap_or(false)
        };
        let mut args = Vec::new();
        if !has("user.name") {
            args.extend(["-c".to_string(), "user.name=slate".to_string()]);
        }
        if !has("user.email") {
            args.extend(["-c".to_string(), "user.email=slate@localhost".to_string()]);
        }
        Ok(args)
    }

    /// Commits from `git log <extra> [-- path]`, newest first.
    fn log(&self, extra: &[&str], path: Option<&str>) -> Result<Vec<Commit>, HistoryError> {
        let dir = self.repo()?;
        let mut args = vec!["log", "--format=%H%x1f%h%x1f%an%x1f%ct%x1f%s%x1e"];
        args.extend(extra);
        if let Some(path) = path {
            args.extend(["--follow", "--", path]);
        }
        let out = git(dir, &args)?;
        // A repository with no commits yet has no history.
        if !out.status.success() {
            return Ok(Vec::new());
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .split('\x1e')
            .filter_map(parse_commit)
            .collect())
    }

    /// The commits that changed the Page at `path` (following renames),
    /// newest first, at most `limit`.
    pub fn page_history(&self, path: &str, limit: usize) -> Result<Vec<Commit>, HistoryError> {
        let n = format!("-{limit}");
        // A private project's own, then what it was before that.
        let mut commits = match self.private_repo(path) {
            Some((repo, inside)) => repo.space.log(&[&n], Some(inside))?,
            None => Vec::new(),
        };
        commits.extend(self.log(&[&n], Some(path))?);
        commits.truncate(limit);
        Ok(commits)
    }

    /// The commit `hash` of the repository the Page at `path` is in.
    fn commit_of(&self, path: &str, hash: &str) -> Result<Commit, HistoryError> {
        let hash = checked_hash(hash)?;
        let find = |space: &Space| -> Result<Option<Commit>, HistoryError> {
            let found = space.log(&["-1", "--end-of-options", hash], None)?;
            Ok(found.into_iter().next())
        };
        if let Some((repo, _)) = self.private_repo(path)
            && let Some(commit) = find(&repo.space)?
        {
            return Ok(commit);
        }
        find(self)?.ok_or_else(|| HistoryError::NoSuchCommit(hash.to_string()))
    }

    /// The Space's latest commits, newest first, at most `limit`, each with
    /// the Pages it changed (Space-relative), the private projects' too.
    pub fn space_history(&self, limit: usize) -> Result<Vec<LogEntry>, HistoryError> {
        let mut entries = self.own_history(limit)?;
        for repo in self.private_repos() {
            for mut entry in repo.space.own_history(limit)? {
                for page in &mut entry.pages {
                    page.insert_str(0, &repo.prefix);
                }
                entries.push(entry);
            }
        }
        entries.sort_by_key(|e| std::cmp::Reverse(e.commit.time));
        entries.truncate(limit);
        Ok(entries)
    }

    /// [`Self::space_history`] of this repository alone.
    fn own_history(&self, limit: usize) -> Result<Vec<LogEntry>, HistoryError> {
        let dir = self.repo()?;
        let n = format!("-{limit}");
        let out = git(
            dir,
            &[
                "log",
                &n,
                "--relative",
                "--name-only",
                "--format=%x1e%H%x1f%h%x1f%an%x1f%ct%x1f%s",
                "--",
                ".",
            ],
        )?;
        if !out.status.success() {
            return Ok(Vec::new());
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .split('\x1e')
            .filter_map(|record| {
                let mut lines = record.lines();
                let commit = parse_commit(lines.next()?)?;
                let pages = lines
                    .filter(|l| l.to_lowercase().ends_with(".md"))
                    .map(str::to_string)
                    .collect();
                Some(LogEntry { commit, pages })
            })
            .collect())
    }

    /// The Page's text at commit `rev` (`HEAD`, a hash, `<hash>^`); `None`
    /// when it wasn't there.
    pub fn page_at(&self, path: &str, rev: &str) -> Result<Option<String>, HistoryError> {
        let path = PagePath::parse(path)?;
        if let Some((repo, inside)) = self.private_repo(path.as_str()) {
            let text = repo.space.page_at(inside, rev)?;
            // An older commit may be the Space's, from before it was private.
            if text.is_some() || rev == "HEAD" {
                return Ok(text);
            }
        }
        let dir = self.repo()?;
        let spec = format!("{rev}:./{}", path.as_str());
        let out = git(dir, &["show", "--end-of-options", &spec])?;
        Ok(out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned()))
    }

    /// [`Space::page_at`] for many Pages at once: the text of each
    /// `(path, rev)` (`None` where it didn't exist), read by one
    /// `git cat-file --batch` instead of a `git show` each.
    pub fn pages_at(
        &self,
        wanted: &[(String, String)],
    ) -> Result<Vec<Option<String>>, HistoryError> {
        use std::io::{BufRead, Read, Write};
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        if wanted
            .iter()
            .any(|(path, _)| self.private_repo(path).is_some())
        {
            return wanted.iter().map(|(p, rev)| self.page_at(p, rev)).collect();
        }
        let dir = self.repo()?;
        // `<rev>:<path>` is from the repository's root: the Space may be a
        // folder inside it, so its paths take the Space's prefix.
        let prefix = git_ok(dir, &["rev-parse", "--show-prefix"])?;
        let prefix = prefix.trim();
        let mut specs = String::new();
        for (path, rev) in wanted {
            let path = PagePath::parse(path)?;
            specs.push_str(&format!("{rev}:{prefix}{}\n", path.as_str()));
        }
        let failed = |problem: String| HistoryError::Git {
            args: "cat-file --batch".to_string(),
            problem,
        };
        let mut child = git_cmd(dir)
            .args(["cat-file", "--batch"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| failed(e.to_string()))?;
        let stdin = child.stdin.take();
        let writer = std::thread::spawn(move || stdin.map(|mut s| s.write_all(specs.as_bytes())));
        let read = (|| -> Result<Vec<Option<String>>, HistoryError> {
            let stdout = child
                .stdout
                .take()
                .ok_or_else(|| failed("git cat-file gave no output".to_string()))?;
            let mut out = std::io::BufReader::new(stdout);
            let mut texts = Vec::with_capacity(wanted.len());
            for _ in wanted {
                let mut header = String::new();
                if out
                    .read_line(&mut header)
                    .map_err(|e| failed(e.to_string()))?
                    == 0
                {
                    return Err(failed("git cat-file stopped answering".to_string()));
                }
                let fields: Vec<&str> = header.split_whitespace().collect();
                match fields.as_slice() {
                    [_, kind, size] => {
                        let size: usize = size.parse().map_err(|_| failed(header.clone()))?;
                        // Its bytes, then a newline.
                        let mut body = vec![0; size + 1];
                        out.read_exact(&mut body)
                            .map_err(|e| failed(e.to_string()))?;
                        body.truncate(size);
                        // A folder (a tree) holds no Page.
                        texts.push(
                            (*kind == "blob").then(|| String::from_utf8_lossy(&body).into_owned()),
                        );
                    }
                    // `<spec> missing`: no Page there at that revision.
                    _ => texts.push(None),
                }
            }
            Ok(texts)
        })();
        // Close our ends and reap git, whatever happened above.
        let _ = writer.join();
        let status = child.wait().map_err(|e| failed(e.to_string()))?;
        let texts = read?;
        if !status.success() {
            return Err(failed(format!("git cat-file exited with {status}")));
        }
        Ok(texts)
    }

    /// What commit `hash` changed in the Page at `path`.
    pub fn commit_diff(&self, path: &str, hash: &str) -> Result<CommitDiff, HistoryError> {
        let commit = self.commit_of(path, hash)?;
        let after = self.page_at(path, &commit.hash)?.unwrap_or_default();
        let before = self
            .page_at(path, &format!("{}^", commit.hash))?
            .unwrap_or_default();
        let hunks = diff::diff(&before, &after);
        Ok(CommitDiff {
            commit,
            before,
            after,
            hunks,
        })
    }

    /// Writes the Page at `path` back to its text at commit `hash` and
    /// commits that at once (`slate: restore <path> to <short>`). The old
    /// text comes back as a new commit; nothing is rewritten.
    pub fn restore_page(&self, path: &str, hash: &str) -> Result<(Written, Commit), HistoryError> {
        let commit = self.commit_of(path, hash)?;
        let text = self
            .page_at(path, &commit.hash)?
            .ok_or_else(|| HistoryError::NoSuchCommit(hash.to_string()))?;
        let written = self.write(path, &text, Author::User)?;
        let subject = format!("slate: restore {path} to {}", commit.short);
        let made = self
            .commit_with(&[written.path().to_string()], By::You, Some(subject))?
            .unwrap_or(commit);
        Ok((written, made))
    }

    /// Who last changed each line of the Page (as it is on disk) in a
    /// commit slate didn't make for you: Claude's and outside changes.
    /// Lines not committed yet, and your own, are left out.
    pub fn page_blame(&self, path: &str) -> Result<Vec<LineBlame>, HistoryError> {
        if let Some((repo, inside)) = self.private_repo(path) {
            return repo.space.page_blame(inside);
        }
        let dir = self.repo()?;
        let out = git(dir, &["blame", "--line-porcelain", "--", path])?;
        if !out.status.success() {
            // Not committed yet: nobody to blame.
            return Ok(Vec::new());
        }
        Ok(parse_blame(&String::from_utf8_lossy(&out.stdout)))
    }
}

fn parse_commit(record: &str) -> Option<Commit> {
    let record = record.trim_start_matches('\n');
    let mut parts = record.split('\x1f');
    let hash = parts.next()?.to_string();
    if hash.is_empty() {
        return None;
    }
    let short = parts.next()?.to_string();
    let author = parts.next()?.to_string();
    let time = parts.next()?.parse().ok()?;
    let subject = parts.next()?.trim_end().to_string();
    Some(Commit {
        hash,
        short,
        by: By::of_subject(&subject),
        author,
        subject,
        time,
    })
}

/// Reads `git blame --line-porcelain`, keeping Claude's and outside lines.
fn parse_blame(out: &str) -> Vec<LineBlame> {
    let mut lines = Vec::new();
    let mut hash = String::new();
    let mut line = 0usize;
    let mut author = String::new();
    let mut time = 0i64;
    for row in out.lines() {
        if row.starts_with('\t') {
            continue;
        }
        let mut words = row.splitn(2, ' ');
        let head = words.next().unwrap_or_default();
        let rest = words.next().unwrap_or_default();
        if head.len() == 40 && head.bytes().all(|b| b.is_ascii_hexdigit()) {
            hash = head.to_string();
            line = rest
                .split(' ')
                .nth(1)
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
        } else if head == "author" {
            author = rest.to_string();
        } else if head == "author-time" {
            time = rest.parse().unwrap_or(0);
        } else if head == "summary" {
            // Uncommitted lines are all zeros.
            if hash.bytes().all(|b| b == b'0') {
                continue;
            }
            let by = By::of_subject(rest);
            if by == By::You {
                continue;
            }
            lines.push(LineBlame {
                line,
                by,
                who: if by == By::Claude {
                    "Claude".to_string()
                } else {
                    author.clone()
                },
                time,
                short: hash[..7].to_string(),
            });
        }
    }
    lines
}

/// One Space's Pages waiting for their quiet period, by who changed them.
#[derive(Debug, Clone)]
struct Waiting {
    space: Space,
    paths: BTreeMap<String, (By, Duration)>,
    /// The latest change's time.
    last: Duration,
}

/// The Pages changed since their last commit, committed once no change has
/// come for the quiet period: one commit per Space and per who changed
/// them. Outside changes (seen by the app's watcher) wait twice the quiet
/// period, so `slate mcp` commits its own writes first, as Claude's.
///
/// The caller gives the time (since the Unix epoch, so it can be shown),
/// and calls [`AutoCommit::due`] now and then.
#[derive(Debug, Clone)]
pub struct AutoCommit {
    quiet: Duration,
    waiting: BTreeMap<PathBuf, Waiting>,
}

/// A commit [`AutoCommit`] made, or the error it met (its Pages are
/// dropped: they go in with the next change).
#[derive(Debug)]
pub struct Flushed {
    pub space: String,
    pub result: Result<Option<Commit>, HistoryError>,
}

impl Default for AutoCommit {
    fn default() -> Self {
        Self::new(DEFAULT_QUIET)
    }
}

impl AutoCommit {
    pub fn new(quiet: Duration) -> Self {
        Self {
            quiet,
            waiting: BTreeMap::new(),
        }
    }

    pub fn set_quiet(&mut self, quiet: Duration) {
        self.quiet = quiet;
    }

    /// The Page at `path` in `space` changed (by `by`) at `now`.
    pub fn note(&mut self, space: &Space, path: &str, by: By, now: Duration) {
        let waiting = self
            .waiting
            .entry(space.path().to_path_buf())
            .or_insert_with(|| Waiting {
                space: space.clone(),
                paths: BTreeMap::new(),
                last: now,
            });
        waiting.last = waiting.last.max(now);
        // Your change to a Page wins over who changed it before.
        let entry = waiting.paths.entry(path.to_string()).or_insert((by, now));
        if by == By::You || entry.0 != By::You {
            entry.0 = by;
        }
        entry.1 = now;
    }

    /// Outside changes in `space` not committed yet: path and when.
    pub fn outside(&self, space: &Space) -> Vec<(String, Duration)> {
        self.waiting
            .get(space.path())
            .map(|w| {
                w.paths
                    .iter()
                    .filter(|(_, (by, _))| *by != By::You)
                    .map(|(p, (_, at))| (p.clone(), *at))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Commits each Space whose quiet period has passed at `now`.
    pub fn due(&mut self, now: Duration) -> Vec<Flushed> {
        let quiet = self.quiet;
        let mut flushed = Vec::new();
        for waiting in self.waiting.values_mut() {
            if now < waiting.last + quiet {
                continue;
            }
            let outside_due = now >= waiting.last + quiet * 2;
            flushed.extend(commit_waiting(waiting, |by| {
                by == By::You || by == By::Claude || outside_due
            }));
        }
        self.waiting.retain(|_, w| !w.paths.is_empty());
        flushed
    }

    /// Commits everything waiting (on quit).
    pub fn flush(&mut self) -> Vec<Flushed> {
        let mut flushed = Vec::new();
        for waiting in self.waiting.values_mut() {
            flushed.extend(commit_waiting(waiting, |_| true));
        }
        self.waiting.clear();
        flushed
    }

    /// Forgets what waits in `space` (auto-commit turned off there).
    pub fn forget(&mut self, space: &Space) {
        self.waiting.remove(space.path());
    }

    /// Whether anything waits.
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }
}

fn commit_waiting(waiting: &mut Waiting, take: impl Fn(By) -> bool) -> Vec<Flushed> {
    let mut by_who: BTreeMap<By, Vec<String>> = BTreeMap::new();
    for (path, (by, _)) in &waiting.paths {
        if take(*by) {
            by_who.entry(*by).or_default().push(path.clone());
        }
    }
    let mut flushed = Vec::new();
    for (by, paths) in by_who {
        let result = waiting.space.commit_pages(&paths, by);
        for p in &paths {
            waiting.paths.remove(p);
        }
        flushed.push(Flushed {
            space: waiting.space.name().to_string(),
            result,
        });
    }
    flushed
}

/// The time since the Unix epoch, as [`AutoCommit`] takes it.
pub fn now() -> Duration {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
}

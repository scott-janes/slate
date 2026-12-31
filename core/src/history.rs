//! A Space's history: slate commits Pages a quiet period after their last
//! change ([`AutoCommit`]), each commit's subject saying who changed them
//! (`slate: 2 pages` for you, `slate (claude): 1 page` for `slate mcp`,
//! `slate (outside): …` for changes the app saw come from elsewhere), with
//! the paths in the body. Per Page: its history ([`Space::page_history`]),
//! its text at a commit, a commit's diff, a restore, and who last changed
//! each line ([`Space::page_blame`]). Plus the Space's remote and sync:
//! setting it up ([`Space::remote`], [`Space::set_remote`],
//! [`Space::test_remote`], [`Space::clone_into`]) and the branch against
//! its upstream ([`Space::push`], [`Space::fetch`], [`Space::ahead_behind`],
//! [`Space::pull`]).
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

/// What [`Space::pull`] did: whether it fast-forwarded remote commits
/// down, and how far the branch and its upstream had got apart when it
/// ran (a pull that fast-forwarded leaves both at 0 again — these are the
/// counts it found).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PullOutcome {
    /// True when the pull brought remote commits down.
    pub pulled: bool,
    /// Commits only on the branch (its own, not on the remote).
    pub ahead: u32,
    /// Commits only on the upstream (on the remote, not here yet).
    pub behind: u32,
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
    #[error("that's not a remote URL: {problem}")]
    BadUrl { problem: String },
    #[error("can't clone into {}: {problem}", folder.display())]
    Clone { folder: PathBuf, problem: String },
    #[error(transparent)]
    Page(#[from] PageError),
}

/// Runs git in `dir`, never taking the index lock from under the user's
/// own git and never running a repository's fsmonitor. Paths after `--`
/// are literal (a Page named `*.md` is that Page, not a glob).
/// A `git` command in `dir` with slate's settings (no fsmonitor, no
/// optional locks or prompts, literal pathspecs), not yet run.
fn git_cmd(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    // Pages are LF text: a Windows checkout must not rewrite them to CRLF
    // (the diff, the blame and a Page's exact text depend on it).
    cmd.args(["-c", "core.fsmonitor=false", "-c", "core.autocrlf=false"])
        .current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LITERAL_PATHSPECS", "1");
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
    let out = git(dir, args)?;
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
    let start = std::time::Instant::now();
    let mut pause = Duration::from_millis(50);
    loop {
        match git_ok(dir, args) {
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

/// A remote URL as the UI typed it: one word, no space or newline in it,
/// so a pasted blob can't reach git as something else. Spaces off the ends.
fn checked_url(url: &str) -> Result<&str, HistoryError> {
    let url = url.trim();
    let problem = if url.is_empty() {
        "it's empty".to_string()
    } else if url.chars().any(char::is_whitespace) {
        format!("`{url}` has a space or newline in it")
    } else {
        return Ok(url);
    };
    Err(HistoryError::BadUrl { problem })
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
        let dir = self.repo()?;
        let changed = self.uncommitted(paths)?;
        if changed.is_empty() {
            return Ok(None);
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
        let dir = self.repo()?;
        if paths.is_empty() {
            return Ok(Vec::new());
        }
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
        let mut changed: Vec<String> = Vec::new();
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
        self.log(&[&n], Some(path))
    }

    /// The Space's latest commits, newest first, at most `limit`, each with
    /// the Pages it changed (Space-relative).
    pub fn space_history(&self, limit: usize) -> Result<Vec<LogEntry>, HistoryError> {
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
        let hash = checked_hash(hash)?;
        let commit = self
            .log(&["-1", "--end-of-options", hash], None)?
            .into_iter()
            .next()
            .ok_or_else(|| HistoryError::NoSuchCommit(hash.to_string()))?;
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
        let hash = checked_hash(hash)?;
        let commit = self
            .log(&["-1", "--end-of-options", hash], None)?
            .into_iter()
            .next()
            .ok_or_else(|| HistoryError::NoSuchCommit(hash.to_string()))?;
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
        let dir = self.repo()?;
        let out = git(dir, &["blame", "--line-porcelain", "--", path])?;
        if !out.status.success() {
            // Not committed yet: nobody to blame.
            return Ok(Vec::new());
        }
        Ok(parse_blame(&String::from_utf8_lossy(&out.stdout)))
    }

    /// The URL the Space's repository pushes to (`origin`'s, else the
    /// first remote's); `None` when it isn't a repository or has no remote.
    pub fn remote(&self) -> Option<String> {
        let dir = self.repo().ok()?;
        let names = git_ok(dir, &["remote"]).ok()?;
        let name = names
            .lines()
            .find(|n| *n == "origin")
            .or_else(|| names.lines().next())?;
        let url = git_ok(dir, &["remote", "get-url", name]).ok()?;
        let url = url.trim();
        (!url.is_empty()).then(|| url.to_string())
    }

    /// Points `origin` at `url`, adding the remote when the repository has
    /// none, so the next [`Self::push`] has somewhere to go. Refuses a URL
    /// with a space or newline in it, and a Space that isn't a repository.
    pub fn set_remote(&self, url: &str) -> Result<(), HistoryError> {
        let dir = self.repo()?;
        let url = checked_url(url)?;
        let origin =
            git_ok(dir, &["remote"]).is_ok_and(|out| out.lines().any(|name| name == "origin"));
        if origin {
            git_ok(dir, &["remote", "set-url", "origin", "--", url])?;
        } else {
            git_ok(dir, &["remote", "add", "origin", "--", url])?;
        }
        Ok(())
    }

    /// Whether `url` answers: `git ls-remote` against it, so the UI can
    /// offer a URL before a Space is wired to it. No `--exit-code`: an
    /// empty remote's nothing-to-list is a success, not a failure.
    pub fn test_remote(&self, url: &str) -> Result<(), HistoryError> {
        let dir = self.repo()?;
        let url = checked_url(url)?;
        git_ok(dir, &["ls-remote", "--quiet", "--", url])?;
        Ok(())
    }

    /// Clones `url` into `folder` for a new Space: parents are made, an
    /// existing folder must be empty (a clone over Pages would hide them),
    /// and an empty remote clones as a repository with no commits yet.
    pub fn clone_into(folder: &Path, url: &str) -> Result<(), HistoryError> {
        let url = checked_url(url)?;
        let problem = |text: &str| HistoryError::Clone {
            folder: folder.to_path_buf(),
            problem: text.to_string(),
        };
        if folder.exists() {
            let empty = std::fs::read_dir(folder)
                .map_err(|e| problem(&e.to_string()))?
                .next()
                .is_none();
            if !empty {
                return Err(problem("it isn't an empty folder"));
            }
        }
        let parent = folder.parent().filter(|p| !p.as_os_str().is_empty());
        if let Some(dir) = parent {
            std::fs::create_dir_all(dir).map_err(|e| problem(&e.to_string()))?;
        }
        let cwd = parent.map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let dest = folder.to_string_lossy().into_owned();
        git_ok(&cwd, &["clone", "--quiet", "--", url, &dest])?;
        Ok(())
    }

    /// Whether the Space's repository has a remote to push to.
    pub fn has_remote(&self) -> bool {
        self.repo()
            .ok()
            .and_then(|dir| git_ok(dir, &["remote"]).ok())
            .is_some_and(|out| !out.trim().is_empty())
    }

    /// Pushes the current branch to its upstream (or `origin`, setting it).
    pub fn push(&self) -> Result<(), HistoryError> {
        let dir = self.repo()?;
        let upstream = git(dir, &["rev-parse", "--abbrev-ref", "@{upstream}"])?;
        if upstream.status.success() {
            git_ok(dir, &["push", "--quiet"])?;
        } else {
            let remotes = git_ok(dir, &["remote"])?;
            let remote = remotes
                .lines()
                .find(|r| *r == "origin")
                .or_else(|| remotes.lines().next())
                .unwrap_or("origin")
                .to_string();
            git_ok(dir, &["push", "--quiet", "--set-upstream", &remote, "HEAD"])?;
        }
        Ok(())
    }

    /// Whether the branch tracks a remote (its upstream), so
    /// [`Self::ahead_behind`] and [`Self::pull`] have something to compare
    /// against.
    pub fn has_upstream(&self) -> bool {
        self.repo().is_ok_and(|dir| {
            git(
                dir,
                &[
                    "rev-parse",
                    "--abbrev-ref",
                    "--symbolic-full-name",
                    "@{upstream}",
                ],
            )
            .is_ok_and(|out| out.status.success())
        })
    }

    /// Fetches from the remote, changing no local branch or Page: the next
    /// [`Self::ahead_behind`] or [`Self::pull`] sees what the remote has.
    /// A repository with no remote has nothing to fetch — that is `Ok`, not
    /// an error (no remote set up yet, or offline with nothing new).
    pub fn fetch(&self) -> Result<(), HistoryError> {
        if !self.has_remote() {
            return Ok(());
        }
        git_ok(self.repo()?, &["fetch", "--quiet"])?;
        Ok(())
    }

    /// How far the branch is from its upstream: `(ahead, behind)` — commits
    /// only here, and only there. Without an upstream there is nothing to
    /// compare against ([`HistoryError::NoUpstream`]); doesn't fetch, so
    /// the counts are as last fetched.
    pub fn ahead_behind(&self) -> Result<(u32, u32), HistoryError> {
        let dir = self.repo()?;
        if !self.has_upstream() {
            return Err(HistoryError::NoUpstream);
        }
        // Left of `...` is only on the upstream (behind), right only here (ahead).
        let args = ["rev-list", "--left-right", "--count", "@{upstream}...HEAD"];
        let out = git_ok(dir, &args)?;
        let bad = |out: &str| HistoryError::Git {
            args: args.join(" "),
            problem: format!("couldn't read the counts from {out}"),
        };
        let mut counts = out.split_whitespace();
        let behind = counts
            .next()
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| bad(out.trim()))?;
        let ahead = counts
            .next()
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| bad(out.trim()))?;
        Ok((ahead, behind))
    }

    /// Fetches, then fast-forwards the branch to its upstream when only the
    /// remote has moved (see [`PullOutcome`]). With nothing to pull it
    /// changes nothing and says so; when both sides have moved it refuses
    /// with [`HistoryError::Diverged`] rather than merging by itself.
    pub fn pull(&self) -> Result<PullOutcome, HistoryError> {
        self.fetch()?;
        if !self.has_upstream() {
            return Err(HistoryError::NoUpstream);
        }
        let (ahead, behind) = self.ahead_behind()?;
        if behind == 0 {
            return Ok(PullOutcome {
                pulled: false,
                ahead,
                behind,
            });
        }
        if ahead > 0 {
            return Err(HistoryError::Diverged { ahead, behind });
        }
        git_locking(
            self.repo()?,
            &["merge", "--ff-only", "--quiet", "@{upstream}"],
        )?;
        Ok(PullOutcome {
            pulled: true,
            ahead,
            behind,
        })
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

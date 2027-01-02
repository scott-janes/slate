//! A Space's remote and sync: setting it up ([`Space::remote`],
//! [`Space::set_remote`], [`Space::test_remote`], [`Space::clone_into`])
//! and the branch against its upstream ([`Space::push`], [`Space::fetch`],
//! [`Space::ahead_behind`], [`Space::pull`], and [`Space::sync`], which is
//! a pull then a push). Commands that talk to a remote are ended after a
//! while, so an unreachable one can't hang slate.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::settle::Tried;
use super::{HistoryError, checked_hash, git, git_cmd, git_ok, locking};
use crate::pages::{TURN_WAIT, take_turn};
use crate::spaces::Space;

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

/// What [`Space::sync`] did. The counts are the ones the pull found (see
/// [`PullOutcome`]), not what is left after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncOutcome {
    /// Remote commits were fast-forwarded in.
    pub pulled: bool,
    /// Local commits went out after the pull.
    pub pushed: bool,
    pub ahead: u32,
    pub behind: u32,
}

/// How git's reflog begins the line of a clone (never translated).
pub(super) const CLONED: &str = "clone: ";

/// A Space's coming to this computer from a remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Arrival {
    /// The commit it came at.
    pub commit: String,
    /// When, in seconds since the Unix epoch.
    pub time: i64,
}

/// How long a remote gets to say whether it is there.
const ASK_REMOTE: Duration = Duration::from_secs(20);
/// How long a fetch or a push may take.
const MOVE_COMMITS: Duration = Duration::from_secs(120);
/// How long a fetch or a push may take when all is to be over `by` then.
pub(super) fn left(by: Option<Instant>) -> Duration {
    by.map_or(MOVE_COMMITS, |by| {
        MOVE_COMMITS.min(by.saturating_duration_since(Instant::now()))
    })
}

/// How long a git told to end may take to clear up.
#[cfg(unix)]
const ENDS_WITHIN: Duration = Duration::from_secs(1);

/// How long a git that changes the files checked out may take. Every save
/// waits for it meanwhile (`Space::turn`), so it is ended after that.
const CHANGE_FILES: Duration = Duration::from_secs(60);

/// How long a clone may take.
const CLONE: Duration = Duration::from_secs(30 * 60);

/// [`git_ok`] for a command that talks to a remote: ended, and
/// [`HistoryError::TimedOut`], once it has taken `limit`.
pub(super) fn git_remote(
    dir: &Path,
    args: &[&str],
    limit: Duration,
) -> Result<String, HistoryError> {
    let mut cmd = git_cmd(dir);
    cmd.args(args);
    run_within(cmd, args, limit)
}

/// Runs `cmd` (git with `args`) for at most `limit`. Its output goes to
/// files, not pipes: a helper it leaves behind (ssh) would keep a pipe open.
fn run_within(mut cmd: Command, args: &[&str], limit: Duration) -> Result<String, HistoryError> {
    let failed = |problem: String| HistoryError::Git {
        args: args.join(" "),
        problem,
    };
    let io = |e: std::io::Error| failed(e.to_string());
    let mut stdout = tempfile::tempfile().map_err(io)?;
    let mut stderr = tempfile::tempfile().map_err(io)?;
    let mut child = cmd
        .stdin(std::process::Stdio::null())
        .stdout(stdout.try_clone().map_err(io)?)
        .stderr(stderr.try_clone().map_err(io)?)
        .spawn()
        .map_err(io)?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(io)? {
            break status;
        }
        if start.elapsed() >= limit {
            end(&mut child);
            return Err(HistoryError::TimedOut {
                command: args.first().copied().unwrap_or_default().to_string(),
                seconds: limit.as_secs(),
            });
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    if !status.success() {
        return Err(failed(
            read_back(&mut stderr).map_err(io)?.trim().to_string(),
        ));
    }
    read_back(&mut stdout).map_err(io)
}

/// Runs git with `args`, which changes the files checked out, in the
/// caller's [`Space::file_turn`]. It never asks a remote.
pub(super) fn change_files(
    dir: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<(), HistoryError> {
    let run = || {
        let mut cmd = git_cmd(dir);
        cmd.args(args).envs(envs.iter().copied());
        run_within(cmd, args, CHANGE_FILES)
    };
    match locking(run) {
        Ok(_) => Ok(()),
        // Not the remote's doing: that would be passed over in silence.
        Err(HistoryError::TimedOut { seconds, .. }) => Err(HistoryError::Git {
            args: args.join(" "),
            problem: format!("it took more than {seconds} seconds and was ended"),
        }),
        Err(e) => Err(e),
    }
}

fn waited(e: std::io::Error) -> HistoryError {
    HistoryError::Git {
        args: "merge".to_string(),
        problem: e.to_string(),
    }
}

/// Ends a git that takes too long, asking first where that can be done: one
/// that is just killed leaves its lock files, and with them no later fetch
/// or push works.
fn end(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let pid = child.id().to_string();
        let asked = crate::platform::command("kill")
            .args(["-TERM", &pid])
            .stderr(std::process::Stdio::null())
            .status();
        let start = Instant::now();
        while asked.as_ref().is_ok_and(|s| s.success()) && start.elapsed() < ENDS_WITHIN {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// What a finished command wrote to `file`.
fn read_back(file: &mut std::fs::File) -> std::io::Result<String> {
    use std::io::{Read, Seek};
    let mut bytes = Vec::new();
    file.rewind()?;
    file.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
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

impl Space {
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
        git_remote(dir, &["ls-remote", "--quiet", "--", url], ASK_REMOTE)?;
        Ok(())
    }

    /// Clones `url` into `folder` for a new Space: parents are made, an
    /// existing folder must be empty (a clone over Pages would hide them),
    /// and an empty remote clones as a repository with no commits yet.
    pub fn clone_into(folder: &Path, url: &str) -> Result<(), HistoryError> {
        Self::clone_with(folder, url, None)
    }

    /// [`Self::clone_into`], reaching the remote with `ssh`, which the clone
    /// keeps as its `core.sshCommand`.
    pub(crate) fn clone_with(
        folder: &Path,
        url: &str,
        ssh: Option<&str>,
    ) -> Result<(), HistoryError> {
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
        let was_there = folder.exists();
        let ssh = ssh.map(|ssh| format!("core.sshCommand={ssh}"));
        let mut args = vec!["clone", "--quiet"];
        if let Some(ssh) = &ssh {
            args.extend(["-c", ssh]);
        }
        args.extend(["--", url, &dest]);
        let mut cmd = git_cmd(&cwd);
        cmd.args(&args);
        let cloned = run_within(cmd, &["clone", url], CLONE);
        if cloned.is_err() && !was_there {
            // git clears up after itself, unless it was stopped for time:
            // half a clone would pass for the Space.
            let _ = std::fs::remove_dir_all(folder);
        }
        cloned.map(drop)
    }

    /// When the Space came to this computer, and at which commit: its last
    /// clone, by slate or any git, as the repository's reflog has it. None
    /// for one begun here, or that came longer ago than the reflog goes
    /// back (90 days, unless git is set otherwise).
    pub(crate) fn arrival(&self) -> Option<Arrival> {
        let cloned = format!("--grep-reflog=^{CLONED}");
        let args = ["log", "-g", "-1", "--basic-regexp", &cloned, "--date=unix"];
        let args = [&args[..], &["--format=%H %gd", "HEAD", "--"]].concat();
        let out = git_ok(self.path(), &args).ok()?;
        // `<hash> HEAD@{<time>}`
        let (commit, at) = out.trim().split_once(" HEAD@{")?;
        Some(Arrival {
            commit: commit.to_string(),
            time: at.strip_suffix('}')?.parse().ok()?,
        })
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
        self.push_by(None)
    }

    pub(super) fn push_by(&self, by: Option<Instant>) -> Result<(), HistoryError> {
        let dir = self.repo()?;
        let upstream = git(dir, &["rev-parse", "--abbrev-ref", "@{upstream}"])?;
        if upstream.status.success() {
            git_remote(dir, &["push", "--quiet"], left(by))?;
        } else {
            let remotes = git_ok(dir, &["remote"])?;
            let remote = remotes
                .lines()
                .find(|r| *r == "origin")
                .or_else(|| remotes.lines().next())
                .unwrap_or("origin")
                .to_string();
            git_remote(
                dir,
                &["push", "--quiet", "--set-upstream", &remote, "HEAD"],
                left(by),
            )?;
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
        self.fetch_by(None)
    }

    /// [`Self::fetch`], over by then.
    pub(super) fn fetch_by(&self, by: Option<Instant>) -> Result<(), HistoryError> {
        if !self.has_remote() {
            return Ok(());
        }
        git_remote(self.repo()?, &["fetch", "--quiet"], left(by))?;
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

    /// Fetches, then takes in what the remote has (see [`PullOutcome`]):
    /// the branch is fast-forwarded when only the remote has moved, and
    /// merged when both have, in different places. Changes to the same
    /// lines are refused with [`HistoryError::Conflict`], nothing touched.
    /// With nothing to pull it changes nothing and says so.
    pub fn pull(&self) -> Result<PullOutcome, HistoryError> {
        let _one = self.sync_turn(None)?;
        self.pull_by(None)
    }

    fn pull_by(&self, by: Option<Instant>) -> Result<PullOutcome, HistoryError> {
        self.fetch_by(by)?;
        self.take_in()
    }

    /// Takes in what was last fetched, as [`Self::pull`] does; again when a
    /// commit made here came in between.
    pub(super) fn take_in(&self) -> Result<PullOutcome, HistoryError> {
        let mut tries = 0;
        loop {
            let from = self.commit_id("HEAD").ok();
            match self.take_in_once() {
                Err(HistoryError::Git { .. })
                    if tries < 3 && self.commit_id("HEAD").ok() != from =>
                {
                    tries += 1;
                }
                done => return done,
            }
        }
    }

    fn take_in_once(&self) -> Result<PullOutcome, HistoryError> {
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
            self.merge_upstream(ahead, behind)?;
            return Ok(PullOutcome {
                pulled: true,
                ahead,
                behind,
            });
        }
        self.fast_forward("@{upstream}")?;
        Ok(PullOutcome {
            pulled: true,
            ahead,
            behind,
        })
    }

    /// Whether the Space is a folder inside a bigger repository.
    fn is_inside(&self) -> Result<bool, HistoryError> {
        let prefix = git_ok(self.repo()?, &["rev-parse", "--show-prefix"])?;
        Ok(!prefix.trim().is_empty())
    }

    /// Why slate couldn't bring this Space's history and the remote's
    /// together again were both to move on; None when it can.
    pub(crate) fn cant_merge(&self) -> Result<Option<&'static str>, HistoryError> {
        if self.is_inside()? {
            return Ok(Some(
                "this Space is in a bigger repository, which slate doesn't merge",
            ));
        }
        let args = ["merge-tree", "--write-tree", "HEAD", "HEAD"];
        let can = git(self.path(), &args)?.status.success();
        Ok((!can).then_some("slate needs git 2.38 or newer for that"))
    }

    /// Merges the upstream in. The merge is made beside the files, as a
    /// commit the branch is then moved on to: one that can't be made whole is
    /// never begun, and there is none to abort, which would drop what a
    /// commit has staged meanwhile. Not in a Space inside
    /// a bigger repository, whose branches aren't slate's to merge, nor over
    /// a merge the user has begun.
    fn merge_upstream(&self, ahead: u32, behind: u32) -> Result<(), HistoryError> {
        let dir = self.repo()?;
        if self.is_inside()? || self.git_path("MERGE_HEAD")?.exists() {
            return Err(HistoryError::Diverged { ahead, behind });
        }
        // By their ids: a commit made here meanwhile, or a fetch, moves the
        // names, and a merge settled from older text would take it back.
        let (ours, theirs) = (self.commit_id("HEAD")?, self.commit_id("@{upstream}")?);
        let tried = git(
            dir,
            &[
                "merge-tree",
                "--write-tree",
                "--no-messages",
                "-z",
                &ours,
                &theirs,
            ],
        )?;
        match tried.status.code() {
            Some(0) => {
                let tried = Tried::read(&String::from_utf8_lossy(&tried.stdout));
                let merge = self.commit_beside(&tried.tree, &[&ours, &theirs], &[], MERGED)?;
                self.fast_forward(&merge)
            }
            Some(1) => {
                let tried = Tried::read(&String::from_utf8_lossy(&tried.stdout));
                match self.settle(&tried, &ours, &theirs, MERGED)? {
                    Some(merge) => self.fast_forward(&merge),
                    None => Err(HistoryError::Conflict {
                        pages: tried.paths(),
                    }),
                }
            }
            // A git too old to try (before 2.38), or histories with nothing
            // in common.
            _ => Err(HistoryError::Diverged { ahead, behind }),
        }
    }

    /// Moves the branch on to `to`, and the files with it.
    fn fast_forward(&self, to: &str) -> Result<(), HistoryError> {
        // Never over a file git ignores: a private project's Pages are.
        let args = ["merge", "--ff-only", "--no-overwrite-ignore", "--quiet", to];
        let _turn = self.file_turn()?;
        change_files(self.path(), &args, &[])
    }

    /// The turns a git that changes the files checked out is run in, the
    /// index's and then the Pages'. It sees that a file is as it knows it,
    /// and replaces it a moment later: a save between the two would be gone.
    pub(super) fn file_turn(&self) -> Result<[Option<File>; 2], HistoryError> {
        let index = self.index_turn()?;
        Ok([index, self.turn().map_err(waited)?])
    }

    /// This process's turn to stage and commit, which no git that moves the
    /// branch may meet halfway. Saves don't wait for it.
    pub(super) fn index_turn(&self) -> Result<Option<File>, HistoryError> {
        let file = File::create(self.git_path("slate-index.lock")?).ok();
        file.map_or(Ok(None), |f| take_turn(f, TURN_WAIT).map_err(waited))
    }

    /// Whether slate syncs the Space by itself: asked for in `history`, and
    /// with a remote's branch to sync with.
    pub fn auto_syncs(&self, history: &crate::settings::History) -> bool {
        history.auto_sync(self.name()) && self.has_remote() && self.has_upstream()
    }

    /// Commits the Pages changed outside slate that nothing has committed
    /// though `after` has passed since: an app that is open does it sooner.
    pub fn commit_left(&self, after: Duration) -> Result<Option<super::Commit>, HistoryError> {
        let left: Vec<String> = self
            .git_state()
            .into_iter()
            .flat_map(|state| state.pages)
            .map(|page| page.path)
            .filter(|path| changed_ago(&self.path().join(path)).is_some_and(|ago| ago >= after))
            .collect();
        if left.is_empty() {
            return Ok(None);
        }
        self.commit_pages(&left, super::By::Outside)
    }

    /// Sync: [`Self::pull`], then [`Self::push`] when there is something to
    /// push. The whole branch goes, as git pushes it: in a Space inside a
    /// bigger repository, that repository's commits too. A branch with no
    /// upstream is pushed to set one, which is how a fresh remote gets its
    /// first push. Refuses what the pull refuses. One sync of a repository
    /// runs at a time on this computer, the app's and each `slate mcp`'s.
    pub fn sync(&self) -> Result<SyncOutcome, HistoryError> {
        self.sync_by(None)
    }

    /// [`Self::sync`], given up with [`HistoryError::TimedOut`] once `limit`
    /// has passed, waiting for another sync to end counted in.
    pub fn sync_within(&self, limit: Duration) -> Result<SyncOutcome, HistoryError> {
        self.sync_by(Some(Instant::now() + limit))
    }

    fn sync_by(&self, by: Option<Instant>) -> Result<SyncOutcome, HistoryError> {
        if !self.has_remote() {
            return Err(HistoryError::NoRemote);
        }
        let _one = self.sync_turn(by)?;
        let mut tries = 1;
        loop {
            match self.sync_once(by) {
                // Another computer pushed between the pull and the push.
                Err(e) if tries < 3 && e.is_behind() => tries += 1,
                done => return done,
            }
        }
    }

    /// This process's turn with the remote, kept until the file is dropped.
    pub(super) fn sync_turn(&self, by: Option<Instant>) -> Result<File, HistoryError> {
        let start = Instant::now();
        let name = self.git_path("slate-sync.lock")?;
        let failed = |e: std::io::Error| HistoryError::Git {
            args: "sync".to_string(),
            problem: format!("{}: {e}", name.display()),
        };
        let file = File::create(&name).map_err(failed)?;
        let Some(by) = by else {
            file.lock().map_err(failed)?;
            return Ok(file);
        };
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(TryLockError::Error(e)) => return Err(failed(e)),
                Err(TryLockError::WouldBlock) if Instant::now() >= by => {
                    return Err(HistoryError::TimedOut {
                        command: "sync".to_string(),
                        seconds: start.elapsed().as_secs(),
                    });
                }
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    }

    fn sync_once(&self, by: Option<Instant>) -> Result<SyncOutcome, HistoryError> {
        if !self.has_upstream() {
            self.push_by(by)?;
            return Ok(SyncOutcome {
                pulled: false,
                pushed: true,
                ahead: 0,
                behind: 0,
            });
        }
        let PullOutcome {
            pulled,
            ahead,
            behind,
        } = self.pull_by(by)?;
        if ahead > 0 {
            self.push_by(by)?;
        }
        Ok(SyncOutcome {
            pulled,
            pushed: ahead > 0,
            ahead,
            behind,
        })
    }

    /// Whether what is checked out here has `commit` in its history.
    pub fn has_commit(&self, commit: &str) -> Result<bool, HistoryError> {
        let commit = checked_hash(commit)?;
        let args = ["merge-base", "--is-ancestor", commit, "HEAD"];
        // Not there at all is an error to git, and no to us.
        Ok(git(self.repo()?, &args)?.status.success())
    }
}

/// The subject of a merge slate makes.
const MERGED: &str = "slate: merge changes from another computer";

/// How long ago `file` changed; for one that is gone, the folder it was in.
fn changed_ago(file: &Path) -> Option<Duration> {
    let there = file.ancestors().find(|at| at.exists())?;
    std::fs::metadata(there)
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .ok()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Git clears up its locks when it is asked to end, not when it is killed.
    #[test]
    fn a_remote_command_ended_leaves_no_lock_behind() {
        let dir = tempfile::tempdir().unwrap();
        let lock = dir.path().join("main.lock");
        let mut slow = Command::new("sh");
        let script = "trap 'rm \"$0\"; exit 1' TERM; : > \"$0\"; while :; do sleep 0.05; done";
        slow.args(["-c", script]).arg(&lock);

        run_within(slow, &["fetch"], Duration::from_millis(500)).unwrap_err();

        assert!(!lock.exists());
    }

    /// A remote that never answers can't hold slate up: the command ends at
    /// its limit, helpers it started or not.
    #[test]
    fn a_remote_command_ends_at_its_limit() {
        let mut slow = Command::new("sh");
        slow.args(["-c", "sleep 30 & sleep 30"]);
        let start = Instant::now();

        let err = run_within(slow, &["fetch"], Duration::from_millis(200)).unwrap_err();

        assert!(start.elapsed() < Duration::from_secs(10));
        assert!(err.is_unreachable());
        assert!(
            err.to_string().contains("`git fetch` had no answer"),
            "{err}"
        );
    }
}

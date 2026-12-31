//! A Space and its repository on the user's own server (`crate::server`):
//! whether it can go there, and its first upload.

use super::remote::CLONED;
use super::{HistoryError, git, git_cmd, git_locking, git_ok, locking, said};
use crate::spaces::Space;

const SSH_COMMAND: &str = "core.sshCommand";

impl Space {
    /// Whether the Space can sync with the user's own server: its folder is
    /// a repository of its own (or none yet), with no remote but one slate
    /// set up before, or typed in by hand: one of slate's on `host` (as a
    /// URL has it).
    pub(crate) fn check_own_server(&self, host: &str) -> Result<(), HistoryError> {
        if !self.is_repo() {
            return Ok(());
        }
        let dir = self.path();
        if !git_ok(dir, &["rev-parse", "--show-prefix"])?
            .trim()
            .is_empty()
        {
            return Err(HistoryError::InsideRepo);
        }
        match self.remote() {
            Some(url) if self.ssh_command().is_none() && !is_ours(&url, host) => {
                Err(HistoryError::OtherRemote { url })
            }
            _ => Ok(()),
        }
    }

    /// The Space's own `core.sshCommand`: only slate's server set-up sets it.
    fn ssh_command(&self) -> Option<String> {
        let set = git_ok(self.path(), &["config", "--local", SSH_COMMAND]).ok()?;
        Some(set.trim().to_string()).filter(|c| !c.is_empty())
    }

    /// Makes `url`, reached with `ssh`, the Space's remote and syncs with
    /// it, having committed whatever isn't yet. A Space with nothing in it
    /// becomes the server's. If the server has the Space with another
    /// history, or can't be reached, the remote is put back as
    /// it was.
    pub(crate) fn upload_to_own_server(&self, url: &str, ssh: &str) -> Result<(), HistoryError> {
        self.create().map_err(|e| HistoryError::Git {
            args: "init".to_string(),
            problem: e.to_string(),
        })?;
        self.commit_all("slate: everything in the Space")?;
        let before = (self.remote(), self.ssh_command());
        git_ok(self.path(), &["config", "--local", SSH_COMMAND, ssh])?;
        let done = self
            .set_remote(url)
            .and_then(|()| self.join_remote())
            .and_then(|()| self.sync().map(drop));
        if done.is_err() {
            let dir = self.path();
            // Best effort: `done`'s error is the one to tell.
            let _ = match &before.0 {
                Some(url) => self.set_remote(url).map(drop),
                None => git_ok(dir, &["remote", "remove", "origin"]).map(drop),
            };
            let _ = match &before.1 {
                Some(ssh) => git_ok(dir, &["config", "--local", SSH_COMMAND, ssh]),
                None => git_ok(dir, &["config", "--local", "--unset", SSH_COMMAND]),
            };
        }
        done
    }

    /// Fetches, and tracks the remote's branch of the same name if it has
    /// one. A Space with nothing in it, a new computer's, takes the remote's
    /// notes; one with notes refuses a remote with others.
    fn join_remote(&self) -> Result<(), HistoryError> {
        let dir = self.path();
        // An earlier remote's branches say nothing about this one.
        let _ = git(dir, &["branch", "--unset-upstream"]);
        self.fetch()?;
        let theirs = git_ok(
            dir,
            &[
                "for-each-ref",
                "--format=%(refname:short)",
                "refs/remotes/origin",
            ],
        )?;
        let branch = git_ok(dir, &["symbolic-ref", "--short", "HEAD"])?;
        let same = format!("origin/{}", branch.trim());
        let theirs: Vec<&str> = theirs.lines().filter(|r| r.contains('/')).collect();
        if theirs.is_empty() {
            return Ok(());
        }
        let related = theirs.contains(&same.as_str())
            && git(dir, &["merge-base", "HEAD", &same])?.status.success();
        if !related && self.holds_nothing()? {
            let theirs = [same.as_str(), "origin/main", "origin/master"]
                .into_iter()
                .find(|b| theirs.contains(b))
                .unwrap_or(theirs[0]);
            let name = theirs.trim_start_matches("origin/");
            let take = ["checkout", "--quiet", "--no-overwrite-ignore", "-B"];
            let take = [&take[..], &[name, "--track", theirs]].concat();
            // In the reflog as a clone, which it amounts to (`arrival`).
            let action = format!("{CLONED}from {theirs}");
            locking(|| {
                let mut cmd = git_cmd(dir);
                cmd.args(&take).env("GIT_REFLOG_ACTION", &action);
                let out = cmd.output().map_err(|e| HistoryError::Git {
                    args: take.join(" "),
                    problem: e.to_string(),
                })?;
                said(&take, out)
            })?;
            return Ok(());
        }
        if !related {
            return Err(HistoryError::OtherNotes {
                space: self.name().to_string(),
            });
        }
        git_ok(dir, &["branch", "--quiet", "--set-upstream-to", &same])?;
        Ok(())
    }

    /// Whether the last commit has no files at all.
    fn holds_nothing(&self) -> Result<bool, HistoryError> {
        let files = git_ok(self.path(), &["ls-tree", "--name-only", "HEAD"])?;
        Ok(files.trim().is_empty())
    }

    /// Commits everything `.gitignore` doesn't leave out, with `subject`. A
    /// repository with no commits gets one, if an empty one, to push.
    pub(super) fn commit_all(&self, subject: &str) -> Result<(), HistoryError> {
        let dir = self.path();
        self.ignore_private()?;
        git_locking(dir, &["add", "-A"])?;
        let born = git(dir, &["rev-parse", "--verify", "--quiet", "HEAD"])?
            .status
            .success();
        let staged = !git(dir, &["diff", "--cached", "--quiet"])?.status.success();
        if born && !staged {
            return Ok(());
        }
        self.commit_staged(subject, &[])
    }

    /// Commits what is staged (only `paths` of it, `-- <path>…`), even if
    /// that is nothing.
    pub(super) fn commit_staged(&self, subject: &str, paths: &[&str]) -> Result<(), HistoryError> {
        let identity = self.identity()?;
        let mut commit: Vec<&str> = identity.iter().map(String::as_str).collect();
        commit.extend(["-c", "commit.gpgsign=false", "commit", "--quiet"]);
        commit.extend(["--no-verify", "--allow-empty", "-m", subject]);
        commit.extend(paths);
        git_locking(self.path(), &commit)?;
        Ok(())
    }
}

/// Whether `url` has the form slate gives a Space's on the server at `host`.
fn is_ours(url: &str, host: &str) -> bool {
    url.strip_prefix("ssh://git@")
        .and_then(|rest| rest.split_once("/slate/"))
        .and_then(|(at, _)| at.rsplit_once(':'))
        .is_some_and(|(at, _)| at.eq_ignore_ascii_case(host))
}

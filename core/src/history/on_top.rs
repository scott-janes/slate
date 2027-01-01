//! A Page changed on the remote before it is changed here ([`OnTop`]): one
//! commit made on the remote's newest without touching a file, whose push
//! being refused says another computer was first. Only then does the copy
//! here take it in. `crate::claim` is what needs this.

use std::cell::RefCell;
use std::fs::File;
use std::time::Instant;

use super::{HistoryError, git, git_cmd, git_locking, git_ok, remote};
use crate::pages::{Author, PagePath, Written};
use crate::spaces::Space;

/// This process's turn with a Space's remote, until `by`.
pub(crate) struct OnTop<'s> {
    space: &'s Space,
    by: Instant,
    /// The remote's newest as last looked at, by its id: the name moves when
    /// anything else fetches (a terminal, an editor), and a commit made from
    /// two states of it would take the newer one back.
    tip: RefCell<String>,
    /// Held: no sync of the Space runs meanwhile.
    _turn: File,
}

/// What became of a push.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Put {
    /// The remote has it, as this commit.
    Taken(String),
    /// The remote has moved on: look again.
    Behind,
}

const UPSTREAM: &str = "@{upstream}";

impl<'s> OnTop<'s> {
    pub fn begin(space: &'s Space, by: Instant) -> Result<Self, HistoryError> {
        let turn = space.sync_turn(Some(by))?;
        Ok(Self {
            space,
            by,
            tip: RefCell::new(space.commit_id(UPSTREAM)?),
            _turn: turn,
        })
    }

    pub fn fetch(&self) -> Result<(), HistoryError> {
        self.space.fetch_by(Some(self.by))?;
        self.look()
    }

    fn look(&self) -> Result<(), HistoryError> {
        *self.tip.borrow_mut() = self.space.commit_id(UPSTREAM)?;
        Ok(())
    }

    /// The commit everything here is read from and put on.
    pub fn tip(&self) -> String {
        self.tip.borrow().clone()
    }

    /// The last commit the branch here and the remote's both have.
    pub fn base(&self) -> Result<String, HistoryError> {
        let base = git_ok(self.space.path(), &["merge-base", "HEAD", &self.tip()])?;
        Ok(base.trim().to_string())
    }

    /// The Page at `path` as the remote has it.
    pub fn page(&self, path: &str) -> Result<Option<String>, HistoryError> {
        let wanted = [(path.to_string(), self.tip())];
        Ok(self.space.pages_at(&wanted)?.pop().flatten())
    }

    /// The Pages under `folder` (empty: the whole Space) there: path, text.
    pub fn pages_in(&self, folder: &str) -> Result<Vec<(String, String)>, HistoryError> {
        let tip = self.tip();
        let mut args = vec!["ls-tree", "-r", "-z", "--name-only", &tip, "--"];
        if !folder.is_empty() {
            args.push(folder);
        }
        let listed = git_ok(self.space.path(), &args)?;
        let wanted: Vec<(String, String)> = listed
            .split('\0')
            .filter(|path| path.ends_with(".md") && PagePath::parse(path).is_ok())
            .map(|path| (path.to_string(), tip.clone()))
            .collect();
        let texts = self.space.pages_at(&wanted)?;
        Ok(wanted
            .into_iter()
            .zip(texts)
            .filter_map(|((path, _), text)| Some((path, text?)))
            .collect())
    }

    /// Makes the branch here and the remote's the same, as a sync does.
    /// [`Put::Behind`] when the remote moved on meanwhile.
    pub fn level(&self) -> Result<Put, HistoryError> {
        if self.space.git_path("MERGE_HEAD")?.exists() {
            let (ahead, behind) = self.space.ahead_behind()?;
            return Err(HistoryError::Diverged { ahead, behind });
        }
        if self.space.take_in()?.ahead > 0 {
            match self.space.push_by(Some(self.by)) {
                Err(e) if e.is_behind() => return Ok(Put::Behind),
                pushed => pushed?,
            }
        }
        self.look()?;
        let tip = self.tip();
        Ok(match self.space.has_commit(&tip)? {
            true => Put::Taken(tip),
            false => Put::Behind,
        })
    }

    /// Whether the user has staged a change to the Page at `path`.
    pub fn is_staged(&self, path: &str) -> Result<bool, HistoryError> {
        let args = ["diff", "--cached", "--quiet", "--", path];
        Ok(!git(self.space.path(), &args)?.status.success())
    }

    /// Puts `text` at `path` in a commit on the remote's newest, and pushes
    /// that one commit.
    pub fn put(&self, path: &str, text: &str, subject: &str) -> Result<Put, HistoryError> {
        let dir = self.space.path();
        let tip = self.tip();
        let commit = self.space.commit_beside(
            &tip,
            &[&tip],
            &[(path.to_string(), Some(text.to_string()))],
            &format!("{subject}\n\n{path}"),
        )?;
        let head = git_ok(dir, &["symbolic-ref", "HEAD"])?;
        let format = "--format=%(upstream:remotename) %(upstream:remoteref)";
        let there = git_ok(dir, &["for-each-ref", format, head.trim()])?;
        let (name, branch) = there
            .trim()
            .split_once(' ')
            .ok_or(HistoryError::NoUpstream)?;
        // With no time left, a push begun and ended could go either way.
        if Instant::now() >= self.by {
            return Err(HistoryError::TimedOut {
                command: "push".to_string(),
                seconds: 0,
            });
        }
        let what = format!("{commit}:{branch}");
        match remote::git_remote(
            dir,
            &["push", "--quiet", name, &what],
            remote::left(Some(self.by)),
        ) {
            Ok(_) => Ok(Put::Taken(commit)),
            Err(e) if e.is_behind() => Ok(Put::Behind),
            Err(e) => Err(e),
        }
    }

    /// Takes in the commit [`Self::put`] has just made of `path`, holding
    /// `text`. An edit here nobody has committed stays one: `edit` makes the
    /// same change to that text. What the Page now holds here.
    pub fn take(
        &self,
        path: &str,
        text: &str,
        edit: impl Fn(&str) -> String,
    ) -> Result<Written, HistoryError> {
        let page = PagePath::parse(path)?;
        let dirty = !self.space.uncommitted(&[path.to_string()])?.is_empty();
        if !dirty {
            self.space.take_in()?;
            // As git wrote it: a checkout may have its own line endings.
            let text = self.space.read(path)?.text().to_string();
            return Ok(Written::landed(self.space, page, text));
        }
        // The Page first: were it still without the change once the branch
        // has it, whoever commits the Page then would take the change back.
        let mine = self.space.read(path)?.text().to_string();
        let written = self
            .space
            .write_over(path, &mine, &edit(&mine), Author::Slate)?;
        if !self.is_staged(path)? {
            // Git moves on past a changed file when its index already has
            // what the new commit says, and leaves the file alone.
            let entry = self.entry(path, text)?;
            git_locking(self.space.path(), &["update-index", "--cacheinfo", &entry])?;
            if self.space.take_in().is_err() {
                // The next sync takes it in, once the Page is committed.
                git_locking(self.space.path(), &["reset", "--quiet", "--", path])?;
            }
        }
        Ok(written)
    }

    fn entry(&self, path: &str, text: &str) -> Result<String, HistoryError> {
        self.space.index_entry(&self.tip(), path, text)
    }
}

impl Space {
    /// `<mode>,<blob>,<path>` for `git update-index --cacheinfo`: `text` at
    /// `path`, in the mode it has at `rev`.
    fn index_entry(&self, rev: &str, path: &str, text: &str) -> Result<String, HistoryError> {
        let dir = self.path();
        let failed = |e: std::io::Error| HistoryError::Git {
            args: "hash-object".to_string(),
            problem: e.to_string(),
        };
        let mut file = tempfile::NamedTempFile::new().map_err(failed)?;
        std::io::Write::write_all(&mut file, text.as_bytes()).map_err(failed)?;
        let name = file.path().display().to_string();
        let blob = git_ok(dir, &["hash-object", "-w", "--no-filters", "--", &name])?;
        let mode = git_ok(dir, &["ls-tree", rev, "--", path])?;
        let mode = mode.split(' ').next().filter(|m| !m.is_empty());
        let prefix = git_ok(dir, &["rev-parse", "--show-prefix"])?;
        Ok(format!(
            "{},{},{}{path}",
            mode.unwrap_or("100644"),
            blob.trim(),
            prefix.trim_end()
        ))
    }

    /// The id of the commit `rev` names now.
    pub(super) fn commit_id(&self, rev: &str) -> Result<String, HistoryError> {
        let args = ["rev-parse", "--verify", "--quiet", "--end-of-options"];
        let id = git_ok(
            self.path(),
            &[&args[..], &[&format!("{rev}^{{commit}}")]].concat(),
        )?;
        Ok(id.trim().to_string())
    }

    /// A commit of `tree` (a tree or a commit) with each `(path, text)` in
    /// `pages` put in it (None: removed), on `parents`, ids all of them: nothing checked out changes, and no
    /// branch has it yet.
    pub(super) fn commit_beside(
        &self,
        tree: &str,
        parents: &[&str],
        pages: &[(String, Option<String>)],
        message: &str,
    ) -> Result<String, HistoryError> {
        let dir = self.path();
        let failed = |e: std::io::Error| HistoryError::Git {
            args: "commit-tree".to_string(),
            problem: e.to_string(),
        };
        let temp = tempfile::TempDir::new().map_err(failed)?;
        let index = temp.path().join("index");
        let beside = |args: &[&str]| -> Result<String, HistoryError> {
            let out = git_cmd(dir)
                .args(args)
                .env("GIT_INDEX_FILE", &index)
                .output()
                .map_err(failed)?;
            super::said(args, out).map(|said| said.trim().to_string())
        };
        beside(&["read-tree", tree])?;
        for (path, text) in pages {
            let Some(text) = text else {
                beside(&["update-index", "--force-remove", "--", path])?;
                continue;
            };
            let entry = self.index_entry(parents[0], path, text)?;
            beside(&["update-index", "--add", "--cacheinfo", &entry])?;
        }
        let tree = beside(&["write-tree"])?;
        let identity = self.identity()?;
        let mut commit: Vec<&str> = identity.iter().map(String::as_str).collect();
        commit.extend(["commit-tree", &tree, "-m", message]);
        for parent in parents {
            commit.extend(["-p", parent]);
        }
        beside(&commit)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use super::{OnTop, Put};
    use crate::spaces::SpacesConfig;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "git {args:?}: {said}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// A terminal or an editor may fetch between the look and the push: put
    /// on what that brought, the older text would take it back.
    #[test]
    fn what_another_fetch_brings_is_never_put_over() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        git(
            root.path(),
            &["init", "--quiet", "--bare", "-b", "main", "remote"],
        );
        git(root.path(), &["clone", "--quiet", "remote", "here"]);
        std::fs::write(at("here").join("a.md"), "one\n").unwrap();
        git(&at("here"), &["checkout", "--quiet", "-B", "main"]);
        git(&at("here"), &["add", "-A"]);
        git(&at("here"), &["commit", "--quiet", "-m", "start"]);
        git(&at("here"), &["push", "--quiet", "-u", "origin", "main"]);
        git(root.path(), &["clone", "--quiet", "remote", "there"]);
        std::fs::create_dir(at("config")).unwrap();
        let config = format!(
            "[[space]]\nname = \"here\"\npath = '{}'\n",
            at("here").display()
        );
        std::fs::write(at("config").join("config.toml"), config).unwrap();
        let config = SpacesConfig::new(at("config"), at("home"));
        let space = config.load().unwrap().default_space().clone();
        let top = OnTop::begin(&space, Instant::now() + Duration::from_secs(30)).unwrap();
        top.fetch().unwrap();
        let text = top.page("a.md").unwrap().unwrap();

        std::fs::write(at("there").join("a.md"), "one\ntheirs\n").unwrap();
        git(&at("there"), &["commit", "--quiet", "-a", "-m", "theirs"]);
        git(&at("there"), &["push", "--quiet"]);
        git(&at("here"), &["fetch", "--quiet"]);
        let put = top.put("a.md", &format!("{text}mine\n"), "mine").unwrap();

        assert_eq!(put, Put::Behind);
        assert_eq!(git(&at("remote"), &["show", "main:a.md"]), "one\ntheirs\n");
    }
}

//! Private projects: a `projects/<name>/` folder that never leaves this
//! computer. It is a git repository of its own, with no remote, that the
//! Space's repository ignores: git itself keeps its Pages out of whatever
//! the Space syncs. Its history is as any Page's: every function here that
//! takes a Page asks the repository the Page is in ([`Space::private_repo`]).
//!
//! What was committed before a project was made private stays in the
//! Space's history, here and wherever that was pushed.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::{HistoryError, git, git_cmd, git_locking, git_ok};
use crate::spaces::Space;

/// The commits that only move a project's Pages between repositories.
const MADE_PRIVATE: &str = "slate: private from here on";
const MADE_SHARED: &str = "slate: shared again";
/// `git log` arguments leaving those out: they add every Page anew.
pub(crate) const NOT_MOVES: [&str; 2] = [
    "--grep=^slate: private from here on$",
    "--grep=^slate: shared again$",
];

/// Where in the Space's git folder the history of a project no longer
/// private is kept, for when it is made private again.
const KEPT: &str = "slate-private";

/// A project, and whether it is private.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectPrivacy {
    pub name: String,
    pub private: bool,
    /// Pages of it are in the Space's history, which goes to the remote:
    /// making it private removes it from the other computers.
    pub synced: bool,
}

/// A private project's repository, as a Space of its own.
pub(crate) struct PrivateRepo {
    pub space: Space,
    /// Its folder in the Space: `projects/<name>/`.
    pub prefix: String,
}

impl Space {
    /// The `projects/` folder, however it is written.
    fn projects_folder(&self) -> &'static str {
        match self.path().join("projects").is_dir() || !self.path().join("Projects").is_dir() {
            true => "projects",
            false => "Projects",
        }
    }

    fn private_repo_at(&self, prefix: String) -> Option<PrivateRepo> {
        let folder = self.path().join(&prefix);
        folder.join(".git").exists().then(|| PrivateRepo {
            space: self.at(folder),
            prefix,
        })
    }

    /// The private project the Page at `path` is in, with the Page's path
    /// inside it.
    pub(crate) fn private_repo<'p>(&self, path: &'p str) -> Option<(PrivateRepo, &'p str)> {
        let mut parts = path.splitn(3, '/');
        let (top, name, rest) = (parts.next()?, parts.next()?, parts.next()?);
        if !matches!(top, "projects" | "Projects") || name.is_empty() || name.starts_with('.') {
            return None;
        }
        Some((self.private_repo_at(format!("{top}/{name}/"))?, rest))
    }

    /// Every private project.
    pub(crate) fn private_repos(&self) -> Vec<PrivateRepo> {
        let top = self.projects_folder();
        let Ok(folders) = std::fs::read_dir(self.path().join(top)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = folders
            .filter_map(|f| f.ok()?.file_name().into_string().ok())
            .filter(|name| !name.starts_with('.'))
            .collect();
        names.sort();
        names
            .into_iter()
            .filter_map(|name| self.private_repo_at(format!("{top}/{name}/")))
            .collect()
    }

    /// The private projects' folders (`projects/<name>`), sorted.
    pub fn private_folders(&self) -> Vec<String> {
        self.private_repos()
            .into_iter()
            .map(|r| r.prefix.trim_end_matches('/').to_string())
            .collect()
    }

    /// `paths` by the repository they are in: the Space's own, then each
    /// private project's (their paths as in that repository).
    pub(super) fn by_repo(
        &self,
        paths: &[String],
    ) -> (Vec<String>, Vec<(PrivateRepo, Vec<String>)>) {
        let mut own = Vec::new();
        let mut private: Vec<(PrivateRepo, Vec<String>)> = Vec::new();
        for path in paths {
            let Some((repo, inside)) = self.private_repo(path) else {
                own.push(path.clone());
                continue;
            };
            let inside = inside.to_string();
            match private.iter_mut().find(|(r, _)| r.prefix == repo.prefix) {
                Some((_, list)) => list.push(inside),
                None => private.push((repo, vec![inside])),
            }
        }
        (own, private)
    }

    /// Each project folder, and whether it is private.
    pub fn project_privacy(&self) -> Result<Vec<ProjectPrivacy>, HistoryError> {
        let top = self.projects_folder();
        let private = self.private_folders();
        let syncs = self.has_remote();
        let projects = self.projects().map_err(|e| HistoryError::Git {
            args: "status".to_string(),
            problem: e.to_string(),
        })?;
        projects
            .into_iter()
            .map(|p| {
                let folder = format!("{top}/{}", p.name);
                Ok(ProjectPrivacy {
                    private: private.contains(&folder),
                    synced: syncs && self.is_tracked(&folder)?,
                    name: p.name,
                })
            })
            .collect()
    }

    fn is_tracked(&self, folder: &str) -> Result<bool, HistoryError> {
        let listed = git_ok(self.path(), &["ls-files", "--", folder])?;
        Ok(!listed.is_empty())
    }

    /// The folder of the project `name`, which must be there.
    fn project_folder(&self, name: &str) -> Result<String, HistoryError> {
        let folder = format!("{}/{name}", self.projects_folder());
        let plain = !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', '\n']);
        if plain && self.path().join(&folder).is_dir() {
            Ok(folder)
        } else {
            Err(HistoryError::NoProject(name.to_string()))
        }
    }

    /// Keeps the project `name` on this computer from now on: its folder
    /// gets a repository of its own and leaves the Space's. The files stay
    /// where they are. On the other computers of a synced Space the folder
    /// goes with their next sync. If it can't be done all is as it was.
    pub fn make_private(&self, name: &str) -> Result<(), HistoryError> {
        self.repo()?;
        let folder = self.project_folder(name)?;
        let at = self.path().join(&folder);
        if at.join(".git").exists() {
            return self.ignore(&folder);
        }
        self.ignore(&folder)?;
        let kept = self.kept(name)?;
        let own = self.at(at.clone());
        let began = if kept.exists() {
            std::fs::rename(&kept, at.join(".git")).map_err(|e| failed("init", &e))
        } else {
            git_ok(&at, &["init", "--quiet"]).map(drop)
        };
        let done = began
            .and_then(|()| own.commit_all(MADE_PRIVATE))
            .and_then(|()| self.untrack(&folder, name));
        if done.is_err() {
            // Not a private folder after all: its new history goes, or is
            // kept again. `done`'s error is the one to tell.
            let git = at.join(".git");
            let _ = std::fs::create_dir_all(kept.parent().unwrap_or(&kept));
            let _ = std::fs::rename(&git, &kept);
            let _ = self.unignore(&folder);
        }
        done
    }

    /// Lets the project `name` sync again: its files go back into the
    /// Space's repository as they are now. Its private history isn't put
    /// there: it is kept in the Space's git folder.
    pub fn make_shared(&self, name: &str) -> Result<(), HistoryError> {
        self.repo()?;
        let folder = self.project_folder(name)?;
        let git = self.path().join(&folder).join(".git");
        if git.exists() {
            self.at(self.path().join(&folder))
                .commit_all("slate: the last of it before it is shared")?;
            let kept = self.kept(name)?;
            std::fs::create_dir_all(kept.parent().unwrap_or(&kept))
                .and_then(|()| std::fs::rename(&git, &kept))
                .map_err(|e| failed("add", &e))?;
        }
        self.unignore(&folder)?;
        let _turn = self.index_turn()?;
        git_locking(self.path(), &["add", "-A", "--", &folder])?;
        if !self.is_tracked(&folder)? {
            return Ok(());
        }
        self.commit_staged(MADE_SHARED, &["--", &folder])
    }

    /// Where the private history of `name` is kept while it isn't private.
    fn kept(&self, name: &str) -> Result<PathBuf, HistoryError> {
        Ok(self.git_path(KEPT)?.join(name))
    }

    /// `name` in the repository's git folder.
    pub(crate) fn git_path(&self, name: &str) -> Result<PathBuf, HistoryError> {
        let path = git_ok(self.path(), &["rev-parse", "--git-path", name])?;
        Ok(self.path().join(path.trim_end()))
    }

    /// Every private project is ignored, one moved or renamed since too.
    pub(super) fn ignore_private(&self) -> Result<(), HistoryError> {
        self.private_folders()
            .iter()
            .try_for_each(|folder| self.ignore(folder))
    }

    /// `folder`'s line in the repository's own ignore file, which is this
    /// clone's alone: `.gitignore` would tell the others its name.
    fn ignore_line(&self, folder: &str) -> Result<String, HistoryError> {
        let prefix = git_ok(self.path(), &["rev-parse", "--show-prefix"])?;
        let mut line = "/".to_string();
        for c in format!("{}{folder}/", prefix.trim_end()).chars() {
            if matches!(c, '*' | '?' | '[' | '\\') {
                line.push('\\');
            }
            line.push(c);
        }
        Ok(line)
    }

    fn ignore(&self, folder: &str) -> Result<(), HistoryError> {
        let line = self.ignore_line(folder)?;
        self.edit_ignored(|lines| {
            if !lines.contains(&line) {
                lines.push(line);
            }
        })
    }

    fn unignore(&self, folder: &str) -> Result<(), HistoryError> {
        let line = self.ignore_line(folder)?;
        self.edit_ignored(|lines| lines.retain(|l| *l != line))
    }

    fn edit_ignored(&self, edit: impl FnOnce(&mut Vec<String>)) -> Result<(), HistoryError> {
        let file = self.git_path("info/exclude")?;
        let before = std::fs::read_to_string(&file).unwrap_or_default();
        let mut lines: Vec<String> = before.lines().map(str::to_string).collect();
        edit(&mut lines);
        let mut text = lines.join("\n");
        if !text.is_empty() {
            text.push('\n');
        }
        if text == before {
            return Ok(());
        }
        let folder = file.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(folder)
            .and_then(|()| crate::spaces::write_atomically(folder, "exclude", &text))
            .map_err(|e| failed("config", &e))
    }

    /// Commits that `folder` is gone from the Space's repository, the files
    /// staying on disk. The commit is made beside the index, so nothing
    /// else that is staged goes in with it.
    fn untrack(&self, folder: &str, name: &str) -> Result<(), HistoryError> {
        let dir = self.path();
        // A commit made between the tree read and the one put on it would
        // be taken back.
        let _turn = self.index_turn()?;
        let born = git(dir, &["rev-parse", "--verify", "--quiet", "HEAD"])?;
        let remove = [
            "rm",
            "-r",
            "--cached",
            "--quiet",
            "--ignore-unmatch",
            "--",
            folder,
        ];
        if born.status.success() {
            let temp = tempfile::TempDir::new().map_err(|e| failed("rm", &e))?;
            let index = temp.path().join("index");
            let beside = |args: &[&str]| -> Result<String, HistoryError> {
                let out = git_cmd(dir)
                    .args(args)
                    .env("GIT_INDEX_FILE", &index)
                    .output()
                    .map_err(|e| failed(args[0], &e))?;
                if !out.status.success() {
                    return Err(failed(
                        args[0],
                        &String::from_utf8_lossy(&out.stderr).trim(),
                    ));
                }
                Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
            };
            beside(&["read-tree", "HEAD"])?;
            beside(&remove)?;
            let tree = beside(&["write-tree"])?;
            if tree != beside(&["rev-parse", "HEAD^{tree}"])? {
                // The name was in the history already.
                let subject = format!("slate: {name} is private to one computer from here on");
                let identity = self.identity()?;
                let mut commit: Vec<&str> = identity.iter().map(String::as_str).collect();
                commit.extend(["commit-tree", &tree, "-p", "HEAD", "-m", &subject]);
                let made = beside(&commit)?;
                beside(&["update-ref", "-m", "slate: private", "HEAD", &made])?;
            }
        }
        git_locking(dir, &remove).map(drop)
    }
}

fn failed(args: &str, problem: &dyn std::fmt::Display) -> HistoryError {
    HistoryError::Git {
        args: args.to_string(),
        problem: problem.to_string(),
    }
}

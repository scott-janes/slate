//! Where an agent run on a Page starts, and asking for it first: a Page in
//! a plan runs in its project's repo (the `_config.md` project map), never
//! in the Space's folder, so a plan with no project, or a project with no
//! repo, is asked for them ([`Space::run_place`]), and the answer is
//! written back: the plan's `project:` and the project's map row
//! ([`Space::set_run_project`]). `_config.md` syncs, and a repo may be
//! somewhere else on each computer: in a synced Space, a repo that isn't
//! where the map says is kept in this computer's config
//! ([`Space::repos_here`]) and the map left alone. See "Where an agent run starts" in
//! `docs/space-format/plans.md`.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::format::Document;
use crate::pages::{Author, PageError, Written};
use crate::project_map::{slugs, with_repo};
use crate::repo_status::project_row;
use crate::spaces::{Space, SpacesConfig, SpacesError, expand};

/// What slate must ask before a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RunNeed {
    /// The plan has no project.
    Project,
    /// The project has no repo in `_config.md`, or it isn't a folder.
    Repo,
}

/// A project the picker offers, with its repo as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectRepo {
    pub name: String,
    pub repo: Option<String>,
    /// The repo is this computer's own place for it, not the map's.
    pub here: bool,
    /// The repo is a folder on this computer.
    pub found: bool,
}

/// Where a run on a Page starts, or what to ask first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunPlace {
    /// The folder the run starts in; `None` while [`RunPlace::need`] is set.
    pub cwd: Option<PathBuf>,
    /// The Page's project (else its plan's).
    pub project: Option<String>,
    pub need: Option<RunNeed>,
    /// Every project the Space knows (its `projects/` folders and map
    /// rows), by name.
    pub projects: Vec<ProjectRepo>,
}

#[derive(Debug, thiserror::Error)]
pub enum RunProjectError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error(transparent)]
    Config(#[from] SpacesError),
    #[error("`{page}` isn't in a plan, so it has no project to set")]
    NoPlan { page: String },
    #[error("`{project}` isn't a project name: one plain name, no `/` or `|`")]
    BadName { project: String },
    #[error("`{plan}` is in projects/{has}/: file it to another project to change it")]
    Filed { plan: String, has: String },
    #[error("`{project}` has no repo: give its folder")]
    NoRepo { project: String },
    #[error("`{repo}` isn't a folder")]
    NotAFolder { repo: String },
    #[error(
        "`{repo}` is in the Space's folder: an agent runs in the project's repo, never the Space's folder"
    )]
    InSpace { repo: String },
    #[error(
        "`{repo}` holds the Space's folder: an agent runs in the project's repo, never around the Space"
    )]
    HoldsSpace { repo: String },
    #[error("`{repo}` can't hold a `|` or a line break: it goes in a table row")]
    BadRepo { repo: String },
    #[error("`{repo}` isn't a git repository (it has no .git)")]
    NotARepo { repo: String },
}

/// The project map's file.
const CONFIG: &str = "_config.md";

impl Space {
    /// Where a run on the Page at `path` starts: its project's repo (the
    /// Page's project, else its plan's) when that folder exists; else, for
    /// a Page in a plan, what to ask ([`RunNeed`]); else (a Page outside
    /// any plan: an Inbox Page, a handoff) the Space's folder.
    pub fn run_place(&self, path: &str, home: &Path) -> RunPlace {
        let plan = self.plan_of(path);
        let project = self
            .project_of(path)
            .or_else(|| plan.as_deref().and_then(|p| self.project_of(p)));
        let repo = project.as_deref().and_then(|p| self.repo_dir(p, home));
        let (cwd, need) = match (repo, &plan, &project) {
            (Some(dir), _, _) => (Some(dir), None),
            (None, None, _) => (Some(self.path().to_path_buf()), None),
            (None, Some(_), None) => (None, Some(RunNeed::Project)),
            (None, Some(_), Some(_)) => (None, Some(RunNeed::Repo)),
        };
        RunPlace {
            cwd,
            project,
            need,
            projects: self.project_repos(home),
        }
    }

    /// Records the project (and, when given, its repo) for runs on the
    /// Page at `path`: `project:` on its plan's `plan.md` unless the plan
    /// already says it (or sits in `projects/<project>/`), and the
    /// project's `_config.md` row (added, or its repo cell replaced; the
    /// map made when there is none). The repo must be an existing folder
    /// outside the Space's; without one, the project must have a repo
    /// already. Nothing is written when anything is refused.
    pub fn set_run_project(
        &self,
        path: &str,
        project: &str,
        repo: Option<&str>,
        config: &SpacesConfig,
        by: Author,
    ) -> Result<Vec<Written>, RunProjectError> {
        let plan = self.plan_of(path).ok_or_else(|| RunProjectError::NoPlan {
            page: path.to_string(),
        })?;
        check_name(project)?;
        if let Some(has) = filed_in(&plan).filter(|has| *has != project) {
            return Err(RunProjectError::Filed {
                has: has.to_string(),
                plan: plan.clone(),
            });
        }
        let home = config.home();
        let repo = repo.map(str::trim).filter(|r| !r.is_empty());
        match repo {
            Some(repo) => {
                self.check_repo(repo, home)?;
            }
            None if self.repo_dir(project, home).is_none() => {
                return Err(RunProjectError::NoRepo {
                    project: project.to_string(),
                });
            }
            None => {}
        }
        let mut written = Vec::new();
        let page = self.read(&plan)?;
        if filed_in(&plan).is_none() && page.document().value("project") != Some(project) {
            let mut doc = Document::parse(page.text());
            doc.set("project", project);
            written.push(self.write_over(&plan, page.text(), doc.as_str(), by.clone())?);
        }
        if let Some(repo) = repo {
            written.extend(self.write_repo(project, repo, config, by)?);
        }
        Ok(written)
    }

    /// Settings → Agents → Connect's Browse… and Clear: `project`'s repo in
    /// its `_config.md` row (added, or its repo cell replaced; the map made
    /// when there is none). A repo must be a git repository (`.git`)
    /// outside the Space's folder; `None` empties the cell, or forgets this
    /// computer's own place for it. Nothing is written when it is refused;
    /// `None` is returned when `_config.md` is left as it was.
    pub fn set_project_repo(
        &self,
        project: &str,
        repo: Option<&str>,
        config: &SpacesConfig,
        by: Author,
    ) -> Result<Option<Written>, RunProjectError> {
        check_name(project)?;
        let repo = repo.map(str::trim).filter(|r| !r.is_empty());
        if let Some(repo) = repo {
            let dir = self.check_repo(repo, config.home())?;
            if !dir.join(".git").exists() {
                return Err(RunProjectError::NotARepo {
                    repo: repo.to_string(),
                });
            }
        }
        self.write_repo(project, repo.unwrap_or(""), config, by)
    }

    /// Writes `project`'s repo (empty: none): to the map, unless the Space
    /// has a remote and the map has another repo for it. That one is some
    /// other computer's, so this one's goes in `config`.
    fn write_repo(
        &self,
        project: &str,
        repo: &str,
        config: &SpacesConfig,
        by: Author,
    ) -> Result<Option<Written>, RunProjectError> {
        let forget = || match self.repos_here().contains_key(project) {
            true => config.set_repo_here(self.name(), project, None),
            false => Ok(()),
        };
        let map = std::fs::read_to_string(self.path().join(CONFIG)).unwrap_or_default();
        let shared = project_row(&map, project).map(|r| r.repo);
        if let Some(shared) = shared.filter(|_| self.has_remote()) {
            let place = |repo: &str| expand(repo, config.home());
            if !repo.is_empty() && place(repo) != place(&shared) {
                config.set_repo_here(self.name(), project, Some(repo))?;
                return Ok(None);
            }
            // The map's own, or cleared: this computer's place goes first.
            if !repo.is_empty() || self.repos_here().contains_key(project) {
                forget()?;
                return Ok(None);
            }
        }
        let written = self.write_repo_row(project, repo, by)?;
        forget()?;
        Ok(Some(written))
    }

    /// `_config.md` with `project`'s repo cell set to `repo` (its row
    /// added, the map made when there is none).
    fn write_repo_row(
        &self,
        project: &str,
        repo: &str,
        by: Author,
    ) -> Result<Written, RunProjectError> {
        let map = std::fs::read_to_string(self.path().join(CONFIG)).ok();
        Ok(self.write_over(
            CONFIG,
            map.as_deref().unwrap_or_default(),
            &with_repo(map.as_deref(), project, repo),
            by,
        )?)
    }

    /// `project`'s repo folder on this computer ([`Space::repos_here`], else
    /// the map's), when it passes
    /// `check_repo` (a hand-written row too).
    pub(crate) fn repo_dir(&self, project: &str, home: &Path) -> Option<PathBuf> {
        let map = std::fs::read_to_string(self.path().join(CONFIG)).unwrap_or_default();
        let repo = self.project_row(&map, project)?.repo;
        self.check_repo(&repo, home).ok()
    }

    /// The folder `repo` names, when a run may start there: one line with
    /// no `|`, an absolute path (`~/` as `home`) to an existing folder,
    /// neither in the Space's folder nor holding it.
    fn check_repo(&self, repo: &str, home: &Path) -> Result<PathBuf, RunProjectError> {
        let refused = |make: fn(String) -> RunProjectError| Err(make(repo.to_string()));
        if repo.contains(['|', '\n', '\r']) {
            return refused(|repo| RunProjectError::BadRepo { repo });
        }
        let dir = expand(repo, home);
        if !dir.is_absolute() || !dir.is_dir() {
            return refused(|repo| RunProjectError::NotAFolder { repo });
        }
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let (real_dir, space) = (real(&dir), real(self.path()));
        if real_dir.starts_with(&space) {
            return refused(|repo| RunProjectError::InSpace { repo });
        }
        if space.starts_with(&real_dir) {
            return refused(|repo| RunProjectError::HoldsSpace { repo });
        }
        Ok(dir)
    }

    /// The `projects/` folders, the map's rows and this computer's own
    /// repos, by name, each with its repo as written (an empty cell is none).
    pub fn project_repos(&self, home: &Path) -> Vec<ProjectRepo> {
        let map = std::fs::read_to_string(self.path().join(CONFIG)).unwrap_or_default();
        let mut names: Vec<String> = self
            .projects()
            .map(|ps| ps.into_iter().map(|p| p.name).collect())
            .unwrap_or_default();
        names.extend(slugs(&map));
        names.extend(self.repos_here().keys().cloned());
        names.sort();
        names.dedup();
        names
            .into_iter()
            .map(|name| {
                let repo = self.project_row(&map, &name).map(|r| r.repo);
                ProjectRepo {
                    here: self.repos_here().contains_key(&name),
                    found: repo.as_ref().is_some_and(|r| expand(r, home).is_dir()),
                    repo,
                    name,
                }
            })
            .collect()
    }
}

/// A project is one plain name: no `/`, `\\`, `|` or line break, not
/// starting with `.`, nothing around it.
fn check_name(project: &str) -> Result<(), RunProjectError> {
    let bad = project.is_empty()
        || project.trim() != project
        || project.starts_with('.')
        || project.contains(['/', '\\', '|', '\n', '\r']);
    if bad {
        return Err(RunProjectError::BadName {
            project: project.to_string(),
        });
    }
    Ok(())
}

/// The project a plan's path files it in: `projects/<p>/…`.
fn filed_in(plan: &str) -> Option<&str> {
    ["projects/", "Projects/"]
        .iter()
        .find_map(|prefix| plan.strip_prefix(prefix)?.split_once('/').map(|(p, _)| p))
}

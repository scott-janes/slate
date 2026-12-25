//! Where an agent run on a Page starts, and asking for it first: a Page in
//! a plan runs in its project's repo (the `_config.md` project map), never
//! in the Space's folder, so a plan with no project, or a project with no
//! repo, is asked for them ([`Space::run_place`]), and the answer is
//! written back: the plan's `project:` and the project's map row
//! ([`Space::set_run_project`]). See "Where an agent run starts" in
//! `docs/space-format.md`.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::format::Document;
use crate::pages::{Author, PageError, Written};
use crate::repo_status::project_row;
use crate::spaces::{Space, expand};

/// What slate must ask before a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RunNeed {
    /// The plan has no project.
    Project,
    /// The project has no repo in `_config.md`, or it isn't a folder.
    Repo,
}

/// A project the picker offers, with its repo as `_config.md` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectRepo {
    pub name: String,
    pub repo: Option<String>,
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
}

/// The project map's file.
const CONFIG: &str = "_config.md";
const HEADER: &str = "| Repo path | Slug | Base branch | Flow | Notes |\n|---|---|---|---|---|\n";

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
            projects: self.project_repos(),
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
        home: &Path,
        by: Author,
    ) -> Result<Vec<Written>, RunProjectError> {
        let plan = self.plan_of(path).ok_or_else(|| RunProjectError::NoPlan {
            page: path.to_string(),
        })?;
        let bad = project.is_empty()
            || project.trim() != project
            || project.starts_with('.')
            || project.contains(['/', '\\', '|', '\n', '\r']);
        if bad {
            return Err(RunProjectError::BadName {
                project: project.to_string(),
            });
        }
        if let Some(has) = filed_in(&plan).filter(|has| *has != project) {
            return Err(RunProjectError::Filed {
                has: has.to_string(),
                plan: plan.clone(),
            });
        }
        let repo = repo.map(str::trim).filter(|r| !r.is_empty());
        match repo {
            Some(repo) => self.check_repo(repo, home)?,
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
            written.push(self.write(&plan, doc.as_str(), by.clone())?);
        }
        if let Some(repo) = repo {
            let map = std::fs::read_to_string(self.path().join(CONFIG)).ok();
            let text = with_repo(map.as_deref(), project, repo);
            written.push(self.write(CONFIG, &text, by)?);
        }
        Ok(written)
    }

    /// `project`'s repo folder from the map, when it exists.
    fn repo_dir(&self, project: &str, home: &Path) -> Option<PathBuf> {
        let map = std::fs::read_to_string(self.path().join(CONFIG)).ok()?;
        let dir = expand(&project_row(&map, project)?.repo, home);
        dir.is_dir().then_some(dir)
    }

    fn check_repo(&self, repo: &str, home: &Path) -> Result<(), RunProjectError> {
        let dir = expand(repo, home);
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        if !dir.is_absolute() || !dir.is_dir() {
            return Err(RunProjectError::NotAFolder {
                repo: repo.to_string(),
            });
        }
        if real(&dir).starts_with(real(self.path())) {
            return Err(RunProjectError::InSpace {
                repo: repo.to_string(),
            });
        }
        Ok(())
    }

    /// The `projects/` folders and the map's rows, by name.
    fn project_repos(&self) -> Vec<ProjectRepo> {
        let map = std::fs::read_to_string(self.path().join(CONFIG)).unwrap_or_default();
        let mut names: Vec<String> = self
            .projects()
            .map(|ps| ps.into_iter().map(|p| p.name).collect())
            .unwrap_or_default();
        names.extend(map_slugs(&map));
        names.sort();
        names.dedup();
        names
            .into_iter()
            .map(|name| ProjectRepo {
                repo: project_row(&map, &name).map(|r| r.repo),
                name,
            })
            .collect()
    }
}

/// The project a plan's path files it in: `projects/<p>/…`.
fn filed_in(plan: &str) -> Option<&str> {
    ["projects/", "Projects/"]
        .iter()
        .find_map(|prefix| plan.strip_prefix(prefix)?.split_once('/').map(|(p, _)| p))
}

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.trim().to_string())
        .collect()
}

/// The map's table: its lines' indexes (header first) and its repo and
/// slug columns, as `project_row` finds them.
fn table(lines: &[&str]) -> Option<(Vec<usize>, usize, usize)> {
    let start = lines.iter().position(|l| l.trim_start().starts_with('|'))?;
    let header: Vec<String> = cells(lines[start])
        .iter()
        .map(|h| h.trim_matches('`').to_lowercase())
        .collect();
    let repo = header.iter().position(|h| h.contains("repo"))?;
    let slug = header.iter().position(|h| h == "slug")?;
    let rows = (start..lines.len())
        .take_while(|&i| lines[i].trim_start().starts_with('|'))
        .collect();
    Some((rows, repo, slug))
}

/// The slugs in the map's table.
fn map_slugs(map: &str) -> Vec<String> {
    let lines: Vec<&str> = map.lines().collect();
    let Some((rows, _, slug)) = table(&lines) else {
        return Vec::new();
    };
    rows.iter()
        .skip(1)
        .map(|&i| cells(lines[i]))
        .filter(|c| !c.iter().all(|c| c.chars().all(|ch| "-: ".contains(ch))))
        .filter_map(|c| c.get(slug).map(|s| s.trim_matches('`').to_string()))
        .filter(|s| !s.is_empty())
        .collect()
}

/// `map` (none: a new one) with `project`'s repo: its row's repo cell
/// replaced, else a row added at the end of the table, else a table added.
fn with_repo(map: Option<&str>, project: &str, repo: &str) -> String {
    let Some(map) = map else {
        return format!(
            "---\ntype: config\n---\n# Project map\n\n{HEADER}| {repo} | {project} |  |  |  |\n"
        );
    };
    let lines: Vec<&str> = map.lines().collect();
    let Some((rows, repo_col, slug_col)) = table(&lines) else {
        let sep = if map.ends_with('\n') { "" } else { "\n" };
        return format!("{map}{sep}\n# Project map\n\n{HEADER}| {repo} | {project} |  |  |  |\n");
    };
    let width = cells(lines[rows[0]]).len();
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let found = rows.iter().skip(1).copied().find(|&i| {
        cells(lines[i])
            .get(slug_col)
            .is_some_and(|s| s.trim_matches('`') == project)
    });
    let row = |mut c: Vec<String>| {
        c.resize(width.max(repo_col + 1).max(slug_col + 1), String::new());
        c[repo_col] = repo.to_string();
        format!("| {} |", c.join(" | "))
    };
    match found {
        Some(i) => out[i] = row(cells(lines[i])),
        None => {
            let mut c = vec![String::new(); width];
            c[slug_col] = project.to_string();
            let at = rows[rows.len() - 1] + 1;
            out.insert(at, row(c));
        }
    }
    let mut text = out.join("\n");
    if map.ends_with('\n') {
        text.push('\n');
    }
    text
}

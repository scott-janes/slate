//! A ticket's repo status: its branch, ahead/behind the base branch,
//! uncommitted files and last commit, and its pull request and CI from
//! `gh`; on trunk projects, its `TICK-NNN:` commits on the base branch. Read
//! from the project's repository (the `_config.md` project map). Every
//! program runs through a [`CommandRunner`], which tests fake for `gh`. See
//! "A ticket's repo status" in `docs/space-format/pipeline.md`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::format::Document;
use crate::page_cards::ticket_id;
use crate::project_map::{self, MapTable};
use crate::runner::{CommandRunner, Ran};
use crate::spaces::Space;

/// How a project ships: `trunk` commits straight to the base branch;
/// `stacked` is one branch and pull request per ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Flow {
    Trunk,
    Stacked,
}

impl Flow {
    /// As the `Flow` column says it.
    pub fn name(self) -> &'static str {
        match self {
            Flow::Trunk => "trunk",
            Flow::Stacked => "stacked",
        }
    }
}

/// A project's row in the `_config.md` project map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRow {
    /// `Repo path` as written (`~/…` or absolute).
    pub repo: String,
    /// `Base branch`, `None` when empty.
    pub base: Option<String>,
    /// `Flow`; empty is `stacked`.
    pub flow: Flow,
    /// `Review gate`: on unless the cell says `off` (empty, or no such
    /// column, is on).
    pub review_gate: bool,
    /// `Code review`: off unless the cell says `on`.
    pub code_review: bool,
}

/// `slug`'s row in a `_config.md` project map (see [`MapTable::find`]),
/// with its `Base branch` and `Flow` when the map has those columns.
pub fn project_row(map: &str, slug: &str) -> Option<ProjectRow> {
    let (repo, row) = any_row(map, slug)?;
    Some(ProjectRow { repo: repo?, ..row })
}

/// `slug`'s row, its repo apart (`None` when the cell is empty).
fn any_row(map: &str, slug: &str) -> Option<(Option<String>, ProjectRow)> {
    let lines: Vec<&str> = map.lines().collect();
    let table = MapTable::find(&lines)?;
    let (_, row) = table.row(&lines, slug)?;
    let cell = |i: Option<usize>| {
        i.and_then(|i| row.get(i))
            .map(|c| project_map::plain(c))
            .filter(|c| !c.is_empty())
            .map(str::to_string)
    };
    let row = ProjectRow {
        repo: String::new(),
        base: cell(table.base),
        flow: match cell(table.flow).map(|f| f.to_lowercase()).as_deref() {
            Some("trunk") => Flow::Trunk,
            _ => Flow::Stacked,
        },
        review_gate: cell(table.gate).map(|g| g.to_lowercase()).as_deref() != Some("off"),
        code_review: cell(table.code_review).map(|c| c.to_lowercase()).as_deref() == Some("on"),
    };
    Some((cell(Some(table.repo)), row))
}

/// One commit, as a card shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitLine {
    /// The abbreviated hash.
    pub short: String,
    pub subject: String,
    /// Seconds since the Unix epoch.
    pub time: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PrState {
    Open,
    Draft,
    Merged,
    Closed,
}

/// The pull request's CI, all its checks taken together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Checks {
    /// Every check passed (or was skipped).
    Passing,
    /// A check failed.
    Failing,
    /// None failed, but some haven't finished.
    Pending,
    /// It has no checks.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrStatus {
    pub number: u64,
    pub state: PrState,
    pub url: String,
    pub checks: Checks,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoStatus {
    /// The repository's folder.
    pub repo: String,
    pub flow: Flow,
    pub base: String,
    /// The ticket's branch (stacked), or the base branch (trunk).
    pub branch: Option<String>,
    /// Whether that branch exists in the repository.
    pub exists: bool,
    /// Whether it is the branch checked out.
    pub checked_out: bool,
    /// Commits on the branch not on the base branch (stacked).
    pub ahead: usize,
    /// Commits on the base branch not on the branch (stacked).
    pub behind: usize,
    /// Uncommitted files, while the branch is checked out.
    pub dirty: usize,
    /// The branch's last commit; on trunk, the ticket's last commit.
    pub last_commit: Option<CommitLine>,
    /// Trunk: the ticket's commits on the base branch, newest first.
    pub commits: Vec<CommitLine>,
    pub pr: Option<PrStatus>,
}

#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    #[error("can't read the repo at {}: git {args}: {problem}", repo.display())]
    Git {
        repo: PathBuf,
        args: String,
        problem: String,
    },
}

/// The most commits of a trunk ticket listed.
const MAX_COMMITS: usize = 30;

pub(crate) struct Git<'a> {
    pub(crate) runner: &'a dyn CommandRunner,
    pub(crate) repo: &'a Path,
}

impl Git<'_> {
    fn run(&self, args: &[&str]) -> Result<Ran, RepoError> {
        let mut all = vec!["-c", "core.fsmonitor=false"];
        all.extend_from_slice(args);
        self.runner
            .run("git", &all, self.repo)
            .map_err(|problem| self.error(args, problem))
    }

    pub(crate) fn ok(&self, args: &[&str]) -> Result<String, RepoError> {
        let out = self.run(args)?;
        if !out.ok() {
            return Err(self.error(args, out.stderr.trim().to_string()));
        }
        Ok(out.stdout)
    }

    fn error(&self, args: &[&str], problem: String) -> RepoError {
        RepoError::Git {
            repo: self.repo.to_path_buf(),
            args: args.join(" "),
            problem,
        }
    }

    /// Whether `rev` names a commit.
    pub(crate) fn has(&self, rev: &str) -> bool {
        self.run(&[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ])
        .is_ok_and(|o| o.ok())
    }

    fn commits(&self, args: &[&str]) -> Result<Vec<CommitLine>, RepoError> {
        let mut all = vec!["log", "--format=%h%x1f%s%x1f%ct"];
        all.extend_from_slice(args);
        Ok(self
            .ok(&all)?
            .lines()
            .filter_map(|l| {
                let mut f = l.split('\x1f');
                Some(CommitLine {
                    short: f.next()?.to_string(),
                    subject: f.next()?.to_string(),
                    time: f.next()?.trim().parse().ok()?,
                })
            })
            .collect())
    }
}

/// What `gh pr view --json …` prints.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhPr {
    number: u64,
    state: String,
    url: String,
    #[serde(default)]
    is_draft: bool,
    #[serde(default)]
    status_check_rollup: Vec<GhCheck>,
}

/// A check run (`status`, `conclusion`) or a commit status (`state`).
#[derive(Deserialize)]
struct GhCheck {
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    state: Option<String>,
}

fn checks_of(rollup: &[GhCheck]) -> Checks {
    if rollup.is_empty() {
        return Checks::None;
    }
    let mut pending = false;
    for c in rollup {
        let outcome = match (&c.state, &c.status) {
            (Some(state), _) => state.as_str(),
            (None, Some(status)) if status != "COMPLETED" => "PENDING",
            _ => c.conclusion.as_deref().unwrap_or(""),
        };
        match outcome {
            "SUCCESS" | "NEUTRAL" | "SKIPPED" => {}
            "PENDING" | "EXPECTED" | "QUEUED" | "IN_PROGRESS" | "WAITING" | "" => pending = true,
            _ => return Checks::Failing,
        }
    }
    if pending {
        Checks::Pending
    } else {
        Checks::Passing
    }
}

/// The pull request for `branch`, from `gh pr view` in `repo`: `None` when
/// there is none, or gh isn't there or can't tell.
pub fn pr_status(runner: &dyn CommandRunner, repo: &Path, branch: &str) -> Option<PrStatus> {
    let out = runner
        .run(
            "gh",
            &[
                "pr",
                "view",
                branch,
                "--json",
                "number,state,url,isDraft,statusCheckRollup",
            ],
            repo,
        )
        .ok()
        .filter(Ran::ok)?;
    let pr: GhPr = serde_json::from_str(&out.stdout).ok()?;
    let state = match pr.state.as_str() {
        "MERGED" => PrState::Merged,
        "CLOSED" => PrState::Closed,
        _ if pr.is_draft => PrState::Draft,
        _ => PrState::Open,
    };
    Some(PrStatus {
        number: pr.number,
        state,
        url: pr.url,
        checks: checks_of(&pr.status_check_rollup),
    })
}

impl Space {
    /// The project of the Page at `path`: its `projects/<slug>/` folder,
    /// else its frontmatter `project:`.
    pub fn project_of(&self, path: &str) -> Option<String> {
        ["projects/", "Projects/"]
            .iter()
            .find_map(|prefix| path.strip_prefix(prefix)?.split_once('/').map(|(p, _)| p))
            .map(str::to_string)
            .or_else(|| {
                let page = self.read(path).ok()?;
                page.document().value("project").map(str::to_string)
            })
    }

    /// `_config.md`'s text, empty without one.
    pub(crate) fn project_map(&self) -> String {
        std::fs::read_to_string(self.path().join("_config.md")).unwrap_or_default()
    }

    /// [`project_row`], with the repo where it is on this computer
    /// ([`Space::repos_here`]) when that isn't where `map` says.
    pub(crate) fn project_row(&self, map: &str, slug: &str) -> Option<ProjectRow> {
        let Some(here) = self.repos_here().get(slug) else {
            return project_row(map, slug);
        };
        let row = any_row(map, slug).map(|(_, row)| row);
        Some(ProjectRow {
            repo: here.clone(),
            ..row.unwrap_or(ProjectRow {
                repo: String::new(),
                base: None,
                flow: Flow::Stacked,
                review_gate: true,
                code_review: false,
            })
        })
    }

    /// `slug`'s base branch and flow in the project map, whether or not its
    /// row names a repo.
    pub(crate) fn project_ships(&self, slug: &str) -> Option<(Option<String>, Flow)> {
        let map = std::fs::read_to_string(self.path().join("_config.md")).ok()?;
        any_row(&map, slug).map(|(_, row)| (row.base, row.flow))
    }

    /// The `_config.md` row of the project of the Page at `path`, with its
    /// repo folder (`~/` as `home`) when that folder exists.
    pub fn project_repo(&self, path: &str, home: &Path) -> Option<(ProjectRow, PathBuf)> {
        let slug = self.project_of(path)?;
        let map = self.project_map();
        let row = self.project_row(&map, &slug)?;
        let dir = crate::spaces::expand(&row.repo, home);
        dir.is_dir().then_some((row, dir))
    }

    /// The repo status of the ticket at `path`; `None` when it isn't a
    /// ticket or its project has no repo (see "A ticket's repo status").
    pub fn repo_status(
        &self,
        path: &str,
        home: &Path,
        runner: &dyn CommandRunner,
    ) -> Result<Option<RepoStatus>, RepoError> {
        let Ok(page) = self.read(path) else {
            return Ok(None);
        };
        let doc: &Document = page.document();
        let stem = page.name().trim_end_matches(".md");
        let in_tickets = path.contains("/tickets/") || path.starts_with("tickets/");
        let is_ticket = match doc.value("type") {
            Some(t) => t == "ticket",
            None => in_tickets,
        };
        if !is_ticket {
            return Ok(None);
        }
        let Some((row, dir)) = self.project_repo(path, home) else {
            return Ok(None);
        };
        let id = doc
            .value("id")
            .map(str::to_string)
            .or_else(|| ticket_id(stem))
            .unwrap_or_else(|| stem.to_string());
        let git = Git { runner, repo: &dir };
        let current = git
            .ok(&["rev-parse", "--abbrev-ref", "HEAD"])?
            .trim()
            .to_string();
        let base = match row.base {
            Some(b) => b,
            None => default_base(&git, &current),
        };
        // The base to count from: the local branch, else the remote's.
        let base_ref = if git.has(&format!("refs/heads/{base}")) {
            base.clone()
        } else {
            format!("origin/{base}")
        };
        let dirty = |on: &str| -> Result<usize, RepoError> {
            if on != current {
                return Ok(0);
            }
            Ok(git
                .ok(&["status", "--porcelain=v1", "--untracked-files=normal"])?
                .lines()
                .filter(|l| !l.trim().is_empty())
                .count())
        };
        let branch = doc.value("branch").map(str::to_string);
        let trunk = row.flow == Flow::Trunk || branch.as_deref().is_none_or(|b| b == base);

        if trunk {
            let exists = git.has(&base_ref);
            let prefix = format!("{id}:");
            let commits: Vec<CommitLine> = if exists {
                git.commits(&[&base_ref, "--fixed-strings", &format!("--grep={prefix}")])?
                    .into_iter()
                    .filter(|c| c.subject.starts_with(&prefix))
                    .take(MAX_COMMITS)
                    .collect()
            } else {
                Vec::new()
            };
            return Ok(Some(RepoStatus {
                repo: dir.display().to_string(),
                flow: row.flow,
                checked_out: current == base,
                dirty: dirty(&base)?,
                branch: Some(base.clone()),
                base,
                exists,
                ahead: 0,
                behind: 0,
                last_commit: commits.first().cloned(),
                commits,
                pr: None,
            }));
        }

        let branch = branch.unwrap_or_default();
        let exists = git.has(&format!("refs/heads/{branch}"));
        let (mut ahead, mut behind, mut last_commit, mut pr) = (0, 0, None, None);
        if exists {
            if git.has(&base_ref) {
                let counts = git.ok(&[
                    "rev-list",
                    "--left-right",
                    "--count",
                    &format!("{base_ref}...{branch}"),
                ])?;
                let mut n = counts.split_whitespace().map(|n| n.parse().unwrap_or(0));
                behind = n.next().unwrap_or(0);
                ahead = n.next().unwrap_or(0);
            }
            last_commit = git.commits(&["-1", &branch])?.into_iter().next();
            pr = pr_status(runner, &dir, &branch);
        }
        Ok(Some(RepoStatus {
            repo: dir.display().to_string(),
            flow: row.flow,
            base,
            checked_out: current == branch,
            dirty: dirty(&branch)?,
            branch: Some(branch),
            exists,
            ahead,
            behind,
            last_commit,
            commits: Vec::new(),
            pr,
        }))
    }
}

/// An empty base branch: `develop` when `origin/develop` exists, else the
/// remote's default branch, else `main` (or `master`, else the branch
/// checked out) when it exists.
pub(crate) fn default_base(git: &Git, current: &str) -> String {
    if git.has("refs/remotes/origin/develop") {
        return "develop".to_string();
    }
    if let Ok(head) = git.ok(&["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"])
        && let Some(b) = head.trim().strip_prefix("refs/remotes/origin/")
    {
        return b.to_string();
    }
    ["main", "master"]
        .into_iter()
        .find(|b| git.has(&format!("refs/heads/{b}")))
        .unwrap_or(current)
        .to_string()
}

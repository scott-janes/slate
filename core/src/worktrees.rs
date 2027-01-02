//! A ticket's own git worktree, so it can build beside one in progress in
//! the main checkout: `<repo>/.worktrees/<plan slug>-TICK-NNN`, on the
//! ticket's branch (its `branch:`, else [`branch_for`]'s convention), made
//! off the base branch on trunk flow or its blocker's branch on stacked
//! (Done, its branch still there locally), and reused once made. Only a ready
//! ticket (its blockers all Done) gets one. `.worktrees/` is hidden through the
//! repo's `info/exclude` (written once), so the main checkout stays clean.
//! A worktree goes once its branch is merged into the base (`git branch
//! --merged`: a squash merge isn't seen) and its ticket is Done, with its
//! branch, unless it has uncommitted changes ([`Space::sweep_worktrees`]). A
//! code review's `review-<sha>` (`code_review/worktree.rs`) is beside them, on
//! no branch, so neither [`list`] nor the sweep has it. Every git call goes
//! through [`CommandRunner`].

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::page_cards::{Column, ticket_id};
use crate::project_map::slugs;
use crate::repo_status::{Flow, Git, default_base};
use crate::runner::CommandRunner;
use crate::spaces::Space;

/// The folder in a repo that holds slate's worktrees.
pub const FOLDER: &str = ".worktrees";

/// One of slate's worktrees.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: String,
    /// Made by this call (false: it was there already).
    pub created: bool,
}

/// What removing worktrees did: those it removed (merged ones with their
/// branches), those it kept for their uncommitted changes, and what failed
/// (it goes on past each).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct WorktreeSweep {
    pub removed: Vec<PathBuf>,
    pub dirty: Vec<PathBuf>,
    pub errors: Vec<String>,
}

/// The branch a ticket without `branch:` gets (the tickets skill's
/// convention): `feat/<plan topic>-<NN>-<ticket topic>`, the plan slug
/// without its date, the ticket's number (two digits at least) and its
/// file name's topic.
pub fn branch_for(plan_slug: &str, id: &str, stem: &str) -> String {
    let topic = dateless(plan_slug);
    let digits: String = id.chars().filter(char::is_ascii_digit).collect();
    let number = digits
        .parse::<u64>()
        .map_or_else(|_| id.to_string(), |n| format!("{n:02}"));
    let rest = stem
        .strip_prefix(id)
        .unwrap_or("")
        .trim_start_matches(['-', '_', ' ']);
    if rest.is_empty() {
        format!("feat/{topic}-{number}")
    } else {
        format!("feat/{topic}-{number}-{rest}")
    }
}

/// A plan slug without its leading `YYYY-MM-DD-`.
fn dateless(slug: &str) -> &str {
    let b = slug.as_bytes();
    let dated = b.len() > 11
        && b[..10].iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
        && b[10] == b'-';
    if dated { &slug[11..] } else { slug }
}

fn git_err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Adds `.worktrees/` to the repo's `info/exclude` unless a line already
/// says it; true when it wrote it.
pub fn exclude(runner: &dyn CommandRunner, repo: &Path) -> Result<bool, String> {
    let git = Git { runner, repo };
    let common = git
        .ok(&["rev-parse", "--git-common-dir"])
        .map_err(git_err)?;
    let common = repo.join(common.trim());
    let file = common.join("info/exclude");
    // Only a missing file reads as empty: any other error must never
    // write over what the file says.
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let line = format!("{FOLDER}/");
    if text
        .lines()
        .any(|l| l.trim() == line || l.trim() == format!("/{line}"))
    {
        return Ok(false);
    }
    std::fs::create_dir_all(common.join("info")).map_err(|e| e.to_string())?;
    let sep = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    std::fs::write(&file, format!("{text}{sep}{line}\n")).map_err(|e| e.to_string())?;
    Ok(true)
}

/// A worktree in the repo's `.worktrees/`, as git has it.
pub(crate) struct Entry {
    /// Its folder, as git names it: the only name git knows a gone one by.
    pub path: PathBuf,
    /// The name of its folder there.
    pub name: OsString,
    /// Its commit, in full.
    pub head: String,
    /// None: it is on no branch.
    pub branch: Option<String>,
    /// Its folder isn't there any more.
    pub gone: bool,
    /// By the user, or by git until it is made.
    pub locked: bool,
}

/// Every worktree in `repo`'s `.worktrees/`, from `git worktree list`.
pub(crate) fn entries(runner: &dyn CommandRunner, repo: &Path) -> Result<Vec<Entry>, String> {
    let out = Git { runner, repo }
        .ok(&["worktree", "list", "--porcelain"])
        .map_err(git_err)?;
    let folder = canonical(&repo.join(FOLDER));
    let entry = |entry: &str| {
        let value = |key: &str| entry.lines().find_map(|l| l.strip_prefix(key));
        let path = Path::new(value("worktree ")?);
        // Its own links are resolved by git already; the folder may be gone.
        (canonical(path.parent()?) == folder).then(|| Entry {
            path: path.to_path_buf(),
            name: path.file_name().unwrap_or_default().to_os_string(),
            head: value("HEAD ").unwrap_or_default().to_string(),
            branch: value("branch refs/heads/").map(str::to_string),
            gone: value("prunable").is_some() || !path.is_dir(),
            locked: value("locked").is_some(),
        })
    };
    Ok(out.split("\n\n").filter_map(entry).collect())
}

/// slate's worktrees of `repo` (those in its `.worktrees/` on a branch), each
/// `created: false`. One whose folder is gone is left out.
pub fn list(runner: &dyn CommandRunner, repo: &Path) -> Result<Vec<Worktree>, String> {
    let on_branch = |e: Entry| {
        Some(Worktree {
            // Under `repo` as given (git names it with links resolved).
            path: repo.join(FOLDER).join(e.name),
            branch: e.branch.filter(|_| !e.gone)?,
            created: false,
        })
    };
    Ok(entries(runner, repo)?
        .into_iter()
        .filter_map(on_branch)
        .collect())
}

/// Removes the worktree at `path`, which slate made, unless it has
/// uncommitted changes, untracked files too; what git ignores goes with it.
/// Whether it is gone; `swept` says what else.
pub(crate) fn remove(
    runner: &dyn CommandRunner,
    repo: &Path,
    path: &Path,
    swept: &mut WorktreeSweep,
) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // Asked here, as git goes by the user's `status.showUntrackedFiles`.
    let status =
        Git { runner, repo: path }.ok(&["status", "--porcelain", "--untracked-files=normal"]);
    match status {
        Ok(s) if s.trim().is_empty() => {}
        Ok(_) => {
            swept.dirty.push(path.to_path_buf());
            return false;
        }
        Err(e) => {
            swept.errors.push(format!("{name} not removed: {e}"));
            return false;
        }
    }
    let at = path.display().to_string();
    if let Err(e) = (Git { runner, repo }).ok(&["worktree", "remove", &at]) {
        swept.errors.push(format!("{name} not removed: {e}"));
        return false;
    }
    swept.removed.push(path.to_path_buf());
    true
}

/// `path` with links resolved (macOS's `/var` is `/private/var`): of one that
/// is gone, those in the folders above it that are still there.
pub(crate) fn canonical(path: &Path) -> PathBuf {
    path.ancestors()
        .find_map(|there| {
            let real = there.canonicalize().ok()?;
            let gone = path.strip_prefix(there).ok()?;
            // Joining nothing would end it in a slash.
            Some(match gone.as_os_str().is_empty() {
                true => real,
                false => real.join(gone),
            })
        })
        .unwrap_or_else(|| path.to_path_buf())
}

/// The worktree at `path` on `branch`: reused when `git worktree list`
/// has it, else added (on `branch` when it exists, else a new `branch`
/// off `from`). Hides `.worktrees/` first.
pub fn ensure(
    runner: &dyn CommandRunner,
    repo: &Path,
    path: &Path,
    branch: &str,
    from: &str,
) -> Result<Worktree, String> {
    exclude(runner, repo)?;
    // Forgets worktrees whose folders were deleted by hand, so one is
    // made again in its place rather than "reused".
    Git { runner, repo }
        .ok(&["worktree", "prune"])
        .map_err(git_err)?;
    let want = canonical(path);
    if let Some(found) = list(runner, repo)?
        .into_iter()
        .find(|w| canonical(&w.path) == want)
    {
        return Ok(Worktree {
            path: path.to_path_buf(),
            ..found
        });
    }
    let git = Git { runner, repo };
    let at = path.display().to_string();
    let args: Vec<&str> = if git.has(&format!("refs/heads/{branch}")) {
        vec!["worktree", "add", "--quiet", &at, branch]
    } else {
        vec!["worktree", "add", "--quiet", "-b", branch, &at, from]
    };
    git.ok(&args).map_err(git_err)?;
    Ok(Worktree {
        path: path.to_path_buf(),
        branch: branch.to_string(),
        created: true,
    })
}

/// Where the ticket `id` of the plan at `plan` has its worktree.
fn folder_of(repo: &Path, plan: &str, id: &str) -> PathBuf {
    let slug = Path::new(plan)
        .parent()
        .and_then(Path::file_name)
        .unwrap_or_default();
    repo.join(FOLDER)
        .join(format!("{}-{id}", slug.to_string_lossy()))
}

impl Space {
    /// Where the ticket at `path` has its worktree in `repo`, made or not;
    /// `None` for another Page.
    pub(crate) fn worktree_folder(&self, path: &str, repo: &Path) -> Option<PathBuf> {
        let stack = self.stack(path).ok()?;
        let me = stack.iter().find(|t| t.path == path)?;
        Some(folder_of(repo, &self.plan_of(path)?, &me.id))
    }

    /// Writes `branch: <branch>` on the ticket at `path` when it has no
    /// `branch:` (a worktree made by the convention), so its build works
    /// on the branch its worktree is on; `None` when it had one.
    pub fn record_branch(
        &self,
        path: &str,
        branch: &str,
        by: crate::pages::Author,
    ) -> Result<Option<crate::pages::Written>, crate::pages::PageError> {
        let page = self.read(path)?;
        if page.document().value("branch").is_some() {
            return Ok(None);
        }
        let mut doc = crate::format::Document::parse(page.text());
        doc.set("branch", branch);
        self.save(page.path(), page.text(), doc.as_str(), by)
            .map(Some)
    }

    /// The ticket at `path`'s worktree in its project's repo (`~/` as
    /// `home`): made, or reused (see the module doc).
    pub fn ticket_worktree(
        &self,
        path: &str,
        home: &Path,
        runner: &dyn CommandRunner,
    ) -> Result<Worktree, String> {
        let not_ticket = || format!("`{path}` isn't a ticket: only a ticket builds in a worktree");
        let stack = self.stack(path).map_err(|_| not_ticket())?;
        let me = stack
            .iter()
            .find(|t| t.path == path)
            .ok_or_else(not_ticket)?;
        if let Some(blocker) = me.blocked_by.iter().find(|id| {
            stack
                .iter()
                .any(|t| &t.id == *id && t.column != Column::Done)
        }) {
            return Err(format!(
                "{} waits for {blocker}: only a ready ticket builds in a worktree",
                me.id
            ));
        }
        let plan = self.plan_of(path).ok_or_else(not_ticket)?;
        // Its project's repo, else its plan's (as a run finds it).
        let (row, repo) = self
            .project_repo(path, home)
            .or_else(|| self.project_repo(&plan, home))
            .ok_or_else(|| {
                format!(
                    "`{path}`'s project has no repo in _config.md: pick its project and repo first"
                )
            })?;
        let plan_slug = Path::new(&plan)
            .parent()
            .and_then(Path::file_name)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let branch_of = |t: &crate::pipeline::StackTicket| {
            t.branch.clone().unwrap_or_else(|| {
                let stem = Path::new(&t.path)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let id = ticket_id(&stem).unwrap_or_else(|| t.id.clone());
                branch_for(&plan_slug, &id, &stem)
            })
        };
        let base = match row.base {
            Some(b) => b,
            None => {
                let git = Git {
                    runner,
                    repo: &repo,
                };
                let current = git
                    .ok(&["rev-parse", "--abbrev-ref", "HEAD"])
                    .map_err(git_err)?;
                default_base(&git, current.trim())
            }
        };
        // Stacked: on top of its blocker's branch while that branch is
        // still there locally (Done, its pull request open), else the base.
        let from = match row.flow {
            Flow::Trunk => base,
            Flow::Stacked => me
                .blocked_by
                .iter()
                .filter_map(|id| stack.iter().find(|t| &t.id == id))
                .map(branch_of)
                .find(|b| {
                    Git {
                        runner,
                        repo: &repo,
                    }
                    .has(&format!("refs/heads/{b}"))
                })
                .unwrap_or(base),
        };
        let dir = folder_of(&repo, &plan, &me.id);
        ensure(runner, &repo, &dir, &branch_of(me), &from)
    }

    /// Removes every slate worktree (in each `_config.md` project's repo,
    /// `~/` as `home`) whose branch is merged into the base and whose
    /// ticket is Done, and its branch; one with uncommitted changes is kept
    /// and reported. A ticket still open, or one slate can't find, keeps
    /// its worktree (a new one's branch sits on the base, "merged", before
    /// its first commit). A failure is reported and the sweep goes on.
    pub fn sweep_worktrees(
        &self,
        home: &Path,
        runner: &dyn CommandRunner,
    ) -> Result<WorktreeSweep, String> {
        let map = self.project_map();
        let mut swept = WorktreeSweep::default();
        let mut plans: Option<Vec<String>> = None;
        let here = self.repos_here().keys().cloned();
        let projects: BTreeSet<String> = slugs(&map).into_iter().chain(here).collect();
        for slug in projects {
            let Some(row) = self.project_row(&map, &slug) else {
                continue;
            };
            let repo = crate::spaces::expand(&row.repo, home);
            if !repo.join(FOLDER).is_dir() {
                continue;
            }
            if let Err(e) = self.sweep_repo(&repo, row.base, runner, &mut plans, &mut swept) {
                swept.errors.push(format!("{}: {e}", repo.display()));
            }
        }
        Ok(swept)
    }

    /// One repo's sweep (see `sweep_worktrees`); an error here is the
    /// repo's, one removing a worktree only that worktree's.
    fn sweep_repo(
        &self,
        repo: &Path,
        base: Option<String>,
        runner: &dyn CommandRunner,
        plans: &mut Option<Vec<String>>,
        swept: &mut WorktreeSweep,
    ) -> Result<(), String> {
        let git = Git { runner, repo };
        let base = match base {
            Some(b) => b,
            None => {
                let current = git
                    .ok(&["rev-parse", "--abbrev-ref", "HEAD"])
                    .map_err(git_err)?;
                default_base(&git, current.trim())
            }
        };
        let merged = git
            .ok(&["branch", "--merged", &base, "--format=%(refname:short)"])
            .map_err(git_err)?;
        let merged: Vec<&str> = merged.lines().map(str::trim).collect();
        for wt in list(runner, repo)? {
            if wt.branch == base || !merged.contains(&wt.branch.as_str()) {
                continue;
            }
            // The Space's plans, read once and only when a worktree is merged.
            let plans = match plans {
                Some(p) => p,
                None => plans.insert(
                    self.pages()
                        .map_err(|e| e.to_string())?
                        .into_iter()
                        .filter(|p| p == "plan.md" || p.ends_with("/plan.md"))
                        .collect(),
                ),
            };
            if !self.worktree_ticket_done(plans, &wt.path) {
                continue;
            }
            let name = wt
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if !remove(runner, repo, &wt.path, swept) {
                continue;
            }
            // Merged into the base (checked above): -D, as the main
            // checkout may be on another branch than the base.
            if let Err(e) = git.ok(&["branch", "-D", &wt.branch]) {
                swept
                    .errors
                    .push(format!("{name}'s branch {} not deleted: {e}", wt.branch));
            }
        }
        Ok(())
    }

    /// Whether the ticket a worktree is for is Done: its folder is
    /// `<plan slug>-<ticket id>`, a ticket of one of `plans`. Not found,
    /// or a plan that can't be read: not Done (the worktree stays).
    fn worktree_ticket_done(&self, plans: &[String], dir: &Path) -> bool {
        let name = dir
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        plans.iter().any(|plan| {
            let plan_slug = Path::new(plan)
                .parent()
                .and_then(Path::file_name)
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let Some(id) = name.strip_prefix(&format!("{plan_slug}-")) else {
                return false;
            };
            self.stack(plan)
                .map(|stack| stack.iter().any(|t| t.id == id && t.column == Column::Done))
                .unwrap_or(false)
        })
    }
}

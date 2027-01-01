//! Unfiled Pages and filing a plan to a project ("Filing a plan" in
//! `docs/space-format/plans.md`): the Inbox's plans and notes (BOARD's Unfiled
//! section), the Space's projects (the folders in `projects/`), and moving
//! a plan into `projects/<p>/plans/<name>/` with `project: <p>` set. The
//! Pages move with their text, so `uid:`s, `slate://` links and the plan's
//! own relative links still work; pins follow.

use jiff::civil::Date;
use serde::Serialize;

use crate::board::heading;
use crate::page_cards::Column;
use crate::pages::{Author, Written};
use crate::plans::slug;
use crate::spaces::{Space, SpacesConfig, SpacesError};

/// A Page in the Inbox that isn't filed to a project yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unfiled {
    pub path: String,
    /// Its first `# ` heading, else its file (or a plan's folder) name.
    pub title: String,
    /// `plan` (a `plan.md`, or `type: plan`), else `note`.
    pub kind: String,
    /// Its stage, else its `status:` (`status::label`).
    pub state: Option<String>,
    /// Its Board column, for a plan or a Page with a `status:` (or an old
    /// `state:`); the sidebar colours its dot by it.
    pub column: Option<Column>,
}

/// A folder in the Space's `projects/` (or `Projects/`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    pub name: String,
    /// Space-relative.
    pub folder: String,
    /// How many plans (folders holding a `plan.md`) are in it.
    pub plans: usize,
}

/// One Page a filing moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FiledPage {
    pub from: String,
    pub to: String,
}

/// What [`SpacesConfig::file_plan`] did.
#[derive(Debug, Clone)]
pub struct Filed {
    /// The plan's `plan.md` where it is now.
    pub plan: String,
    pub moved: Vec<FiledPage>,
    /// Every write (each Page at its new path, then `plan.md` with its `project:`).
    pub written: Vec<Written>,
}

/// The folder named `lower`, or `upper` when only that exists. Compared by
/// exact name, since macOS folders ignore case.
fn folder_of(space: &Space, lower: &'static str, upper: &'static str) -> &'static str {
    let names: Vec<String> = std::fs::read_dir(space.path())
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    let has = |name: &str| names.iter().any(|n| n == name);
    if has(upper) && !has(lower) {
        upper
    } else {
        lower
    }
}

fn is_inbox(path: &str) -> bool {
    path.starts_with("inbox/") || path.starts_with("Inbox/")
}

fn is_projects(path: &str) -> Option<&str> {
    path.strip_prefix("projects/")
        .or_else(|| path.strip_prefix("Projects/"))
}

/// A file or folder name without `.md`.
fn stem(path: &str) -> &str {
    path.rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".md")
}

/// `YYYY-MM-DD-` at the start of `name`.
fn dated(name: &str) -> bool {
    name.len() > 11 && name[..10].parse::<Date>().is_ok() && name.as_bytes()[10] == b'-'
}

impl Space {
    /// The Inbox's plans and notes, by path: every Page under `inbox/` (or
    /// `Inbox/`) but the Inbox's `cards.md`; a plan folder (one holding a
    /// `plan.md`) is its `plan.md` alone.
    pub fn unfiled(&self) -> Result<Vec<Unfiled>, SpacesError> {
        let pages = self.pages().map_err(rejected)?;
        let plan_folders: Vec<&str> = pages
            .iter()
            .filter(|p| is_inbox(p))
            .filter_map(|p| p.strip_suffix("/plan.md"))
            .collect();
        let mut out = Vec::new();
        for path in pages.iter().filter(|p| is_inbox(p)) {
            if path.ends_with("box/cards.md") && path.matches('/').count() == 1 {
                continue;
            }
            let folder = path.rsplit_once('/').map_or("", |(f, _)| f);
            let is_plan_md = path.ends_with("/plan.md");
            if !is_plan_md
                && plan_folders
                    .iter()
                    .any(|f| folder == *f || folder.starts_with(&format!("{f}/")))
            {
                continue;
            }
            let Ok(page) = self.read(path) else { continue };
            let doc = page.document();
            let plan = is_plan_md || doc.value("type") == Some("plan");
            let name = if is_plan_md { stem(folder) } else { stem(path) };
            out.push(Unfiled {
                path: path.clone(),
                title: heading(doc).unwrap_or_else(|| name.to_string()),
                kind: if plan { "plan" } else { "note" }.to_string(),
                state: crate::status::label(path, doc),
                column: {
                    let read = crate::status::read(path, doc);
                    (plan || read.named).then_some(read.column)
                },
            });
        }
        Ok(out)
    }

    /// The folders directly in `projects/` (or `Projects/`), empty ones
    /// too, by name, with how many plans each holds.
    pub fn projects(&self) -> Result<Vec<Project>, SpacesError> {
        let folders = self.folders().map_err(rejected)?;
        let plans = self.plans().map_err(|e| SpacesError::Rejected {
            problem: e.to_string(),
        })?;
        let mut out: Vec<Project> = folders
            .iter()
            .filter_map(|f| {
                let name = is_projects(f)?;
                (!name.is_empty() && !name.contains('/')).then(|| Project {
                    name: name.to_string(),
                    folder: f.clone(),
                    plans: plans
                        .iter()
                        .filter(|p| p.folder.starts_with(&format!("{f}/")))
                        .count(),
                })
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }
}

fn rejected(e: impl std::fmt::Display) -> SpacesError {
    SpacesError::Rejected {
        problem: e.to_string(),
    }
}

fn check_project(project: &str) -> Result<(), SpacesError> {
    let bad = project.is_empty()
        || project.trim() != project
        || project.starts_with('.')
        || project.contains(['/', '\\', '\n', '\r']);
    if bad {
        return Err(rejected(format!(
            "`{project}` isn't a project name: one folder name, not starting with a dot"
        )));
    }
    Ok(())
}

impl SpacesConfig {
    /// Files the plan at `plan` (a plan's `plan.md`, or a one-Page plan) to
    /// `project`: its folder (whole, `assets/` and all, in one rename), or
    /// the one Page as `plan.md` with the images it links in its folder's
    /// `assets/`, moves to `projects/<project>/plans/<name>/` (`Projects/`
    /// when only that exists; the project's folder is made if new), and
    /// `plan.md` gets `project: <project>`. `<name>` is the plan folder's
    /// (or Page's) name as a slug, led by its `created:` date (else
    /// `today`) unless it starts with one. Refused, moving nothing, when
    /// the project name isn't one folder name or the target is there; a
    /// failure part-way moves back what moved.
    pub fn file_plan(
        &self,
        space: &Space,
        plan: &str,
        project: &str,
        by: Author,
        today: Date,
    ) -> Result<Filed, SpacesError> {
        check_project(project)?;
        let page = space.read(plan).map_err(rejected)?;
        let path = page.path().to_string();
        let (folder, name) = match path.strip_suffix("/plan.md") {
            Some(folder) => (Some(folder.to_string()), stem(folder).to_string()),
            None => (None, stem(&path).to_string()),
        };
        let mut name = slug(&name);
        if !dated(&name) {
            let date = page
                .document()
                .value("created")
                .and_then(|d| d.get(..10)?.parse::<Date>().ok())
                .unwrap_or(today);
            name = format!("{date}-{name}");
        }
        let projects = folder_of(space, "projects", "Projects");
        let target = format!("{projects}/{project}/plans/{name}");
        if space.path().join(&target).exists() {
            return Err(rejected(format!(
                "`{target}` is already there: rename the plan or pick another project"
            )));
        }
        let moves: Vec<FiledPage> = match &folder {
            Some(folder) => space
                .pages()
                .map_err(rejected)?
                .into_iter()
                .filter_map(|p| {
                    let rel = p.strip_prefix(&format!("{folder}/"))?.to_string();
                    Some(FiledPage {
                        to: format!("{target}/{rel}"),
                        from: p,
                    })
                })
                .collect(),
            None => vec![FiledPage {
                from: path.clone(),
                to: format!("{target}/plan.md"),
            }],
        };
        // The files that move: a plan folder whole (its `assets/` and any
        // other file in it), or a one-Page plan and the images it links
        // in its folder's `assets/` (so its `assets/…` links still work).
        let files: Vec<(String, String)> = match &folder {
            Some(folder) => vec![(folder.clone(), target.clone())],
            None => {
                let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
                let assets = if dir.is_empty() {
                    "assets/".to_string()
                } else {
                    format!("{dir}/assets/")
                };
                let mut files = vec![(path.clone(), format!("{target}/plan.md"))];
                for image in space.page_images(&path).map_err(rejected)? {
                    if let Some(rel) = image.path.strip_prefix(&assets) {
                        files.push((image.path.clone(), format!("{target}/assets/{rel}")));
                    }
                }
                files
            }
        };

        let root = space.path();
        let made = root.join(&target);
        let parent = made.parent().expect("the target is in a project");
        std::fs::create_dir_all(parent).map_err(rejected)?;
        // Taken first, so a plan filed there meanwhile is never written over.
        std::fs::create_dir(&made).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => rejected(format!(
                "`{target}` is already there: rename the plan or pick another project"
            )),
            _ => rejected(e),
        })?;
        // For the watcher, before its events: the writes below wait for the disk.
        for m in &moves {
            if let Ok(page) = space.read(&m.from) {
                crate::watcher::writing(space, &m.to, page.text());
                crate::watcher::removing(space, &m.from);
            }
        }
        let mut done: Vec<&(String, String)> = Vec::new();
        let undo = |done: &[&(String, String)]| {
            for (from, to) in done.iter().rev() {
                let _ = std::fs::rename(root.join(to), root.join(from));
            }
            remove_empty(&made);
        };
        for file in &files {
            let (from, to) = file;
            let moved = (|| {
                let to = root.join(to);
                std::fs::create_dir_all(to.parent().expect("a file is in a folder"))?;
                if to.exists() && !(folder.is_some() && to == made) {
                    return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists));
                }
                std::fs::rename(root.join(from), to)
            })();
            if let Err(e) = moved {
                undo(&done);
                return Err(rejected(format!("can't move `{from}`: {e}")));
            }
            done.push(file);
        }
        let plan_md = format!("{target}/plan.md");
        let with_project = space.read(&plan_md).map_err(rejected).and_then(|page| {
            let mut doc = page.document().clone();
            doc.set("project", project);
            space
                .save(&plan_md, page.text(), doc.as_str(), by.clone())
                .map_err(rejected)
        });
        let plan_written = match with_project {
            Ok(w) => w,
            Err(e) => {
                undo(&done);
                return Err(e);
            }
        };

        // The move is done: pins follow, and each Page at its new path is
        // the app's own write (for the watcher).
        let mut written = Vec::new();
        for m in &moves {
            let _ = self.repin(space, &m.from, Some(&m.to));
            if m.to != plan_md
                && let Ok(page) = space.read(&m.to)
                && let Ok(to) = crate::pages::PagePath::parse(&m.to)
            {
                written.push(Written::moved(
                    space.name(),
                    to,
                    by.clone(),
                    page.text().to_string(),
                ));
            }
        }
        written.push(plan_written);
        if folder.is_none() {
            // A one-Page plan's `assets/`, if it took the last image there.
            let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
            let _ = std::fs::remove_dir(root.join(dir).join("assets"));
        }
        Ok(Filed {
            plan: plan_md,
            moved: moves,
            written,
        })
    }
}

/// Removes `dir` and the folders in it if nothing but empty folders is left.
fn remove_empty(dir: &std::path::Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                remove_empty(&entry.path());
            }
        }
    }
    let _ = std::fs::remove_dir(dir);
}

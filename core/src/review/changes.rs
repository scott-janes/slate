//! What changed outside slate: each Page's outside commits in REVIEW's
//! window, its change nobody has committed yet, and which of those commits
//! a reviewer had when they reviewed the Page ([`Seen`]).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use super::Uncommitted;
use crate::history::{Arrival, By};
use crate::spaces::Space;

/// A commit outside slate that changed a Page.
#[derive(Debug, Clone)]
pub(super) struct Commit {
    /// The folder of the repository it is in (`projects/<name>/`), empty for
    /// the Space's own.
    repo: String,
    hash: String,
    /// The Page's text in it, as git's id of it.
    pub blob: String,
    pub time: i64,
    by: By,
    who: String,
}

/// The outside change to one Page.
#[derive(Debug, Clone)]
pub(super) struct Change {
    pub by: By,
    pub who: String,
    /// The latest of it.
    pub time: i64,
    /// The commit before the earliest outside change in the window; None
    /// when only uncommitted changes: then HEAD.
    pub before: Option<String>,
    /// Newest first.
    pub commits: Vec<Commit>,
    /// When it last changed since the last commit.
    pub uncommitted: Option<i64>,
}

impl Change {
    /// No outside change: the user's own, if any.
    pub fn none() -> Self {
        Self {
            by: By::You,
            who: "you".to_string(),
            time: 0,
            before: None,
            commits: Vec::new(),
            uncommitted: None,
        }
    }

    /// The same without its uncommitted part, which was committed since (a
    /// sync brings Pages with their commits); none if that was all of it.
    pub fn committed_only(mut self) -> Option<Self> {
        let newest = self.commits.first()?;
        self.by = newest.by;
        self.who = newest.who.clone();
        self.time = newest.time;
        self.uncommitted = None;
        Some(self)
    }

    /// The revision its diff starts from when it was never reviewed.
    pub fn start(&self) -> String {
        self.before.clone().unwrap_or_else(|| "HEAD".to_string())
    }
}

fn who(by: By, author: &str) -> String {
    match by {
        By::Claude => "Claude".to_string(),
        By::You => "you".to_string(),
        By::Outside if author.is_empty() => "outside slate".to_string(),
        By::Outside => author.to_string(),
    }
}

/// Outside changes since `since`: committed ones from git, but for those
/// the Space had at `arrival`, then `uncommitted`.
pub(super) fn outside(
    space: &Space,
    since: i64,
    arrival: Option<&Arrival>,
    uncommitted: &[Uncommitted],
) -> BTreeMap<String, Change> {
    let mut changes: BTreeMap<String, Change> = BTreeMap::new();
    // The private projects first: theirs are the newer.
    for repo in space.private_repos() {
        committed(&repo.space, &repo.prefix, since, None, &mut changes);
    }
    committed(space, "", since, arrival, &mut changes);
    for u in uncommitted {
        let change = changes.entry(u.path.clone()).or_insert_with(|| Change {
            time: u.time,
            ..Change::none()
        });
        change.uncommitted = Some(u.time);
        if u.time >= change.time {
            change.by = u.by;
            change.who = who(u.by, "");
            change.time = u.time;
        }
    }
    changes
}

/// Outside changes since `since` that `space`'s repository has commits of,
/// into `changes`, their paths after `prefix`. Those it had at `arrival`
/// are left out.
fn committed(
    space: &Space,
    prefix: &str,
    since: i64,
    arrival: Option<&Arrival>,
    changes: &mut BTreeMap<String, Change>,
) {
    let since = format!("--since=@{since}");
    let not_these = arrival.map(|a| format!("^{}", a.commit));
    let out = crate::platform::command("git")
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.quotepath=false",
            "log",
            &since,
            "--relative",
            "--raw",
            "--no-abbrev",
            "--format=%x1e%H%x1f%an%x1f%ct%x1f%s",
            "--ignore-missing",
            "HEAD",
        ])
        .args(not_these)
        .args(["--", "."])
        .current_dir(space.path())
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output();
    let Some(out) = out.ok().filter(|o| o.status.success()) else {
        return;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    for record in text.split('\x1e').filter(|r| !r.trim().is_empty()) {
        let mut lines = record.lines();
        let head: Vec<&str> = lines.next().unwrap_or_default().split('\x1f').collect();
        let [hash, author, time, subject] = head[..] else {
            continue;
        };
        let by = By::of_subject(subject);
        if by == By::You {
            continue;
        }
        let time: i64 = time.parse().unwrap_or(0);
        for line in lines {
            // `:<mode> <mode> <blob> <blob> M<tab><path>`, a rename's with
            // both paths.
            let mut columns = line.split('\t');
            let what = columns.next().unwrap_or_default();
            let Some(path) = columns.next_back() else {
                continue;
            };
            if !path.to_lowercase().ends_with(".md") {
                continue;
            }
            let change = changes
                .entry(format!("{prefix}{path}"))
                .or_insert_with(|| Change {
                    by,
                    who: who(by, author),
                    time,
                    ..Change::none()
                });
            // Older commits come later: the earliest wins.
            change.before = Some(format!("{hash}^"));
            change.commits.push(Commit {
                repo: prefix.to_string(),
                hash: hash.to_string(),
                blob: what.split(' ').nth(3).unwrap_or_default().to_string(),
                time,
                by,
                who: who(by, author),
            });
        }
    }
}

/// A repository's commits in the window, each with its parents.
type Graph = HashMap<String, Vec<String>>;

/// Those reachable from a HEAD, by repository and HEAD.
type Reached = HashMap<(String, String), Rc<HashSet<String>>>;

/// Which outside commits a reviewer had: those reachable from the commit
/// that was their HEAD. Each repository's window is read once, however
/// many reviews are asked about.
pub(super) struct Seen<'a> {
    space: &'a Space,
    since: i64,
    /// The HEADs asked about that this computer has, and when each is from.
    known: HashMap<String, i64>,
    graphs: RefCell<HashMap<String, Rc<Graph>>>,
    reached: RefCell<Reached>,
}

impl<'a> Seen<'a> {
    pub fn new(space: &'a Space, since: i64, known: HashMap<String, i64>) -> Self {
        Self {
            space,
            since,
            known,
            graphs: RefCell::default(),
            reached: RefCell::default(),
        }
    }

    /// Whether this computer has the commit `head`.
    pub fn knows(&self, head: &str) -> bool {
        self.known.contains_key(head)
    }

    /// Whether a reviewer whose HEAD was `head` had `commit`; None when
    /// that can't be told: `head` is gone, or no part of the history now
    /// (rebased since, or another repository's).
    pub fn had(&self, head: &str, commit: &Commit) -> Option<bool> {
        let at = *self.known.get(head)?;
        let graph = self.graph(&commit.repo);
        if !graph.contains_key(head) {
            // Before the window, and all in it came after.
            return (at < self.since).then_some(false);
        }
        let key = (commit.repo.clone(), head.to_string());
        let mut reached = self.reached.borrow_mut();
        let reached = reached
            .entry(key)
            .or_insert_with(|| Rc::new(reachable(&graph, head)));
        Some(reached.contains(&commit.hash))
    }

    fn graph(&self, repo: &str) -> Rc<Graph> {
        if let Some(graph) = self.graphs.borrow().get(repo) {
            return graph.clone();
        }
        let dir: PathBuf = self.space.path().join(repo);
        let graph = Rc::new(window(&dir, self.since));
        self.graphs
            .borrow_mut()
            .insert(repo.to_string(), graph.clone());
        graph
    }
}

/// The commits since `since` of the repository at `dir`.
fn window(dir: &std::path::Path, since: i64) -> Graph {
    let out = crate::platform::command("git")
        .args(["rev-list", "--parents", &format!("--since=@{since}")])
        .args(["HEAD", "--"])
        .current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output();
    let Some(out) = out.ok().filter(|o| o.status.success()) else {
        return Graph::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut ids = line.split(' ').map(str::to_string);
            Some((ids.next()?, ids.collect()))
        })
        .collect()
}

fn reachable(graph: &Graph, from: &str) -> HashSet<String> {
    let mut reached = HashSet::new();
    let mut next = vec![from.to_string()];
    while let Some(id) = next.pop() {
        let Some(parents) = graph.get(&id) else {
            continue;
        };
        if reached.insert(id) {
            next.extend(parents.iter().cloned());
        }
    }
    reached
}

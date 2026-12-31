//! REVIEW: the Pages changed outside slate (by Claude through `slate mcp`,
//! another editor, git) since you last reviewed them, each diffed against
//! the text you last reviewed, hunk by hunk: accept one (it becomes what you
//! reviewed) or revert one (the Page is written back, as your change, so
//! its commit is yours).
//!
//! What you last reviewed of each Page is kept in the Space's data folder
//! (`review.json`, see `crate::dirs`), never in the Space. A Page never reviewed is diffed
//! against its text before the earliest outside commit in the window (or
//! the last commit, when its outside change isn't committed yet).
//!
//! What a Space held when it was brought to this computer (a clone) counts
//! as reviewed: only what changed here or was synced since is looked at.

use crate::format::Document;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::diff::{self, Hunk};
use crate::history::{Arrival, By, HistoryError};
use crate::pages::{Author, PagePath, Written};
use crate::spaces::{Space, SpacesConfig, SpacesError};

/// How far back REVIEW looks for outside changes: a week.
pub const WINDOW_SECONDS: i64 = 7 * 24 * 60 * 60;

/// A Page's review state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewState {
    /// Changed since you last reviewed it.
    Pending,
    /// Reviewed, and you kept the change (some of it, at least).
    Accepted,
    /// Reviewed, and you reverted all of the change.
    Reverted,
}

/// One Page in REVIEW's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewEntry {
    pub path: String,
    pub by: By,
    /// `Claude`, an author's name, or `outside slate`.
    pub who: String,
    /// The latest outside change, in seconds since the Unix epoch.
    pub time: i64,
    pub added: usize,
    pub removed: usize,
    pub state: ReviewState,
    /// The `plan.md` of the plan folder the Page sits in (REVIEW groups by
    /// it), or none.
    pub plan: Option<String>,
    /// That plan's title: its first `# ` heading, else its folder's name.
    pub plan_title: Option<String>,
}

/// A Page's change to review: the text you last reviewed, the text now, and
/// the hunks between them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewDiff {
    pub entry: ReviewEntry,
    /// What the left side is: `HEAD a5bed79`, `a5bed79`, or `last reviewed`.
    pub base_label: String,
    pub base: String,
    pub current: String,
    pub hunks: Vec<Hunk>,
}

/// An outside change not committed yet (the app's watcher saw it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncommitted {
    pub path: String,
    pub by: By,
    pub time: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    pages: BTreeMap<String, Record>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Record {
    /// The text you last reviewed.
    base: String,
    /// When you finished reviewing the change (0: not yet).
    reviewed_at: i64,
    /// The outside change this review is of (its time).
    round: i64,
    accepted: bool,
    reverted: bool,
    added: usize,
    removed: usize,
}

/// An outside change to one Page.
#[derive(Debug, Clone)]
struct Change {
    by: By,
    who: String,
    time: i64,
    /// The commit before the earliest outside change in the window; None
    /// when only uncommitted changes: then HEAD.
    before: Option<String>,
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
            "log",
            &since,
            "--relative",
            "--name-only",
            "--format=%x1e%H%x1f%an%x1f%ct%x1f%s",
            "--ignore-missing",
            "HEAD",
        ])
        .args(not_these)
        .args(["--", "."])
        .current_dir(space.path())
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output();
    if let Some(out) = out.ok().filter(|o| o.status.success()) {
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
            for path in lines.filter(|l| l.to_lowercase().ends_with(".md")) {
                let change = changes
                    .entry(format!("{prefix}{path}"))
                    .or_insert_with(|| Change {
                        by,
                        who: who(by, author),
                        time,
                        before: None,
                    });
                // Older commits come later: the earliest wins.
                change.before = Some(format!("{hash}^"));
            }
        }
    }
}

/// One Space's REVIEW, its store `review.json` in the Space's data folder.
pub struct Review<'a> {
    space: &'a Space,
    file: PathBuf,
    /// Bases read ahead in one batch (`list_where`), by `(path, rev)`.
    read_ahead: std::cell::RefCell<std::collections::HashMap<(String, String), String>>,
    /// The Space's coming to this computer, once asked for.
    arrival: std::cell::OnceCell<Option<Arrival>>,
}

impl<'a> Review<'a> {
    /// `space`'s REVIEW, its store in `config`'s data folder for it.
    pub fn of(config: &SpacesConfig, space: &'a Space) -> Result<Self, SpacesError> {
        Ok(Self {
            space,
            file: config.data_dir(space)?.join("review.json"),
            read_ahead: Default::default(),
            arrival: Default::default(),
        })
    }

    /// Where what you last reviewed is kept.
    pub fn file(&self) -> &Path {
        &self.file
    }

    fn arrival(&self) -> Option<&Arrival> {
        self.arrival.get_or_init(|| self.space.arrival()).as_ref()
    }

    /// What you reviewed, but for reviews from before the Space came here:
    /// those were of an earlier copy with its name. A private project never
    /// came from anywhere: its reviews all count.
    fn load(&self) -> Store {
        let mut store: Store = std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        if let Some(arrival) = self.arrival().filter(|_| !store.pages.is_empty()) {
            store.pages.retain(|path, r| {
                r.reviewed_at.max(r.round) >= arrival.time
                    || self.space.private_repo(path).is_some()
            });
        }
        store
    }

    /// Writes the store whole: a temp file beside it, then a rename.
    fn save(&self, store: &Store) -> Result<(), HistoryError> {
        let text = serde_json::to_string_pretty(store).expect("the store serialises");
        let problem = |e: std::io::Error| HistoryError::Store {
            file: self.file.clone(),
            problem: e.to_string(),
        };
        let dir = self
            .file
            .parent()
            .expect("review.json is in the data folder");
        std::fs::create_dir_all(dir).map_err(problem)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir).map_err(problem)?;
        std::io::Write::write_all(&mut temp, text.as_bytes()).map_err(problem)?;
        crate::platform::persist(temp, &self.file).map_err(problem)
    }

    /// The Page's text on disk; a missing Page reads empty. A path that
    /// isn't a Page of the Space is refused.
    fn current(&self, path: &str) -> Result<String, HistoryError> {
        let path = PagePath::parse(path)?;
        let file = self.space.inside(path.as_str())?;
        Ok(std::fs::read_to_string(file).unwrap_or_default())
    }

    /// Outside changes since `since`: committed ones from git, newest
    /// first, then `uncommitted`.
    fn changes(&self, since: i64, uncommitted: &[Uncommitted]) -> BTreeMap<String, Change> {
        let mut changes: BTreeMap<String, Change> = BTreeMap::new();
        // The private projects first: theirs are the newer.
        for repo in self.space.private_repos() {
            committed(&repo.space, &repo.prefix, since, None, &mut changes);
        }
        committed(self.space, "", since, self.arrival(), &mut changes);
        for u in uncommitted {
            let change = changes.entry(u.path.clone()).or_insert_with(|| Change {
                by: u.by,
                who: who(u.by, ""),
                time: u.time,
                before: None,
            });
            if u.time >= change.time {
                change.by = u.by;
                change.who = who(u.by, "");
                change.time = u.time;
            }
        }
        changes
    }

    /// The title of the plan whose `plan.md` is `plan`: its first `# `
    /// heading, else its folder's name (as the Board names it).
    fn plan_title(&self, plan: &str) -> String {
        let text = std::fs::read_to_string(self.space.path().join(plan)).unwrap_or_default();
        let body = &text[Document::parse(text.as_str()).body_start()..];
        body.lines()
            .find_map(|l| l.strip_prefix("# ").map(|h| h.trim().to_string()))
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| {
                let folder = plan.strip_suffix("/plan.md").unwrap_or("");
                folder
                    .rsplit('/')
                    .next()
                    .filter(|f| !f.is_empty())
                    .unwrap_or("plan")
                    .to_string()
            })
    }

    /// Whether the plan whose `plan.md` is `plan` is done, with a `done:`
    /// date more than `FINISHED_DAYS` before `today`.
    fn finished(&self, plan: &str, today: Option<jiff::civil::Date>) -> bool {
        let Some(today) = today else { return false };
        let text = std::fs::read_to_string(self.space.path().join(plan)).unwrap_or_default();
        let doc = Document::parse(text.as_str());
        if crate::status::read(plan, &doc).column != crate::page_cards::Column::Done {
            return false;
        }
        doc.value("done")
            .and_then(|d| d.parse::<jiff::civil::Date>().ok())
            .is_some_and(|done| done < today.saturating_sub(jiff::Span::new().days(FINISHED_DAYS)))
    }

    /// The base a Page is diffed against, and its label. It takes the
    /// Page's current status bookkeeping (`BOOKKEEPING`), so a change to
    /// those alone is nothing to review.
    fn base_of(
        &self,
        path: &str,
        change: &Change,
        record: Option<&Record>,
        current: &str,
    ) -> (String, BaseLabel) {
        let (base, label) = self.raw_base(path, change, record);
        (with_bookkeeping_of(&base, current), label)
    }

    /// The base before it takes the current bookkeeping: what you last
    /// reviewed, else the Page before its first outside change.
    fn raw_base(
        &self,
        path: &str,
        change: &Change,
        record: Option<&Record>,
    ) -> (String, BaseLabel) {
        if let Some(r) = record {
            return (r.base.clone(), BaseLabel::LastReviewed);
        }
        let rev = change.before.clone().unwrap_or_else(|| "HEAD".to_string());
        let ahead = self
            .read_ahead
            .borrow()
            .get(&(path.to_string(), rev.clone()))
            .cloned();
        let text = ahead.unwrap_or_else(|| {
            self.space
                .page_at(path, &rev)
                .ok()
                .flatten()
                .unwrap_or_default()
        });
        (text, BaseLabel::Rev(rev))
    }

    /// What the left side of a diff is, in words: `last reviewed`, or the
    /// commit (`HEAD a5bed79`, `a5bed79`, `nothing`). Only the diff shows it,
    /// so the list and the review gate never pay for the `git rev-parse`.
    fn label_text(&self, path: &str, label: &BaseLabel) -> String {
        let rev = match label {
            BaseLabel::LastReviewed => return "last reviewed".to_string(),
            BaseLabel::Rev(rev) => rev,
        };
        let short_in = |dir: &Path| {
            crate::platform::command("git")
                .args(["rev-parse", "--short", rev])
                .current_dir(dir)
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        };
        let private = self.space.private_repo(path);
        let short = private
            .and_then(|(repo, _)| short_in(repo.space.path()))
            .or_else(|| short_in(self.space.path()))
            .unwrap_or_default();
        match (rev.as_str(), short.is_empty()) {
            (_, true) => "nothing".to_string(),
            ("HEAD", false) => format!("HEAD {short}"),
            _ => short,
        }
    }

    fn entry(
        &self,
        path: &str,
        change: &Change,
        record: Option<&Record>,
    ) -> Option<(ReviewEntry, String, BaseLabel)> {
        let current = self.current(path).ok()?;
        let (base, label) = self.base_of(path, change, record, &current);
        let plan = self.space.plan_md_of(path);
        let (added, removed) = diff::counts(&base, &current);
        let changed = added + removed > 0;
        let pending = record.is_none_or(|r| change.time > r.reviewed_at) && changed;
        let (state, added, removed) = match record {
            _ if pending => (ReviewState::Pending, added, removed),
            Some(r) if r.reverted && !r.accepted => (ReviewState::Reverted, r.added, r.removed),
            Some(r) => (ReviewState::Accepted, r.added, r.removed),
            None => return None,
        };
        Some((
            ReviewEntry {
                path: path.to_string(),
                by: change.by,
                who: change.who.clone(),
                time: change.time,
                added,
                removed,
                state,
                plan: plan.clone(),
                plan_title: plan.as_deref().map(|p| self.plan_title(p)),
            },
            base,
            label,
        ))
    }

    /// The Pages changed outside slate in the week before `now`, newest
    /// first: pending ones, and those you reviewed since.
    /// Pages under a plan done more than `FINISHED_DAYS` ago are left out.
    pub fn list(&self, now: i64, uncommitted: &[Uncommitted]) -> Vec<ReviewEntry> {
        self.list_where(now, uncommitted, |_| true)
    }

    /// [`Review::list`] over only the changed Pages `keep` keeps: the
    /// others cost nothing (each Page diffed reads git).
    pub fn list_where(
        &self,
        now: i64,
        uncommitted: &[Uncommitted],
        keep: impl Fn(&str) -> bool,
    ) -> Vec<ReviewEntry> {
        let store = self.load();
        let changes = self.changes(now - WINDOW_SECONDS, uncommitted);
        let today = crate::clock::date_of(now, &jiff::tz::TimeZone::system());
        // The bases never reviewed come from git: read them in one batch.
        let wanted: Vec<(String, String)> = changes
            .iter()
            .filter(|(path, _)| keep(path) && !store.pages.contains_key(*path))
            .map(|(path, c)| {
                (
                    path.clone(),
                    c.before.clone().unwrap_or_else(|| "HEAD".to_string()),
                )
            })
            .collect();
        if let Ok(texts) = self.space.pages_at(&wanted) {
            let mut ahead = self.read_ahead.borrow_mut();
            for (key, text) in wanted.into_iter().zip(texts) {
                ahead.insert(key, text.unwrap_or_default());
            }
        }
        let mut entries: Vec<ReviewEntry> = changes
            .iter()
            .filter(|(path, _)| keep(path))
            .filter_map(|(path, change)| self.entry(path, change, store.pages.get(path)))
            .map(|(e, _, _)| e)
            .filter(|e| {
                !e.plan
                    .as_deref()
                    .is_some_and(|plan| self.finished(plan, today))
            })
            .collect();
        entries.sort_by(|a, b| b.time.cmp(&a.time).then(a.path.cmp(&b.path)));
        entries
    }

    /// The Page's change to review. A Page with no outside change in the
    /// window is diffed against its last commit.
    pub fn diff(
        &self,
        path: &str,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> Result<ReviewDiff, HistoryError> {
        let current = self.current(path)?;
        let store = self.load();
        let changes = self.changes(now - WINDOW_SECONDS, uncommitted);
        let change = changes.get(path).cloned().unwrap_or(Change {
            by: By::You,
            who: "you".to_string(),
            time: 0,
            before: None,
        });
        let record = store.pages.get(path);
        Ok(match self.entry(path, &change, record) {
            Some((entry, base, label)) => ReviewDiff {
                hunks: if entry.state == ReviewState::Pending {
                    diff::diff(&base, &current)
                } else {
                    Vec::new()
                },
                entry,
                base_label: self.label_text(path, &label),
                base,
                current,
            },
            None => {
                let (base, label) = self.base_of(path, &change, None, &current);
                let base_label = self.label_text(path, &label);
                ReviewDiff {
                    entry: ReviewEntry {
                        path: path.to_string(),
                        by: change.by,
                        who: change.who,
                        time: change.time,
                        added: 0,
                        removed: 0,
                        state: ReviewState::Accepted,
                        plan: self.space.plan_md_of(path),
                        plan_title: self.space.plan_md_of(path).map(|p| self.plan_title(&p)),
                    },
                    hunks: diff::diff(&base, &current),
                    base_label,
                    base,
                    current,
                }
            }
        })
    }

    /// The record to change for the Page's current round of review, with
    /// the change being reviewed.
    fn round(&self, store: &mut Store, path: &str, d: &ReviewDiff) {
        let record = store.pages.entry(path.to_string()).or_default();
        if record.round != d.entry.time || record.reviewed_at >= d.entry.time {
            *record = Record {
                base: d.base.clone(),
                reviewed_at: 0,
                round: d.entry.time,
                accepted: false,
                reverted: false,
                added: d.entry.added,
                removed: d.entry.removed,
            };
        }
    }

    fn finish(record: &mut Record, current: &str, now: i64) {
        if diff::diff(&record.base, current).is_empty() {
            record.reviewed_at = now.max(record.round);
        }
    }

    fn hunk(d: &ReviewDiff, index: usize) -> Result<Hunk, HistoryError> {
        d.hunks
            .get(index)
            .cloned()
            .ok_or(HistoryError::NoHunk(index + 1))
    }

    /// Accepts hunk `index` (0-based) of the Page's change: it becomes what
    /// you reviewed. Returns the change left to review.
    pub fn accept_hunk(
        &self,
        path: &str,
        index: usize,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> Result<ReviewDiff, HistoryError> {
        let d = self.diff(path, now, uncommitted)?;
        let hunk = Self::hunk(&d, index)?;
        let mut store = self.load();
        self.round(&mut store, path, &d);
        let record = store.pages.get_mut(path).expect("round made it");
        record.base = diff::apply(&record.base, &hunk);
        record.accepted = true;
        Self::finish(record, &d.current, now);
        self.save(&store)?;
        self.diff(path, now, uncommitted)
    }

    /// The Page's change as REVIEW showed it: `reviewed` is the Page's text
    /// the hunks were made from. A Page changed since is refused with
    /// `ChangedOnDisk`, so a revert never undoes a change nobody saw.
    fn as_reviewed(
        &self,
        path: &str,
        reviewed: &str,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> Result<ReviewDiff, HistoryError> {
        let d = self.diff(path, now, uncommitted)?;
        if d.current != reviewed {
            return Err(crate::pages::PageError::ChangedOnDisk {
                space: self.space.name().to_string(),
                page: path.to_string(),
                disk: d.current,
            }
            .into());
        }
        Ok(d)
    }

    /// Reverts hunk `index` (0-based) of the change REVIEW showed (the Page
    /// reading `reviewed`): the Page is written with that hunk as you last
    /// reviewed it, as your change, only if it still reads `reviewed`.
    /// Returns the write (for the watcher) and the change left to review.
    pub fn revert_hunk(
        &self,
        path: &str,
        reviewed: &str,
        index: usize,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> Result<(Written, ReviewDiff), HistoryError> {
        let d = self.as_reviewed(path, reviewed, now, uncommitted)?;
        let hunk = Self::hunk(&d, index)?;
        let text = diff::revert(&d.current, &hunk);
        let written = self
            .space
            .write_over(path, &d.current, &text, Author::User)?;
        let mut store = self.load();
        self.round(&mut store, path, &d);
        let record = store.pages.get_mut(path).expect("round made it");
        record.reverted = true;
        Self::finish(record, &text, now);
        self.save(&store)?;
        Ok((written, self.diff(path, now, uncommitted)?))
    }

    /// Accepts the whole change to the Page.
    pub fn accept_file(
        &self,
        path: &str,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> Result<ReviewDiff, HistoryError> {
        let d = self.diff(path, now, uncommitted)?;
        let mut store = self.load();
        self.round(&mut store, path, &d);
        let record = store.pages.get_mut(path).expect("round made it");
        if !d.hunks.is_empty() {
            record.accepted = true;
        }
        record.base = d.current.clone();
        Self::finish(record, &d.current, now);
        self.save(&store)?;
        self.diff(path, now, uncommitted)
    }

    /// Reverts the whole change REVIEW showed (the Page reading
    /// `reviewed`): the Page is written back as you last reviewed it, as
    /// your change, only if it still reads `reviewed`.
    pub fn revert_file(
        &self,
        path: &str,
        reviewed: &str,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> Result<(Written, ReviewDiff), HistoryError> {
        let d = self.as_reviewed(path, reviewed, now, uncommitted)?;
        let written = self
            .space
            .write_over(path, &d.current, &d.base, Author::User)?;
        let mut store = self.load();
        self.round(&mut store, path, &d);
        let record = store.pages.get_mut(path).expect("round made it");
        record.reverted = true;
        Self::finish(record, &d.base, now);
        self.save(&store)?;
        Ok((written, self.diff(path, now, uncommitted)?))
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

/// The left side of a Page's diff, put into words only when shown
/// ([`Review::label_text`]).
#[derive(Debug, Clone)]
enum BaseLabel {
    LastReviewed,
    /// The commit-ish the base was read from (`HEAD`, `<hash>^`).
    Rev(String),
}

/// How many days after its plan is done a Page's change stays in REVIEW.
const FINISHED_DAYS: i64 = 7;

/// Frontmatter keys slate and the agents write as status bookkeeping: a
/// change to these alone isn't a change to review.
const BOOKKEEPING: [&str; 6] = [
    "status",
    "stage",
    "done",
    "priority",
    "since",
    "blocked_reason",
];

/// `base` with `current`'s bookkeeping keys: `current`'s frontmatter, in
/// its order, with every other key put back as `base` has it (set, changed
/// or removed), then `base`'s body. A change to the bookkeeping alone leaves
/// nothing to review; any other change still shows.
fn with_bookkeeping_of(base: &str, current: &str) -> String {
    let old = Document::parse(base);
    let mut doc = Document::parse(current);
    if old.frontmatter().is_empty() || doc.frontmatter().is_empty() {
        return base.to_string();
    }
    let keys: Vec<String> = old
        .frontmatter()
        .iter()
        .chain(doc.frontmatter().iter())
        .map(|(k, _)| k.to_string())
        .filter(|k| !BOOKKEEPING.contains(&k.as_str()))
        .collect();
    for key in keys {
        match (
            old.get(&key).map(str::to_string),
            doc.get(&key).map(str::to_string),
        ) {
            (a, b) if a == b => {}
            (Some(value), _) => doc.set(&key, &value),
            (None, Some(_)) => doc.remove(&key),
            (None, None) => {}
        }
    }
    let head = doc.body_start();
    let mut text = doc.into_string();
    text.truncate(head);
    text.push_str(&base[old.body_start()..]);
    text
}

impl Space {
    /// The review gate: the specs and tickets not done with a change REVIEW
    /// lists as pending (as of `now`, with the watcher's `uncommitted` changes), in
    /// projects whose `_config.md` row doesn't say `Review gate: off`, and
    /// the `plan.md` of each one's plan.
    /// Their next step waits until they are reviewed
    /// ([`Space::linked_page_cards_gated`], [`Space::for_claude_gated`]).
    pub fn review_gate(
        &self,
        config: &SpacesConfig,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> std::collections::BTreeSet<String> {
        let Ok(review) = Review::of(config, self) else {
            return Default::default();
        };
        let map = std::fs::read_to_string(self.path().join("_config.md")).unwrap_or_default();
        let gated_page = |path: &str| -> bool {
            let text = std::fs::read_to_string(self.path().join(path)).unwrap_or_default();
            let doc = Document::parse(text.as_str());
            let kind = doc.value("type");
            let gated_kind = matches!(kind, Some("spec" | "ticket"))
                || (kind.is_none() && (path.contains("/spec/") || path.contains("/tickets/")));
            // A done one is built: its code was reviewed in the build, and
            // its Outcome waits in REVIEW without holding anything.
            let done = crate::status::read(path, &doc).column == crate::page_cards::Column::Done;
            if !gated_kind || done {
                return false;
            }
            let project = path
                .strip_prefix("projects/")
                .and_then(|rest| rest.split('/').next())
                .map(str::to_string)
                .or_else(|| doc.value("project").map(str::to_string));
            project
                .and_then(|slug| crate::repo_status::project_row(&map, &slug))
                .is_none_or(|row| row.review_gate)
        };
        // Only the candidates are diffed (each reads git): a busy week of
        // other changes costs one `git log`.
        let pending: std::collections::BTreeSet<String> = review
            .list_where(now, uncommitted, gated_page)
            .into_iter()
            .filter(|e| e.state == ReviewState::Pending)
            .map(|e| e.path)
            .collect();
        // Their plans wait too: a To do ticket or an approved spec is counted
        // on its plan's card, whose Build or Make tickets would run it.
        let plans: Vec<String> = pending.iter().filter_map(|p| self.plan_md_of(p)).collect();
        pending.into_iter().chain(plans).collect()
    }
}

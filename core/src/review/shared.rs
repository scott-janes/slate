//! The lists of reviewed Pages a Space's computers share ("Reviewed Pages"
//! in `docs/space-format/reviewed.md`): hidden files in the Space, one for
//! each computer in each project's folder (and one at the Space's root), so
//! two computers never write the same file and what is reviewed on one is
//! reviewed on all.
//!
//! [`Review::share`] writes this computer's from what it keeps for itself
//! (`review.json`); [`Shared`] reads everybody's. A Space with no remote
//! has nobody to share with, and no lists.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{Record, Review};
use crate::history::{HistoryError, LISTS};
use crate::links::{RandomUids, UidSource};
use crate::pages::PagePath;
use crate::spaces::Space;
use crate::sync::Locked;

/// The first line of a list, before `complete`.
const FORMAT: &str = "slate-reviewed 1";
const COMPLETE: &str = " complete";
/// `seen` of a review from before slate noted it.
const UNKNOWN: &str = "-";
/// This computer's name in the lists of one Space, in its data folder.
const COMPUTER: &str = "computer-id";

/// A reviewed Page in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Line {
    /// Git's id of the text reviewed, its lines ending in LF.
    pub blob: String,
    /// The repository's HEAD when it was reviewed, if known.
    pub seen: Option<String>,
    pub time: i64,
}

/// One computer's list in one folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct List {
    /// At the Space's root: a Page in none of this computer's lists wasn't
    /// reviewed on it.
    pub complete: bool,
    /// By path from the list's folder.
    pub lines: BTreeMap<String, Line>,
}

impl List {
    /// None for a text that isn't a list this slate can read.
    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let complete = match lines.next()?.strip_prefix(FORMAT)? {
            "" => false,
            COMPLETE => true,
            _ => return None,
        };
        let lines = lines.filter_map(|line| {
            let mut parts = line.splitn(4, ' ');
            let blob = parts.next().filter(|id| is_id(id))?.to_string();
            let seen = parts.next().filter(|id| *id == UNKNOWN || is_id(id))?;
            let line = Line {
                blob,
                seen: Some(seen.to_string()).filter(|s| s != UNKNOWN),
                time: parts.next()?.parse().ok()?,
            };
            let path = PagePath::parse(parts.next()?).ok()?;
            Some((path.as_str().to_string(), line))
        });
        Some(Self {
            complete,
            lines: lines.collect(),
        })
    }

    fn text(&self) -> String {
        let mut text = format!("{FORMAT}{}\n", if self.complete { COMPLETE } else { "" });
        for (path, l) in &self.lines {
            let seen = l.seen.as_deref().unwrap_or(UNKNOWN);
            text.push_str(&format!("{} {seen} {} {path}\n", l.blob, l.time));
        }
        text
    }
}

/// A full object id: hex, so nothing else gets to git.
fn is_id(id: &str) -> bool {
    matches!(id.len(), 40 | 64) && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The folder whose lists the Page at `path` is in (`projects/<name>/`, or
/// the root, empty), and its path from there.
fn folder_of(path: &str) -> (&str, &str) {
    let mut parts = path.splitn(3, '/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(top @ ("projects" | "Projects")), Some(name), Some(_)) => {
            path.split_at(top.len() + name.len() + 2)
        }
        _ => ("", path),
    }
}

/// Every computer's list in `folder`, by computer.
fn lists_in(space: &Space, folder: &str) -> Vec<(String, List)> {
    let files = std::fs::read_dir(space.path().join(folder).join(LISTS));
    files
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let f = f
                .ok()
                .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))?;
            let computer = f.file_name().into_string().ok()?;
            if computer.starts_with('.') {
                return None;
            }
            Some((
                computer,
                List::parse(&std::fs::read_to_string(f.path()).ok()?)?,
            ))
        })
        .collect()
}

/// Every computer's lists, each folder's read once, when a Page in it is
/// asked about.
pub(super) struct Shared<'a> {
    space: &'a Space,
    /// This computer, if it has a list.
    me: Option<String>,
    folders: HashMap<String, Vec<(String, List)>>,
}

impl<'a> Shared<'a> {
    pub fn read(space: &'a Space, data: &Path) -> Self {
        Self {
            space,
            me: computer(data),
            folders: HashMap::new(),
        }
    }

    fn folder(&mut self, folder: &str) -> &[(String, List)] {
        self.folders
            .entry(folder.to_string())
            .or_insert_with(|| lists_in(self.space, folder))
    }

    /// Whether a computer has a complete list: what none has was reviewed
    /// nowhere.
    pub fn complete(&mut self) -> bool {
        self.folder("").iter().any(|(_, list)| list.complete)
    }

    /// The lines of the Page at `path`, newest first, and whether each is
    /// this computer's.
    pub fn of(&mut self, path: &str) -> Vec<(bool, Line)> {
        let (folder, inside) = folder_of(path);
        let me = self.me.clone();
        let mut lines: Vec<(bool, Line)> = self
            .folder(folder)
            .iter()
            .filter_map(|(who, list)| {
                Some((Some(who) == me.as_ref(), list.lines.get(inside)?.clone()))
            })
            .collect();
        lines.sort_by_key(|(_, line)| std::cmp::Reverse(line.time));
        lines
    }
}

/// This computer's name in the Space's lists, if it has one yet.
fn computer(data: &Path) -> Option<String> {
    let id = std::fs::read_to_string(data.join(COMPUTER)).ok()?;
    let id = id.trim();
    let plain = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric());
    plain.then(|| id.to_string())
}

/// This computer's name in the Space's lists, made at random the first
/// time: it says nothing about the computer or its user.
fn name_computer(data: &Path) -> std::io::Result<String> {
    if let Some(id) = computer(data) {
        return Ok(id);
    }
    let id = format!("{}{}", RandomUids.next_uid(), RandomUids.next_uid());
    std::fs::create_dir_all(data)?;
    crate::spaces::write_atomically(data, COMPUTER, &format!("{id}\n"))?;
    Ok(id)
}

/// Held while this computer's lists are read and written.
static WRITING: Mutex<()> = Mutex::new(());

impl Review<'_> {
    fn data(&self) -> &Path {
        self.file.parent().unwrap_or(Path::new("."))
    }

    pub(super) fn shared(&self) -> Shared<'_> {
        Shared::read(self.space, self.data())
    }

    /// Writes what was reviewed here into this computer's lists, where they
    /// don't have it yet. Where the Space began, its older reviews go in
    /// too, the first time, and the list is complete. A computer the Space
    /// was brought to keeps its older ones to itself: they may have been
    /// made only to clear what it shouldn't have listed.
    pub fn share(&self) -> Result<(), HistoryError> {
        if !self.space.has_remote() {
            return Ok(());
        }
        let _one = WRITING.locked();
        let began_here = self.arrival().is_none();
        let store = self.load();
        let mut folders: BTreeMap<&str, Vec<(&str, &Record)>> = BTreeMap::new();
        for (path, record) in &store.pages {
            let finished = record.reviewed_at > 0 && (began_here || record.seen.is_some());
            if finished && !path.contains(['\n', '\r']) {
                let (folder, inside) = folder_of(path);
                folders.entry(folder).or_default().push((inside, record));
            }
        }
        // Last, so it says it is complete only once the others are there.
        let root = folders.remove("").unwrap_or_default();
        let mut wrote = false;
        for (folder, reviewed) in folders {
            wrote |= self.share_in(folder, &reviewed, false)?;
        }
        // Without a review of its own yet, a computer that follows a
        // complete list has nothing to say.
        let follows = || self.shared().complete();
        let complete = began_here || ((wrote || !root.is_empty()) && follows());
        self.share_in("", &root, complete)?;
        Ok(())
    }

    /// Puts `reviewed` in this computer's list in `folder`; whether that
    /// changed it.
    fn share_in(
        &self,
        folder: &str,
        reviewed: &[(&str, &Record)],
        complete: bool,
    ) -> Result<bool, HistoryError> {
        let at = self.space.path().join(folder);
        if !at.is_dir() {
            return Ok(false);
        }
        let there = |inside: &str| at.join(inside).is_file();
        let before = match computer(self.data()) {
            Some(me) => std::fs::read_to_string(at.join(LISTS).join(me)).ok(),
            None => None,
        };
        let mut list = match &before {
            Some(text) => match List::parse(text) {
                Some(list) => list,
                // A newer slate's, left alone.
                None if text.starts_with("slate-reviewed ") => return Ok(false),
                None => List::default(),
            },
            None => List::default(),
        };
        let new: Vec<&(&str, &Record)> = reviewed
            .iter()
            .filter(|(inside, r)| {
                let listed = list.lines.get(*inside).map(|l| l.time);
                listed.is_none_or(|time| r.stamp() > time) && there(inside)
            })
            .collect();
        let completes = complete && !list.complete;
        if new.is_empty() && !completes {
            return Ok(false);
        }
        let unnamed: Vec<&str> = new
            .iter()
            .filter(|(_, r)| r.blob.is_none())
            .map(|(_, r)| r.base.as_str())
            .collect();
        let mut named = blob_ids(self.space, &unnamed)?.into_iter();
        for (inside, record) in new {
            let Some(blob) = record.blob.clone().or_else(|| named.next()) else {
                continue;
            };
            let line = Line {
                blob,
                seen: record.seen.clone(),
                time: record.stamp(),
            };
            list.lines.insert(inside.to_string(), line);
        }
        list.lines.retain(|inside, _| there(inside));
        list.complete |= complete;
        let file = self.write_list(folder, &list.text());
        file.map(|_| true)
    }

    fn write_list(&self, folder: &str, text: &str) -> Result<PathBuf, HistoryError> {
        // Never through a link out of the Space, which others may write.
        let dir = self.space.inside(&format!("{folder}{LISTS}"))?;
        let write = || {
            let me = name_computer(self.data())?;
            std::fs::create_dir_all(&dir)?;
            // Made again from `review.json`: not synced.
            crate::spaces::write_unsynced(&dir, &me, text)?;
            Ok(dir.join(me))
        };
        write().map_err(|e: std::io::Error| HistoryError::Store {
            file: dir.clone(),
            problem: e.to_string(),
        })
    }

    /// This computer's lists that aren't committed as they are now
    /// (Space-relative), for auto-commit.
    pub fn lists_to_commit(&self) -> Result<Vec<String>, HistoryError> {
        let Some(me) = computer(self.data()) else {
            return Ok(Vec::new());
        };
        let mut lists = vec![format!("{LISTS}{me}")];
        for top in ["projects", "Projects"] {
            let projects = std::fs::read_dir(self.space.path().join(top));
            for project in projects.into_iter().flatten().flatten() {
                if let Some(name) = project.file_name().to_str() {
                    lists.push(format!("{top}/{name}/{LISTS}{me}"));
                }
            }
        }
        lists.retain(|list| self.space.path().join(list).is_file());
        if lists.is_empty() || !self.space.is_repo() {
            return Ok(Vec::new());
        }
        self.space.uncommitted(&lists)
    }
}

/// Git's id of each of `texts` as a Page's text, whose lines end in LF in
/// the history whatever they end in on disk.
pub(super) fn blob_ids(space: &Space, texts: &[&str]) -> Result<Vec<String>, HistoryError> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let texts: Vec<String> = texts.iter().map(|t| t.replace("\r\n", "\n")).collect();
    space.hash_objects(&texts)
}

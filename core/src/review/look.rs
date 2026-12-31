//! What REVIEW goes by: the Pages changed outside slate, and what was last
//! reviewed of each, on whichever computer ([`Review::look`]).

use std::collections::{BTreeMap, HashMap};

use super::changes::{self, Change, Seen};
use super::shared::Line;
use super::{Record, Review, Uncommitted, WINDOW_SECONDS};
use crate::diff;
use crate::history::{Object, Spec};

/// The Pages changed outside slate, and what was last reviewed of each.
pub(super) struct Look<'a> {
    pub changes: BTreeMap<String, Change>,
    pub reviewed: BTreeMap<String, Record>,
    seen: Seen<'a>,
}

impl Look<'_> {
    /// Whether an outside change is there that the review `r` wasn't of.
    pub fn unseen(&self, r: &Record, change: &Change) -> bool {
        // Another computer never had what isn't committed on this one.
        let uncommitted = change
            .uncommitted
            .is_some_and(|at| r.elsewhere || at > r.reviewed_at);
        r.reviewed_at == 0
            || uncommitted
            || change.commits.iter().any(|commit| {
                // The very text reviewed, committed after.
                if r.blob.as_ref() == Some(&commit.blob) {
                    return false;
                }
                let had = r.seen.as_ref().and_then(|s| self.seen.had(s, commit));
                !had.unwrap_or(commit.time <= r.reviewed_at)
            })
    }
}

impl<'a> Review<'a> {
    /// The outside changes to the Pages `keep` keeps, and what was last
    /// reviewed of each, on whichever computer. All it needs of git's
    /// objects is read in one batch.
    pub(super) fn look(
        &self,
        now: i64,
        uncommitted: &[Uncommitted],
        keep: impl Fn(&str) -> bool,
    ) -> Look<'a> {
        let since = now - WINDOW_SECONDS;
        let mut lists = self.shared();
        let arrival = match lists.complete() {
            true => None,
            false => self.arrival(),
        };
        let mut changes = changes::outside(self.space, since, arrival, uncommitted);
        changes.retain(|path, _| keep(path));
        let mut reviewed = self.load().pages;
        let mut wanted: Vec<(String, Spec)> = Vec::new();
        let mut newer: Vec<(&String, Vec<(bool, Line)>)> = Vec::new();
        for (path, change) in &changes {
            let mut want = |spec| wanted.push((path.clone(), spec));
            let local = reviewed.get(path);
            let mut lines = lists.of(path);
            lines.retain(|(_, line)| local.is_none_or(|r| line.time > r.stamp()));
            if change.uncommitted.is_some() {
                want(Spec::At("HEAD".to_string()));
            }
            if local.is_none() || !lines.is_empty() {
                want(Spec::At(change.start()));
            }
            if let Some(seen) = local.and_then(|r| r.seen.clone()) {
                want(Spec::Id(seen));
            }
            for (_, line) in &lines {
                want(Spec::Id(line.blob.clone()));
                if let Some(seen) = &line.seen {
                    want(Spec::Id(seen.clone()));
                }
            }
            if !lines.is_empty() {
                newer.push((path, lines));
            }
        }
        let objects = self.space.read_objects(&wanted);
        let found = !wanted.is_empty() && objects.is_ok();
        let objects: HashMap<(String, Spec), Option<Object>> = wanted
            .into_iter()
            .zip(objects.unwrap_or_default())
            .collect();
        let known = objects
            .iter()
            .filter_map(|((_, spec), object)| match spec {
                Spec::Id(id) => Some((id.clone(), committed_at(object.as_ref()?)?)),
                Spec::At(_) => None,
            })
            .collect();
        let seen = Seen::new(self.space, since, known);
        let text = |path: &str, spec: Spec| -> Option<String> {
            let object = objects.get(&(path.to_string(), spec))?.as_ref()?;
            (object.kind == "blob").then(|| object.text.clone())
        };
        for (path, lines) in newer {
            // One whose text or commit isn't here (yet) says nothing.
            let here = lines.into_iter().find_map(|(mine, line)| {
                let base = text(path, Spec::Id(line.blob.clone()))?;
                let seen = line.seen.as_ref().is_none_or(|s| seen.knows(s));
                seen.then_some((mine, line, base))
            });
            let Some((mine, line, base)) = here else {
                continue;
            };
            let before = text(path, Spec::At(changes[path].start())).unwrap_or_default();
            let (added, removed) = diff::counts(&before, &base);
            let record = Record {
                base,
                reviewed_at: line.time,
                round: line.time,
                at: line.time,
                seen: line.seen,
                blob: Some(line.blob),
                accepted: true,
                reverted: false,
                added,
                removed,
                listed: true,
                elsewhere: !mine,
            };
            reviewed.insert(path.clone(), record);
        }
        // What a sync brought is seen as a change on disk too: it's committed.
        let committed: Vec<String> = changes
            .iter()
            .filter(|(path, change)| {
                let head = Spec::At("HEAD".to_string());
                change.uncommitted.is_some()
                    && text(path, head)
                        .is_some_and(|head| self.current(path).is_ok_and(|now| same(&head, &now)))
            })
            .map(|(path, _)| path.clone())
            .collect();
        for path in committed {
            if let Some(change) = changes.remove(&path).and_then(Change::committed_only) {
                changes.insert(path, change);
            }
        }
        if found {
            let mut ahead = self.read_ahead.borrow_mut();
            for ((path, spec), object) in objects {
                if let Spec::At(rev) = spec {
                    let text = object.filter(|o| o.kind == "blob").map(|o| o.text);
                    ahead.insert((path, rev), text.unwrap_or_default());
                }
            }
        }
        Look {
            changes,
            reviewed,
            seen,
        }
    }
}

/// When `object` was committed, if it is a commit.
fn committed_at(object: &Object) -> Option<i64> {
    let mut lines = object.text.lines().take_while(|l| !l.is_empty());
    let committer = lines.find_map(|l| l.strip_prefix("committer "));
    // `<name> <email> <time> <zone>`
    committer
        .filter(|_| object.kind == "commit")?
        .rsplit(' ')
        .nth(1)?
        .parse()
        .ok()
}

/// Whether two texts are the same lines, however those end.
fn same(a: &str, b: &str) -> bool {
    a.lines().eq(b.lines())
}

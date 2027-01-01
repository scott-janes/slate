//! A merge stopped only by a claim (`crate::claim`): two computers changed
//! a ticket's status lines, one of them by claiming it, or one removed the
//! ticket the other claimed. Those lines are slate's own, so slate chooses,
//! and a claim never leaves a Space in conflict. A conflict in anything else
//! is still the user's to solve.

use std::collections::BTreeMap;

use super::{HistoryError, Spec, git_cmd, said};
use crate::spaces::Space;

/// What `git merge-tree -z` says of a merge it couldn't make.
pub(super) struct Tried {
    /// The tree it got to.
    pub(super) tree: String,
    /// Each file in conflict: its blob in the base, here and there, where
    /// it has one. A file renamed on one side is under its new name.
    files: BTreeMap<String, [Option<String>; 3]>,
}

impl Tried {
    pub fn read(said: &str) -> Self {
        let mut said = said.split('\0').filter(|p| !p.is_empty());
        let tree = said.next().unwrap_or_default().to_string();
        let mut files: BTreeMap<String, [Option<String>; 3]> = BTreeMap::new();
        for line in said {
            // `<mode> <blob> <stage>\t<path>`
            let Some((entry, path)) = line.split_once('\t') else {
                continue;
            };
            let mut words = entry.split(' ').skip(1);
            let blob = words.next().map(str::to_string);
            let stage = words.next().and_then(|n| n.parse::<usize>().ok());
            let sides = files.entry(path.to_string()).or_default();
            if let Some(side) = stage.and_then(|n| sides.get_mut(n.wrapping_sub(1))) {
                *side = blob;
            }
        }
        Self { tree, files }
    }

    pub fn paths(&self) -> String {
        let paths: Vec<&str> = self.files.keys().map(String::as_str).collect();
        paths.join(", ")
    }
}

impl Space {
    /// The merge of `theirs` into `ours` (the commits `tried` is of), as a
    /// commit no branch has yet, when every file in conflict can be settled;
    /// None when one can't.
    pub(super) fn settle(
        &self,
        tried: &Tried,
        ours: &str,
        theirs: &str,
        message: &str,
    ) -> Result<Option<String>, HistoryError> {
        let mut settled = Vec::new();
        for (path, blobs) in &tried.files {
            if !path.ends_with(".md") {
                return Ok(None);
            }
            match self.settle_page(path, blobs)? {
                Settled::No => return Ok(None),
                Settled::Gone => settled.push((path.clone(), None)),
                Settled::As(text) => settled.push((path.clone(), Some(text))),
            }
        }
        if settled.is_empty() {
            return Ok(None);
        }
        self.commit_beside(&tried.tree, &[ours, theirs], &settled, message)
            .map(Some)
    }

    fn settle_page(
        &self,
        path: &str,
        blobs: &[Option<String>; 3],
    ) -> Result<Settled, HistoryError> {
        let mut texts: [Option<String>; 3] = Default::default();
        for (text, blob) in texts.iter_mut().zip(blobs) {
            let Some(blob) = blob else { continue };
            let wanted = [(path.to_string(), Spec::Id(blob.clone()))];
            let read = self.read_objects(&wanted)?.pop().flatten();
            // Not text, or not all of it: writing it back would change it.
            let Some(read) = read.filter(|o| !o.text.contains('\u{fffd}')) else {
                return Ok(Settled::No);
            };
            *text = Some(read.text);
        }
        Ok(match &texts {
            [Some(base), Some(ours), Some(theirs)] => {
                match crate::claim::settled(path, base, ours, theirs) {
                    Some(sides) => merged(self, &sides)?.map_or(Settled::No, Settled::As),
                    None => Settled::No,
                }
            }
            [Some(base), Some(left), None] | [Some(base), None, Some(left)]
                if crate::claim::only_claimed(base, left) =>
            {
                Settled::Gone
            }
            _ => Settled::No,
        })
    }
}

/// A Page in conflict, as both sides can have it.
enum Settled {
    As(String),
    /// Removed on one side, and only claimed on the other.
    Gone,
    /// The user's to say.
    No,
}

/// `[base, ours, theirs]` merged line by line; None on a conflict.
fn merged(space: &Space, sides: &[String; 3]) -> Result<Option<String>, HistoryError> {
    let failed = |e: std::io::Error| HistoryError::Git {
        args: "merge-file".to_string(),
        problem: e.to_string(),
    };
    let dir = tempfile::TempDir::new().map_err(failed)?;
    let [base, ours, theirs] = ["base", "ours", "theirs"].map(|name| dir.path().join(name));
    for (file, text) in [&base, &ours, &theirs].into_iter().zip(sides) {
        std::fs::write(file, text).map_err(failed)?;
    }
    let out = git_cmd(space.path())
        .args(["merge-file", "-p", "--quiet"])
        .args([&ours, &base, &theirs])
        .output()
        .map_err(failed)?;
    match out.status.code() {
        Some(0) => said(&["merge-file"], out).map(Some),
        _ => Ok(None),
    }
}

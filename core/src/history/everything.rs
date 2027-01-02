//! Committing everything that waits in a Space, for a sync the user asked
//! for: the Pages auto-commit hasn't come to (or never does, when it is
//! off), the lists of reviewed Pages, and the images in `assets/` folders,
//! which auto-commit never takes. Any other file is the user's to commit.

use std::collections::BTreeMap;

use super::{By, HistoryError, git_ok, lists};
use crate::spaces::Space;

impl Space {
    /// Whether a merge the user began is unfinished: a commit of some files
    /// only is refused until it is done.
    pub fn is_merging(&self) -> bool {
        self.git_path("MERGE_HEAD").is_ok_and(|at| at.exists())
    }

    /// Commits every Page, list and image not committed yet, each Page as
    /// changed by who `by` says; returns how many files went in. Nothing
    /// while the user is merging.
    pub fn commit_everything(&self, by: impl Fn(&str) -> By) -> Result<usize, HistoryError> {
        if self.is_merging() {
            return Ok(0);
        }
        let mut pages: BTreeMap<By, Vec<String>> = BTreeMap::new();
        let (mut reviewed, mut images) = (Vec::new(), Vec::new());
        for file in self.uncommitted_files()? {
            if lists::is_list(&file) {
                reviewed.push(file);
            } else if file.to_lowercase().ends_with(".md") {
                pages.entry(by(&file)).or_default().push(file);
            } else if crate::assets::is_asset(&file) {
                images.push(file);
            }
        }
        let count = pages.values().map(Vec::len).sum::<usize>() + reviewed.len() + images.len();
        for (by, pages) in pages {
            self.commit_pages(&pages, by)?;
        }
        if !reviewed.is_empty() {
            self.commit_lists(&reviewed)?;
        }
        if !images.is_empty() {
            let what = match images.len() {
                1 => "1 image".to_string(),
                n => format!("{n} images"),
            };
            self.commit_as(&images, By::You, &format!("{}: {what}", By::You.prefix()))?;
        }
        Ok(count)
    }

    /// Every file of the Space that differs from the last commit, its
    /// private projects' too (Space-relative). A renamed file is both the
    /// one gone and the one new.
    fn uncommitted_files(&self) -> Result<Vec<String>, HistoryError> {
        let dir = self.repo()?;
        let args = [
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--no-renames",
            "--",
            ".",
        ];
        let status = git_ok(dir, &args)?;
        let prefix = git_ok(dir, &["rev-parse", "--show-prefix"])?;
        let prefix = prefix.trim_end();
        let mut files: Vec<String> = status
            .split('\0')
            .filter_map(|entry| entry.get(3..))
            .map(|path| path.strip_prefix(prefix).unwrap_or(path).to_string())
            .collect();
        for repo in self.private_repos() {
            let inside = repo.space.uncommitted_files()?;
            files.extend(inside.iter().map(|f| format!("{}{f}", repo.prefix)));
        }
        Ok(files)
    }
}

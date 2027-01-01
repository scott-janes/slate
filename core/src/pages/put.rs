//! Putting a Page's text on disk: whole or not at all, and never over a
//! text other than the one the new text was made from.

use std::fs::{File, TryLockError};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::{PageError, PagePath};
use crate::durable::Folder;
use crate::spaces::Space;

/// How long a write waits for its turn: longer than any git is let hold it
/// (`history::remote`'s `CHANGE_FILES`), then it is refused, not made.
pub(crate) const TURN_WAIT: Duration = Duration::from_secs(90);

impl Space {
    /// Writes the file through a hidden temp file of its own and a rename, so a
    /// reader never sees half a Page, and synced, so a power cut leaves the old
    /// text or the new (`durable`). Creates missing folders inside the
    /// Space, never the Space folder itself.
    ///
    /// With a `base`, only if the file still reads it (or is gone), else
    /// `ChangedOnDisk`. That is checked right before the rename, in this
    /// process's turn ([`turn`](Self::turn)), so two slates (the app, each
    /// agent's `slate mcp`) never write over each other unseen.
    pub(super) fn put(
        &self,
        path: &PagePath,
        base: Option<&str>,
        text: &str,
    ) -> Result<(), PageError> {
        let file = self.file(path)?;
        let failed = |source| PageError::Write {
            space: self.name().to_string(),
            page: path.0.clone(),
            source,
        };
        let dir = file
            .parent()
            .expect("a Page file is inside the Space folder");
        let folder = Folder::make(dir).map_err(failed)?;
        let name = file.file_name().expect("a Page path ends in a file name");
        let temp =
            crate::spaces::synced_temp(dir, &name.to_string_lossy(), text).map_err(failed)?;
        // The slow part, the sync, is done: the turn is short.
        let turn = self.turn().map_err(failed)?;
        if let Some(base) = base {
            match std::fs::read_to_string(&file) {
                Ok(disk) if disk != base => {
                    return Err(PageError::ChangedOnDisk {
                        space: self.name().to_string(),
                        page: path.0.clone(),
                        disk,
                    });
                }
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => {
                    return Err(PageError::Read {
                        space: self.name().to_string(),
                        page: path.0.clone(),
                        source,
                    });
                }
            }
        }
        crate::watcher::writing(self, path.as_str(), text);
        crate::platform::persist(temp, &file).map_err(failed)?;
        drop(turn);
        folder.sync();
        Ok(())
    }

    /// The turn to change the Pages' files, among every slate process's,
    /// held until dropped: for a compare and a rename (`put`), or for a git
    /// that changes what is checked out (`history::remote`), which compares
    /// and replaces too. Never held over the network or a sync to the disk.
    ///
    /// It is not reentrant: whoever holds it must not write a Page. A sync's
    /// own turn (`sync_turn`) is always taken before it, never after.
    ///
    /// It is a lock on a folder itself, so nothing is added to it: the one
    /// of the repository the Space is in, whose every Space one merge may
    /// change, else the Space's. None where a folder can't be locked (some
    /// network drives): writes go on without. An error when another holds it
    /// for longer than any may.
    pub(crate) fn turn(&self) -> std::io::Result<Option<File>> {
        self.turn_within(TURN_WAIT)
    }

    fn turn_within(&self, limit: Duration) -> std::io::Result<Option<File>> {
        let Some(file) = self.turn_file() else {
            return Ok(None);
        };
        take_turn(file, limit)
    }

    fn turn_folder(&self) -> Option<PathBuf> {
        let here = self.path().canonicalize().ok()?;
        let repo = here.ancestors().find(|at| at.join(".git").exists());
        Some(repo.unwrap_or(&here).to_path_buf())
    }

    #[cfg(unix)]
    fn turn_file(&self) -> Option<File> {
        File::open(self.turn_folder()?).ok()
    }

    /// Windows locks no folders: a file named after it in the user's temp
    /// folder instead.
    #[cfg(not(unix))]
    fn turn_file(&self) -> Option<File> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut of = DefaultHasher::new();
        self.turn_folder()?.hash(&mut of);
        File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(std::env::temp_dir().join(format!("slate-{:016x}.lock", of.finish())))
            .ok()
    }
}

/// Locks `file` until it is dropped. None where it can't be locked; an error
/// when another has held it for `limit`.
pub(crate) fn take_turn(file: File, limit: Duration) -> std::io::Result<Option<File>> {
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::Error(_)) => return Ok(None),
            Err(TryLockError::WouldBlock) if start.elapsed() >= limit => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "another slate has been changing files here for too long",
                ));
            }
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spaces::SpacesConfig;

    /// Two Spaces in one repository take turns too: a merge changes both.
    #[test]
    fn a_turn_is_the_repositorys_and_is_waited_for_only_so_long() {
        let root = tempfile::tempdir().unwrap();
        let at = |p: &str| root.path().join(p);
        for dir in ["config", "repo/.git", "repo/a", "repo/b", "other"] {
            std::fs::create_dir_all(at(dir)).unwrap();
        }
        let space = |name: &str, dir: &str| {
            format!(
                "[[space]]\nname = \"{name}\"\npath = '{}'\n",
                at(dir).display()
            )
        };
        let config = [
            space("a", "repo/a"),
            space("b", "repo/b"),
            space("o", "other"),
        ];
        std::fs::write(at("config/config.toml"), config.concat()).unwrap();
        let spaces = SpacesConfig::new(at("config"), at("home")).load().unwrap();
        let of = |name: &str| spaces.get(Some(name)).unwrap();
        let soon = Duration::from_millis(50);

        let held = of("a").turn_within(soon).unwrap();

        assert!(held.is_some());
        let refused = of("b").turn_within(soon).unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::TimedOut);
        assert!(of("o").turn_within(soon).unwrap().is_some());
        drop(held);
        assert!(of("b").turn_within(soon).unwrap().is_some());
    }

    #[test]
    fn a_page_changed_since_its_copy_was_made_is_not_deleted() {
        let root = tempfile::tempdir().unwrap();
        let at = |p: &str| root.path().join(p);
        std::fs::create_dir_all(at("config")).unwrap();
        std::fs::create_dir_all(at("notes")).unwrap();
        let config = format!(
            "[[space]]\nname = \"notes\"\npath = '{}'\n",
            at("notes").display()
        );
        std::fs::write(at("config/config.toml"), config).unwrap();
        let spaces = SpacesConfig::new(at("config"), at("home")).load().unwrap();
        let space = spaces.default_space();
        std::fs::write(at("notes/a.md"), "one\ntwo\n").unwrap();

        let refused = space.delete_page_over("a.md", "one\n").unwrap_err();

        assert!(matches!(refused, PageError::ChangedOnDisk { .. }));
        let text = std::fs::read_to_string(at("notes/a.md")).unwrap();
        assert_eq!(text, "one\ntwo\n");
        space.delete_page_over("a.md", "one\ntwo\n").unwrap();
        assert!(!at("notes/a.md").exists());
    }
}

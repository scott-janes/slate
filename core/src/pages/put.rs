//! Putting a Page's text on disk: whole or not at all, and never over a
//! text other than the one the new text was made from.

use std::fs::File;

use super::{PageError, PagePath};
use crate::durable::Folder;
use crate::spaces::Space;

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
        let turn = self.turn();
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

    /// This write's turn among every slate process's in the Space, held
    /// until dropped: a lock on the Space's folder itself, so nothing is
    /// added to it. Held only for a compare and a rename. Where a folder
    /// can't be locked (some network drives) writes go on without.
    #[cfg(unix)]
    fn turn(&self) -> Option<File> {
        let folder = File::open(self.path()).ok()?;
        folder.lock().ok().map(|()| folder)
    }

    /// As on Unix, but Windows locks no folders: a file named after it in
    /// the user's temp folder instead.
    #[cfg(not(unix))]
    fn turn(&self) -> Option<File> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut of = DefaultHasher::new();
        self.path().canonicalize().ok()?.hash(&mut of);
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(std::env::temp_dir().join(format!("slate-{:016x}.lock", of.finish())))
            .ok()?;
        file.lock().ok().map(|()| file)
    }
}

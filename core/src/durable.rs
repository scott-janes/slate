//! Writes that survive a power cut: what the user made (Pages, pasted
//! images, trash and conflict copies, reviews, settings, slate's key) is on
//! the disk before it takes an older text's place, so after one a file
//! holds the old text or the new, never half or nothing.
//!
//! A rename alone doesn't give that: a file system may write the new name
//! down before the text it points to. So the file is synced, renamed, and
//! then its folder is synced, for the new name to last too:
//!
//! - Linux: `fsync` on the file and on the folder.
//! - macOS: `F_FULLFSYNC` (what `File::sync_all` is there). `fsync` only
//!   hands the data to the drive, whose cache a power cut empties. A disk
//!   that hasn't got it (a network drive, some external ones) gets `fsync`.
//! - Windows: `FlushFileBuffers` on the file. A folder can't be flushed;
//!   NTFS's journal keeps a rename whole.
//!
//! One sync can take seconds on a busy disk, so a caller is never on the
//! app's main thread and holds no lock others wait for, and what slate can
//! make again (caches, indexes, presence, run logs, the session) isn't
//! synced: that uses `platform::persist` or `spaces::write_unsynced`.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// Puts `file`'s data on the disk. A disk that can't sync is no error (the
/// write goes on as it did without), one that fails to is: the text may
/// not be there.
pub(crate) fn sync_file(file: &File) -> io::Result<()> {
    match file.sync_all() {
        Err(e) if cannot(&e) => {
            #[cfg(unix)]
            if let Err(e) = rustix::fs::fsync(file).map_err(io::Error::from)
                && !cannot(&e)
            {
                return Err(e);
            }
            Ok(())
        }
        done => done,
    }
}

/// Whether the error says the file system has no sync, not that it failed.
fn cannot(e: &io::Error) -> bool {
    // EINVAL and ENOTTY; on Windows ERROR_INVALID_FUNCTION and
    // ERROR_NOT_SUPPORTED.
    let codes: &[i32] = if cfg!(windows) { &[1, 50] } else { &[22, 25] };
    e.kind() == io::ErrorKind::Unsupported || e.raw_os_error().is_some_and(|c| codes.contains(&c))
}

/// Puts the names in `folder` on the disk, where that can be done. Never an
/// error: the file is written and whole, and network drives and odd file
/// systems often can't.
pub(crate) fn sync_folder(folder: &Path) {
    #[cfg(unix)]
    if let Ok(folder) = File::open(folder) {
        let _ = sync_file(&folder);
    }
    #[cfg(not(unix))]
    let _ = folder;
}

/// A folder a file is about to go in, and those whose names in their own
/// folder are new with it.
pub(crate) struct Folder(Vec<PathBuf>);

impl Folder {
    /// Makes `folder` and the ones above it that are missing.
    pub(crate) fn make(folder: &Path) -> io::Result<Self> {
        let made = folder.ancestors().take_while(|f| !f.exists());
        let above = made.filter_map(|f| Some(f.parent()?.to_path_buf()));
        let all = std::iter::once(folder.to_path_buf()).chain(above).collect();
        std::fs::create_dir_all(folder)?;
        Ok(Self(all))
    }

    /// Call once the file is in place.
    pub(crate) fn sync(&self) {
        self.0.iter().for_each(|f| sync_folder(f));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_without_sync_is_told_from_one_that_fails() {
        let code = io::Error::from_raw_os_error;
        assert!(cannot(&io::ErrorKind::Unsupported.into()));
        #[cfg(unix)]
        {
            assert!(cannot(&code(22)), "EINVAL");
            assert!(!cannot(&code(5)), "EIO");
            assert!(!cannot(&code(28)), "ENOSPC");
        }
        #[cfg(windows)]
        assert!(!cannot(&code(112)), "ERROR_DISK_FULL");
    }

    #[test]
    fn the_folders_made_for_a_file_are_synced_in_the_ones_above() {
        let root = tempfile::tempdir().unwrap();
        let at = |p: &str| root.path().join(p);

        let new = Folder::make(&at("a/b")).unwrap();
        let there = Folder::make(&at("a/b")).unwrap();

        assert_eq!(new.0, [at("a/b"), at("a"), root.path().to_path_buf()]);
        assert_eq!(there.0, [at("a/b")]);
    }
}

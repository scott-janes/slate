//! The `slate` command in `~/.local/bin`, for a slate no installer put on
//! the `PATH`: an AppImage, the Windows installer's, or a `.app` dragged to
//! Applications. Claude Code's hooks run `slate hook` with that folder
//! first (`plugin/hooks/hooks.json`), and a desktop shortcut can run `slate
//! capture`. (The `.deb` installs `/usr/bin/slate`, `make install` its own
//! link.)
//!
//! Only what slate made is ever replaced: a link to an AppImage or to
//! nothing, or a script with [`MARK`] in it.

use std::io;
use std::path::{Path, PathBuf};

use crate::platform::Os;

/// The line in the Windows scripts that says slate wrote them.
const MARK: &str = "Written by slate";

/// The program `~/.local/bin/slate` should start, if this slate needs one:
/// the AppImage (`appimage`, its own variable) on Linux, the app in a
/// `.app` that isn't run from a disk image on macOS, the installed `exe` on
/// Windows.
pub fn target(os: Os, exe: &Path, appimage: Option<&Path>) -> Option<PathBuf> {
    match os {
        Os::Linux => appimage.map(Path::to_path_buf),
        Os::Mac => {
            let path = exe.to_string_lossy();
            let moving = path.starts_with("/Volumes/") || path.contains("/AppTranslocation/");
            (path.contains(".app/Contents/MacOS/") && !moving).then(|| exe.to_path_buf())
        }
        Os::Windows => Some(exe.to_path_buf()),
    }
}

/// Makes `slate` in `home`'s `.local/bin` start `target`, unless something
/// slate didn't make is there. True if it wrote anything.
pub fn install(os: Os, home: &Path, target: &Path) -> io::Result<bool> {
    let bin = home.join(".local/bin");
    if os != Os::Windows {
        return link(&bin, target);
    }
    let exe = target.display().to_string();
    // For Git Bash, which runs Claude Code's hooks, and for cmd and PowerShell.
    let sh = format!(
        "#!/bin/sh\n# {MARK}\nexec '{}' \"$@\"\n",
        exe.replace('\\', "/").replace('\'', "'\\''")
    );
    let cmd = format!("@rem {MARK}\r\n@\"{exe}\" %*\r\n");
    let wrote = script(&bin.join("slate"), &sh)?;
    Ok(script(&bin.join("slate.cmd"), &cmd)? || wrote)
}

fn script(file: &Path, text: &str) -> io::Result<bool> {
    match std::fs::read(file) {
        Ok(old) if old == text.as_bytes() => return Ok(false),
        Ok(old) if !String::from_utf8_lossy(&old).contains(MARK) => return Ok(false),
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, text)?;
    Ok(true)
}

#[cfg(unix)]
fn link(bin: &Path, target: &Path) -> io::Result<bool> {
    let file = bin.join("slate");
    match std::fs::symlink_metadata(&file) {
        Ok(found) => {
            let to = std::fs::read_link(&file).unwrap_or_default();
            let ours = found.is_symlink()
                && (!file.exists() || to.extension().is_some_and(|e| e == "AppImage"));
            if !ours || to == target {
                return Ok(false);
            }
            std::fs::remove_file(&file)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => std::fs::create_dir_all(bin)?,
        Err(e) => return Err(e),
    }
    std::os::unix::fs::symlink(target, &file)?;
    Ok(true)
}

#[cfg(not(unix))]
fn link(_bin: &Path, _target: &Path) -> io::Result<bool> {
    Ok(false)
}

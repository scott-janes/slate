//! Updating the slate of a server: what `scripts/install-server.sh` put in
//! `~/.local/lib/slate`, replaced the way that script does, but only by a
//! download signed with slate's key. `curl` (or `wget`) downloads and `tar`
//! unpacks, as in the script, so the server build needs no HTTP or TLS of
//! its own.

use std::fs::File;
use std::path::{Path, PathBuf};

use super::{Release, Source, UpdateError, Version, due, verify};
use crate::dirs::Dirs;
use crate::runner::{CommandRunner, Ran};

/// A half-made install's folder, beside the real one.
const NEW: &str = ".slate-update.";
/// Held while an update is made.
const LOCK: &str = ".slate-update.lock";

/// The name of the server build for this processor in `latest.json`.
pub fn server_platform() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "slate-server-linux-arm64"
    } else {
        "slate-server-linux-x64"
    }
}

/// The newest release, beside the version it was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// This is the newest (or newer: slate never goes back).
    Newest,
    Newer(Release),
}

/// What an automatic update did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoUpdate {
    /// It wasn't time, there is nothing newer, or another session is at it.
    Nothing,
    Installed(Version),
}

/// Looks up the newest release and compares it with `current`.
pub fn check(
    source: &Source,
    current: Version,
    runner: &dyn CommandRunner,
) -> Result<Checked, UpdateError> {
    let dir = tempfile::tempdir().map_err(io("make a temporary folder"))?;
    let list = dir.path().join("latest.json");
    download(&source.latest, &list, runner)?;
    let text = std::fs::read_to_string(&list).map_err(io("read the list"))?;
    let release = Release::parse(&text)?;
    Ok(match release.version > current {
        true => Checked::Newer(release),
        false => Checked::Newest,
    })
}

/// A slate the install script made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerInstall {
    /// `~/.local/lib`, where `slate` is.
    lib: PathBuf,
}

impl ServerInstall {
    /// The install `exe` runs from: only `~/.local/lib/slate/slate`, with
    /// `~/.local/bin/slate` the link the script made to it.
    pub fn find(home: &Path, exe: &Path) -> Option<Self> {
        let lib = home.join(".local/lib");
        let ours = lib.join("slate/slate").canonicalize().ok()?;
        let link = home.join(".local/bin/slate");
        let linked = link.is_symlink() && link.canonicalize().is_ok_and(|to| to == ours);
        let running = exe.canonicalize().is_ok_and(|exe| exe == ours);
        (linked && running).then_some(Self { lib })
    }

    /// The folder it is in.
    pub fn dir(&self) -> PathBuf {
        self.lib.join("slate")
    }

    /// [`check`] by [`Self::install`]'s rules, at most once a day and by one
    /// session at a time: the look is noted before it is made, so a server
    /// that is offline isn't slowed at every session either.
    pub fn auto_update(
        &self,
        source: &Source,
        dirs: &Dirs,
        current: Version,
        now: i64,
        runner: &dyn CommandRunner,
    ) -> Result<AutoUpdate, UpdateError> {
        let _lock = match self.lock() {
            Err(UpdateError::UnderWay) => return Ok(AutoUpdate::Nothing),
            lock => lock?,
        };
        // Asked again now that no other session can be at it.
        if !auto_due(dirs, now) {
            return Ok(AutoUpdate::Nothing);
        }
        let noted = looked_file(dirs);
        std::fs::create_dir_all(dirs.cache_root())
            .and_then(|()| std::fs::write(&noted, now.to_string()))
            .map_err(io(&format!("write {}", noted.display())))?;
        match check(source, current, runner)? {
            Checked::Newest => Ok(AutoUpdate::Nothing),
            Checked::Newer(release) => {
                self.replace(source, &release, runner)?;
                Ok(AutoUpdate::Installed(release.version))
            }
        }
    }

    /// Downloads `release`, checks its signature, unpacks it, sees that it
    /// runs here, and puts it in this one's place. Whatever goes wrong
    /// before that leaves the installed slate as it was; a slate that is
    /// running keeps the files it has open.
    pub fn install(
        &self,
        source: &Source,
        release: &Release,
        runner: &dyn CommandRunner,
    ) -> Result<(), UpdateError> {
        let _lock = self.lock()?;
        self.replace(source, release, runner)
    }

    fn lock(&self) -> Result<File, UpdateError> {
        let path = self.lib.join(LOCK);
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(io(&format!("open {}", path.display())))?;
        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(std::fs::TryLockError::WouldBlock) => Err(UpdateError::UnderWay),
            Err(std::fs::TryLockError::Error(e)) => Err(io("lock the install")(e)),
        }
    }

    /// With the lock held.
    fn replace(
        &self,
        source: &Source,
        release: &Release,
        runner: &dyn CommandRunner,
    ) -> Result<(), UpdateError> {
        let version = release.version;
        self.clear_left();
        let file = release.file(server_platform())?;
        // A list from the web never sends slate anywhere but the web.
        if source.latest.starts_with("https://") && !file.url.starts_with("https://") {
            return Err(UpdateError::BadList(format!("not https: {}", file.url)));
        }
        let new = tempfile::Builder::new()
            .prefix(NEW)
            .tempdir_in(&self.lib)
            .map_err(io(&format!("write in {}", self.lib.display())))?;
        let packed = new.path().join("slate.tar.gz");
        download(&file.url, &packed, runner)?;
        let bytes = std::fs::read(&packed).map_err(io("read the download"))?;
        verify(&bytes, &file.signature, &source.key, version)?;
        drop(bytes);

        let broken = |why: String| UpdateError::Broken { version, why };
        let unpacked = runner
            .run("tar", &["-xzf", "slate.tar.gz"], new.path())
            .map_err(broken)?;
        if !unpacked.ok() {
            return Err(broken(unpacked.stderr.trim().to_string()));
        }
        let fresh = new.path().join("slate");
        let program = fresh.join("slate").display().to_string();
        let said = runner
            .run(&program, &["--version"], new.path())
            .map_err(broken)?;
        if !said.ok() || said.stdout.trim() != format!("slate {version}") {
            let Ran { stdout, stderr, .. } = said;
            return Err(broken(format!("it says `{}`", (stdout + &stderr).trim())));
        }
        swap(&fresh, &self.dir(), &new.path().join("old"))
            .map_err(io(&format!("replace {}", self.dir().display())))
    }

    /// What an update that was killed left.
    fn clear_left(&self) {
        let Ok(entries) = std::fs::read_dir(&self.lib) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with(NEW) && name != LOCK {
                // Only rubbish: a next update tries again.
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Whether an automatic look for an update is due.
pub fn auto_due(dirs: &Dirs, now: i64) -> bool {
    let last = std::fs::read_to_string(looked_file(dirs));
    due(last.ok().and_then(|t| t.trim().parse().ok()), now)
}

/// When the last automatic look was: `<cache root>/.update-looked`.
fn looked_file(dirs: &Dirs) -> PathBuf {
    dirs.cache_root().join(".update-looked")
}

/// Puts the folder `new` at `place`, which goes to `old` (or `new`): in one
/// step where the system can, so there is no moment without a slate.
fn swap(new: &Path, place: &Path, old: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        if renameat_with(CWD, new, CWD, place, RenameFlags::EXCHANGE).is_ok() {
            return Ok(());
        }
    }
    std::fs::rename(place, old)?;
    std::fs::rename(new, place).inspect_err(|_| {
        // The error to tell is the first one.
        let _ = std::fs::rename(old, place);
    })
}

/// Downloads `url` to the file `to`, with `curl` or else `wget`.
fn download(url: &str, to: &Path, runner: &dyn CommandRunner) -> Result<(), UpdateError> {
    let failed = |why: &str| UpdateError::Unreachable {
        url: url.to_string(),
        why: why.trim().to_string(),
    };
    let file = to.display().to_string();
    let cwd = to.parent().unwrap_or(Path::new("/"));
    let mut curl = vec!["-fsSL", "--connect-timeout", "20", "--max-time", "900"];
    if url.starts_with("https://") {
        // Not even a redirect leaves https.
        curl.extend(["--proto", "=https"]);
    }
    curl.extend(["-o", &file, "--", url]);
    let wget = ["-q", "-T", "20", "-t", "2", "-O", &file, "--", url];
    let ran = match runner.run("curl", &curl, cwd) {
        Ok(ran) => ran,
        Err(_) => runner
            .run("wget", &wget, cwd)
            .map_err(|_| failed("neither curl nor wget is installed"))?,
    };
    match (ran.ok(), ran.stderr.trim()) {
        (true, _) => Ok(()),
        // `wget -q` says nothing.
        (false, "") => Err(failed("no answer, or no such file")),
        (false, why) => Err(failed(why)),
    }
}

fn io(what: &str) -> impl Fn(std::io::Error) -> UpdateError {
    move |e| UpdateError::Io(format!("can't {what}: {e}"))
}

//! Pages: read, write and exact-replace edit of the markdown files in a Space.
//!
//! Every operation takes the Page's **address** as a string: a Space-relative
//! path (`plans/TICK-002.md`), a Page UID (`k3f9x2qa`) or a `slate://` link
//! to a Page in this Space (see `links`).

use std::path::PathBuf;

use crate::durable::{self, Folder};
use crate::format::Document;
use crate::spaces::Space;

mod put;
pub(crate) use put::{TURN_WAIT, take_turn};

/// How often an edit starts over when the Page changes under it.
const EDIT_TRIES: usize = 5;

/// A Page as read: its path and its text.
#[derive(Debug, Clone)]
pub struct Page {
    path: PagePath,
    document: Document,
}

impl Page {
    /// The Space-relative path, e.g. `plans/TICK-002.md`.
    pub fn path(&self) -> &str {
        self.path.as_str()
    }

    /// The Page's name: its path without `.md`.
    pub fn name(&self) -> &str {
        self.path.name()
    }

    pub fn text(&self) -> &str {
        self.document.as_str()
    }

    /// The Page UID (frontmatter `uid:`), if it has one.
    pub fn uid(&self) -> Option<String> {
        crate::links::uid_of(&self.document)
    }

    /// The parsed Page, for reading its frontmatter.
    pub fn document(&self) -> &Document {
        &self.document
    }
}

/// A checked Space-relative Page path: `/`-separated, ends in `.md`, no `..`,
/// `.`, empty or hidden parts, not absolute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagePath(String);

impl PagePath {
    pub fn parse(path: &str) -> Result<Self, PageError> {
        let reject = |problem: &str| PageError::BadPath {
            path: path.to_string(),
            problem: problem.to_string(),
        };
        if path.starts_with('/') {
            return Err(reject("Space-relative paths don't start with `/`"));
        }
        if path.contains('\\') {
            return Err(reject("use `/` between folders, not `\\`"));
        }
        for part in path.split('/') {
            match part {
                ".." => return Err(reject("paths can't contain `..`")),
                "." => return Err(reject("paths can't contain `.` parts")),
                "" if path.ends_with(".md") => {
                    return Err(reject("paths can't have empty parts (`//`)"));
                }
                _ if part.starts_with('.') => {
                    return Err(reject("hidden files and folders aren't Pages"));
                }
                _ => {}
            }
        }
        let name = path.strip_suffix(".md").unwrap_or("");
        if name.is_empty() || name.ends_with('/') {
            return Err(reject(
                "a Page path must end in `.md`, e.g. `notes/idea.md`",
            ));
        }
        Ok(Self(path.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The path without `.md`.
    pub fn name(&self) -> &str {
        self.0.strip_suffix(".md").unwrap_or(&self.0)
    }
}

/// Who made a write, kept for History.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Author {
    /// The person, in the app.
    User,
    /// An agent, by name (the MCP client's name, e.g. `claude-code`).
    Agent(String),
    /// slate itself (e.g. adding a Page UID or a Done date).
    Slate,
}

/// A write that happened: which Page, who made it, and whether it created
/// the Page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    space: String,
    path: PagePath,
    by: Author,
    created: bool,
    before: Option<String>,
    text: String,
}

impl Written {
    /// A Page moved, folder and all, to `path`, where it holds `text`.
    pub(crate) fn moved(space: &str, path: PagePath, by: Author, text: String) -> Self {
        Self {
            space: space.to_string(),
            path,
            by,
            created: true,
            before: None,
            text,
        }
    }

    /// The Page at `path` now holds `text`, put there by git for slate.
    pub(crate) fn landed(space: &Space, path: PagePath, text: String) -> Self {
        Self {
            space: space.name().to_string(),
            path,
            by: Author::Slate,
            created: false,
            before: None,
            text,
        }
    }

    pub fn space(&self) -> &str {
        &self.space
    }

    pub fn path(&self) -> &str {
        self.path.as_str()
    }

    pub fn by(&self) -> &Author {
        &self.by
    }

    /// The Page's text before this write; `None` for a new Page (or one
    /// that wasn't text).
    pub fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    /// True when the write made a new Page.
    pub fn created(&self) -> bool {
        self.created
    }

    /// The Page's whole text as written (with any `uid:` slate kept).
    pub fn text(&self) -> &str {
        &self.text
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PageError {
    #[error("`{path}` isn't a Page path: {problem}")]
    BadPath { path: String, problem: String },
    #[error("no Page `{page}` in Space `{space}`")]
    NotFound { space: String, page: String },
    #[error(
        "the text to replace isn't in `{page}` (Space `{space}`); \
         it must match the Page exactly, including whitespace"
    )]
    EditNotFound { space: String, page: String },
    #[error(
        "the text to replace is in `{page}` (Space `{space}`) {times} times; \
         include more of the surrounding text so it matches once"
    )]
    EditAmbiguous {
        space: String,
        page: String,
        times: usize,
    },
    #[error(
        "`{page}` has uid `{uid}`, and a Page UID never changes; \
         write it with `uid: {uid}`, or leave `uid:` out and slate keeps it"
    )]
    UidChanged { page: String, uid: String },
    #[error(
        "this edit changes the `uid: {uid}` of `{page}`, and a Page UID \
         never changes; leave that line as it is"
    )]
    UidEdited { page: String, uid: String },
    #[error("the text to replace is empty; give text that is in `{page}` exactly once")]
    EmptyEdit { page: String },
    #[error("there is already a Page `{page}` in Space `{space}`")]
    PageExists { space: String, page: String },
    #[error("there is already a folder `{folder}` in Space `{space}`")]
    FolderExists { space: String, folder: String },
    #[error("can't change `{page}` in Space `{space}`: {source}")]
    Files {
        space: String,
        page: String,
        source: std::io::Error,
    },
    #[error("`{page}` in Space `{space}` changed on disk since it was read; nothing was written")]
    ChangedOnDisk {
        space: String,
        page: String,
        /// The Page's text on disk now.
        disk: String,
    },
    #[error("can't write `{page}` in Space `{space}`: {source}")]
    Write {
        space: String,
        page: String,
        source: std::io::Error,
    },
    #[error("can't read `{page}` in Space `{space}`: {source}")]
    Read {
        space: String,
        page: String,
        source: std::io::Error,
    },
    #[error(
        "`{page}` leads outside Space `{space}` (through a symlink); \
         slate only reads and writes inside the Space folder"
    )]
    OutsideSpace { space: String, page: String },
    #[error("Space `{space}` folder `{}` doesn't exist", path.display())]
    NoSpaceFolder { space: String, path: PathBuf },
    #[error(transparent)]
    BadLink(#[from] crate::links::LinkError),
    #[error(transparent)]
    Space(#[from] crate::spaces::SpacesError),
    #[error(
        "`{link}` is a link to Space `{link_space}`, not `{space}`; leave out `space` or give `{link_space}`"
    )]
    OtherSpace {
        link: String,
        link_space: String,
        space: String,
    },
    #[error("no Page has uid `{uid}` in {}", spaces_phrase(spaces))]
    UidNotFound { uid: String, spaces: Vec<String> },
    #[error(
        "uid `{uid}` is on more than one Page ({}), so the link is ambiguous; \
         give the Page's path, or change one Page's `uid:`",
        pages.join(", ")
    )]
    DuplicateUid { uid: String, pages: Vec<String> },
    #[error("can't list the Pages of Space `{space}`: {source}")]
    List {
        space: String,
        source: std::io::Error,
    },
}

fn spaces_phrase(spaces: &[String]) -> String {
    match spaces {
        [one] => format!("Space `{one}`"),
        many => format!("any Space ({})", many.join(", ")),
    }
}

impl Space {
    /// Reads the Page at `address` (see the module docs).
    pub fn read(&self, address: &str) -> Result<Page, PageError> {
        let path = self.locate(address)?;
        let file = self.file(&path)?;
        match std::fs::read_to_string(&file) {
            Ok(text) => Ok(Page {
                path,
                document: Document::parse(text),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(PageError::NotFound {
                space: self.name().to_string(),
                page: path.0,
            }),
            Err(source) => Err(PageError::Read {
                space: self.name().to_string(),
                page: path.0,
                source,
            }),
        }
    }

    /// The Space-relative paths of every Page in the Space, sorted (hidden
    /// files and folders, and symlinks out of the Space, are skipped).
    pub fn pages(&self) -> Result<Vec<String>, PageError> {
        self.root()?;
        self.page_paths("").map_err(|source| PageError::List {
            space: self.name().to_string(),
            source,
        })
    }

    /// Writes `text` as the whole Page at `address`, creating it (and its
    /// folders) if needed. The file is replaced atomically. A Page's `uid:`
    /// never changes: if `text` leaves it out, it is kept (added as the last
    /// frontmatter key); a different one is refused.
    pub fn write(&self, address: &str, text: &str, by: Author) -> Result<Written, PageError> {
        self.replace(self.locate(address)?, None, text, by)
    }

    /// `write`, with the text the Page must still read, if any.
    fn replace(
        &self,
        path: PagePath,
        base: Option<&str>,
        text: &str,
        by: Author,
    ) -> Result<Written, PageError> {
        let created = !self.file(&path)?.exists();
        let mut new = Document::parse(text);
        let old = match self.read(path.as_str()) {
            Ok(page) => Some(page),
            // A Page that isn't there, or isn't UTF-8 text, has no uid to keep.
            Err(PageError::NotFound { .. }) => None,
            Err(PageError::Read { .. }) if base.is_none() => None,
            Err(e) => return Err(e),
        };
        if let (Some(page), Some(base)) = (&old, base)
            && page.text() != base
        {
            return Err(PageError::ChangedOnDisk {
                space: self.name().to_string(),
                page: path.0,
                disk: page.text().to_string(),
            });
        }
        if let Some(uid) = old.as_ref().and_then(Page::uid) {
            match crate::links::uid_of(&new) {
                None => new.set("uid", &uid),
                Some(given) if given == uid => {}
                Some(_) => {
                    return Err(PageError::UidChanged { page: path.0, uid });
                }
            }
        }
        self.put(&path, base, new.as_str())?;
        Ok(Written {
            space: self.name().to_string(),
            path,
            by,
            created,
            before: old.map(|page| page.document.into_string()),
            text: new.as_str().to_string(),
        })
    }

    /// `write`, only if the Page on disk still reads `base` (the text the
    /// new one was made from), so a change made outside meanwhile is never
    /// written over: then it is refused with `ChangedOnDisk`, which carries
    /// the disk's text. A Page that is gone is written again.
    pub fn write_over(
        &self,
        address: &str,
        base: &str,
        text: &str,
        by: Author,
    ) -> Result<Written, PageError> {
        self.replace(self.locate(address)?, Some(base), text, by)
    }

    /// Replaces `old` with `new` in the Page at `address`. `old` must be in
    /// the Page exactly once; otherwise nothing changes. On a `\r\n` Page,
    /// `\n` line breaks in `old` and `new` are taken as `\r\n`. An edit
    /// that changes or removes the Page's `uid:` is refused. A Page that
    /// changes meanwhile is read and edited again.
    pub fn edit(
        &self,
        address: &str,
        old: &str,
        new: &str,
        by: Author,
    ) -> Result<Written, PageError> {
        let mut tries = 1;
        loop {
            match self.edit_once(address, old, new, by.clone()) {
                Err(PageError::ChangedOnDisk { .. }) if tries < EDIT_TRIES => tries += 1,
                done => return done,
            }
        }
    }

    fn edit_once(
        &self,
        address: &str,
        old: &str,
        new: &str,
        by: Author,
    ) -> Result<Written, PageError> {
        let page = self.read(address)?;
        if old.is_empty() {
            return Err(PageError::EmptyEdit { page: page.path.0 });
        }
        let text = page.text();
        let (old, new) = if !text.contains(old) && text.contains("\r\n") && !old.contains('\r') {
            (old.replace('\n', "\r\n"), new.replace('\n', "\r\n"))
        } else {
            (old.to_string(), new.to_string())
        };
        match occurrences(text, &old) {
            1 => {}
            0 => {
                return Err(PageError::EditNotFound {
                    space: self.name().to_string(),
                    page: page.path.0,
                });
            }
            times => {
                return Err(PageError::EditAmbiguous {
                    space: self.name().to_string(),
                    page: page.path.0,
                    times,
                });
            }
        }
        let edited = text.replacen(&old, &new, 1);
        if let Some(uid) = page.uid()
            && crate::links::uid_of(&Document::parse(edited.as_str())).as_ref() != Some(&uid)
        {
            return Err(PageError::UidEdited {
                page: page.path.0,
                uid,
            });
        }
        self.save(page.path(), page.text(), &edited, by)
    }

    /// Makes a new Page at `path` holding `text` (and any folders it needs).
    /// A Page already there is never written over: that is `PageExists`.
    pub fn create_page(&self, path: &str, text: &str, by: Author) -> Result<Written, PageError> {
        let path = PagePath::parse(path)?;
        let file = self.file(&path)?;
        let exists = || PageError::PageExists {
            space: self.name().to_string(),
            page: path.0.clone(),
        };
        if file.exists() {
            return Err(exists());
        }
        let write = || -> std::io::Result<()> {
            let dir = file
                .parent()
                .expect("a Page file is inside the Space folder");
            let folder = Folder::make(dir)?;
            let file_name = file.file_name().expect("a Page path ends in a file name");
            crate::watcher::writing(self, path.as_str(), text);
            crate::spaces::create_atomically(dir, &file_name.to_string_lossy(), text)?;
            folder.sync();
            Ok(())
        };
        match write() {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(exists()),
            Err(source) => {
                return Err(PageError::Write {
                    space: self.name().to_string(),
                    page: path.0.clone(),
                    source,
                });
            }
        }
        Ok(Written {
            space: self.name().to_string(),
            path,
            by,
            created: true,
            before: None,
            text: text.to_string(),
        })
    }

    /// Renames or moves the Page at `from` (any address) to the path `to`,
    /// making `to`'s folders. Its text, and so its `uid:`, is unchanged. A
    /// Page at `to` is never written over (`PageExists`). Returns the
    /// Page as written at `to`.
    pub fn move_page(&self, from: &str, to: &str, by: Author) -> Result<Written, PageError> {
        let page = self.read(from)?;
        let source = self.file(&page.path)?;
        let target_path = PagePath::parse(to)?;
        let target = self.file(&target_path)?;
        let exists = || PageError::PageExists {
            space: self.name().to_string(),
            page: target_path.0.clone(),
        };
        if target.exists() {
            return Err(exists());
        }
        // A link, then the old name removed: a Page made at `to` meanwhile
        // (even by a racing move) is never replaced, unlike a rename.
        let moved = || -> std::io::Result<()> {
            let folder = Folder::make(target.parent().expect("a Page file is in a folder"))?;
            crate::watcher::writing(self, target_path.as_str(), page.text());
            crate::watcher::removing(self, page.path());
            // Else a save between the two would go with the old name.
            let _turn = self.turn()?;
            std::fs::hard_link(&source, &target)?;
            if let Err(e) = std::fs::remove_file(&source) {
                let _ = std::fs::remove_file(&target);
                return Err(e);
            }
            // The text was on the disk already; its new name goes first.
            folder.sync();
            durable::sync_folder(source.parent().expect("a Page file is in a folder"));
            Ok(())
        };
        match moved() {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(exists()),
            Err(source) => {
                return Err(PageError::Files {
                    space: self.name().to_string(),
                    page: page.path.0.clone(),
                    source,
                });
            }
        }
        Ok(Written {
            space: self.name().to_string(),
            path: target_path,
            by,
            created: true,
            before: None,
            text: page.text().to_string(),
        })
    }

    /// Deletes the Page at `address` (its file; the folder stays).
    pub fn delete_page(&self, address: &str) -> Result<PagePath, PageError> {
        self.delete(address, None)
    }

    /// [`Self::delete_page`], only if the Page still reads `base`, the text
    /// a copy of it was made from; else `ChangedOnDisk`.
    pub(crate) fn delete_page_over(
        &self,
        address: &str,
        base: &str,
    ) -> Result<PagePath, PageError> {
        self.delete(address, Some(base))
    }

    fn delete(&self, address: &str, base: Option<&str>) -> Result<PagePath, PageError> {
        let path = self.locate(address)?;
        let file = self.file(&path)?;
        let _turn = self.turn().map_err(|source| PageError::Files {
            space: self.name().to_string(),
            page: path.0.clone(),
            source,
        })?;
        if let Some(base) = base {
            let now = self.read(path.as_str())?;
            if now.text() != base {
                return Err(PageError::ChangedOnDisk {
                    space: self.name().to_string(),
                    page: path.0,
                    disk: now.text().to_string(),
                });
            }
        }
        crate::watcher::removing(self, path.as_str());
        match std::fs::remove_file(&file) {
            Ok(()) => Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(PageError::NotFound {
                space: self.name().to_string(),
                page: path.0,
            }),
            Err(source) => Err(PageError::Files {
                space: self.name().to_string(),
                page: path.0,
                source,
            }),
        }
    }

    /// Makes the folder `folder` (Space-relative, e.g. `plans/v2`) and any
    /// folders above it. One already there is `FolderExists`.
    pub fn create_folder(&self, folder: &str) -> Result<(), PageError> {
        let folder = folder_path(folder)?;
        let dir = self.path().join(&folder);
        let root = self.root()?;
        let existing = dir.ancestors().find(|p| p.exists()).unwrap_or(self.path());
        if !existing
            .canonicalize()
            .is_ok_and(|real| real.starts_with(&root))
        {
            return Err(PageError::OutsideSpace {
                space: self.name().to_string(),
                page: folder,
            });
        }
        if dir.exists() {
            return Err(PageError::FolderExists {
                space: self.name().to_string(),
                folder,
            });
        }
        std::fs::create_dir_all(&dir).map_err(|source| PageError::Files {
            space: self.name().to_string(),
            page: folder,
            source,
        })
    }

    /// The Space-relative paths of every folder in the Space, sorted,
    /// empty ones included (hidden and symlinked folders are skipped).
    pub fn folders(&self) -> Result<Vec<String>, PageError> {
        self.root()?;
        let mut out = Vec::new();
        folders_in(self.path(), "", &mut out).map_err(|source| PageError::List {
            space: self.name().to_string(),
            source,
        })?;
        out.sort();
        Ok(out)
    }

    /// Writes `text` as the whole existing Page at `path`, for edits made
    /// by other modules (Cards, grill rounds) to `base`, the text they
    /// read: refused with `ChangedOnDisk` if the Page no longer reads it.
    pub(crate) fn save(
        &self,
        path: &str,
        base: &str,
        text: &str,
        by: Author,
    ) -> Result<Written, PageError> {
        let path = PagePath::parse(path)?;
        self.put(&path, Some(base), text)?;
        Ok(Written {
            space: self.name().to_string(),
            path,
            by,
            created: false,
            before: Some(base.to_string()),
            text: text.to_string(),
        })
    }

    /// The Space-relative paths of the `.md` files in `folder` (`""` for
    /// the whole Space) and below, sorted, skipping hidden names, symlinked
    /// folders and symlinks that lead outside the Space.
    pub(crate) fn page_paths(&self, folder: &str) -> std::io::Result<Vec<String>> {
        let mut out = Vec::new();
        let root = self.path().canonicalize()?;
        if self.path().join(folder).canonicalize()?.starts_with(&root) {
            walk(self.path(), &root, folder, &mut out)?;
        }
        Ok(out)
    }

    /// The file for `path`, checked to stay inside the Space folder: the
    /// deepest part of it that exists (the file, or the folder a new file
    /// goes in), with symlinks followed, must be inside the Space folder.
    fn file(&self, path: &PagePath) -> Result<PathBuf, PageError> {
        self.inside(path.as_str())
    }

    /// The file for the checked Space-relative path `path` (a Page or
    /// another file, such as an image), held to the same rule as `file`.
    pub(crate) fn inside(&self, path: &str) -> Result<PathBuf, PageError> {
        let root = self.root()?;
        let file = self.path().join(path);
        let existing = file.ancestors().find(|p| p.exists()).unwrap_or(self.path());
        let inside = existing
            .canonicalize()
            .is_ok_and(|real| real.starts_with(&root));
        if !inside {
            return Err(PageError::OutsideSpace {
                space: self.name().to_string(),
                page: path.to_string(),
            });
        }
        Ok(file)
    }

    /// The Space folder with symlinks resolved; an error if it doesn't exist.
    fn root(&self) -> Result<PathBuf, PageError> {
        self.path()
            .canonicalize()
            .ok()
            .filter(|root| root.is_dir())
            .ok_or_else(|| PageError::NoSpaceFolder {
                space: self.name().to_string(),
                path: self.path().to_path_buf(),
            })
    }
}

/// Collects the Space-relative paths of the `.md` files under `space/prefix`,
/// sorted, skipping hidden names, symlinked folders, dangling symlinks and
/// symlinks whose target isn't inside `root` (the Space folder with
/// symlinks resolved).
fn walk(
    space: &std::path::Path,
    root: &std::path::Path,
    prefix: &str,
    out: &mut Vec<String>,
) -> std::io::Result<()> {
    // Entries that can't be read (a dangling symlink, a file removed
    // mid-walk) are skipped, so one bad entry doesn't hide the Space.
    let mut entries: Vec<_> = std::fs::read_dir(space.join(prefix))?
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with('.') {
            continue;
        }
        let path = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            walk(space, root, &path, out)?;
        } else if name.ends_with(".md")
            && let Ok(target) = entry.path().canonicalize()
            && target.starts_with(root)
            && target.is_file()
        {
            out.push(path);
        }
    }
    Ok(())
}

/// A checked Space-relative folder path (the rules of `PagePath`, without
/// the `.md`), with any trailing `/` dropped.
fn folder_path(folder: &str) -> Result<String, PageError> {
    let reject = |problem: &str| PageError::BadPath {
        path: folder.to_string(),
        problem: problem.to_string(),
    };
    let trimmed = folder.strip_suffix('/').unwrap_or(folder);
    if trimmed.is_empty() {
        return Err(reject("give the folder a name"));
    }
    if trimmed.starts_with('/') {
        return Err(reject("Space-relative paths don't start with `/`"));
    }
    if trimmed.contains('\\') {
        return Err(reject("use `/` between folders, not `\\`"));
    }
    for part in trimmed.split('/') {
        match part {
            ".." => return Err(reject("paths can't contain `..`")),
            "." => return Err(reject("paths can't contain `.` parts")),
            "" => return Err(reject("paths can't have empty parts (`//`)")),
            _ if part.starts_with('.') => {
                return Err(reject("hidden folders aren't shown in slate"));
            }
            _ => {}
        }
    }
    Ok(trimmed.to_string())
}

/// Collects the Space-relative paths of the folders under `space/prefix`,
/// skipping hidden names and symlinks, and a folder whose Pages are gone and
/// that only slate's own `.slate` still keeps.
fn folders_in(space: &std::path::Path, prefix: &str, out: &mut Vec<String>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(space.join(prefix))?.filter_map(Result::ok) {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with('.') || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let path = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        };
        if only_slates(&entry.path()) {
            continue;
        }
        folders_in(space, &path, out)?;
        out.push(path);
    }
    Ok(())
}

/// Whether `folder` holds `.slate` and nothing else.
fn only_slates(folder: &std::path::Path) -> bool {
    let mut names = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|e| Some(e.ok()?.file_name()));
    names.next().is_some_and(|name| name == ".slate") && names.next().is_none()
}

/// How many times `needle` starts in `text`, counting overlapping matches.
fn occurrences(text: &str, needle: &str) -> usize {
    let step = needle.chars().next().map_or(1, char::len_utf8);
    let mut count = 0;
    let mut from = 0;
    while let Some(i) = text[from..].find(needle) {
        count += 1;
        from += i + step;
    }
    count
}

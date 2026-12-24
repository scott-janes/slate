//! Pages: read, write and exact-replace edit of the markdown files in a Space.
//!
//! Every operation takes the Page's **address** as a string. Today an address
//! is a Space-relative path (`plans/TICK-002.md`); `slate://` links resolve
//! through the same argument later, so callers won't change.

use std::path::PathBuf;

use crate::format::Document;
use crate::spaces::Space;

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

    /// The parsed Page, for reading its frontmatter.
    pub fn frontmatter(&self) -> &Document {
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

#[derive(Debug, thiserror::Error)]
pub enum PageError {
    #[error("`{path}` isn't a Page path: {problem}")]
    BadPath { path: String, problem: String },
    #[error("no Page `{page}` in Space `{space}`")]
    NotFound { space: String, page: String },
    #[error("can't read `{page}` in Space `{space}`: {source}")]
    Read {
        space: String,
        page: String,
        source: std::io::Error,
    },
}

impl Space {
    /// Reads the Page at `address` (see the module docs).
    pub fn read(&self, address: &str) -> Result<Page, PageError> {
        let path = PagePath::parse(address)?;
        let file = self.file(&path);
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

    fn file(&self, path: &PagePath) -> PathBuf {
        self.path().join(path.as_str())
    }
}

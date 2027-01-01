//! `slate://` links (see "slate:// links" in `docs/space-format/links.md`):
//! parsing, building, Page UIDs, and finding the Page an address names.

use std::fmt;

use crate::format::Document;
use crate::pages::{Author, PageError, PagePath, Written};
use crate::spaces::{Space, Spaces, is_valid_name};

const FORMS: &str =
    "use slate://<space>/page/<uid>, slate://page/<uid> or slate://<space>/open/<path>";

/// A parsed `slate://` link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// `slate://<space>/page/<uid>`, or `slate://page/<uid>` (`space: None`,
    /// search every Space).
    Page { space: Option<String>, uid: String },
    /// `slate://<space>/open/<path>`: `path` is the Page name, decoded and
    /// without `.md`.
    Open { space: String, path: String },
}

#[derive(Debug, thiserror::Error)]
#[error("`{link}` isn't a slate link: {problem}; {FORMS}")]
pub struct LinkError {
    pub link: String,
    pub problem: String,
}

impl Link {
    /// The stable link to the Page with `uid` in `space`.
    pub fn page(space: &str, uid: &str) -> Self {
        Self::Page {
            space: Some(space.to_string()),
            uid: uid.to_string(),
        }
    }

    /// The path link to the Page at `path` (a trailing `.md` is dropped).
    pub fn open(space: &str, path: &str) -> Self {
        Self::Open {
            space: space.to_string(),
            path: path.strip_suffix(".md").unwrap_or(path).to_string(),
        }
    }

    /// The Space the link names; `None` for `slate://page/<uid>`.
    pub fn space(&self) -> Option<&str> {
        match self {
            Self::Page { space, .. } => space.as_deref(),
            Self::Open { space, .. } => Some(space),
        }
    }

    pub fn parse(link: &str) -> Result<Self, LinkError> {
        let fail = |problem: &str| LinkError {
            link: link.to_string(),
            problem: problem.to_string(),
        };
        let rest = link
            .strip_prefix("slate://")
            .ok_or_else(|| fail("it doesn't start with `slate://`"))?;
        if let Some(uid) = rest.strip_prefix("page/") {
            return Ok(Self::Page {
                space: None,
                uid: parse_uid(uid).map_err(fail)?,
            });
        }
        let (space, rest) = rest
            .split_once('/')
            .ok_or_else(|| fail("it has no `/page/` or `/open/` part"))?;
        if !is_valid_name(space) {
            return Err(fail(&format!("`{space}` isn't a valid Space name")));
        }
        if let Some(uid) = rest.strip_prefix("page/") {
            Ok(Self::Page {
                space: Some(space.to_string()),
                uid: parse_uid(uid).map_err(fail)?,
            })
        } else if let Some(path) = rest.strip_prefix("open/") {
            let path = path
                .split('/')
                .map(decode)
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| fail("its path has a bad `%` escape"))?
                .join("/");
            let path = path.strip_suffix(".md").unwrap_or(&path);
            if path.is_empty() {
                return Err(fail("its path is empty"));
            }
            Ok(Self::Open {
                space: space.to_string(),
                path: path.to_string(),
            })
        } else {
            Err(fail("it has no `/page/` or `/open/` part"))
        }
    }
}

fn parse_uid(uid: &str) -> Result<String, &'static str> {
    if uid.is_empty() {
        Err("its uid is empty")
    } else if uid.contains('/') {
        Err("a uid has no `/`")
    } else {
        Ok(uid.to_string())
    }
}

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Page {
                space: Some(space),
                uid,
            } => write!(f, "slate://{space}/page/{uid}"),
            Self::Page { space: None, uid } => write!(f, "slate://page/{uid}"),
            Self::Open { space, path } => {
                let path: Vec<String> = path.split('/').map(encode).collect();
                write!(f, "slate://{space}/open/{}", path.join("/"))
            }
        }
    }
}

/// Percent-encodes everything but unreserved URL characters.
pub(crate) fn encode(segment: &str) -> String {
    segment
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn decode(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = segment.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Where new Page UIDs come from. Injected so tests can fix them.
pub trait UidSource {
    /// A candidate UID: 8 characters from `0-9a-z`.
    fn next_uid(&mut self) -> String;
}

/// Random UIDs, for the app and `slate mcp`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RandomUids;

impl UidSource for RandomUids {
    fn next_uid(&mut self) -> String {
        use std::hash::{BuildHasher, RandomState};
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let mut n = RandomState::new().hash_one(COUNTER.fetch_add(1, Ordering::Relaxed));
        (0..8)
            .map(|_| {
                let digit = (n % 36) as u32;
                n /= 36;
                char::from_digit(digit, 36).expect("a base-36 digit")
            })
            .collect()
    }
}

/// A bare Page UID as an address: 8 characters from `0-9a-z`.
fn is_uid(address: &str) -> bool {
    address.len() == 8
        && address
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
}

/// The result of [`Space::ensure_uid`].
#[derive(Debug, Clone)]
pub struct EnsuredUid {
    pub uid: String,
    /// `slate://<space>/page/<uid>`.
    pub link: Link,
    /// The Page's Space-relative path.
    pub path: String,
    /// True when this call added the `uid:` (false: it already had one).
    pub added: bool,
    /// The write that added the `uid:`, attributed to the caller's author.
    pub written: Option<Written>,
}

impl Space {
    /// Turns a Page address (path, bare UID, or `slate://` link to this
    /// Space) into the Page's path. UIDs are looked up in this Space.
    pub fn locate(&self, address: &str) -> Result<PagePath, PageError> {
        if address.starts_with("slate://") {
            let link = Link::parse(address)?;
            if let Some(link_space) = link.space().filter(|s| *s != self.name()) {
                return Err(PageError::OtherSpace {
                    link: address.to_string(),
                    link_space: link_space.to_string(),
                    space: self.name().to_string(),
                });
            }
            match &link {
                Link::Page { uid, .. } => self.only_page_with_uid(uid),
                Link::Open { path, .. } => PagePath::parse(&format!("{path}.md")),
            }
        } else if is_uid(address) {
            // A UID no Page has is the Page of that name, there or not (so
            // a new Page can be written at `scratch1`).
            match self.only_page_with_uid(address) {
                Err(PageError::UidNotFound { .. }) => page_path(address),
                found => found,
            }
        } else {
            page_path(address)
        }
    }

    /// Gives the Page at `address` a UID if it has none, keeping any it has,
    /// and returns it with the Page's stable link. A new UID is unique in
    /// the Space and added as the last frontmatter key (see "Page UIDs" in
    /// `docs/space-format/pages.md`).
    pub fn ensure_uid(
        &self,
        address: &str,
        uids: &mut dyn UidSource,
        by: Author,
    ) -> Result<EnsuredUid, PageError> {
        let page = self.read(address)?;
        let ensured = |uid: String, written: Option<Written>| EnsuredUid {
            link: Link::page(self.name(), &uid),
            path: page.path().to_string(),
            uid,
            added: written.is_some(),
            written,
        };
        if let Some(uid) = page.uid() {
            return Ok(ensured(uid, None));
        }
        let taken = self.uids()?;
        let uid = (0..100)
            .map(|_| uids.next_uid())
            .find(|uid| !taken.iter().any(|(_, t)| t == uid))
            .expect("a free UID within 100 tries");
        let mut doc = Document::parse(page.text());
        doc.set("uid", &uid);
        let written = self.save(page.path(), page.text(), doc.as_str(), by)?;
        Ok(ensured(uid, Some(written)))
    }

    fn only_page_with_uid(&self, uid: &str) -> Result<PagePath, PageError> {
        let mut found = self.pages_with_uid(uid)?;
        match found.len() {
            1 => Ok(found.remove(0)),
            0 => Err(PageError::UidNotFound {
                uid: uid.to_string(),
                spaces: vec![self.name().to_string()],
            }),
            _ => Err(PageError::DuplicateUid {
                uid: uid.to_string(),
                pages: found.iter().map(|p| format!("`{}`", p.as_str())).collect(),
            }),
        }
    }

    fn pages_with_uid(&self, uid: &str) -> Result<Vec<PagePath>, PageError> {
        Ok(self
            .uids()?
            .into_iter()
            .filter(|(_, u)| u == uid)
            .map(|(path, _)| path)
            .collect())
    }

    /// Every Page in the Space that has a UID, with it.
    fn uids(&self) -> Result<Vec<(PagePath, String)>, PageError> {
        let paths = self.page_paths("").map_err(|source| PageError::List {
            space: self.name().to_string(),
            source,
        })?;
        Ok(paths
            .into_iter()
            .filter_map(|path| {
                let text = std::fs::read_to_string(self.path().join(&path)).ok()?;
                let uid = uid_of(&Document::parse(text))?;
                Some((PagePath::parse(&path).ok()?, uid))
            })
            .collect())
    }
}

/// A Space-relative Page path, `.md` added when it is left out (as
/// `slate://<space>/open/<path>` links leave it out).
fn page_path(address: &str) -> Result<PagePath, PageError> {
    if address.ends_with(".md") || address.is_empty() || address.ends_with('/') {
        PagePath::parse(address)
    } else {
        PagePath::parse(&format!("{address}.md"))
    }
}

pub(crate) fn uid_of(doc: &Document) -> Option<String> {
    doc.value("uid").map(str::to_string)
}

impl Spaces {
    /// Finds the Space and path a Page address names. `space` is the
    /// caller's Space (`None`: the default). A link naming a Space uses
    /// that Space (and must agree with `space` if given); `slate://page/<uid>`
    /// or a bare UID without `space` searches every Space, default first.
    pub fn locate(
        &self,
        address: &str,
        space: Option<&str>,
    ) -> Result<(&Space, PagePath), PageError> {
        let link = if address.starts_with("slate://") {
            Some(Link::parse(address)?)
        } else {
            None
        };
        let link_space = link.as_ref().and_then(Link::space);
        if let (Some(link_space), Some(given)) = (link_space, space)
            && link_space != given
        {
            return Err(PageError::OtherSpace {
                link: address.to_string(),
                link_space: link_space.to_string(),
                space: given.to_string(),
            });
        }
        let any_space_uid = match &link {
            Some(Link::Page { space: None, uid }) => Some(uid.as_str()),
            None if is_uid(address) => Some(address),
            _ => None,
        };
        match (any_space_uid, space) {
            // A bare UID-shaped address no Page has as its uid is a Page
            // name (`scratch1`) in the default Space, there or not.
            (Some(uid), None) if link.is_none() => match self.search_uid(uid) {
                Err(PageError::UidNotFound { .. }) => {
                    let space = self.default_space();
                    Ok((space, page_path(address)?))
                }
                found => found,
            },
            (Some(uid), None) => self.search_uid(uid),
            _ => {
                let space = self.get(link_space.or(space))?;
                Ok((space, space.locate(address)?))
            }
        }
    }

    fn search_uid(&self, uid: &str) -> Result<(&Space, PagePath), PageError> {
        let default = self.default_space();
        let order = std::iter::once(default).chain(self.list().iter().filter(|s| *s != default));
        let mut found = Vec::new();
        for space in order.filter(|s| s.path().is_dir()) {
            for path in space.pages_with_uid(uid)? {
                found.push((space, path));
            }
        }
        match found.len() {
            1 => Ok(found.remove(0)),
            0 => Err(PageError::UidNotFound {
                uid: uid.to_string(),
                spaces: self.list().iter().map(|s| s.name().to_string()).collect(),
            }),
            _ => Err(PageError::DuplicateUid {
                uid: uid.to_string(),
                pages: found
                    .iter()
                    .map(|(s, p)| format!("`{}` in Space `{}`", p.as_str(), s.name()))
                    .collect(),
            }),
        }
    }
}

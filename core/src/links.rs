//! `slate://` links (see "slate:// links" in `docs/space-format.md`):
//! parsing and building. Resolving a link to a Page is in `pages`.

use std::fmt;

use crate::spaces::is_valid_name;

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
fn encode(segment: &str) -> String {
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

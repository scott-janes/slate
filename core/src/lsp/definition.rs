//! Where a server says a symbol is defined. What it answers may be anything,
//! so a place only counts when it is a file inside the checkout the server
//! was given: by its name, before the disk is looked at, and by where that
//! file really is, once links are followed.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use super::Position;

/// The most places of one answer that are looked at.
const MOST: usize = 20;

/// Where a symbol of a code review is defined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Definition {
    /// In a file of the repository, as it is at the review's last commit.
    Here {
        /// From the repository's root.
        path: String,
        /// From 1, and from 0 in UTF-16 units, as [`Position`].
        line: u32,
        column: u32,
        text: String,
        /// Whether that file's symbols can be asked about too.
        answers: bool,
    },
    /// Only in files that aren't part of it: the standard library, a
    /// dependency, something generated.
    Outside,
    /// The server names none (or has none yet).
    Unknown,
}

/// The places in a `textDocument/definition` result, in any of the shapes
/// the protocol allows: none, a `Location`, or several of those or of
/// `LocationLink`s.
pub fn places(result: &Value) -> Vec<(&str, Position)> {
    let many = match result {
        Value::Array(many) => many.as_slice(),
        one => std::slice::from_ref(one),
    };
    many.iter().filter_map(place).take(MOST).collect()
}

fn place(location: &Value) -> Option<(&str, Position)> {
    let (uri, range) = match location["targetUri"].as_str() {
        Some(uri) => (uri, &location["targetSelectionRange"]),
        None => (location["uri"].as_str()?, &location["range"]),
    };
    let number = |key: &str| u32::try_from(range["start"][key].as_u64()?).ok();
    let at = Position {
        line: number("line")?.saturating_add(1),
        column: number("character")?,
    };
    Some((uri, at))
}

/// The path, from the checkout's root with `/` between folders, of the file
/// `uri` names; `None` when that isn't a file inside it.
pub fn path_in(checkout: &Path, uri: &str) -> Option<String> {
    let file = file_of(uri)?;
    let real = checkout.canonicalize().ok()?;
    // By name first: nothing outside the checkout is even looked for.
    let inside = [checkout, &real]
        .into_iter()
        .find_map(|root| file.strip_prefix(plain(root)).ok())?;
    if !inside
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        return None;
    }
    let file = real.join(inside).canonicalize().ok()?;
    if !file.is_file() {
        return None;
    }
    let parts = file.strip_prefix(&real).ok()?.components();
    let parts: Option<Vec<&str>> = parts.map(|c| c.as_os_str().to_str()).collect();
    Some(parts?.join("/"))
}

/// The file a `file://` URI on this computer names; `None` for any other.
fn file_of(uri: &str) -> Option<PathBuf> {
    let scheme = uri.get(..7)?;
    if !scheme.eq_ignore_ascii_case("file://") || uri.contains(['?', '#']) {
        return None;
    }
    let rest = &uri[7..];
    let (host, path) = rest.split_at(rest.find('/')?);
    if !(host.is_empty() || host.eq_ignore_ascii_case("localhost")) {
        return None;
    }
    let path = decoded(path)?;
    // `//host/share` is another computer's on Windows.
    if path.starts_with("//") || path.chars().any(char::is_control) {
        return None;
    }
    if !cfg!(windows) {
        return Some(PathBuf::from(path));
    }
    // `/c:/a` is `C:\a`.
    let path = path[1..].replace('/', "\\");
    path.get(1..3)
        .is_some_and(|drive| drive == ":\\")
        .then(|| plain(Path::new(&path)))
}

/// `path` as paths are compared here: on Windows with a capital drive and
/// without the `\\?\` that `canonicalize` puts before it.
fn plain(path: &Path) -> PathBuf {
    if !cfg!(windows) {
        return path.to_path_buf();
    }
    let path = path.to_string_lossy().replace('/', "\\");
    let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
    match path.split_at_checked(1) {
        Some((drive, rest)) if rest.starts_with(':') => {
            PathBuf::from(drive.to_ascii_uppercase() + rest)
        }
        _ => PathBuf::from(path),
    }
}

/// `text` with its `%41`s as the bytes they are; `None` when one isn't
/// two hex digits, or they aren't UTF-8 together.
fn decoded(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let mut digit = || char::from(bytes.next()?).to_digit(16);
        let (high, low) = (digit()?, digit()?);
        out.push(u8::try_from(high * 16 + low).ok()?);
    }
    String::from_utf8(out).ok()
}

//! Wiki links and backlinks (see "Wiki links" and "Backlinks" in
//! `docs/space-format/links.md`): parsing `[[…]]` links out of a Page, and the
//! links graph of a Space, which answers "which Pages link here" and is
//! kept current from the watcher's batches.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::pages::PageError;
use crate::spaces::Space;
use crate::watcher::{Change, ChangeKind};

/// One `[[target]]`, `[[target#heading]]` or `[[target|text]]` link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WikiLink {
    /// The Page name it links to: Space-relative, without `.md`.
    pub target: String,
    /// The `#heading` part, if any (not part of finding the Page).
    pub heading: Option<String>,
    /// The text after `|`, shown instead of the target.
    pub text: Option<String>,
}

impl WikiLink {
    /// The linked Page's Space-relative path (`<target>.md`).
    pub fn path(&self) -> String {
        format!("{}.md", self.target)
    }
}

/// The wiki links in a Page's text, in order, outside code.
pub fn wiki_links(text: &str) -> Vec<WikiLink> {
    outside_code(text)
        .into_iter()
        .flat_map(|(_, line)| wiki_links_in(&line))
        .collect()
}

/// The wiki links on one line (already outside code).
fn wiki_links_in(line: &str) -> Vec<WikiLink> {
    let mut links = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else { break };
        let inner = &after[..end];
        rest = &after[end + 2..];
        if inner.contains('[') || inner.contains(']') {
            continue;
        }
        let (target, text) = match inner.split_once('|') {
            Some((target, text)) => (target, Some(text.trim().to_string())),
            None => (inner, None),
        };
        let (target, heading) = match target.split_once('#') {
            Some((target, heading)) => (target, Some(heading.trim().to_string())),
            None => (target, None),
        };
        let target = target.trim();
        let target = target.strip_suffix(".md").unwrap_or(target);
        if target.is_empty() {
            continue;
        }
        links.push(WikiLink {
            target: target.to_string(),
            heading: heading.filter(|h| !h.is_empty()),
            text: text.filter(|t| !t.is_empty()),
        });
    }
    links
}

/// The relative `.md` link destinations on one line (already outside code).
fn markdown_links_in(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find("](") {
        let after = &rest[start + 2..];
        let Some(end) = after.find(')') else { break };
        rest = &after[end + 1..];
        let dest = after[..end].trim();
        let dest = dest
            .strip_prefix('<')
            .and_then(|d| d.strip_suffix('>'))
            .unwrap_or_else(|| dest.split_whitespace().next().unwrap_or(""));
        let dest = dest.split('#').next().unwrap_or("");
        let scheme = dest
            .find(':')
            .is_some_and(|colon| !dest[..colon].contains('/'));
        if dest.is_empty() || dest.starts_with('/') || scheme || !dest.ends_with(".md") {
            continue;
        }
        if let Some(dest) = percent_decode(dest) {
            found.push(dest);
        }
    }
    found
}

pub(crate) fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `dest` relative to the folder of the Page at `from`, as a Space-relative
/// path; `None` if it leaves the Space.
pub(crate) fn resolve(from: &str, dest: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in dest.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The lines of `text` (1-based) outside fenced code blocks, each with its
/// inline code spans blanked out.
pub(crate) fn outside_code(text: &str) -> Vec<(usize, String)> {
    let mut lines = Vec::new();
    let mut fence: Option<String> = None;
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let marker: String = trimmed
            .chars()
            .take_while(|c| *c == '`' || *c == '~')
            .collect();
        let is_fence = indent <= 3
            && marker.len() >= 3
            && marker.chars().all(|c| c == marker.chars().next().unwrap());
        match &fence {
            Some(open) => {
                if is_fence
                    && marker.starts_with(open.as_str())
                    && trimmed[marker.len()..].trim().is_empty()
                {
                    fence = None;
                }
                continue;
            }
            None if is_fence => {
                fence = Some(marker);
                continue;
            }
            None => {}
        }
        lines.push((i + 1, blank_inline_code(line)));
    }
    lines
}

/// `line` with each inline code span (between matching backtick runs) replaced by spaces.
pub(crate) fn blank_inline_code(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('`') {
        out.push_str(&rest[..start]);
        let run = rest[start..].chars().take_while(|c| *c == '`').count();
        let ticks = &rest[start..start + run];
        let after = &rest[start + run..];
        match after.find(ticks) {
            Some(end) => {
                out.push_str(&" ".repeat(run * 2 + end));
                rest = &after[end + run..];
            }
            None => {
                out.push_str(ticks);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `line` with each link replaced by spaces, byte for byte: wiki links
/// (`[[…]]`), markdown links and images (`[text](dest)`, no `]` in the
/// text), autolinks (`<scheme://…>`) and bare `http(s)://` URLs. An
/// unmatched bracket stays.
pub(crate) fn blank_links(line: &str) -> String {
    let mut out = line.to_string();
    for find in LINK_FINDERS {
        let mut at = 0;
        while let Some((from, to)) = find(&out, at) {
            out.replace_range(from..to, &" ".repeat(to - from));
            at = to;
        }
    }
    out
}

/// Each finds, from a byte offset, the next link's span (see [`blank_links`]).
type FindLink = fn(&str, usize) -> Option<(usize, usize)>;

const LINK_FINDERS: [FindLink; 4] = [next_wiki, next_markdown, next_autolink, next_bare_url];

fn next_wiki(s: &str, at: usize) -> Option<(usize, usize)> {
    let start = s[at..].find("[[")? + at;
    let end = s[start + 2..].find("]]")? + start + 4;
    Some((start, end))
}

fn next_markdown(s: &str, mut at: usize) -> Option<(usize, usize)> {
    loop {
        let start = s[at..].find('[')? + at;
        let close = s[start + 1..].find(']')? + start + 1;
        if s[close + 1..].starts_with('(')
            && let Some(end) = s[close + 2..].find(')')
        {
            return Some((start, close + 2 + end + 1));
        }
        at = close;
    }
}

fn next_autolink(s: &str, mut at: usize) -> Option<(usize, usize)> {
    loop {
        let start = s[at..].find('<')? + at;
        let end = s[start..].find('>')? + start + 1;
        if s[start + 1..end - 1].contains("://") {
            return Some((start, end));
        }
        at = start + 1;
    }
}

fn next_bare_url(s: &str, at: usize) -> Option<(usize, usize)> {
    let start = ["http://", "https://"]
        .iter()
        .filter_map(|p| s[at..].find(p))
        .min()?
        + at;
    let end = s[start..]
        .find(char::is_whitespace)
        .map_or(s.len(), |e| e + start);
    Some((start, end))
}

/// A Page that links to another, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Backlink {
    /// The linking Page's Space-relative path.
    pub path: String,
    /// Its first `# ` heading, else its file name without `.md`.
    pub title: String,
    /// The 1-based line the link is on.
    pub line: usize,
    /// That line, trimmed, for context.
    pub text: String,
}

/// The Pages each Page links to (the paths of the targets) with the line,
/// for one Space. Built once, then kept current with [`LinksGraph::update`]
/// from the watcher's batches (slate's own writes included).
#[derive(Debug, Clone, Default)]
pub struct LinksGraph {
    /// By linking Page: (target path, line, line text).
    out: BTreeMap<String, Vec<(String, usize, String)>>,
    /// Each linking Page's title.
    titles: BTreeMap<String, String>,
}

impl LinksGraph {
    /// Reads every Page of `space`.
    pub fn build(space: &Space) -> Result<Self, PageError> {
        let mut graph = Self::default();
        for path in space.pages()? {
            graph.read(space, &path);
        }
        Ok(graph)
    }

    /// Follows a batch of changed Pages: removed ones drop out, the others
    /// are read again.
    pub fn update(&mut self, space: &Space, changes: &[Change]) {
        for change in changes {
            match change.kind {
                ChangeKind::Removed => {
                    self.out.remove(&change.path);
                    self.titles.remove(&change.path);
                }
                ChangeKind::Added | ChangeKind::Changed => self.read(space, &change.path),
            }
        }
    }

    fn read(&mut self, space: &Space, path: &str) {
        match std::fs::read_to_string(space.path().join(path)) {
            Ok(text) => {
                self.out.insert(path.to_string(), links_from(path, &text));
                self.titles
                    .insert(path.to_string(), crate::search::title(path, &text));
            }
            Err(_) => {
                self.out.remove(path);
                self.titles.remove(path);
            }
        }
    }

    /// The Pages linking to the Page at `path` (`.md` optional), by path
    /// then line; the Page itself isn't one.
    pub fn backlinks(&self, path: &str) -> Vec<Backlink> {
        let path = if path.ends_with(".md") {
            path.to_string()
        } else {
            format!("{path}.md")
        };
        self.out
            .iter()
            .filter(|(from, _)| **from != path)
            .flat_map(|(from, links)| {
                links
                    .iter()
                    .filter(|(target, _, _)| *target == path)
                    .map(|(_, line, text)| Backlink {
                        path: from.clone(),
                        title: self.titles.get(from).cloned().unwrap_or_default(),
                        line: *line,
                        text: text.clone(),
                    })
            })
            .collect()
    }
}

/// The Pages the links on `line` of the Page at `from` name, in order:
/// wiki links, then relative `.md` links not leaving the Space (the
/// format doc's `link-targets` example; the UI's `lib/links.ts` follows
/// the same rule, tested on the same example).
pub fn link_targets(from: &str, line: &str) -> Vec<String> {
    let wiki = wiki_links_in(line).into_iter().map(|l| l.path());
    let relative = markdown_links_in(line)
        .into_iter()
        .filter_map(|dest| resolve(from, &dest));
    wiki.chain(relative).collect()
}

/// The links (target path, line, line text) of the Page at `path`: wiki
/// links and relative `.md` links, outside code, not leaving the Space.
fn links_from(path: &str, text: &str) -> Vec<(String, usize, String)> {
    let mut links = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    for (n, line) in outside_code(text) {
        let context = lines[n - 1].trim().to_string();
        for target in link_targets(path, &line) {
            links.push((target, n, context.clone()));
        }
    }
    links
}

//! The code review Page's text (`docs/space-format/code-reviews.md`): the
//! comments under its `## Comments` and the files ticked as viewed, read
//! ([`read`]) and edited in place ([`apply`]). An edit touches only its own
//! lines. What the user types can't become structure: a line of it that
//! would read as a quote, a reply or `at:` is written with a backslash, and
//! every line after the first is indented, so none is a heading or another
//! comment. Lines slate doesn't know are left alone.

use serde::{Deserialize, Serialize};

use crate::cards::{Task, line_hash, set_mark};
use crate::code_diff::Sha;
use crate::format::{Document, Line};

/// A code review's Page as the Code view shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ReviewPage {
    /// Where it is; none until the first comment or viewed file.
    pub path: Option<String>,
    /// In file order.
    pub comments: Vec<Comment>,
    /// The files ticked as viewed.
    pub viewed: Vec<Viewed>,
    /// `head:`, as written: the last commit of the user's last round.
    #[serde(skip)]
    pub head: Option<String>,
}

/// A file ticked as viewed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Viewed {
    pub path: String,
    /// The commit it was read at. None, when somebody else wrote the tick:
    /// the Page's `head:`.
    pub at: Option<String>,
}

/// One comment and its replies.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Comment {
    /// `<line>:<hash of what it says>`: names it in an edit, also after
    /// other lines of the Page moved it. A reply or a tick keeps the hash.
    pub id: String,
    /// What it is on; none: the whole change.
    pub location: Option<Location>,
    /// What it says, a nit's `NBD:` left out.
    pub text: String,
    /// A suggestion ("no big deal"): it starts with `NBD:`.
    pub nit: bool,
    /// It holds up Approve: open, and no suggestion.
    pub blocking: bool,
    /// Request changes sends it to the agent: open, and the last word on it
    /// is the user's.
    pub for_agent: bool,
    /// The line it was made on, as it read then.
    pub quote: Option<String>,
    /// The commit its line is counted in.
    pub at: Option<String>,
    pub resolved: bool,
    pub replies: Vec<Reply>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reply {
    /// `you`, `claude`, …
    pub by: String,
    pub text: String,
}

/// A file of the change, or one line of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    /// From the repository's root, as the change names it.
    pub path: String,
    /// 1-based; none: the whole file.
    pub line: Option<usize>,
    /// The line is a removed one, counted in the file as it was.
    #[serde(default)]
    pub old: bool,
}

/// One change to a code review's Page.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ReviewEdit {
    /// A new comment, last under `## Comments`.
    Comment {
        location: Option<Location>,
        quote: Option<String>,
        /// The commit `location`'s line is counted in.
        at: String,
        text: String,
    },
    /// The user's reply to the comment `id`, after its others.
    Reply { id: String, text: String },
    /// Ticks the comment `id`, or opens it again.
    Resolve { id: String, resolved: bool },
    /// Ticks a file of the change as viewed at the commit `at`, or not.
    Viewed {
        path: String,
        viewed: bool,
        at: String,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum ReviewEditError {
    #[error("that comment isn't on the Page any more, or says something else now")]
    Gone,
    #[error("the Page moved, and more than one comment says that now")]
    Ambiguous,
    #[error("the comment is empty")]
    Empty,
    #[error("`{0}` isn't a commit's SHA (7 to 64 hex digits)")]
    BadSha(String),
    #[error("`{}` isn't the path of a file in the repo", .0.escape_debug())]
    BadPath(String),
    #[error("the Page's `viewed:` isn't a list on one line (`[a.rs, b.rs]`)")]
    BadViewed,
}

const SECTION: &str = "## Comments";
/// How the user signs.
const YOU: &str = "you";
/// The most of a quoted line that is kept, in characters.
const QUOTE: usize = 300;
/// How many digits of its commit a viewed file is written with.
const SHORT: usize = 12;

/// The comments and viewed files of a code review's Page (its `path` is the
/// caller's to fill in).
pub(super) fn read(text: &str) -> ReviewPage {
    let doc = Document::parse(text);
    ReviewPage {
        path: None,
        comments: blocks(&doc).1.into_iter().map(|b| b.comment).collect(),
        viewed: viewed(&doc).unwrap_or_default(),
        head: doc.value("head").map(str::to_string),
    }
}

/// `text` after `edit`; the same text when there is nothing to change.
pub(super) fn apply(text: &str, edit: &ReviewEdit) -> Result<String, ReviewEditError> {
    let mut doc = Document::parse(text);
    match edit {
        ReviewEdit::Comment {
            location,
            quote,
            at,
            text,
        } => {
            let at = Sha::parse(at).ok_or_else(|| ReviewEditError::BadSha(at.clone()))?;
            if let Some(location) = location {
                check_path(&location.path)?;
            }
            add(&mut doc, location.as_ref(), quote.as_deref(), &at, text)?;
        }
        ReviewEdit::Reply { id, text } => {
            let block = find(&doc, id)?;
            let indent = block.reply_indent.unwrap_or(2);
            let lines = typed(text)?;
            let mut new = vec![format!("{}- {YOU}: {}", " ".repeat(indent), lines[0])];
            new.extend(nested(&lines[1..], indent + 2));
            insert_after(&mut doc, block.last, &new);
        }
        ReviewEdit::Resolve { id, resolved } => {
            let block = find(&doc, id)?;
            if block.comment.resolved != *resolved {
                let line = doc.line_text(block.head).to_string();
                doc.replace_line(
                    block.head,
                    &set_mark(&line, if *resolved { 'x' } else { ' ' }),
                );
            }
        }
        ReviewEdit::Viewed {
            path,
            viewed: on,
            at,
        } => {
            check_path(path)?;
            let at = Sha::parse(at).ok_or_else(|| ReviewEditError::BadSha(at.clone()))?;
            let at = at.as_str().chars().take(SHORT).collect::<String>();
            let before = viewed(&doc).ok_or(ReviewEditError::BadViewed)?;
            let mut list = before.clone();
            let ticked = |v: &Viewed| v.path == *path && v.at.as_ref() == Some(&at);
            if !(*on && list.iter().any(ticked)) {
                // Ticked again, it is at this commit and no other.
                list.retain(|v| v.path != *path);
                list.extend(on.then(|| Viewed {
                    path: path.clone(),
                    at: Some(at),
                }));
            }
            if list != before {
                let list: Vec<String> = list.iter().map(yaml_string).collect();
                doc.set("viewed", &format!("[{}]", list.join(", ")));
            }
        }
    }
    Ok(doc.into_string())
}

/// `text` at the end of a round: the user has read up to `head`, and `note`
/// (none when it is empty) is a comment on the whole change. Sent again, a
/// note that is already the last comment isn't added twice.
pub(super) fn finish_round(text: &str, head: &str, note: &str) -> Result<String, ReviewEditError> {
    let head = Sha::parse(head).ok_or_else(|| ReviewEditError::BadSha(head.to_string()))?;
    let note = note.trim();
    let sent = read(text).comments.last().is_some_and(|c| {
        c.for_agent && c.location.is_none() && c.replies.is_empty() && c.text == note
    });
    let mut doc = Document::parse(text);
    if !note.is_empty() && !sent {
        add(&mut doc, None, None, &head, note)?;
    }
    doc.set("head", head.as_str());
    Ok(doc.into_string())
}

/// A comment where it stands in the text.
struct Block {
    comment: Comment,
    /// Its checklist line.
    head: Line,
    /// The last line that is its own.
    last: Line,
    /// How far its replies are indented, once it has one.
    reply_indent: Option<usize>,
}

/// Where a new comment goes: after `last`, the section's last line that
/// isn't blank (its heading, a comment's, or something else).
struct Section {
    last: Line,
    after_comment: bool,
}

/// The comments under `## Comments` (and where that is). Fences aren't
/// looked at inside it: an unclosed one in a comment hides nothing.
fn blocks(doc: &Document) -> (Option<Section>, Vec<Block>) {
    let mut section = None;
    let mut inside = false;
    let mut blocks: Vec<Block> = Vec::new();
    // The lines of the comment being read: its first, then those nested.
    let mut open: Vec<(usize, Line)> = Vec::new();
    for l in doc.body_lines() {
        let text = doc.line_text(l.line);
        let heading = text.starts_with("# ") || text.starts_with("## ");
        if heading && (inside || !l.in_code) {
            blocks.extend(block(doc, &std::mem::take(&mut open)));
            inside = text.trim_end() == SECTION;
        } else if !inside {
            continue;
        } else if text.trim().is_empty() {
            if !open.is_empty() {
                open.push((l.number, l.line));
            }
            continue;
        } else if text.starts_with([' ', '\t']) {
            if !open.is_empty() {
                open.push((l.number, l.line));
            }
        } else {
            blocks.extend(block(doc, &std::mem::take(&mut open)));
            if Task::parse(text).is_some() {
                open.push((l.number, l.line));
            }
        }
        if inside {
            section = Some(Section {
                last: l.line,
                after_comment: !open.is_empty(),
            });
        }
    }
    blocks.extend(block(doc, &open));
    (section, blocks)
}

/// The comment on `lines`, its checklist line first (none: no comment).
fn block(doc: &Document, lines: &[(usize, Line)]) -> Option<Block> {
    let end = lines
        .iter()
        .rposition(|(_, l)| !doc.line_text(*l).trim().is_empty())?;
    let (number, head) = lines[0];
    let line = doc.line_text(head);
    let task = Task::parse(line)?;
    let first = line[task.text_start..].trim();
    let (location, first) = match location(first) {
        Some((location, rest)) => (Some(location), rest.to_string()),
        None => (None, unescape_first(first)),
    };
    let mut text = vec![first];
    let mut quote: Option<Vec<&str>> = None;
    let mut at = None;
    let mut replies: Vec<(&str, Vec<String>)> = Vec::new();
    let mut reply_indent = None;
    for (_, l) in &lines[1..=end] {
        let line = doc.line_text(*l).trim_end();
        let rest = line.trim_start_matches([' ', '\t']);
        let indent = line.len() - rest.len();
        if let Some((by, said)) = reply(rest)
            && reply_indent.is_none_or(|at| indent <= at)
        {
            reply_indent.get_or_insert(indent);
            replies.push((by, vec![said.to_string()]));
        } else if let Some((_, said)) = replies.last_mut() {
            said.push(unescape(line, reply_indent.unwrap_or(0) + 2));
        } else if let Some(quoted) = rest.strip_prefix('>') {
            let quoted = quoted.strip_prefix(' ').unwrap_or(quoted);
            quote.get_or_insert_default().push(quoted);
        } else if let Some(sha) = rest.strip_prefix("at:").and_then(|s| Sha::parse(s.trim()))
            && at.is_none()
        {
            at = Some(sha.as_str().to_string());
        } else {
            text.push(unescape(line, 2));
        }
    }
    let quote = quote.map(|q| q.join("\n"));
    let text = text.join("\n").trim().to_string();
    let says = format!("{location:?}\0{text}\0{quote:?}\0{at:?}");
    let (nit, text) = match suggestion(&text) {
        Some(rest) => (true, rest.to_string()),
        None => (false, text),
    };
    let answered = replies.last().is_some_and(|(by, _)| *by != YOU);
    Some(Block {
        comment: Comment {
            id: format!("{number}:{:08x}", line_hash(&says)),
            location,
            text,
            nit,
            blocking: !task.ticked && !nit,
            for_agent: !task.ticked && !answered,
            quote,
            at,
            resolved: task.ticked,
            replies: replies
                .into_iter()
                .map(|(by, said)| Reply {
                    by: by.to_string(),
                    text: said.join("\n").trim().to_string(),
                })
                .collect(),
        },
        head,
        last: lines[end].1,
        reply_indent,
    })
}

/// What a suggestion says: a comment's text after the `NBD:` it starts
/// with, in any case. None for a comment that isn't one.
fn suggestion(text: &str) -> Option<&str> {
    let (mark, rest) = text.split_at_checked(4)?;
    mark.eq_ignore_ascii_case("NBD:").then(|| rest.trim_start())
}

/// The comment `id` names: on its line, else the one comment saying the same.
fn find(doc: &Document, id: &str) -> Result<Block, ReviewEditError> {
    let hash = |id: &str| id.split_once(':').map(|(_, h)| h.to_string());
    let mut same: Vec<Block> = blocks(doc)
        .1
        .into_iter()
        .filter(|b| hash(&b.comment.id) == hash(id))
        .collect();
    if let Some(at) = same.iter().position(|b| b.comment.id == id) {
        return Ok(same.swap_remove(at));
    }
    match same.len() {
        1 => Ok(same.remove(0)),
        0 => Err(ReviewEditError::Gone),
        _ => Err(ReviewEditError::Ambiguous),
    }
}

fn add(
    doc: &mut Document,
    location: Option<&Location>,
    quote: Option<&str>,
    at: &Sha,
    text: &str,
) -> Result<(), ReviewEditError> {
    let lines = typed(text)?;
    if suggestion(&lines.join("\n")).is_some_and(str::is_empty) {
        return Err(ReviewEditError::Empty);
    }
    let first = match location {
        Some(location) => format!("{} {}", span(location), lines[0]),
        None if lines[0].starts_with(['`', '\\']) => format!("\\{}", lines[0]),
        None => lines[0].clone(),
    };
    let mut new = vec![format!("- [ ] {first}")];
    new.extend(nested(&lines[1..], 2));
    if let Some(quote) = quote {
        new.push(format!("  > {}", quoted(quote)).trim_end().to_string());
    }
    new.push(format!("  at: {}", at.as_str()));
    match blocks(doc).0 {
        Some(section) => {
            if !section.after_comment {
                new.insert(0, String::new());
            }
            insert_after(doc, section.last, &new);
        }
        None => {
            let eol = doc.line_ending();
            let text = doc.as_str();
            let gap = match text {
                "" => "",
                t if t.ends_with('\n') => eol,
                _ => &format!("{eol}{eol}"),
            };
            let end = text.len();
            let new = format!("{gap}{SECTION}{eol}{eol}{}{eol}", new.join(eol));
            doc.replace(end..end, &new);
        }
    }
    Ok(())
}

/// Puts `lines` after `line`, with the file's line ending.
fn insert_after(doc: &mut Document, line: Line, lines: &[String]) {
    let eol = doc.line_ending();
    let text = lines.join(eol);
    let new = match line.next == line.end {
        // The file's last line has no ending: the new last one has none either.
        true => format!("{eol}{text}"),
        false => format!("{text}{eol}"),
    };
    doc.replace(line.next..line.next, &new);
}

/// What the user typed, as lines: the first isn't empty, and no line holds
/// a control character (a tab aside).
fn typed(text: &str) -> Result<Vec<String>, ReviewEditError> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<String> = text
        .split('\n')
        .map(|l| clean(l).trim_end().to_string())
        .collect();
    let lines = lines.join("\n").trim().to_string();
    if lines.is_empty() {
        return Err(ReviewEditError::Empty);
    }
    Ok(lines.split('\n').map(str::to_string).collect())
}

/// A line of a file as a comment quotes it.
pub(super) fn quoted(line: &str) -> String {
    clean(line).chars().take(QUOTE).collect()
}

fn clean(line: &str) -> String {
    line.chars()
        .filter(|c| *c == '\t' || !c.is_control())
        .collect()
}

/// Lines after a comment's or a reply's first, `indent` spaces in, each
/// escaped where it would read as something else.
fn nested(lines: &[String], indent: usize) -> impl Iterator<Item = String> + '_ {
    lines.iter().map(move |line| {
        let rest = line.trim_start();
        if rest.is_empty() {
            return String::new();
        }
        let (space, pad) = (&line[..line.len() - rest.len()], " ".repeat(indent));
        if rest.starts_with(['>', '\\']) || ["- ", "* ", "+ "].iter().any(|b| rest.starts_with(b)) {
            return format!("{pad}{space}\\{rest}");
        }
        match at_slashes(rest) {
            Some(_) => format!("{pad}{space}at\\{}", &rest[2..]),
            None => format!("{pad}{space}{rest}"),
        }
    })
}

/// A nested line as it was typed: `indent` off, and its escape.
fn unescape(line: &str, indent: usize) -> String {
    let rest = line.trim_start_matches([' ', '\t']);
    let space = &line[..line.len() - rest.len()];
    let space = match space.strip_prefix('\t') {
        Some(more) => more,
        None => &space[indent.min(space.len())..],
    };
    if let Some(typed) = rest.strip_prefix('\\')
        && typed.starts_with(['>', '\\', '-', '*', '+'])
    {
        return format!("{space}{typed}");
    }
    match at_slashes(rest) {
        Some(1..) => format!("{space}at{}", &rest[3..]),
        _ => format!("{space}{rest}"),
    }
}

/// How many backslashes are between `at` and its `:`, when a line starts so.
fn at_slashes(line: &str) -> Option<usize> {
    let after = line.strip_prefix("at")?;
    let colon = after.trim_start_matches('\\');
    colon.starts_with(':').then(|| after.len() - colon.len())
}

/// A comment with no location whose text starts with a backtick has a
/// backslash before it.
fn unescape_first(text: &str) -> String {
    match text.strip_prefix('\\') {
        Some(typed) if typed.starts_with(['`', '\\']) => typed.to_string(),
        _ => text.to_string(),
    }
}

/// `- <name>: <text>` at the start of a nested line.
fn reply(line: &str) -> Option<(&str, &str)> {
    let item = ["- ", "* ", "+ "]
        .iter()
        .find_map(|bullet| line.strip_prefix(bullet))?;
    let (by, text) = item.trim_start().split_once(':')?;
    let name = !by.is_empty()
        && by
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (name && (text.is_empty() || text.starts_with(' '))).then(|| (by, text.trim()))
}

/// The location a comment's text starts with, and the text after it: a code
/// span (as markdown reads one) holding `path`, `path:12` or `path:-12`.
fn location(text: &str) -> Option<(Location, &str)> {
    let ticks = run(text);
    let inner = &text[ticks..];
    let mut from = 0;
    let close = loop {
        let at = from + inner[from..].find('`')?;
        match run(&inner[at..]) {
            n if n == ticks => break at,
            n => from = at + n,
        }
    };
    let rest = &inner[close + ticks..];
    if ticks == 0 || !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return None;
    }
    let held = &inner[..close];
    let held = held
        .strip_prefix(' ')
        .and_then(|h| h.strip_suffix(' '))
        .filter(|h| !h.trim().is_empty())
        .unwrap_or(held);
    if held.trim().is_empty() {
        return None;
    }
    Some((place(held), rest.trim_start()))
}

/// How many backticks `text` starts with.
fn run(text: &str) -> usize {
    text.len() - text.trim_start_matches('`').len()
}

/// `path:12` is line 12, `path:-12` a removed one, `path:0` the whole file
/// (written so only for a path that itself ends like a line).
fn place(held: &str) -> Location {
    let line = held.rsplit_once(':').and_then(|(path, line)| {
        let digits = line.strip_prefix('-').unwrap_or(line);
        let number = digits.bytes().all(|b| b.is_ascii_digit());
        let n: usize = digits.parse().ok().filter(|_| number)?;
        (!path.is_empty()).then(|| Location {
            path: path.to_string(),
            line: (n > 0).then_some(n),
            old: n > 0 && line.starts_with('-'),
        })
    });
    line.unwrap_or_else(|| Location {
        path: held.to_string(),
        line: None,
        old: false,
    })
}

/// A location as a code span that reads back as it ([`location`]).
fn span(location: &Location) -> String {
    let path = &location.path;
    let held = match location.line {
        Some(n) => format!("{path}:{}{n}", if location.old { "-" } else { "" }),
        None if place(path).path != *path => format!("{path}:0"),
        None => path.clone(),
    };
    let longest = held.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let ticks = "`".repeat(longest + 1);
    let edge = |c: Option<char>| matches!(c, Some('`' | ' '));
    let pad = match edge(held.chars().next()) || edge(held.chars().last()) {
        true => " ",
        false => "",
    };
    format!("{ticks}{pad}{held}{pad}{ticks}")
}

/// A path as git names a file of a repository: relative, inside it, with no
/// control character (which one line of a Page couldn't hold).
fn check_path(path: &str) -> Result<(), ReviewEditError> {
    let ok = !path.trim().is_empty()
        && !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..");
    ok.then_some(())
        .ok_or_else(|| ReviewEditError::BadPath(path.to_string()))
}

/// The files in `viewed:`, each `path@commit`; `None` when it isn't a list
/// on its line.
fn viewed(doc: &Document) -> Option<Vec<Viewed>> {
    let value = doc.get("viewed").unwrap_or_default().trim();
    if value.is_empty() {
        // Its items on lines of their own wouldn't survive an edit of this one.
        let (key, _) = doc.key_line("viewed").unwrap_or_default();
        let item = doc.as_str().lines().nth(key).unwrap_or_default();
        let items = key > 0 && item != "---" && item.trim_start().starts_with('-');
        return (!items).then(Vec::new);
    }
    let mut rest = value.strip_prefix('[')?.strip_suffix(']')?.trim_start();
    let mut out = Vec::new();
    while !rest.is_empty() {
        let quoted = rest.starts_with(['"', '\'']);
        let end = match quoted {
            true => string_end(rest)?,
            false => rest.find(',').unwrap_or(rest.len()),
        };
        let item = &rest[..end];
        out.push(match rest.as_bytes()[0] {
            b'"' => serde_json::from_str(item).ok()?,
            b'\'' => item[1..end - 1].replace("''", "'"),
            _ => item.trim().to_string(),
        });
        let after = rest[end..].trim_start();
        rest = match after.strip_prefix(',') {
            Some(more) => more.trim_start(),
            None if after.is_empty() => after,
            None => return None,
        };
    }
    out.retain(|p: &String| !p.is_empty());
    let read = |item: String| match item.rsplit_once('@') {
        Some((path, at)) if !path.is_empty() && Sha::parse(at).is_some() => Viewed {
            path: path.to_string(),
            at: Some(at.to_ascii_lowercase()),
        },
        _ => Viewed {
            path: item,
            at: None,
        },
    };
    Some(out.into_iter().map(read).collect())
}

/// Where the quoted string `text` starts with ends, its quote included.
fn string_end(text: &str) -> Option<usize> {
    let quote = text.chars().next()?;
    let mut chars = text.char_indices().skip(1).peekable();
    while let Some((i, c)) = chars.next() {
        if quote == '"' && c == '\\' {
            chars.next();
        } else if c == quote {
            if quote == '\'' && chars.peek().is_some_and(|(_, next)| *next == quote) {
                chars.next();
                continue;
            }
            return Some(i + 1);
        }
    }
    None
}

/// A viewed file in a YAML list: as it is when it is plain, else
/// double-quoted.
fn yaml_string(Viewed { path, at }: &Viewed) -> String {
    let text = match at {
        Some(at) => format!("{path}@{at}"),
        None => path.clone(),
    };
    let plain = text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-' | '@'));
    match plain && !text.starts_with(['-', '@']) {
        true => text,
        false => serde_json::Value::from(text).to_string(),
    }
}

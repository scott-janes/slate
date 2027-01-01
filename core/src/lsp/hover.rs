//! What a server says about a symbol, as text to draw: its code blocks, each
//! with its language, and the prose between them. Nothing of it is markup any
//! more, so no link or picture in it can be followed or loaded.

use serde::Serialize;
use serde_json::Value;

/// The most characters shown of one hover.
const MAX_TEXT: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum HoverPart {
    /// `language` as the server names it (`""` when it doesn't).
    Code {
        code: String,
        language: String,
    },
    Text {
        text: String,
    },
}

impl HoverPart {
    fn said(&mut self) -> &mut String {
        match self {
            Self::Code { code, .. } => code,
            Self::Text { text } => text,
        }
    }
}

/// The parts of a `textDocument/hover` result, in any of the shapes the
/// protocol allows.
pub fn parts(result: &Value) -> Vec<HoverPart> {
    let mut out = Vec::new();
    match &result["contents"] {
        Value::Array(many) => many.iter().for_each(|one| add(one, &mut out)),
        one => add(one, &mut out),
    }
    let mut left = MAX_TEXT;
    out.retain_mut(|part| {
        let said = part.said();
        let had = left;
        match said.char_indices().nth(left) {
            Some((end, _)) => {
                said.truncate(end);
                said.push('…');
                left = 0;
            }
            None => left -= said.chars().count(),
        }
        had > 0
    });
    out
}

fn add(content: &Value, out: &mut Vec<HoverPart>) {
    let value = content["value"].as_str();
    if let Some(markdown) = content.as_str() {
        add_markdown(markdown, out);
    } else if let (Some(code), Some(language)) = (value, content["language"].as_str()) {
        add_code(code, language, out);
    } else if let Some(text) = value {
        match content["kind"].as_str() {
            Some("plaintext") => add_text(text, out),
            _ => add_markdown(text, out),
        }
    }
}

fn add_code(code: &str, language: &str, out: &mut Vec<HoverPart>) {
    let code = code.trim_matches('\n').trim_end();
    if !code.is_empty() {
        out.push(HoverPart::Code {
            code: code.to_string(),
            language: language.to_string(),
        });
    }
}

fn add_text(text: &str, out: &mut Vec<HoverPart>) {
    let text = text.trim();
    if !text.is_empty() {
        out.push(HoverPart::Text {
            text: text.to_string(),
        });
    }
}

/// Cuts `markdown` at its code fences; the prose loses its rules, escapes
/// and the targets of its links, which are noise when it is read as text.
fn add_markdown(markdown: &str, out: &mut Vec<HoverPart>) {
    let mut fence: Option<(&str, &str)> = None;
    let mut lines = String::new();
    for line in markdown.lines() {
        let trimmed = line.trim();
        let marks = trimmed.len() - trimmed.trim_start_matches(['`', '~']).len();
        match fence {
            Some((open, language)) => {
                if marks == trimmed.len() && trimmed.starts_with(open) {
                    add_code(&std::mem::take(&mut lines), language, out);
                    fence = None;
                } else {
                    lines.push_str(line);
                    lines.push('\n');
                }
            }
            None if marks >= 3 && !trimmed[marks..].contains('`') => {
                add_text(&std::mem::take(&mut lines), out);
                let language = trimmed[marks..].split([' ', ',', '{']).next();
                fence = Some((&trimmed[..marks], language.unwrap_or_default()));
            }
            None if matches!(trimmed, "---" | "***" | "___") => {
                add_text(&std::mem::take(&mut lines), out);
            }
            None => {
                lines.push_str(&plain(line));
                lines.push('\n');
            }
        }
    }
    match fence {
        Some((_, language)) => add_code(&lines, language, out),
        None => add_text(&lines, out),
    }
}

/// A line of prose without its backslash escapes and with each
/// `[text](target)` as its text.
fn plain(line: &str) -> String {
    let line = line.replace("&nbsp;", " ");
    let mut out = String::new();
    let mut rest = line.as_str();
    while let Some(at) = rest.find(['\\', '[']) {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let link = || {
            let (text, target) = after.split_once("](")?;
            let (_, past) = target.split_once(')')?;
            (!text.contains('[')).then_some((text, past))
        };
        if rest.as_bytes()[at] == b'\\' {
            match after.chars().next().filter(char::is_ascii_punctuation) {
                Some(c) => {
                    out.push(c);
                    rest = &after[1..];
                }
                None => {
                    out.push('\\');
                    rest = after;
                }
            }
        } else if let Some((text, past)) = link() {
            out.push_str(text);
            rest = past;
        } else {
            out.push('[');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

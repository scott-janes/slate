//! An agent's own record of a session, read-only ("View conversation" in
//! the Sessions view). Claude Code keeps each session's transcript as
//! JSON lines at `~/.claude/projects/<project>/<session id>.jsonl`, where
//! `<project>` is the folder it ran in with every character that isn't a
//! letter or digit turned into `-` (`/Users/me/.config` →
//! `-Users-me--config`). OpenCode and T3 Code keep no such file slate
//! can read, so they have none here.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::agents::AgentKind;

/// Claude Code's project folder for a session run in `cwd`.
pub fn claude_project_dir(home: &Path, cwd: &Path) -> PathBuf {
    let name: String = cwd
        .display()
        .to_string()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    home.join(".claude/projects").join(name)
}

/// A session id that can only name a file in a folder.
fn plain_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Claude Code's transcript of session `id` run in `cwd`: in `cwd`'s
/// project folder, else in any project folder (the run may have started
/// elsewhere). `None` when there is none.
pub fn find_claude_transcript(home: &Path, cwd: &Path, id: &str) -> Option<PathBuf> {
    if !plain_id(id) {
        return None;
    }
    let file = format!("{id}.jsonl");
    let first = claude_project_dir(home, cwd).join(&file);
    if first.is_file() {
        return Some(first);
    }
    std::fs::read_dir(home.join(".claude/projects"))
        .ok()?
        .flatten()
        .map(|e| e.path().join(&file))
        .find(|p| p.is_file())
}

/// The transcript of `agent`'s session `id`, when the agent keeps one
/// slate can read.
pub fn transcript_of(home: &Path, cwd: &Path, agent: AgentKind, id: &str) -> Option<PathBuf> {
    match agent {
        AgentKind::Claude => find_claude_transcript(home, cwd, id),
        AgentKind::OpenCode | AgentKind::T3 => None,
    }
}

/// One turn of a transcript: `user`, `assistant`, or `tool` (a tool the
/// assistant called, by name; a tool's result as `(result)`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Turn {
    pub role: String,
    pub text: String,
    /// A tool call's target ([`tool_target`]), when it has one.
    pub target: Option<String>,
    /// Its timestamp, as written.
    pub at: Option<String>,
}

/// A Claude Code transcript's turns, in order. Lines that aren't user or
/// assistant messages (summaries, broken lines) are skipped.
pub fn read_transcript(file: &Path) -> std::io::Result<Vec<Turn>> {
    let text = std::fs::read_to_string(file)?;
    let mut turns = Vec::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let role = match v["type"].as_str() {
            Some(r @ ("user" | "assistant")) => r,
            _ => continue,
        };
        let at = v["timestamp"].as_str().map(str::to_string);
        let turn = |role: &str, text: String| Turn {
            role: role.to_string(),
            text,
            target: None,
            at: at.clone(),
        };
        match &v["message"]["content"] {
            serde_json::Value::String(s) => turns.push(turn(role, s.clone())),
            serde_json::Value::Array(parts) => {
                for part in parts {
                    match part["type"].as_str() {
                        Some("text") => {
                            if let Some(t) = part["text"].as_str() {
                                turns.push(turn(role, t.to_string()));
                            }
                        }
                        Some("tool_use") => turns.push(Turn {
                            target: tool_target(&part["input"]),
                            ..turn("tool", part["name"].as_str().unwrap_or("tool").to_string())
                        }),
                        Some("tool_result") => turns.push(turn("tool", "(result)".to_string())),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    Ok(turns)
}

/// What a tool call was about: the first of its `path`, `file_path`,
/// `pattern` and `question` it has, when that is text. The Agent panel's
/// live lines use the same rule (`toolTarget` in the UI's `stream.ts`).
pub fn tool_target(input: &serde_json::Value) -> Option<String> {
    ["path", "file_path", "pattern", "question"]
        .iter()
        .map(|key| &input[key])
        .find(|v| !v.is_null())?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

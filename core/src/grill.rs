//! Grill rounds (`docs/space-format.md`, "Grill rounds"): a Page with
//! `type: grill-round` whose top-level task lines are questions, each with
//! nested `suggestion:` / `answer:` bullets. The round shows as one Card.

use jiff::civil::Date;

use crate::cards::Task;
use crate::format::{BodyLine, Document};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestionState {
    /// The box is unticked.
    Open,
    /// Ticked with an empty `answer:`: the suggestion is accepted.
    Accepted,
    /// Ticked with the user's own answer.
    Answered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// `Qn` from the start of the bold text, else the 1-based position.
    pub id: String,
    /// The task text without attributes.
    pub text: String,
    pub state: QuestionState,
    pub suggestion: Option<String>,
    /// The `answer:` text, continuation lines joined with `\n`; empty if none.
    pub answer: String,
    /// Other nested bullets (`options: …`, `why: …`) as written.
    pub notes: Vec<String>,
    /// The question's 1-based line number in the file.
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Round {
    /// Frontmatter `status:` (`awaiting-you` or `answered`).
    pub status: String,
    /// Frontmatter `done:`.
    pub done_date: Option<Date>,
    /// The first `# ` heading, if any.
    pub heading: Option<String>,
    pub questions: Vec<Question>,
}

impl Round {
    pub fn open(&self) -> usize {
        self.questions
            .iter()
            .filter(|q| q.state == QuestionState::Open)
            .count()
    }
}

/// The round on a Page, or `None` when the Page isn't `type: grill-round`.
pub fn parse_round(text: &str) -> Option<Round> {
    round_of(&Document::parse(text))
}

/// The questions on a Page (or a piece of one): its top-level task lines.
pub fn questions(text: &str) -> Vec<Question> {
    let doc = Document::parse(text);
    layout(&doc).into_iter().map(|q| q.question).collect()
}

pub(crate) fn is_round(doc: &Document) -> bool {
    doc.get("type").map(str::trim) == Some("grill-round")
}

pub(crate) fn round_of(doc: &Document) -> Option<Round> {
    if !is_round(doc) {
        return None;
    }
    let questions: Vec<Question> = layout(doc).into_iter().map(|q| q.question).collect();
    let all_ticked = questions.iter().all(|q| q.state != QuestionState::Open);
    let status = match doc.get("status").map(str::trim) {
        Some(s) if !s.is_empty() => s.to_string(),
        _ if all_ticked => "answered".to_string(),
        _ => "awaiting-you".to_string(),
    };
    let heading = doc
        .body_lines()
        .into_iter()
        .filter(|l| !l.in_code)
        .find_map(|l| {
            doc.line_text(l.line)
                .strip_prefix("# ")
                .map(|h| h.trim().to_string())
        });
    Some(Round {
        status,
        done_date: doc.get("done").and_then(|d| d.trim().parse().ok()),
        heading,
        questions,
    })
}

/// A question and where its parts are in the file.
pub(crate) struct QuestionLayout {
    pub(crate) question: Question,
    /// The `answer:` bullet and its continuation lines.
    pub(crate) answer: Option<(BodyLine, Vec<BodyLine>)>,
    /// The last line that belongs to the question (its last nested line).
    pub(crate) last: BodyLine,
    /// Indentation and bullet of the nested bullets (`  * `).
    pub(crate) bullet: String,
}

pub(crate) fn layout(doc: &Document) -> Vec<QuestionLayout> {
    let lines: Vec<BodyLine> = doc
        .body_lines()
        .into_iter()
        .filter(|l| !l.in_code)
        .collect();
    let mut out: Vec<QuestionLayout> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let text = doc.line_text(lines[i].line);
        let Some(task) = Task::parse(text).filter(|t| t.indent == 0) else {
            i += 1;
            continue;
        };
        let question_text = task.title(text);
        let id = numbered_id(&question_text).unwrap_or_else(|| format!("Q{}", out.len() + 1));
        let mut q = QuestionLayout {
            question: Question {
                id,
                text: question_text,
                state: QuestionState::Open,
                suggestion: None,
                answer: String::new(),
                notes: Vec::new(),
                line: lines[i].number,
            },
            answer: None,
            last: lines[i],
            bullet: "  * ".to_string(),
        };
        let mut bullet_set = false;
        i += 1;
        // Nested lines: indented, until the next line at column 0.
        while i < lines.len() {
            let line = doc.line_text(lines[i].line);
            if line.trim().is_empty() {
                i += 1;
                continue;
            }
            let indent = indent_of(line);
            if indent == 0 {
                break;
            }
            q.last = lines[i];
            let Some(content) = bullet_content(line) else {
                i += 1;
                continue;
            };
            if !bullet_set {
                q.bullet = line[..line.len() - content.len()].to_string();
                bullet_set = true;
            }
            if let Some(answer) = content.strip_prefix("answer:") {
                let mut parts = vec![answer.trim().to_string()];
                let mut more = Vec::new();
                let bullet_line = lines[i];
                i += 1;
                while i < lines.len() {
                    let next = doc.line_text(lines[i].line);
                    if next.trim().is_empty() || indent_of(next) <= indent {
                        break;
                    }
                    parts.push(next.trim().to_string());
                    more.push(lines[i]);
                    q.last = lines[i];
                    i += 1;
                }
                q.question.answer = parts.join("\n").trim().to_string();
                q.answer = Some((bullet_line, more));
                continue;
            } else if let Some(suggestion) = content.strip_prefix("suggestion:") {
                q.question.suggestion = Some(suggestion.trim().to_string());
            } else {
                q.question.notes.push(content.trim_end().to_string());
            }
            i += 1;
        }
        q.question.state = match (task.ticked, q.question.answer.is_empty()) {
            (false, _) => QuestionState::Open,
            (true, true) => QuestionState::Accepted,
            (true, false) => QuestionState::Answered,
        };
        out.push(q);
    }
    out
}

/// `Qn` when the text starts with `**Qn`.
fn numbered_id(text: &str) -> Option<String> {
    let rest = text.strip_prefix("**Q")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!digits.is_empty()).then(|| format!("Q{digits}"))
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

/// The text after a bullet (`* `, `- `, `+ `), if the line is one.
fn bullet_content(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches([' ', '\t']);
    ["* ", "- ", "+ "]
        .iter()
        .find_map(|b| rest.strip_prefix(b))
        .map(|c| c.trim_start())
}

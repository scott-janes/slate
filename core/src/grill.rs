//! Grill rounds (`docs/space-format/grill-rounds.md`, "Grill rounds"): a Page with
//! `type: grill-round` whose top-level task lines are questions, each with
//! nested `suggestion:` / `answer:` bullets. The round shows as one Card.

use jiff::civil::Date;

use crate::cards::Task;
use crate::format::{BodyLine, Document};
use crate::pages::{Author, PageError, Written};
use crate::spaces::Space;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuestionState {
    /// The box is unticked.
    Open,
    /// Ticked with an empty `answer:`: the suggestion is accepted.
    Accepted,
    /// Ticked with the user's own answer.
    Answered,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Question {
    /// `Qn` from the start of the bold text, else the 1-based position.
    pub id: String,
    /// The task text without attributes.
    pub text: String,
    pub state: QuestionState,
    /// The `suggestion:` text, continuation lines joined with `\n`; `None`
    /// without one or when it is blank.
    pub suggestion: Option<String>,
    /// The `answer:` text, continuation lines joined with `\n`; empty if none.
    pub answer: String,
    /// Other nested bullets (`options: …`, `why: …`), continuation lines
    /// joined with `\n`.
    pub notes: Vec<String>,
    /// A nested `rephrase:` bullet asks Claude to reword the question.
    pub rephrase: bool,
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
    doc.value("type") == Some("grill-round")
}

pub(crate) fn round_of(doc: &Document) -> Option<Round> {
    if !is_round(doc) {
        return None;
    }
    let questions: Vec<Question> = layout(doc).into_iter().map(|q| q.question).collect();
    // A round with no questions yet is still waiting for them.
    let all_ticked =
        !questions.is_empty() && questions.iter().all(|q| q.state != QuestionState::Open);
    let status = match doc.value("status") {
        Some(s) => s.to_string(),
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
        done_date: doc.value("done").and_then(|d| d.parse().ok()),
        heading,
        questions,
    })
}

/// A question and where its parts are in the file.
pub(crate) struct QuestionLayout {
    pub(crate) question: Question,
    /// Byte offset of the question's box mark in the file.
    pub(crate) mark: usize,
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
                rephrase: false,
                line: lines[i].number,
            },
            mark: lines[i].line.start + task.mark,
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
            let bullet_line = lines[i];
            // Which deeper bullets are part of its text: all of an answer's,
            // a suggestion's but those with a key of their own, none of a note's.
            let holds: fn(&str) -> bool = if content.starts_with("answer:") {
                |_| true
            } else if content.starts_with("suggestion:") {
                |bullet| !KEYS.iter().any(|key| bullet.starts_with(key))
            } else {
                |_| false
            };
            let more = continuation(doc, &lines[i + 1..], indent, holds);
            i += 1 + more.len();
            q.last = more.last().copied().unwrap_or(bullet_line);
            if let Some(answer) = content.strip_prefix("answer:") {
                q.question.answer = joined(doc, answer, &more);
                q.answer = Some((bullet_line, more));
            } else if let Some(suggestion) = content.strip_prefix("suggestion:") {
                // A blank `suggestion:` is no suggestion: nothing to accept.
                let suggestion = joined(doc, suggestion, &more);
                q.question.suggestion = (!suggestion.is_empty()).then_some(suggestion);
            } else if content.starts_with("rephrase:") {
                q.question.rephrase = true;
            } else {
                q.question.notes.push(joined(doc, content, &more));
            }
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

/// The bullets a question has beside its suggestion, which one indented under
/// the suggestion still is.
const KEYS: [&str; 4] = ["answer:", "rephrase:", "why:", "options:"];

/// The lines of `after` that carry on the text of a bullet indented by
/// `indent`: those indented deeper, up to a blank line or a deeper bullet
/// that `holds` refuses (it is read as a bullet of its own).
fn continuation(
    doc: &Document,
    after: &[BodyLine],
    indent: usize,
    holds: fn(&str) -> bool,
) -> Vec<BodyLine> {
    after
        .iter()
        .take_while(|l| {
            let line = doc.line_text(l.line);
            !line.trim().is_empty()
                && indent_of(line) > indent
                && bullet_content(line).is_none_or(holds)
        })
        .copied()
        .collect()
}

/// A bullet's `first` text and its continuation lines, each trimmed, joined with `\n`.
fn joined(doc: &Document, first: &str, more: &[BodyLine]) -> String {
    std::iter::once(first)
        .chain(more.iter().map(|l| doc.line_text(l.line)))
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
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

#[derive(Debug, thiserror::Error)]
pub enum GrillError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error("can't watch the round for answers: {0}")]
    Watch(String),
    #[error("`{page}` isn't a grill round (frontmatter `type: grill-round`)")]
    NotARound { page: String },
    /// `open` reads `open: Q3`, or `all answered`.
    #[error("no question `{question}` in `{page}`; its questions are {all} ({open})")]
    UnknownQuestion {
        page: String,
        question: String,
        all: String,
        open: String,
    },
    /// `open` is a clause naming the open questions (see `open_clause`).
    #[error("`{question}` in `{page}` is already answered; {open}")]
    AlreadyAnswered {
        page: String,
        question: String,
        open: String,
    },
    #[error("`{question}` in `{page}` has no suggestion to accept; give an answer")]
    NoSuggestion { page: String, question: String },
    /// `answered` is a clause naming the answered questions (see `answered_clause`).
    #[error("`{question}` in `{page}` is already open; {answered}")]
    AlreadyOpen {
        page: String,
        question: String,
        answered: String,
    },
    #[error("`{question}` in `{page}` is already answered; reopen it to ask for a rephrase")]
    RephraseAnswered { page: String, question: String },
}

/// The ids of the questions that are open (`open`) or answered.
fn ids(questions: &[QuestionLayout], open: bool) -> Vec<&str> {
    questions
        .iter()
        .filter(|q| (q.question.state == QuestionState::Open) == open)
        .map(|q| q.question.id.as_str())
        .collect()
}

/// "the open questions are Q2, Q3", "the open question is Q2", or that none is.
fn open_clause(questions: &[QuestionLayout]) -> String {
    match ids(questions, true).as_slice() {
        [] => "every question in this round is already answered".to_string(),
        [one] => format!("the open question is {one}"),
        many => format!("the open questions are {}", many.join(", ")),
    }
}

/// "the answered questions are Q1, Q2", "the answered question is Q1", or that none is.
fn answered_clause(questions: &[QuestionLayout]) -> String {
    match ids(questions, false).as_slice() {
        [] => "no question in this round is answered yet".to_string(),
        [one] => format!("the answered question is {one}"),
        many => format!("the answered questions are {}", many.join(", ")),
    }
}

/// The question `wanted` (`Q3`, `q3` or `3`) among `questions`.
fn find<'a>(
    questions: &'a [QuestionLayout],
    page: &str,
    wanted: &str,
) -> Result<&'a QuestionLayout, GrillError> {
    let id = wanted.trim().to_uppercase();
    let id = if id.chars().all(|c| c.is_ascii_digit()) {
        format!("Q{id}")
    } else {
        id
    };
    questions
        .iter()
        .find(|q| q.question.id == id)
        .ok_or_else(|| GrillError::UnknownQuestion {
            page: page.to_string(),
            question: wanted.to_string(),
            all: questions
                .iter()
                .map(|q| q.question.id.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            open: match ids(questions, true).as_slice() {
                [] => "all answered".to_string(),
                open => format!("open: {}", open.join(", ")),
            },
        })
}

impl Space {
    /// Answers question `question` (`Q3`, `q3` or `3`) of the grill round at
    /// `path`: with no `answer`, accepts the suggestion by ticking it;
    /// otherwise writes the `answer:` line (adding one as the last nested
    /// bullet if there is none), then ticks it. When every question is
    /// ticked, the round becomes `status: answered` with `done: <today>`.
    pub fn answer_grill(
        &self,
        path: &str,
        question: &str,
        answer: Option<&str>,
        by: Author,
        today: Date,
    ) -> Result<Written, GrillError> {
        let page = self.read(path)?;
        let page_name = page.path().to_string();
        let mut doc = Document::parse(page.text());
        if !is_round(&doc) {
            return Err(GrillError::NotARound { page: page_name });
        }
        let questions = layout(&doc);
        let q = find(&questions, &page_name, question)?;
        if q.question.state != QuestionState::Open {
            return Err(GrillError::AlreadyAnswered {
                page: page_name,
                question: q.question.id.clone(),
                open: open_clause(&questions),
            });
        }
        let answer = answer.map(str::trim).filter(|a| !a.is_empty());
        if answer.is_none() && q.question.suggestion.is_none() {
            return Err(GrillError::NoSuggestion {
                page: page_name,
                question: q.question.id.clone(),
            });
        }

        // The answer comes after the question line, so write it first and
        // the question's offsets stay put.
        if let Some(answer) = answer {
            let eol = doc.line_ending();
            let indent: String = q.bullet.chars().take_while(|c| c.is_whitespace()).collect();
            let mut block = format!("{}answer:", q.bullet);
            for (i, part) in answer.lines().enumerate() {
                let part = part.trim();
                if i == 0 {
                    block.push(' ');
                } else {
                    block.push_str(&format!("{eol}{indent}  "));
                }
                block.push_str(part);
            }
            match &q.answer {
                Some((bullet, more)) => {
                    let end = more.last().unwrap_or(bullet).line.end;
                    doc.replace(bullet.line.start..end, &block);
                }
                None => {
                    let at = q.last.line.end;
                    doc.replace(at..at, &format!("{eol}{block}"));
                }
            }
        }
        doc.replace(q.mark..q.mark + 1, "x");

        let all_ticked = layout(&doc)
            .iter()
            .all(|q| q.question.state != QuestionState::Open);
        if all_ticked {
            doc.set("status", "answered");
            doc.set("done", &today.to_string());
        }
        Ok(self.save(page.path(), page.text(), doc.as_str(), by)?)
    }

    /// Reopens ticked question `question` of the grill round at `path`:
    /// unticks its box and clears its `answer:` text (the bullet stays). An answered round goes
    /// back to `status: awaiting-you` without `done:`.
    pub fn reopen_grill(
        &self,
        path: &str,
        question: &str,
        by: Author,
    ) -> Result<Written, GrillError> {
        let page = self.read(path)?;
        let page_name = page.path().to_string();
        let mut doc = Document::parse(page.text());
        if !is_round(&doc) {
            return Err(GrillError::NotARound { page: page_name });
        }
        let questions = layout(&doc);
        let q = find(&questions, &page_name, question)?;
        if q.question.state == QuestionState::Open {
            return Err(GrillError::AlreadyOpen {
                page: page_name,
                question: q.question.id.clone(),
                answered: answered_clause(&questions),
            });
        }
        // The answer comes after the box, so clear it first and the box's
        // offset stays put. The bullet stays, empty: Accept then records the
        // suggestion, not the old answer.
        if let Some((bullet, more)) = &q.answer {
            let end = more.last().unwrap_or(bullet).line.end;
            doc.replace(bullet.line.start..end, &format!("{}answer:", q.bullet));
        }
        doc.replace(q.mark..q.mark + 1, " ");
        if doc.value("status") == Some("answered") {
            doc.set("status", "awaiting-you");
            doc.remove("done");
        }
        Ok(self.save(page.path(), page.text(), doc.as_str(), by)?)
    }

    /// Asks Claude to reword open question `question` of the grill round at
    /// `path`: adds a `rephrase: please` bullet as its last nested line. The
    /// box stays unticked; asking again while the line is there changes
    /// nothing.
    pub fn request_rephrase(
        &self,
        path: &str,
        question: &str,
        by: Author,
    ) -> Result<Written, GrillError> {
        let page = self.read(path)?;
        let page_name = page.path().to_string();
        let mut doc = Document::parse(page.text());
        if !is_round(&doc) {
            return Err(GrillError::NotARound { page: page_name });
        }
        let questions = layout(&doc);
        let q = find(&questions, &page_name, question)?;
        if q.question.state != QuestionState::Open {
            return Err(GrillError::RephraseAnswered {
                page: page_name,
                question: q.question.id.clone(),
            });
        }
        if !q.question.rephrase {
            let eol = doc.line_ending();
            let at = q.last.line.end;
            doc.replace(at..at, &format!("{eol}{}rephrase: please", q.bullet));
        }
        Ok(self.save(page.path(), page.text(), doc.as_str(), by)?)
    }
}

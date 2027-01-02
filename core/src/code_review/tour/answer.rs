//! What is taken of a model's answer as a tour ([`steps`]). The model read
//! code that anybody may have written, and a Page is read by agents that act
//! on what it says, so nothing of the answer is written as it came: its steps
//! are read, each ref must reach a hunk of the change, and they are written
//! anew ([`step`]) as prose, lists, code and nothing else. No line of one can
//! be a heading, a checklist item, a mark of the format, a link, an image or
//! HTML, and every fence is closed.

use super::{SECTION, Tour, TourLines, TourStep, Written, after_mark, lines_of, reached, read};
use crate::code_diff::{CodeDiff, Sha};
use crate::code_review::anchor::is_at;
use crate::code_review::page::{clean, code_span, in_code, quoted};
use crate::format::Document;

/// The longest answer that is read, in bytes.
const LONGEST: usize = 60_000;

/// The steps in `answer`, each with its number there, as they are to be
/// written for `head`, the last commit of `diff`; or why it is no tour.
pub(super) fn steps(
    answer: &str,
    diff: &CodeDiff,
    head: &Sha,
) -> Result<Vec<(usize, TourStep)>, String> {
    if answer.len() > LONGEST {
        return Err("it is too long".to_string());
    }
    let answer = answer.replace("\r\n", "\n").replace('\r', "\n");
    let answer = unfenced(answer.trim());
    let body = match answer.lines().position(|l| l.trim_end() == SECTION) {
        Some(at) => answer.lines().skip(at + 1).collect::<Vec<_>>().join("\n"),
        None => answer.to_string(),
    };
    let doc = Document::parse(format!("{SECTION}\n\n{body}\n"));
    let Some(Tour { steps }) = read(&doc) else {
        return Err("it has no steps".to_string());
    };
    let lines = doc.body_lines();
    let numbers = Written::find(&doc, &lines).map(|w| w.heads);
    let numbers = numbers.unwrap_or_default().into_iter().map(|at| {
        let head = doc.line_text(lines[at].line).trim_start_matches(['#', ' ']);
        let digits = head.split('.').next().unwrap_or_default();
        digits.parse().unwrap_or(0)
    });
    numbers
        .zip(steps)
        .map(|(number, step)| {
            for r in &step.refs {
                if !r.on.as_ref().is_some_and(|on| reaches(diff, on)) {
                    let text = &r.text;
                    return Err(format!(
                        "step {number} names `{text}`, which isn't in this change"
                    ));
                }
            }
            if step.refs.is_empty() {
                return Err(format!("step {number} doesn't say which hunks it is about"));
            }
            Ok((number, tamed(step, head)))
        })
        .collect()
}

/// `answer` without the code fence around all of it, if there is one.
fn unfenced(answer: &str) -> &str {
    let inner = answer.split_once('\n').and_then(|(first, rest)| {
        let (rest, last) = rest.rsplit_once('\n')?;
        let fence = first.starts_with("```") && !first.trim_start_matches('`').contains('`');
        (fence && last.trim_end().len() >= 3 && last.trim_end().bytes().all(|b| b == b'`'))
            .then_some(rest)
    });
    inner.unwrap_or(answer)
}

/// Whether `on` has a hunk of `diff`.
fn reaches(diff: &CodeDiff, on: &TourLines) -> bool {
    let file = is_at(diff, &on.path);
    match on.lines {
        None => file.is_some(),
        Some((from, to)) => !reached(file, on.old, (from - 1, to)).is_empty(),
    }
}

/// `step` as it reads once written for `head`.
fn tamed(step: TourStep, head: &Sha) -> TourStep {
    let unsure = step.unsure.unwrap_or_default();
    let unsure: Vec<String> = unsure
        .lines()
        .map(|l| prose(l).trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    let title = inline(&quoted(&step.title)).trim().to_string();
    TourStep {
        title: if title.is_empty() {
            "Step".into()
        } else {
            title
        },
        text: blocks(&step.text),
        unsure: (!unsure.is_empty()).then(|| unsure.join("\n")),
        refs: step
            .refs
            .into_iter()
            .map(|mut r| {
                let held = r.on.as_ref().map(held).unwrap_or_default();
                r.text = quoted(&held);
                r
            })
            .collect(),
        at: Some(head.clone()),
    }
}

/// `step` as it is written, under `number`; a blank line ends it.
pub(super) fn step(number: usize, step: &TourStep) -> String {
    let mut out = format!("### {number}. {}\n\n", step.title);
    if !step.text.is_empty() {
        out.push_str(&format!("{}\n\n", step.text));
    }
    if let Some(unsure) = &step.unsure {
        out.push_str(&format!("Unsure: {unsure}\n"));
    }
    let refs: Vec<String> = step.refs.iter().flat_map(|r| &r.on).map(written).collect();
    out.push_str(&format!("hunks: {}\n", refs.join(", ")));
    if let Some(at) = &step.at {
        out.push_str(&format!("at: {}\n", at.as_str()));
    }
    out.push('\n');
    out
}

/// Lines of a file as a `hunks:` line names them.
pub(super) fn written(on: &TourLines) -> String {
    in_code(&held(on))
}

fn held(on: &TourLines) -> String {
    let held = on.to_string();
    match on.lines {
        // A path that itself ends like lines.
        None if lines_of(&held).as_ref() != Some(on) => format!("{held}:0"),
        _ => held,
    }
}

/// A step's prose: its fenced code in fences that are closed, the rest line
/// by line.
fn blocks(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let start = line.trim_start();
        let Some(mark) = ['`', '~'].into_iter().find(|c| run(start, *c) >= 3) else {
            out.push(prose(line));
            continue;
        };
        let ends = |l: &&str| {
            let l = l.trim();
            run(l, mark) >= run(start, mark) && l.chars().all(|c| c == mark)
        };
        let code: Vec<String> = lines
            .by_ref()
            .take_while(|l| !ends(l))
            .map(|l| seen(&clean(l)).trim_end().to_string())
            .collect();
        let longest = code
            .iter()
            .flat_map(|l| l.split(|c| c != '`'))
            .map(str::len);
        let fence = "`".repeat((longest.max().unwrap_or(0) + 1).max(3));
        let info = start.trim_start_matches(mark).trim();
        // A diagram is drawn from what it says, not shown.
        let plain = info.chars().all(|c| c.is_ascii_alphanumeric());
        let info = Some(info).filter(|i| plain && !i.eq_ignore_ascii_case("mermaid"));
        out.push(format!("{fence}{}", info.unwrap_or_default()));
        out.extend(code);
        out.push(fence);
    }
    out.join("\n").trim_matches('\n').to_string()
}

fn run(text: &str, mark: char) -> usize {
    text.chars().take_while(|c| *c == mark).count()
}

/// A line outside fenced code that is a paragraph's or a list's; empty when
/// it would be anything else.
fn prose(line: &str) -> String {
    let line = seen(&clean(line));
    // Bullets, numbers and quotes may go before a heading or a box.
    let (mut lead, mut rest) = (String::new(), line.as_str());
    loop {
        let at = rest.find(|c: char| !(c.is_ascii_digit() || " \t>-*+.)".contains(c)));
        let (more, after) = rest.split_at(at.unwrap_or(rest.len()));
        lead.push_str(more);
        rest = after;
        match heading(rest).or_else(|| checkbox(rest)) {
            Some(after) => rest = after.trim_start(),
            None => break,
        }
    }
    let line = format!("{lead}{}", inline(rest)).trim_end().to_string();
    // A rule, the line under a heading or a table's head, or a mark.
    let drawn = line.chars().all(|c| " \t-=*_|:+>~".contains(c));
    let marked = ["unsure:", "hunks:", "at:"]
        .iter()
        .any(|m| after_mark(&line, m).is_some());
    match drawn || marked {
        true => String::new(),
        false => line,
    }
}

/// What a heading says.
fn heading(text: &str) -> Option<&str> {
    let after = text.trim_start_matches('#');
    (after.len() < text.len() && (after.is_empty() || after.starts_with([' ', '\t'])))
        .then_some(after)
}

/// What is after the `[ ]` a checklist item starts with, ticked or not.
fn checkbox(text: &str) -> Option<&str> {
    let mut chars = text.strip_prefix('[')?.chars();
    chars.next()?;
    chars.as_str().strip_prefix(']')
}

/// `text` with its `code` as it is and nothing else that is more than words.
/// Each line's code is closed on it, so that a backtick on one can't open or
/// close what is on another.
fn inline(text: &str) -> String {
    let (mut out, mut words, mut rest) = (String::new(), String::new(), text);
    while let Some(at) = rest.find('`') {
        // A backslash before it would make it no code at all.
        words.push_str(rest[..at].trim_end_matches('\\'));
        rest = &rest[at..];
        match code_span(rest) {
            Some((held, after)) => {
                out.push_str(&plain(&std::mem::take(&mut words)));
                out.push_str(&format!("`{}`", held.replace('`', "'")));
                rest = after;
            }
            None => rest = rest.trim_start_matches('`'),
        }
    }
    words.push_str(rest);
    out + &plain(&words)
}

/// `words` with a space in what would be a link, an image, a fence or HTML.
fn plain(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let mut before = ['\0'; 2];
    for c in words.chars() {
        let breaks = match before[1] {
            '[' => c == '[',
            ']' => c == '(' || c == ':',
            '<' => c.is_alphabetic() || "/!?".contains(c),
            '~' => c == '~' && before[0] == '~',
            _ => false,
        };
        if breaks {
            out.push(' ');
        }
        before = [if breaks { ' ' } else { before[1] }, c];
        out.push(c);
    }
    out
}

/// `line` without the characters that show as nothing, or turn what is around
/// them about.
fn seen(line: &str) -> String {
    let hidden = |c: char| {
        matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
    };
    line.chars().filter(|c| !hidden(*c)).collect()
}

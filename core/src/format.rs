//! The one parser and writer for the Space format (`docs/space-format/index.md`).
//!
//! A [`Document`] keeps a Page's text exactly as read; reading frontmatter
//! never changes it, and editing a key rewrites only that key's line, so
//! everything else stays byte-identical.

/// A Page's text, with its frontmatter readable and editable in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    text: String,
}

/// One line of the text: where it starts, where its content ends (before
/// the line ending) and where the next line starts.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Line {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) next: usize,
}

/// A markdown line of the body (after any frontmatter), with its 1-based
/// line number in the file, and whether it is inside a fenced code block
/// (fence lines included).
#[derive(Debug, Clone, Copy)]
pub(crate) struct BodyLine {
    pub(crate) number: usize,
    pub(crate) line: Line,
    pub(crate) in_code: bool,
}

impl Document {
    pub fn parse(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }

    /// The text, byte-for-byte as read plus any edits made through this type.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn into_string(self) -> String {
        self.text
    }

    /// Every frontmatter key in file order, with its value as written (the
    /// text after `key: `, e.g. `[TICK-001]`). Empty when the Page has no
    /// frontmatter.
    pub fn frontmatter(&self) -> Vec<(&str, &str)> {
        self.key_lines()
            .into_iter()
            .filter_map(|line| split_key(&self.text[line.start..line.end]))
            .collect()
    }

    /// The value of frontmatter key `key`, as written.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.frontmatter()
            .into_iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    }

    /// The value of frontmatter key `key` with surrounding spaces and quotes
    /// removed; `None` when the key is missing or its value is empty.
    pub fn value(&self, key: &str) -> Option<&str> {
        let value = self.get(key)?.trim().trim_matches(['"', '\'']).trim();
        (!value.is_empty()).then_some(value)
    }

    /// The 1-based line number and text of frontmatter key `key`'s line.
    pub(crate) fn key_line(&self, key: &str) -> Option<(usize, String)> {
        let line = self
            .key_lines()
            .into_iter()
            .find(|l| split_key(self.line_text(*l)).is_some_and(|(k, _)| k == key))?;
        let number = self.lines().take_while(|l| l.start < line.start).count() + 1;
        Some((number, self.line_text(line).to_string()))
    }

    /// Sets frontmatter key `key` to `value`: rewrites that key's line if it
    /// exists, otherwise adds it as the last frontmatter line.
    ///
    /// A Page with no frontmatter gets a frontmatter block holding only this
    /// key. New lines use the file's line ending.
    pub fn set(&mut self, key: &str, value: &str) {
        let eol = self.line_ending();
        let new_line = format!("{key}: {value}");
        match self.fences() {
            None => self
                .text
                .insert_str(0, &format!("---{eol}{new_line}{eol}---{eol}")),
            Some((_, close)) => {
                let existing = self
                    .key_lines()
                    .into_iter()
                    .find(|l| split_key(&self.text[l.start..l.end]).is_some_and(|(k, _)| k == key));
                match existing {
                    Some(line) => self.text.replace_range(line.start..line.end, &new_line),
                    None => self
                        .text
                        .insert_str(close.start, &format!("{new_line}{eol}")),
                }
            }
        }
    }

    /// Removes frontmatter key `key`'s line, if there is one.
    pub fn remove(&mut self, key: &str) {
        let line = self
            .key_lines()
            .into_iter()
            .find(|l| split_key(&self.text[l.start..l.end]).is_some_and(|(k, _)| k == key));
        if let Some(line) = line {
            self.text.replace_range(line.start..line.next, "");
        }
    }

    /// Replaces frontmatter key `key`'s line with one line per `(key,
    /// value)` in `lines`, in order, where it stood (none: the line is
    /// removed). New lines use the file's line ending. Nothing happens
    /// when there is no such key.
    pub(crate) fn replace_key(&mut self, key: &str, lines: &[(&str, &str)]) {
        let eol = self.line_ending();
        let line = self
            .key_lines()
            .into_iter()
            .find(|l| split_key(&self.text[l.start..l.end]).is_some_and(|(k, _)| k == key));
        if let Some(line) = line {
            let new: String = lines
                .iter()
                .map(|(k, v)| format!("{k}: {v}{eol}"))
                .collect();
            self.text.replace_range(line.start..line.next, &new);
        }
    }

    /// The text of `line`, without its line ending.
    pub(crate) fn line_text(&self, line: Line) -> &str {
        &self.text[line.start..line.end]
    }

    /// Replaces the content of `line` (not its line ending) with `new`.
    pub(crate) fn replace_line(&mut self, line: Line, new: &str) {
        self.replace(line.start..line.end, new);
    }

    /// Replaces the bytes in `range` with `new`.
    pub(crate) fn replace(&mut self, range: std::ops::Range<usize>, new: &str) {
        self.text.replace_range(range, new);
    }

    /// The byte where the body starts: just after the frontmatter, 0 without one.
    pub(crate) fn body_start(&self) -> usize {
        self.fences().map_or(0, |(_, close)| close.next)
    }

    /// Every line after the frontmatter, marking those in fenced code blocks.
    pub(crate) fn body_lines(&self) -> Vec<BodyLine> {
        let body_start = self.body_start();
        let mut fence: Option<(char, usize)> = None;
        let mut out = Vec::new();
        for (i, line) in self.lines().enumerate() {
            if line.start < body_start {
                continue;
            }
            let trimmed = self.text[line.start..line.end].trim_start();
            let run = |c: char| trimmed.chars().take_while(|x| *x == c).count();
            let in_code = match fence {
                Some((c, len)) => {
                    if run(c) >= len && trimmed.trim_end().chars().all(|x| x == c) {
                        fence = None;
                    }
                    true
                }
                None => {
                    for c in ['`', '~'] {
                        if run(c) >= 3 {
                            fence = Some((c, run(c)));
                        }
                    }
                    fence.is_some()
                }
            };
            out.push(BodyLine {
                number: i + 1,
                line,
                in_code,
            });
        }
        out
    }

    /// The file's line ending: that of its first line, `\n` if it has none.
    pub(crate) fn line_ending(&self) -> &'static str {
        match self.text.find('\n') {
            Some(i) if self.text[..i].ends_with('\r') => "\r\n",
            _ => "\n",
        }
    }

    fn lines(&self) -> impl Iterator<Item = Line> + '_ {
        let mut start = 0;
        std::iter::from_fn(move || {
            if start >= self.text.len() {
                return None;
            }
            let rest = &self.text[start..];
            let line = match rest.find('\n') {
                Some(i) => {
                    let end = if rest[..i].ends_with('\r') { i - 1 } else { i };
                    Line {
                        start,
                        end: start + end,
                        next: start + i + 1,
                    }
                }
                None => Line {
                    start,
                    end: self.text.len(),
                    next: self.text.len(),
                },
            };
            start = line.next;
            Some(line)
        })
    }

    /// The frontmatter's opening and closing `---` lines, if it has any.
    fn fences(&self) -> Option<(Line, Line)> {
        let mut lines = self.lines();
        let open = lines.next().filter(|l| self.is_fence(l))?;
        let close = lines.find(|l| self.is_fence(l))?;
        Some((open, close))
    }

    fn is_fence(&self, line: &Line) -> bool {
        &self.text[line.start..line.end] == "---"
    }

    /// The lines between the fences that start a key (`key: value` at column 0).
    fn key_lines(&self) -> Vec<Line> {
        let Some((open, close)) = self.fences() else {
            return Vec::new();
        };
        self.lines()
            .skip_while(|l| l.start < open.next)
            .take_while(|l| l.start < close.start)
            .filter(|l| split_key(&self.text[l.start..l.end]).is_some())
            .collect()
    }
}

/// Splits a `key: value` (or `key:`) line. Indented, list and comment lines
/// aren't keys.
fn split_key(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(':')?;
    let is_key = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !is_key {
        return None;
    }
    if value.is_empty() {
        return Some((key, ""));
    }
    value.strip_prefix(' ').map(|v| (key, v))
}

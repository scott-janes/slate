//! The one parser and writer for the Space format (`docs/space-format.md`).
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
struct Line {
    start: usize,
    end: usize,
    next: usize,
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

    /// The file's line ending: that of its first line, `\n` if it has none.
    fn line_ending(&self) -> &'static str {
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

//! Line diffs between two texts, as hunks with no context: what REVIEW
//! walks (`]c` `[c`), accepts and reverts, and what the history shows.
//! Myers' algorithm over whole lines. A line ending in CRLF is the line
//! ending in LF: a Windows git writes a Page's lines as CRLF and keeps them
//! as LF in its history. A hunk applied takes the endings of the text it
//! goes into, and otherwise puts the text back exactly.

use serde::{Serialize, Serializer};

/// One run of changed lines: `old` lines at `old_start` became `new` lines
/// at `new_start` (0-based line indexes). One side is empty for a pure
/// addition or removal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hunk {
    pub old_start: usize,
    #[serde(serialize_with = "trimmed")]
    pub old: Vec<String>,
    pub new_start: usize,
    #[serde(serialize_with = "trimmed")]
    pub new: Vec<String>,
}

/// Lines go over IPC without their line endings.
fn trimmed<S: Serializer>(lines: &[String], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(lines.iter().map(|l| l.trim_end_matches(['\n', '\r'])))
}

impl Hunk {
    pub fn added(&self) -> usize {
        self.new.len()
    }

    pub fn removed(&self) -> usize {
        self.old.len()
    }
}

/// The lines of `text`, each with its line ending.
pub fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// The hunks turning `old` into `new`, in order.
pub fn diff(old: &str, new: &str) -> Vec<Hunk> {
    let a = lines(old);
    let b = lines(new);
    let mut hunks: Vec<Hunk> = Vec::new();
    let mut open: Option<Hunk> = None;
    for op in script(old, new) {
        match op {
            Op::Same(..) => {
                if let Some(h) = open.take() {
                    hunks.push(h);
                }
            }
            Op::Del(i, j) => {
                let h = open.get_or_insert_with(|| Hunk {
                    old_start: i,
                    old: Vec::new(),
                    new_start: j,
                    new: Vec::new(),
                });
                h.old.push(a[i].to_string());
            }
            Op::Ins(i, j) => {
                let h = open.get_or_insert_with(|| Hunk {
                    old_start: i,
                    old: Vec::new(),
                    new_start: j,
                    new: Vec::new(),
                });
                h.new.push(b[j].to_string());
            }
        }
    }
    if let Some(h) = open {
        hunks.push(h);
    }
    hunks
}

/// Where line `n` (1-based) of the old text is in the new one, by the hunks
/// between them; `None` when it was changed or removed.
pub fn moved(hunks: &[Hunk], n: usize) -> Option<usize> {
    let at = n.checked_sub(1)?;
    match hunks.iter().rev().find(|h| h.old_start <= at) {
        Some(h) => {
            let after = at.checked_sub(h.old_start + h.old.len())?;
            Some(h.new_start + h.new.len() + after + 1)
        }
        None => Some(n),
    }
}

/// The whole of `new` against `old`, a line each: `- ` for a line only in
/// `old`, `+ ` for one only in `new`, `  ` for the rest (what a fix shows
/// before it is run).
pub fn marked(old: &str, new: &str) -> String {
    let a = lines(old);
    let b = lines(new);
    let line = |mark: &str, l: &str| format!("{mark}{}", l.trim_end_matches(['\n', '\r']));
    script(old, new)
        .into_iter()
        .map(|op| match op {
            Op::Same(i, _) => line("  ", a[i]),
            Op::Del(i, _) => line("- ", a[i]),
            Op::Ins(_, j) => line("+ ", b[j]),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Lines added and removed from `old` to `new`.
pub fn counts(old: &str, new: &str) -> (usize, usize) {
    diff(old, new)
        .iter()
        .fold((0, 0), |(a, r), h| (a + h.added(), r + h.removed()))
}

/// `new` with hunk `hunk` (of `diff(old, new)`) put back as it was in `old`.
pub fn revert(new: &str, hunk: &Hunk) -> String {
    splice(new, hunk.new_start, hunk.new.len(), &hunk.old)
}

/// `old` with hunk `hunk` (of `diff(old, new)`) taken as it is in `new`.
pub fn apply(old: &str, hunk: &Hunk) -> String {
    splice(old, hunk.old_start, hunk.old.len(), &hunk.new)
}

fn splice(text: &str, start: usize, len: usize, with: &[String]) -> String {
    let lines = lines(text);
    let crlf = text.contains("\r\n");
    let mut out = String::with_capacity(text.len());
    for l in &lines[..start.min(lines.len())] {
        out.push_str(l);
    }
    // A line put in after a last line with no ending needs one.
    if !with.is_empty() && !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    for l in with {
        match l.strip_suffix("\r\n").or(l.strip_suffix('\n')) {
            // As the lines around it end (`text` may have none to go by).
            Some(line) if !text.is_empty() => {
                out.push_str(line);
                out.push_str(if crlf { "\r\n" } else { "\n" });
            }
            _ => out.push_str(l),
        }
    }
    for l in &lines[(start + len).min(lines.len())..] {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(l);
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    /// Old line i is new line j.
    Same(usize, usize),
    /// Old line i goes (at new position j).
    Del(usize, usize),
    /// New line j comes in (at old position i).
    Ins(usize, usize),
}

/// The edit script from `old` to `new` by line, however the lines end.
fn script(old: &str, new: &str) -> Vec<Op> {
    let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
    shortest(&lines(&old), &lines(&new))
}

/// The most changed lines `shortest` looks for the smallest script of.
/// Past it the whole differing middle is one change: still right, and a
/// rewritten 20,000-line file takes no gigabytes to compare.
const MOST_EDITS: isize = 2_000;

/// Myers' shortest edit script from `a` to `b`, deletions before
/// insertions within a run.
fn shortest(a: &[&str], b: &[&str]) -> Vec<Op> {
    let n = a.len() as isize;
    let m = b.len() as isize;
    let max = (n + m) as usize;
    let offset = max as isize + 1;
    let mut v = vec![0isize; 2 * max + 3];
    // Before each step d: the part of `v` walking back reads, -d-1 to d+1.
    let mut trace: Vec<Vec<isize>> = Vec::new();
    'search: for d in 0..=max as isize {
        if d > MOST_EDITS {
            return replaced(a, b);
        }
        trace.push(v[(offset - d - 1) as usize..=(offset + d + 1) as usize].to_vec());
        let mut k = -d;
        while k <= d {
            let at = (k + offset) as usize;
            let mut x = if k == -d || (k != d && v[at - 1] < v[at + 1]) {
                v[at + 1]
            } else {
                v[at - 1] + 1
            };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[at] = x;
            if x >= n && y >= m {
                break 'search;
            }
            k += 2;
        }
    }
    // Walk back through the trace.
    let mut ops = Vec::new();
    let (mut x, mut y) = (n, m);
    for d in (1..trace.len()).rev() {
        let v = &trace[d];
        let d = d as isize;
        let k = x - y;
        let at = (k + d + 1) as usize;
        let prev_k = if k == -d || (k != d && v[at - 1] < v[at + 1]) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = v[(prev_k + d + 1) as usize];
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
            ops.push(Op::Same(x as usize, y as usize));
        }
        if x == prev_x {
            y -= 1;
            ops.push(Op::Ins(x as usize, y as usize));
        } else {
            x -= 1;
            ops.push(Op::Del(x as usize, y as usize));
        }
    }
    while x > 0 && y > 0 {
        x -= 1;
        y -= 1;
        ops.push(Op::Same(x as usize, y as usize));
    }
    ops.reverse();
    // Within a run of changes, deletions first.
    let mut out: Vec<Op> = Vec::with_capacity(ops.len());
    let mut run: Vec<Op> = Vec::new();
    for op in ops {
        if let Op::Same(..) = op {
            flush(&mut run, &mut out);
            out.push(op);
        } else {
            run.push(op);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// `a` to `b` as one change between the lines they start and end with alike.
fn replaced(a: &[&str], b: &[&str]) -> Vec<Op> {
    let alike = |(x, y): &(&&str, &&str)| x == y;
    let top = a.iter().zip(b).take_while(alike).count();
    let (rest_a, rest_b) = (&a[top..], &b[top..]);
    let end = rest_a
        .iter()
        .rev()
        .zip(rest_b.iter().rev())
        .take_while(alike)
        .count();
    let (to_a, to_b) = (a.len() - end, b.len() - end);
    (0..top)
        .map(|i| Op::Same(i, i))
        .chain((top..to_a).map(|i| Op::Del(i, top)))
        .chain((top..to_b).map(|j| Op::Ins(to_a, j)))
        .chain((0..end).map(|i| Op::Same(to_a + i, to_b + i)))
        .collect()
}

fn flush(run: &mut Vec<Op>, out: &mut Vec<Op>) {
    if run.is_empty() {
        return;
    }
    let start_i = run
        .iter()
        .map(|o| match o {
            Op::Del(i, _) | Op::Ins(i, _) | Op::Same(i, _) => *i,
        })
        .min()
        .unwrap_or(0);
    let start_j = run
        .iter()
        .map(|o| match o {
            Op::Del(_, j) | Op::Ins(_, j) | Op::Same(_, j) => *j,
        })
        .min()
        .unwrap_or(0);
    let dels: Vec<usize> = run
        .iter()
        .filter_map(|o| match o {
            Op::Del(i, _) => Some(*i),
            _ => None,
        })
        .collect();
    let ins: Vec<usize> = run
        .iter()
        .filter_map(|o| match o {
            Op::Ins(_, j) => Some(*j),
            _ => None,
        })
        .collect();
    for i in dels {
        out.push(Op::Del(i, start_j));
    }
    for j in ins {
        out.push(Op::Ins(start_i, j));
    }
    run.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(hunks: &[Hunk]) -> Vec<(usize, Vec<&str>, usize, Vec<&str>)> {
        hunks
            .iter()
            .map(|h| {
                (
                    h.old_start,
                    h.old.iter().map(|l| l.trim_end()).collect(),
                    h.new_start,
                    h.new.iter().map(|l| l.trim_end()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn marked_shows_every_line_with_what_happened_to_it() {
        assert_eq!(
            marked("a\nb\nc\n", "a\nB\nc\nd\n"),
            "  a\n- b\n+ B\n  c\n+ d"
        );
        assert_eq!(marked("", "x\n"), "+ x");
    }

    #[test]
    fn a_line_is_followed_over_the_changes_before_it() {
        let hunks = diff("a\nb\nc\nd\ne\n", "new\na\nB\nB2\nc\ne\n");
        let to: Vec<_> = (0..=6).map(|n| moved(&hunks, n)).collect();
        assert_eq!(to, [None, Some(2), None, Some(5), None, Some(6), Some(7)]);
        assert_eq!(moved(&[], 3), Some(3));
    }

    #[test]
    fn the_same_text_has_no_hunks() {
        assert!(diff("a\nb\n", "a\nb\n").is_empty());
        assert!(diff("", "").is_empty());
    }

    #[test]
    fn changed_added_and_removed_lines_are_separate_hunks() {
        let old =
            "# Tasks\n- [ ] Build [status: todo]\n- [ ] Wire\n- [x] Pins\n\nInbox --> Board\n";
        let new =
            "# Tasks\n- [ ] Build [status: in-progress]\n- [ ] Wire\n- [ ] Filters\n- [x] Pins\n\n";
        assert_eq!(
            shown(&diff(old, new)),
            vec![
                (
                    1,
                    vec!["- [ ] Build [status: todo]"],
                    1,
                    vec!["- [ ] Build [status: in-progress]"]
                ),
                (3, vec![], 3, vec!["- [ ] Filters"]),
                (5, vec!["Inbox --> Board"], 6, vec![]),
            ]
        );
        assert_eq!(counts(old, new), (2, 2));
    }

    #[test]
    fn a_long_rewrite_is_one_change_between_the_lines_left_alone() {
        let text = |word: &str| -> String {
            let middle: String = (0..3_000).map(|i| format!("{word} {i}\n")).collect();
            format!("top\n{middle}end\n")
        };
        let (old, new) = (text("old"), text("new"));
        let hunks = diff(&old, &new);
        assert_eq!(hunks.len(), 1);
        assert_eq!((hunks[0].old_start, hunks[0].new_start), (1, 1));
        assert_eq!(counts(&old, &new), (3_000, 3_000));
        assert_eq!(apply(&old, &hunks[0]), new);
        // A long block put in a file is only that block.
        let hunks = diff("top\nend\n", &new);
        assert_eq!(hunks.len(), 1);
        assert_eq!((hunks[0].old_start, hunks[0].new_start), (1, 1));
        assert_eq!((hunks[0].removed(), hunks[0].added()), (0, 3_000));
    }

    #[test]
    fn from_nothing_every_line_is_added() {
        assert_eq!(
            shown(&diff("", "a\nb\n")),
            vec![(0, vec![], 0, vec!["a", "b"])]
        );
    }

    #[test]
    fn reverting_or_applying_each_hunk_gives_back_either_side() {
        let old = "one\ntwo\nthree\nfour\nfive\n";
        let new = "one\n2\nthree\nfive\nsix\n";
        let hunks = diff(old, new);
        assert_eq!(hunks.len(), 3);
        // Reverting from the last hunk keeps the earlier ones' positions.
        let mut back = new.to_string();
        for h in hunks.iter().rev() {
            back = revert(&back, h);
        }
        assert_eq!(back, old);
        let mut forward = old.to_string();
        for h in hunks.iter().rev() {
            forward = apply(&forward, h);
        }
        assert_eq!(forward, new);
        // One hunk alone.
        assert_eq!(revert(new, &hunks[0]), "one\ntwo\nthree\nfive\nsix\n");
        assert_eq!(apply(old, &hunks[2]), "one\ntwo\nthree\nfour\nfive\nsix\n");
    }

    #[test]
    fn a_last_line_without_an_ending_is_kept_apart() {
        let hunks = diff("a\nb", "a\nb\nc\n");
        assert_eq!(revert("a\nb\nc\n", &hunks[0]), "a\nb");
    }

    #[test]
    fn a_windows_checkouts_line_endings_are_no_change_and_are_kept() {
        let old = "a\nb\nc\n";
        let new = "a\r\nB\r\nc\r\n";
        let hunks = diff(old, new);
        assert_eq!(shown(&hunks), vec![(1, vec!["b"], 1, vec!["B"])]);
        assert_eq!(revert(new, &hunks[0]), "a\r\nb\r\nc\r\n");
        assert_eq!(apply(old, &hunks[0]), "a\nB\nc\n");
        assert_eq!(marked(old, "a\r\nb\r\nc\r\n"), "  a\n  b\n  c");
    }
}

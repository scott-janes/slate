//! The `_config.md` project map's table, found and edited in one place:
//! the first markdown table whose header has a column containing "repo"
//! and one named "slug" (other tables in the file are skipped). Read by
//! `repo_status` (a project's row) and `run_project` (the projects it
//! offers, and writing a project's repo). See "Where an agent run
//! starts" in `docs/space-format/plans.md`.

/// The map's table in a file's lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapTable {
    /// Its lines' indexes, header first.
    pub lines: Vec<usize>,
    pub repo: usize,
    pub slug: usize,
    /// The `Base branch` column, when it has one.
    pub base: Option<usize>,
    /// The `Flow` column, when it has one.
    pub flow: Option<usize>,
    /// The `Review gate` column, when it has one (`off` turns the gate off).
    pub gate: Option<usize>,
    /// The `Code review` column, when it has one (`on` turns it on).
    pub code_review: Option<usize>,
}

/// A table line's cells, trimmed, as written (backticks kept).
pub fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.trim().to_string())
        .collect()
}

/// A cell's text without its backticks.
pub fn plain(cell: &str) -> &str {
    cell.trim_matches('`')
}

fn is_row(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

fn is_separator(cells: &[String]) -> bool {
    cells.iter().all(|c| c.chars().all(|ch| "-: ".contains(ch)))
}

impl MapTable {
    /// The first table in `lines` with repo and slug columns.
    pub fn find(lines: &[&str]) -> Option<MapTable> {
        let mut i = 0;
        while i < lines.len() {
            if !is_row(lines[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < lines.len() && is_row(lines[i]) {
                i += 1;
            }
            let header: Vec<String> = cells(lines[start])
                .iter()
                .map(|h| plain(h).to_lowercase())
                .collect();
            let repo = header.iter().position(|h| h.contains("repo"));
            let slug = header.iter().position(|h| h == "slug");
            if let (Some(repo), Some(slug)) = (repo, slug) {
                return Some(MapTable {
                    lines: (start..i).collect(),
                    repo,
                    slug,
                    base: header.iter().position(|h| h.contains("base")),
                    flow: header.iter().position(|h| h == "flow"),
                    // `Code review` holds "review" too, and is never the gate.
                    gate: header
                        .iter()
                        .position(|h| h.contains("review") && h != CODE_REVIEW),
                    code_review: header.iter().position(|h| h == CODE_REVIEW),
                });
            }
        }
        None
    }

    /// Its rows (not the header or separator): line index and cells.
    pub fn rows<'a>(
        &'a self,
        lines: &'a [&str],
    ) -> impl Iterator<Item = (usize, Vec<String>)> + 'a {
        self.lines
            .iter()
            .skip(1)
            .map(|&i| (i, cells(lines[i])))
            .filter(|(_, c)| !is_separator(c))
    }

    /// `slug`'s row: line index and cells.
    pub fn row(&self, lines: &[&str], slug: &str) -> Option<(usize, Vec<String>)> {
        self.rows(lines)
            .find(|(_, c)| c.get(self.slug).is_some_and(|s| plain(s) == slug))
    }
}

/// The slugs in `map`'s table.
pub fn slugs(map: &str) -> Vec<String> {
    let lines: Vec<&str> = map.lines().collect();
    let Some(table) = MapTable::find(&lines) else {
        return Vec::new();
    };
    table
        .rows(&lines)
        .filter_map(|(_, c)| c.get(table.slug).map(|s| plain(s).to_string()))
        .filter(|s| !s.is_empty())
        .collect()
}

/// The `Code review` column's header, lowercase.
const CODE_REVIEW: &str = "code review";

/// The header a new map is made with. `Code review` comes after `Review
/// gate`: a slate from before it takes the first "review" for the gate.
const HEADER: &str = "| Repo path | Slug | Base branch | Flow | Review gate | Code review | Notes |\n|---|---|---|---|---|---|---|\n";

/// `map` (none: a new one) with `project`'s repo: its row's repo cell
/// replaced, else a row added at the end of the table, else a table added.
pub fn with_repo(map: Option<&str>, project: &str, repo: &str) -> String {
    let Some(map) = map else {
        return format!(
            "---\ntype: config\n---\n# Project map\n\n{HEADER}| {repo} | {project} |  |  |  |  |  |\n"
        );
    };
    let lines: Vec<&str> = map.lines().collect();
    let Some(table) = MapTable::find(&lines) else {
        let sep = if map.ends_with('\n') { "" } else { "\n" };
        return format!(
            "{map}{sep}\n# Project map\n\n{HEADER}| {repo} | {project} |  |  |  |  |  |\n"
        );
    };
    let width = cells(lines[table.lines[0]]).len();
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let row = |mut c: Vec<String>| {
        c.resize(width.max(table.repo + 1).max(table.slug + 1), String::new());
        c[table.repo] = repo.to_string();
        format!("| {} |", c.join(" | "))
    };
    match table.row(&lines, project) {
        Some((i, c)) => out[i] = row(c),
        None => {
            let mut c = vec![String::new(); width];
            c[table.slug] = project.to_string();
            let at = table.lines[table.lines.len() - 1] + 1;
            out.insert(at, row(c));
        }
    }
    let mut text = out.join("\n");
    if map.ends_with('\n') {
        text.push('\n');
    }
    text
}

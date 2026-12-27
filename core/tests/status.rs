//! One status field ("Status and stage", "Old `state:`" and "Migrating
//! `state:`" in `docs/space-format/cards.md`): the old `state:` table, reading
//! old Pages through it, and `migrate_status` rewriting only those lines,
//! once, on real git in temp dirs.

mod support;

use std::path::Path;
use std::process::Command;

use slate_core::format::Document;
use slate_core::page_cards::{Column, PageCard};
use slate_core::status::{self, MIGRATE_SUBJECT};
use support::{TempSpace, example};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// One row of the `state-table` example.
#[derive(Debug)]
struct Row {
    state: String,
    kind: Option<String>,
    status: Option<String>,
    stage: Option<String>,
}

fn rows() -> Vec<Row> {
    let yaml = &example("state-table")[0].text;
    yaml.lines()
        .map(|line| {
            let inner = line
                .trim()
                .strip_prefix("- { ")
                .and_then(|l| l.strip_suffix(" }"))
                .unwrap();
            let field = |key: &str| -> Option<String> {
                inner.split(", ").find_map(|kv| {
                    let (k, v) = kv.split_once(": ")?;
                    (k == key && v != "null").then(|| v.to_string())
                })
            };
            Row {
                state: field("state").unwrap(),
                kind: field("type"),
                status: field("status"),
                stage: field("stage"),
            }
        })
        .collect()
}

fn page(kind: Option<&str>, state: &str) -> String {
    match kind {
        Some(kind) => format!("---\ntype: {kind}\nstate: {state}\n---\n# P\n"),
        None => format!("---\ntype: ticket\nstate: {state}\n---\n# P\n"),
    }
}

#[test]
fn state_table() {
    let rows = rows();
    assert!(rows.len() > 10);
    for row in rows {
        let card = !matches!(row.kind.as_deref(), Some("adr" | "note"));
        let (column, stage) = status::from_state(row.kind.as_deref(), card, &row.state);
        assert_eq!(
            (column.map(Column::as_str), stage.as_deref()),
            (row.status.as_deref(), row.stage.as_deref()),
            "{row:?}"
        );
    }
}

#[test]
fn an_old_page_reads_through_the_table_and_migrates_to_what_it_reads_as() {
    for row in rows() {
        let path = "plans/p/x.md";
        let text = page(row.kind.as_deref(), &row.state);
        let doc = Document::parse(text.as_str());
        let before = status::read(path, &doc);
        let new = status::migrate(path, &doc).expect("an old state: always migrates");
        let after = status::read(path, &new);
        assert_eq!(before, after, "{row:?}");
        assert_eq!(new.value("state"), None, "{row:?}");
        assert_eq!(new.value("status"), row.status.as_deref(), "{row:?}");
        assert_eq!(new.value("stage"), row.stage.as_deref(), "{row:?}");
        if let Some(card) = PageCard::read("notes", path, &text) {
            assert_eq!(Some(card.column.as_str()), row.status.as_deref(), "{row:?}");
            assert_eq!(card.stage, row.stage, "{row:?}");
        }
    }
}

#[test]
fn status_wins_over_state_and_older_status_words_read_as_their_column() {
    let read = |text: &str| status::read("notes/a.md", &Document::parse(text));
    let spec = read("---\ntype: spec\nstate: draft\nstatus: blocked\n---\n");
    assert_eq!(
        (spec.column, spec.stage.as_deref()),
        (Column::Blocked, Some("draft"))
    );
    let old = read("---\nstatus: in-progress\n---\n");
    assert_eq!(old.column, Column::Doing);
    let staged = read("---\ntype: plan\nstatus: doing\nstage: grilling\n---\n");
    assert_eq!(
        (staged.column, staged.stage.as_deref()),
        (Column::Doing, Some("grilling"))
    );
    let none = read("---\ntype: ticket\n---\n");
    assert_eq!((none.column, none.named), (Column::Todo, false));
}

/// The Pages of the `status-migrate` example labelled `<label> `path``.
fn pages(label: &str) -> Vec<(String, String)> {
    example("status-migrate")
        .into_iter()
        .filter_map(|b| {
            let path = b
                .label
                .strip_prefix(&format!("{label} `"))?
                .strip_suffix('`')?;
            Some((path.to_string(), b.text))
        })
        .collect()
}

#[test]
fn status_migrate() {
    let env = TempSpace::new();
    let dir = env.dir();
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    let before = pages("Before");
    let unchanged = pages("Unchanged");
    for (path, text) in before.iter().chain(&unchanged) {
        env.put(path, text);
    }
    env.put("notes/plain.md", "# No frontmatter\n\nstate: draft\n");
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "--quiet", "-m", "Start"]);
    let space = env.spaces().default_space().clone();

    let dry = space.migrate_status(true).unwrap();
    let mut expected: Vec<String> = before.iter().map(|(p, _)| p.clone()).collect();
    expected.sort();
    assert_eq!(dry.pages, expected);
    assert_eq!(dry.commit, None);
    for (path, text) in &before {
        assert_eq!(&env.contents(path), text, "a dry run writes nothing");
    }

    let done = space.migrate_status(false).unwrap();
    assert_eq!(done.pages, expected);
    assert_eq!(done.commit.unwrap().subject, MIGRATE_SUBJECT);
    for (path, text) in pages("After") {
        assert_eq!(env.contents(&path), text, "{path}");
    }
    for (path, text) in &unchanged {
        assert_eq!(&env.contents(path), text, "{path}");
    }
    assert_eq!(
        env.contents("notes/plain.md"),
        "# No frontmatter\n\nstate: draft\n"
    );
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");

    let again = space.migrate_status(false).unwrap();
    assert_eq!((again.pages.len(), again.commit), (0, None));
    assert_eq!(
        git(&dir, &["log", "-1", "--format=%s"]).trim(),
        MIGRATE_SUBJECT
    );
}

#[test]
fn migrate_status_outside_git_writes_and_commits_nothing() {
    let env = TempSpace::new();
    env.put("t.md", "---\ntype: ticket\nstate: doing\n---\n# T\n");
    let space = env.spaces().default_space().clone();

    let done = space.migrate_status(false).unwrap();

    assert_eq!((done.pages, done.commit), (vec!["t.md".to_string()], None));
    assert_eq!(
        env.contents("t.md"),
        "---\ntype: ticket\nstatus: doing\n---\n# T\n"
    );
}

/// The lines of `text`, each with its line ending.
fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

fn key(line: &str) -> &str {
    line.split(':').next().unwrap_or("")
}

#[test]
fn migrating_changes_only_the_state_status_and_stage_lines_byte_for_byte_and_twice_is_once() {
    let mut texts: Vec<String> = pages("Before").into_iter().map(|(_, t)| t).collect();
    texts.extend(rows().iter().map(|r| page(r.kind.as_deref(), &r.state)));
    texts.push(
        "---\r\ntype: plan\r\ntitle: \"a: b\"\r\nstate: grilled\r\ntags:\r\n  - x\r\nsize: small\r\n---\r\n# P\r\n\r\nstate: body\r\n"
            .to_string(),
    );
    texts.push("---\ntype: ticket\nstate:\nid: T-1\n---\n".to_string());
    texts
        .push("---\ntype: note\nstate: 'needs-info'\nstatus: awaiting-you\n---\n# Q\n".to_string());
    texts.push("---\ntype: plan\nstate: draft\nstage: grilling\nstatus: doing\n---\n".to_string());
    texts.push("---\ntype: plan\nstatus: draft\nsize: small\n---\n".to_string());
    texts.push("---\ntype: spec\nstate: draft\nstatus: review\n---\n".to_string());
    for text in texts {
        for path in ["plans/p/plan.md", "inbox/x.md"] {
            let doc = Document::parse(text.as_str());
            let Some(new) = status::migrate(path, &doc) else {
                continue;
            };
            let new = new.as_str();
            let ours = |l: &&str| matches!(key(l), "state" | "status" | "stage");
            let kept_before: Vec<&str> = lines(&text).into_iter().filter(|l| !ours(l)).collect();
            let kept_after: Vec<&str> = lines(new).into_iter().filter(|l| !ours(l)).collect();
            assert_eq!(kept_before, kept_after, "{text:?} → {new:?}");
            assert_eq!(Document::parse(new).get("state"), None, "{new:?}");
            let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
            assert!(
                lines(new)
                    .iter()
                    .filter(|l| ours(l))
                    .all(|l| l.ends_with(eol)),
                "{new:?}"
            );
            assert_eq!(
                status::migrate(path, &Document::parse(new)),
                None,
                "twice is once: {new:?}"
            );
        }
    }
}

/// A Page with edits not yet committed is the user's: migrating refuses,
/// naming it, and writes nothing.
#[test]
fn migrate_status_refuses_pages_with_uncommitted_edits() {
    let env = TempSpace::new();
    let dir = env.dir();
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    env.put("a.md", "---\ntype: ticket\nstate: doing\n---\n# A\n");
    env.put("b.md", "---\ntype: ticket\nstate: doing\n---\n# B\n");
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "--quiet", "-m", "Start"]);
    env.put(
        "b.md",
        "---\ntype: ticket\nstate: doing\n---\n# B, half edited\n",
    );
    let space = env.spaces().default_space().clone();

    let err = space.migrate_status(false).unwrap_err().to_string();

    assert!(err.contains("b.md") && !err.contains("a.md"), "{err}");
    assert!(err.contains("uncommitted"), "{err}");
    assert_eq!(
        env.contents("a.md"),
        "---\ntype: ticket\nstate: doing\n---\n# A\n"
    );
    assert_eq!(git(&dir, &["log", "--format=%s"]).trim(), "Start");
    assert_eq!(
        space.migrate_status(true).unwrap().pages,
        ["a.md", "b.md"],
        "a dry run still lists them"
    );
}

/// A run that fails partway commits the Pages it already rewrote.
#[cfg(unix)]
#[test]
fn migrate_status_that_fails_partway_commits_what_it_wrote() {
    use std::os::unix::fs::PermissionsExt;
    let env = TempSpace::new();
    let dir = env.dir();
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    env.put("a.md", "---\ntype: ticket\nstate: doing\n---\n# A\n");
    env.put("z/b.md", "---\ntype: ticket\nstate: doing\n---\n# B\n");
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "--quiet", "-m", "Start"]);
    let locked = dir.join("z");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    let space = env.spaces().default_space().clone();

    let result = space.migrate_status(false);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert!(result.is_err(), "{result:?}");
    assert_eq!(
        git(&dir, &["log", "-1", "--format=%s"]).trim(),
        MIGRATE_SUBJECT
    );
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
    assert_eq!(
        env.contents("a.md"),
        "---\ntype: ticket\nstatus: doing\n---\n# A\n"
    );
}

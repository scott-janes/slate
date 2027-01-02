//! Code reviews' tours written by another model, through a window's Space: a
//! script stands in for Claude Code, and takes its place on the `PATH`.

use std::path::Path;
use std::time::{Duration, Instant};

use slate_core::agents::StepChoice;
use slate_core::runs::{RunLog, RunRecord};
use slate_core::watcher::ChangeKind;

use super::agents::agent_env;
use super::code_review::{TICKET, built, git};
use super::*;

const UID: &str = "t1ck3t01";
const TOLD: &str = "### 1. Two\\n\\nIt was missing.\\n\\nhunks: `a.rs:2`";
const LONG: Duration = Duration::from_secs(60);

fn today() -> Date {
    jiff::civil::date(2026, 1, 16)
}

/// What `built` makes, with Claude Code as the writer.
fn with_writer(root: &Path) -> (SpacesConfig, AgentEnv) {
    let (config, ..) = built(root);
    let ticket = root.join("notes").join(TICKET);
    let text = std::fs::read_to_string(&ticket).unwrap();
    let text = text.replace("---\ntype", &format!("---\nuid: {UID}\ntype"));
    std::fs::write(ticket, text).unwrap();
    choose(&config, AgentKind::Claude);
    (config, agent_env(root))
}

fn choose(config: &SpacesConfig, agent: AgentKind) {
    let mut settings = config.load_settings().unwrap();
    let choice = StepChoice {
        agent,
        model: "haiku".into(),
    };
    settings.agents.steps.insert("tour".into(), choice);
    config.save_settings(&settings).unwrap();
}

/// A `claude` that notes each run of it in `root`/asked, runs `first` and
/// answers `result`.
fn claude(root: &Path, first: &str, result: &str) {
    let asked = root.join("asked").display().to_string();
    let file = root.join("bin/claude");
    let text = format!(
        "#!/bin/sh\necho \"$(pwd) $(($(ls -A | wc -l))) $SLATE_AGENT_SESSION\" >> '{asked}'\ncat > '{asked}.stdin'\necho \"$@\" > '{asked}.args'\n{first}\ncat <<'END'\n{{\"subtype\":\"success\",\"is_error\":false,\"result\":\"{result}\"}}\nEND\n"
    );
    std::fs::write(file, text).unwrap();
}

/// The `PATH` of a script's own commands.
fn env_with_tools(mut env: AgentEnv) -> AgentEnv {
    env.extra = vec!["/usr/bin".into(), "/bin".into()];
    env
}

fn asked(root: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(root.join("asked")).unwrap_or_default();
    text.lines().map(str::to_string).collect()
}

/// **Write the tour**, and its end.
fn write(config: &SpacesConfig, env: &AgentEnv, tours: &Tours) -> TourView {
    let notes = notes(config);
    let head = notes.review_head(TICKET).unwrap();
    let run = tours.start("notes", TICKET, &head).unwrap();
    notes.write_tour(TICKET, run, tours, env, today(), LONG);
    notes.code_tour(TICKET, tours).unwrap()
}

fn page(config: &SpacesConfig) -> String {
    let page = notes(config).code_review_page(TICKET).unwrap();
    let text = page.path.map(|p| notes(config).read_page(&p).unwrap());
    text.unwrap_or_default()
}

fn build_run(path: &str) -> RunRecord {
    serde_json::from_value(serde_json::json!({
        "id": 1, "space": "notes", "page": path, "plan": null, "plan_uid": UID,
        "agent": "claude", "mode": "headless", "command": "claude",
        "prompt": "/sw:build \"x\" tour-notes", "session": "s1", "started": 1,
        "ended": 2, "exit_code": 0, "pages": [], "running": false,
    }))
    .unwrap()
}

fn commit(root: &Path, text: &str) -> String {
    let repo = root.join("repo");
    std::fs::write(repo.join("a.rs"), text).unwrap();
    git(&repo, &["commit", "--quiet", "-am", "More"]);
    git(&repo, &["rev-parse", "HEAD"])
}

fn set_head(config: &SpacesConfig, root: &Path, head: &str) {
    let old = notes(config).review_head(TICKET).unwrap();
    let ticket = root.join("notes").join(TICKET);
    let text = std::fs::read_to_string(&ticket).unwrap();
    std::fs::write(ticket, text.replace(&old, head)).unwrap();
}

#[test]
fn the_model_is_asked_in_an_empty_folder_and_its_tour_is_slates_own_write() {
    let root = tempfile::tempdir().unwrap();
    let (config, env) = with_writer(root.path());
    let env = env_with_tools(env);
    claude(root.path(), "", TOLD);
    std::fs::create_dir(root.path().join("notes/projects/p/plans/v1/reviews")).unwrap();
    let (watcher, timing, rx) = watched(&config);
    let notes = WindowSpace::new(&config, "notes", Some(&watcher));
    let tours = Tours::default();

    let head = notes.review_head(TICKET).unwrap();
    let run = tours.start("notes", TICKET, &head).unwrap();
    let written = notes.write_tour(TICKET, run, &tours, &env, today(), LONG);
    let review = "projects/p/plans/v1/reviews/2026-01-16-tick-001-code.md";
    assert_eq!(written.as_deref(), Some(review));
    let batch = next_batch(&watcher, &timing, &rx, &[review]);
    assert_eq!(
        batch.changes,
        [change(review, ChangeKind::Added, Origin::Own)]
    );
    let page = notes.code_review_page(TICKET).unwrap();
    assert_eq!(page.tour.unwrap().steps[0].title, "Two");
    assert_eq!(
        notes.code_tour(TICKET, &tours).unwrap(),
        TourView::default()
    );

    let asked = asked(root.path());
    let [line] = &asked[..] else {
        panic!("{asked:?}")
    };
    let [cwd, files, ..] = line.split(' ').collect::<Vec<_>>()[..] else {
        panic!("{line}")
    };
    assert_eq!(files, "0", "its folder is empty");
    assert!(line.ends_with(' '), "it has no session: {line}");
    assert!(!Path::new(cwd).exists(), "its folder goes with it: {cwd}");
    assert!(!cwd.contains("repo") && !cwd.contains("notes"), "{cwd}");
    let args = std::fs::read_to_string(root.path().join("asked.args")).unwrap();
    assert_eq!(
        args,
        "-p --model haiku --tools  --strict-mcp-config --safe-mode --disable-slash-commands --no-session-persistence --permission-mode dontAsk --output-format json\n"
    );
    let prompt = std::fs::read_to_string(root.path().join("asked.stdin")).unwrap();
    assert!(prompt.contains("hunk `a.rs:2`"), "{prompt}");
    // No run of the plan's agent: Request changes resumes the builder.
    assert!(RunLog::new(config.runs_dir()).all().is_empty());
}

#[test]
fn it_starts_once_where_the_build_ran_and_the_review_opens_meanwhile() {
    let root = tempfile::tempdir().unwrap();
    let (config, env) = with_writer(root.path());
    let env = env_with_tools(env);
    let go = root.path().join("go");
    let waits = format!("while [ ! -e '{}' ]; do sleep 0.02; done", go.display());
    claude(root.path(), &waits, TOLD);
    let notes = notes(&config);
    let batch = PageChanges {
        space: "notes".into(),
        changes: vec![change(TICKET, ChangeKind::Changed, Origin::Outside)],
    };
    let log = RunLog::new(config.runs_dir());

    // Built on another computer, or by hand.
    assert!(notes.tours_due(Some(&batch)).is_empty());
    log.append(&build_run(TICKET)).unwrap();
    // The builder writes it, or nobody does.
    let mut settings = config.load_settings().unwrap();
    settings.code_review.tour = false;
    config.save_settings(&settings).unwrap();
    assert!(notes.tours_due(Some(&batch)).is_empty());
    settings.code_review.tour = true;
    settings.agents.steps.clear();
    config.save_settings(&settings).unwrap();
    assert!(notes.tours_due(Some(&batch)).is_empty());
    choose(&config, AgentKind::Claude);

    let head = notes.review_head(TICKET).unwrap();
    let due = [(TICKET.to_string(), head.clone())];
    assert_eq!(notes.tours_due(Some(&batch)), due);
    assert!(notes.tours_due(Some(&batch)).is_empty(), "the next event");
    assert!(notes.tours_due(None).is_empty(), "the next start");

    let tours = Tours::default();
    let run = tours.start("notes", TICKET, &head).unwrap();
    assert_eq!(tours.start("notes", TICKET, &head), None, "being written");
    std::thread::scope(|s| {
        let writing =
            s.spawn(|| super::notes(&config).write_tour(TICKET, run, &tours, &env, today(), LONG));
        let until = Instant::now() + LONG;
        while asked(root.path()).is_empty() {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(10));
        }
        let view = TourView {
            writing: true,
            failed: None,
            run,
        };
        assert_eq!(notes.code_tour(TICKET, &tours).unwrap(), view);
        let runner = slate_core::runner::SystemRunner::default();
        let review = notes.code_review(TICKET, false, &runner).unwrap();
        assert!(review.tour.is_none());
        // What the user says meanwhile stays.
        let edit = ReviewEdit::Comment {
            location: None,
            quote: None,
            at: head.clone(),
            text: "Meanwhile".into(),
        };
        notes.edit_code_review(TICKET, &edit, today()).unwrap();
        std::fs::write(&go, "").unwrap();
        assert!(writing.join().unwrap().is_some());
    });
    let page = notes.code_review_page(TICKET).unwrap();
    assert_eq!(page.comments[0].text, "Meanwhile");
    assert_eq!(page.tour.unwrap().steps.len(), 1);
    assert_eq!(asked(root.path()).len(), 1);
}

#[test]
fn what_was_built_while_slate_was_closed_is_due_at_its_start() {
    let root = tempfile::tempdir().unwrap();
    let (config, _) = with_writer(root.path());
    let log = RunLog::new(config.runs_dir());
    log.append(&build_run(TICKET)).unwrap();
    let due = notes(&config).tours_due(None);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].0, TICKET);
}

#[test]
fn a_tour_for_an_older_commit_is_dropped() {
    let root = tempfile::tempdir().unwrap();
    let (config, env) = with_writer(root.path());
    let env = env_with_tools(env);
    claude(root.path(), "sleep 300", TOLD);
    let notes = notes(&config);
    let tours = Tours::default();
    let old = notes.review_head(TICKET).unwrap();
    let run = tours.start("notes", TICKET, &old).unwrap();
    std::thread::scope(|s| {
        let writing =
            s.spawn(|| super::notes(&config).write_tour(TICKET, run, &tours, &env, today(), LONG));
        let until = Instant::now() + LONG;
        while asked(root.path()).is_empty() {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(10));
        }
        // The next round comes: the one under way ends, and has no say.
        let head = commit(root.path(), "one\ntwo\nthree\n");
        set_head(&config, root.path(), &head);
        assert_eq!(
            notes.code_tour(TICKET, &tours).unwrap(),
            TourView::default()
        );
        let next = tours.start("notes", TICKET, &head).unwrap();
        assert_eq!(writing.join().unwrap(), None);
        let view = notes.code_tour(TICKET, &tours).unwrap();
        assert_eq!((view.writing, view.failed, view.run), (true, None, next));
    });
    assert_eq!(page(&config), "");

    // And so does one whose answer comes with the next round there already.
    let head = commit(root.path(), "one\ntwo\nthree\nfour\n");
    let ticket = root.path().join("notes").join(TICKET);
    let moves = format!(
        "sed -i.bak 's/^review_head: .*/review_head: {head}/' '{}'",
        ticket.display()
    );
    claude(root.path(), &moves, "### 1. Two\\nhunks: `a.rs:2-3`");
    let tours = Tours::default();
    write(&config, &env, &tours);
    assert_eq!(notes.review_head(TICKET).unwrap(), head);
    assert_eq!(page(&config), "");
}

#[test]
fn a_tour_ends_with_its_review() {
    let root = tempfile::tempdir().unwrap();
    let (config, env) = with_writer(root.path());
    let env = env_with_tools(env);
    claude(root.path(), "sleep 300", TOLD);
    let notes = notes(&config);
    let tours = Tours::default();
    let batch = PageChanges {
        space: "notes".into(),
        changes: vec![change(TICKET, ChangeKind::Changed, Origin::Own)],
    };
    let head = notes.review_head(TICKET).unwrap();
    let run = tours.start("notes", TICKET, &head).unwrap();
    std::thread::scope(|s| {
        let writing =
            s.spawn(|| super::notes(&config).write_tour(TICKET, run, &tours, &env, today(), LONG));
        let until = Instant::now() + LONG;
        while asked(root.path()).is_empty() {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(10));
        }
        // It still waits: the change was of something else.
        notes.end_tours(&batch, &tours);
        assert!(notes.code_tour(TICKET, &tours).unwrap().writing);

        // Approved, sent back or moved by hand.
        let ticket = root.path().join("notes").join(TICKET);
        let text = std::fs::read_to_string(&ticket).unwrap();
        std::fs::write(ticket, text.replace("awaiting-you", "done")).unwrap();
        notes.end_tours(&batch, &tours);
        assert_eq!(writing.join().unwrap(), None);
    });
    assert_eq!(
        notes.code_tour(TICKET, &tours).unwrap(),
        TourView::default()
    );
}

#[test]
fn a_failure_says_why_and_changes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let (config, env) = with_writer(root.path());
    let env = env_with_tools(env);
    let tours = Tours::default();
    let why = |tours: &Tours| {
        let view = write(&config, &env, tours);
        assert!(!view.writing);
        view.failed.unwrap()
    };
    claude(root.path(), "", "I would rather not.");
    assert_eq!(why(&tours), "what it wrote is no tour: it has no steps");
    claude(root.path(), "echo 'Please log in' >&2; exit 1", "");
    assert_eq!(
        why(&tours),
        "Claude Code ended without an answer: Please log in"
    );
    choose(&config, AgentKind::OpenCode);
    assert_eq!(
        why(&tours),
        "slate can't be sure that OpenCode runs without tools, so it never writes a tour: pick Claude Code in Settings → Agents → Steps"
    );
    choose(&config, AgentKind::Claude);
    std::fs::remove_file(root.path().join("bin/claude")).unwrap();
    let said = why(&tours);
    assert!(said.starts_with("Claude Code isn't installed"), "{said}");
    assert_eq!(page(&config), "");

    // Asked again, it is written, and the failure is forgotten.
    agent_env(root.path());
    claude(root.path(), "", TOLD);
    assert_eq!(write(&config, &env, &tours), TourView::default());
    assert!(page(&config).contains("### 1. Two"), "{}", page(&config));
}

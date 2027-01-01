//! `make bench`: times slate-core on a generated Space of 10k Pages and 50k
//! tasks, against the budgets in `docs/bench.md`, and exits non-zero when
//! one is missed. Not part of `make check`; run it in release.
//!
//! - cold start: load the config, list the Pages, open the (built) search
//!   index and catch it up, Today across Spaces;
//! - search: the median of a few queries;
//! - Board: as the app builds it, the review gate (`review_gate`: REVIEW's
//!   pending changes, from git) then `page_board_gated` with the default
//!   filter; the Space is a git repo, committed a month ago, then 20
//!   tickets changed in a commit of Claude's (all 20 gated, and their
//!   plans); the gate is timed once more with every Page in another
//!   computer's list of reviewed ones;
//! - save: a Page saved as the editor saves it (`write_over`), the median
//!   and the slowest of 25, beside what the disk takes for a bare sync of the same
//!   text (most of a save; set `TMPDIR` to time another disk than /tmp's);
//! - watcher burst: 1k Pages written at once, until the watcher's batches
//!   (debounced, `DEBOUNCE`) have reported every one and the search index
//!   has followed them.
//!
//! Everything lives in a temp dir; the real config, cache and home are
//! never touched.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use jiff::civil::date;
use slate_core::board::BoardFilter;
use slate_core::search::SearchIndex;
use slate_core::spaces::SpacesConfig;
use slate_core::watcher::{DEBOUNCE, RealTiming, Watcher};

const PAGES: usize = 10_000;
const TASKS_PER_PAGE: usize = 5;
const PLANS: usize = 200;
const BURST: usize = 1_000;

struct Budget {
    name: &'static str,
    limit: Option<Duration>,
}

const BUDGETS: [Budget; 5] = [
    Budget {
        name: "cold start",
        limit: Some(Duration::from_millis(1000)),
    },
    Budget {
        name: "search",
        limit: Some(Duration::from_millis(100)),
    },
    Budget {
        name: "Board build",
        limit: Some(Duration::from_millis(200)),
    },
    Budget {
        name: "save",
        limit: None,
    },
    Budget {
        name: "1k-file watcher burst",
        limit: None,
    },
];

/// The Page `time_saves` saves.
const SAVED: &str = "notes/1/note-401.md";

const WORDS: [&str; 12] = [
    "heron", "reeds", "login", "schema", "cookie", "river", "ledger", "budget", "kestrel",
    "harbour", "lantern", "meadow",
];

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A Space of `PAGES` Pages: `PLANS` plans with a ticket each, the rest
/// notes; every Page holds `TASKS_PER_PAGE` tasks.
fn generate(space: &Path) {
    let statuses = ["todo", "in-progress", "awaiting-you", "blocked"];
    let tasks = |n: usize| -> String {
        (0..TASKS_PER_PAGE)
            .map(|t| {
                let status = statuses[(n + t) % statuses.len()];
                let done = if t == 0 { "x" } else { " " };
                format!("* [{done}] Task {n}-{t} [status: {status}]\n")
            })
            .collect()
    };
    let mut written = 0;
    for p in 0..PLANS {
        let dir = space.join(format!("projects/p{}/plans/2026-12-01-plan-{p}", p % 20));
        write(
            &dir.join("plan.md"),
            &format!(
                "---\ntype: plan\nstate: building\n---\n# Plan {p}\n\n{}",
                tasks(written)
            ),
        );
        written += 1;
        write(
            &dir.join(format!("tickets/TICK-{p:03}-work.md")),
            &format!(
                "---\ntype: ticket\nid: TICK-{p:03}\nstate: doing\n---\n# TICK-{p:03}: Work\n\n{}",
                tasks(written)
            ),
        );
        written += 1;
    }
    while written < PAGES {
        let n = written;
        let word = WORDS[n % WORDS.len()];
        write(
            &space.join(format!("notes/{}/note-{n}.md", n % 100)),
            &format!(
                "# Note {n}\n\nA {word} by the {} and [[notes/{}/note-{}]].\n\n{}",
                WORDS[(n / 7) % WORDS.len()],
                (n + 1) % 100,
                n + 1,
                tasks(n)
            ),
        );
        written += 1;
    }
}

fn main() {
    let root = tempfile::tempdir().unwrap();
    // `make bench` times everything; `bench save` only the saves, in
    // seconds, for trying one disk after another.
    let only_saves = std::env::args().nth(1).is_some_and(|a| a == "save");
    let space_dir = root.path().join("home/bench");
    let config_dir = root.path().join("config");
    write(
        &config_dir.join("config.toml"),
        &format!(
            "[[space]]\nname = \"bench\"\npath = '{}'\n",
            space_dir.display()
        ),
    );
    let config = || {
        SpacesConfig::new(&config_dir, root.path().join("home"))
            .with_cache_root(root.path().join("cache"))
            .with_data_root(root.path().join("data"))
    };
    let today = date(2026, 12, 24);

    if only_saves {
        write(&space_dir.join(SAVED), "# Note\n\nA heron by the river.\n");
        let spaces = config().load().unwrap();
        println!("save: median {:?}", time_saves(spaces.default_space()));
        return;
    }

    let t = Instant::now();
    generate(&space_dir);
    println!(
        "generated {PAGES} Pages, {} tasks in {:?}",
        PAGES * TASKS_PER_PAGE,
        t.elapsed()
    );
    let t = Instant::now();
    commit_history(&space_dir);
    println!(
        "git history (all a month ago, then Claude's 20 tickets): {:?}",
        t.elapsed()
    );

    // The first open builds the index (once per Space; not budgeted).
    let t = Instant::now();
    {
        let config = config();
        let spaces = config.load().unwrap();
        SearchIndex::open(&config, spaces.get(Some("bench")).unwrap()).unwrap();
    }
    println!("first index build: {:?}", t.elapsed());

    let mut times = Vec::new();

    let t = Instant::now();
    let config = config();
    let spaces = config.load().unwrap();
    let space = spaces.get(Some("bench")).unwrap();
    let pages = space.pages().unwrap();
    let mut index = SearchIndex::open(&config, space).unwrap();
    spaces.today(today).unwrap();
    times.push(t.elapsed());
    assert_eq!(pages.len(), PAGES);

    let mut searches: Vec<Duration> = ["heron", "lantern meadow", "kest", "task 99"]
        .iter()
        .map(|q| {
            let t = Instant::now();
            let found = index.search(q, 50).unwrap();
            let took = t.elapsed();
            assert!(!found.hits.is_empty(), "no hits for {q}");
            took
        })
        .collect();
    searches.sort();
    times.push(searches[searches.len() / 2]);

    let t = Instant::now();
    let now = slate_core::history::now().as_secs() as i64;
    let gated = space.review_gate(&config, now, &[]);
    let gate_took = t.elapsed();
    let board = space
        .page_board_gated(&BoardFilter::default(), today, &gated)
        .unwrap();
    times.push(t.elapsed());
    println!("  of which the review gate: {gate_took:?}");
    list_reviewed(&space_dir);
    let t = Instant::now();
    let still = space.review_gate(&config, now, &[]);
    println!(
        "  the same, all reviewed elsewhere before: {:?}",
        t.elapsed()
    );
    assert_eq!(still, gated);
    assert_eq!(gated.len(), 40, "Claude's 20 tickets and their plans");
    assert!(!board.in_progress.is_empty());

    times.push(time_saves(space));

    let (tx, rx) = channel();
    let watcher = Watcher::start(space, DEBOUNCE, Arc::new(RealTiming::default()), move |c| {
        let _ = tx.send(c);
    })
    .unwrap();
    let t = Instant::now();
    let burst: BTreeSet<String> = (0..BURST).map(|n| format!("burst/b-{n}.md")).collect();
    for path in &burst {
        write(&space_dir.join(path), "# Burst\n\nA kestrel.\n");
    }
    let mut seen = BTreeSet::new();
    while seen.len() < burst.len() {
        let changes = rx
            .recv_timeout(Duration::from_secs(30))
            .expect("watcher batch");
        index.update(space, &changes).unwrap();
        seen.extend(
            changes
                .into_iter()
                .map(|c| c.path)
                .filter(|p| burst.contains(p)),
        );
    }
    times.push(t.elapsed());
    drop(watcher);

    let mut missed = false;
    println!();
    for (budget, took) in BUDGETS.iter().zip(&times) {
        let verdict = match budget.limit {
            Some(limit) if *took <= limit => format!("ok (< {limit:?})"),
            Some(limit) => {
                missed = true;
                format!("OVER (budget {limit:?})")
            }
            None => "no budget".to_string(),
        };
        println!("{:<24} {:>12?}  {verdict}", budget.name, took);
    }
    if missed {
        std::process::exit(1);
    }
}

/// The median time of saving a Page; prints the slowest too, and the disk's
/// own time to sync the same text, taken in turn with the saves.
fn time_saves(space: &slate_core::spaces::Space) -> Duration {
    const SAVES: usize = 25;
    let page = SAVED;
    let bare = space.path().join(".bare-sync");
    let (mut saves, mut syncs) = (Vec::new(), Vec::new());
    for n in 0..SAVES {
        let before = space.read(page).unwrap().text().to_string();
        let text = format!("{before}\nLine {n}.\n");
        let t = Instant::now();
        space
            .write_over(page, &before, &text, slate_core::pages::Author::User)
            .unwrap();
        saves.push(t.elapsed());
        let t = Instant::now();
        let mut file = std::fs::File::create(&bare).unwrap();
        std::io::Write::write_all(&mut file, text.as_bytes()).unwrap();
        file.sync_all().unwrap();
        syncs.push(t.elapsed());
    }
    std::fs::remove_file(&bare).unwrap();
    saves.sort();
    syncs.sort();
    println!(
        "  saves: slowest {:?}; a bare sync on this disk: median {:?}, slowest {:?}",
        saves[SAVES - 1],
        syncs[SAVES / 2],
        syncs[SAVES - 1]
    );
    saves[SAVES / 2]
}

/// Runs git in `dir`, its commits dated `when` (a Unix time, or now).
fn git(dir: &Path, when: Option<&str>, args: &[&str]) {
    let mut cmd = std::process::Command::new("git");
    if let Some(when) = when {
        cmd.env("GIT_AUTHOR_DATE", when)
            .env("GIT_COMMITTER_DATE", when);
    }
    let out = cmd
        .args(["-c", "user.name=Bench", "-c", "user.email=b@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Another computer's lists, of every Page as it was before Claude's change.
fn list_reviewed(dir: &Path) {
    let out = std::process::Command::new("git")
        .args(["ls-tree", "-r", "HEAD^"])
        .current_dir(dir)
        .output()
        .unwrap();
    let head = std::process::Command::new("git")
        .args(["rev-parse", "HEAD^"])
        .current_dir(dir)
        .output()
        .unwrap();
    let head = String::from_utf8_lossy(&head.stdout).trim().to_string();
    let mut lists: std::collections::BTreeMap<String, String> = Default::default();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        // `<mode> blob <id><tab><path>`
        let (what, path) = line.split_once('\t').unwrap();
        let blob = what.rsplit(' ').next().unwrap();
        let parts: Vec<&str> = path.splitn(3, '/').collect();
        let (folder, inside) = match parts[..] {
            ["projects", name, rest] => (format!("projects/{name}/"), rest),
            _ => (String::new(), path),
        };
        lists
            .entry(folder)
            .or_insert_with(|| "slate-reviewed 1 complete\n".to_string())
            .push_str(&format!("{blob} {head} 1000000000 {inside}\n"));
    }
    for (folder, list) in lists {
        write(&dir.join(folder).join(".slate/reviewed/other"), &list);
    }
}

/// Makes the Space a git repo as a real one is: everything committed a
/// month ago (before REVIEW's week), then Claude's change to 20 tickets, so
/// the review gate has history to read.
fn commit_history(dir: &Path) {
    let month_ago = format!(
        "@{} +0000",
        slate_core::history::now().as_secs() - 30 * 24 * 3600
    );
    git(dir, None, &["init", "--quiet"]);
    git(dir, None, &["add", "-A"]);
    git(
        dir,
        Some(&month_ago),
        &["commit", "--quiet", "-m", "slate: start"],
    );
    for p in 0..20 {
        let ticket = dir.join(format!(
            "projects/p{}/plans/2026-12-01-plan-{p}/tickets/TICK-{p:03}-work.md",
            p % 20
        ));
        let text = std::fs::read_to_string(&ticket).unwrap();
        write(&ticket, &format!("{text}\nClaude was here.\n"));
    }
    git(dir, None, &["add", "-A"]);
    git(
        dir,
        None,
        &["commit", "--quiet", "-m", "slate (claude): 20 pages"],
    );
}

//! INSIGHTS: every number on its tiles and the weekly review page, computed
//! from frontmatter and real git history in temp repositories, with a fixed
//! today and UTC as the time zone.

mod support;

use std::path::Path;
use std::process::Command;

use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use slate_core::insights::{InsightsError, InsightsQuery, Item};
use support::TempSpace;

const TODAY: Date = date(2026, 12, 24);

fn git(dir: &Path, args: &[&str], day: Option<&str>) -> String {
    let mut cmd = Command::new("git");
    cmd.args([
        "-c",
        "user.name=Tester",
        "-c",
        "user.email=t@example.com",
        "-c",
        "commit.gpgsign=false",
    ])
    .args(args)
    .current_dir(dir);
    if let Some(day) = day {
        let when = format!("{day}T12:00:00+00:00");
        cmd.env("GIT_AUTHOR_DATE", &when)
            .env("GIT_COMMITTER_DATE", &when);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Spaces `names`, each its own fresh repository.
fn repos(names: &[&str]) -> TempSpace {
    let env = TempSpace::with(names);
    for name in names {
        git(
            &env.dir_of(name),
            &["init", "--quiet", "--initial-branch=main"],
            None,
        );
    }
    env
}

/// Writes `pages` in `space` and commits them on `day` (noon UTC) with
/// `subject`.
fn commit_in(env: &TempSpace, space: &str, day: &str, subject: &str, pages: &[(&str, &str)]) {
    for (path, text) in pages {
        env.put_in(space, path, text);
    }
    let dir = env.dir_of(space);
    git(&dir, &["add", "-A"], None);
    git(&dir, &["commit", "--quiet", "-m", subject], Some(day));
}

fn commit(env: &TempSpace, day: &str, subject: &str, pages: &[(&str, &str)]) {
    commit_in(env, "notes", day, subject, pages);
}

fn query(days: u32) -> InsightsQuery {
    InsightsQuery {
        days,
        space: None,
        stale_days: 7,
    }
}

fn ticket(id: &str, state: &str, done: Option<&str>) -> String {
    let done = done.map(|d| format!("done: {d}\n")).unwrap_or_default();
    format!("---\ntype: ticket\nstate: {state}\n{done}---\n# {id}: Work\n")
}

fn paths(items: &[Item]) -> Vec<&str> {
    items.iter().map(|i| i.path.as_str()).collect()
}

#[test]
fn cards_done_per_day_count_page_cards_and_line_cards_by_their_done_date() {
    let env = TempSpace::new();
    let t = "projects/slate/tickets";
    env.put(
        &format!("{t}/TICK-001.md"),
        &ticket("TICK-001", "done", Some("2026-12-11")),
    );
    env.put(
        &format!("{t}/TICK-002.md"),
        &ticket("TICK-002", "done", Some("2026-12-21")),
    );
    env.put(
        &format!("{t}/TICK-003.md"),
        &ticket("TICK-003", "done", Some("2026-12-21")),
    );
    // Before the range, and Done without a date: not counted.
    env.put(
        &format!("{t}/TICK-004.md"),
        &ticket("TICK-004", "done", Some("2026-12-10")),
    );
    env.put(
        &format!("{t}/TICK-005.md"),
        &ticket("TICK-005", "done", None),
    );
    env.put(
        &format!("{t}/TICK-006.md"),
        &ticket("TICK-006", "doing", None),
    );
    env.put(
        "inbox/cards.md",
        "* [x] Write docs [status: in-progress] [done: 2026-12-24]\n\
         * [ ] Not done [status: in-progress]\n",
    );
    // A todo is personal, not counted.
    env.put("todo.md", "* [x] Buy milk [done: 2026-12-24]\n");

    let insights = env
        .spaces()
        .insights(&query(14), TODAY, &TimeZone::UTC)
        .unwrap();
    let t = &insights.throughput;

    assert_eq!(
        (insights.from.as_str(), insights.to.as_str()),
        ("2026-12-11", "2026-12-24")
    );
    assert_eq!(t.days.len(), 14);
    let counts: Vec<usize> = t.days.iter().map(|d| d.count).collect();
    assert_eq!(counts, [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 1]);
    assert_eq!(t.days[0].date, "2026-12-11");
    assert_eq!(t.total, 4);
    assert_eq!(t.per_day, 0.3);
    let best = t.best.as_ref().unwrap();
    assert_eq!((best.date.as_str(), best.count), ("2026-12-21", 2));
    assert_eq!(
        paths(&t.items),
        [
            "inbox/cards.md",
            "projects/slate/tickets/TICK-002.md",
            "projects/slate/tickets/TICK-003.md",
            "projects/slate/tickets/TICK-001.md",
        ],
        "newest first"
    );
    assert_eq!(t.items[0].line, Some(1));
    assert_eq!(t.items[0].title, "Write docs");
    assert_eq!(t.items[1].title, "TICK-002: Work");
}

#[test]
fn the_range_is_7_14_30_or_90_days() {
    let env = TempSpace::new();
    let week = env
        .spaces()
        .insights(&query(7), TODAY, &TimeZone::UTC)
        .unwrap();
    assert_eq!(week.from, "2026-12-18");
    assert_eq!(week.throughput.days.len(), 7);
    assert!(week.throughput.best.is_none());
    assert!(matches!(
        env.spaces().insights(&query(10), TODAY, &TimeZone::UTC),
        Err(InsightsError::BadRange { days: 10 })
    ));
}

#[test]
fn cycle_time_runs_from_in_progress_to_done_in_history() {
    let env = repos(&["notes"]);
    let t = "projects/slate/tickets";
    let a = format!("{t}/TICK-001.md");
    let b = format!("{t}/TICK-002.md");
    let c = format!("{t}/TICK-003.md");
    commit(
        &env,
        "2026-12-10",
        "slate: 1 page",
        &[(&a, &ticket("TICK-001", "todo", None))],
    );
    commit(
        &env,
        "2026-12-14",
        "slate (claude): 1 page",
        &[(&a, &ticket("TICK-001", "doing", None))],
    );
    commit(
        &env,
        "2026-12-17",
        "slate (claude): 1 page",
        &[(&a, &ticket("TICK-001", "done", Some("2026-12-17")))],
    );
    // Made already in progress; done 6 days later.
    commit(
        &env,
        "2026-12-15",
        "slate: 1 page",
        &[(&b, &ticket("TICK-002", "doing", None))],
    );
    commit(
        &env,
        "2026-12-21",
        "slate: 1 page",
        &[(&b, &ticket("TICK-002", "done", Some("2026-12-21")))],
    );
    // Done without ever being in progress: no cycle time.
    commit(
        &env,
        "2026-12-22",
        "slate: 1 page",
        &[(&c, &ticket("TICK-003", "done", Some("2026-12-22")))],
    );
    // Five weeks back: the trend's first week.
    let d = format!("{t}/TICK-004.md");
    commit(
        &env,
        "2026-11-16",
        "slate: 1 page",
        &[(&d, &ticket("TICK-004", "doing", None))],
    );
    commit(
        &env,
        "2026-11-20",
        "slate: 1 page",
        &[(&d, &ticket("TICK-004", "done", Some("2026-11-20")))],
    );
    // `slate migrate-status` rewrites words, not columns: left out.
    let migrated =
        |id: &str, day: &str| ticket(id, "done", Some(day)).replace("state: done", "status: done");
    commit(
        &env,
        "2026-12-23",
        slate_core::status::MIGRATE_SUBJECT,
        &[
            (&a, &migrated("TICK-001", "2026-12-17")),
            (&b, &migrated("TICK-002", "2026-12-21")),
        ],
    );

    let insights = env
        .spaces()
        .insights(&query(14), TODAY, &TimeZone::UTC)
        .unwrap();
    let cycle = &insights.cycle;

    assert_eq!(cycle.count, 2);
    assert_eq!(cycle.median, Some(4.5));
    assert_eq!(cycle.p90, Some(6.0));
    assert_eq!(
        paths(&cycle.items),
        [b.as_str(), a.as_str()],
        "slowest first"
    );
    assert_eq!(cycle.items[0].detail, "6.0d");
    let weeks: Vec<(&str, Option<f64>)> = cycle
        .weeks
        .iter()
        .map(|w| (w.label.as_str(), w.median))
        .collect();
    assert_eq!(
        weeks,
        [
            ("w47", Some(4.0)),
            ("w48", None),
            ("w49", None),
            ("w50", None),
            ("w51", Some(3.0)),
            ("w52", Some(6.0)),
        ]
    );
    assert_eq!(cycle.earlier, Some(4.0));
    assert_eq!(cycle.change_pct, Some(13));
}

#[test]
fn grill_rounds_count_closed_rounds_answered_questions_and_time_to_answer() {
    let env = repos(&["notes"]);
    let g = "projects/slate/plans/v1/grill";
    let open_round = "---\ntype: grill-round\nplan: v1\nround: 1\nstatus: awaiting-you\n---\n# Grill\n\n\
                      * [ ] **Q1** Which?\n  * suggestion: A\n  * answer:\n\
                      * [ ] **Q2** Where?\n  * suggestion: B\n  * answer:\n";
    let answered = "---\ntype: grill-round\nplan: v1\nround: 1\nstatus: answered\ndone: 2026-12-13\n---\n# Grill\n\n\
                    * [x] **Q1** Which?\n  * suggestion: A\n  * answer:\n\
                    * [x] **Q2** Where?\n  * suggestion: B\n  * answer: C\n";
    let second = "---\ntype: grill-round\nplan: v1\nround: 2\nstatus: awaiting-you\n---\n# Grill\n\n\
                  * [x] **Q1** How?\n  * suggestion: A\n  * answer:\n\
                  * [ ] **Q2** When?\n  * suggestion: B\n  * answer:\n";
    env.put(
        "projects/slate/plans/v1/plan.md",
        "---\ntype: plan\nstate: active\n---\n# slate v1\n",
    );
    commit(
        &env,
        "2026-12-12",
        "slate (claude): 1 page",
        &[(&format!("{g}/round-01.md"), open_round)],
    );
    commit(
        &env,
        "2026-12-13",
        "slate: 1 page",
        &[(&format!("{g}/round-01.md"), answered)],
    );
    commit(
        &env,
        "2026-12-22",
        "slate (claude): 1 page",
        &[(&format!("{g}/round-02.md"), second)],
    );
    // Answered before the range: not counted.
    env.put(
        &format!("{g}/round-00.md"),
        "---\ntype: grill-round\nstatus: answered\ndone: 2026-11-01\n---\n* [x] Old?\n",
    );

    let insights = env
        .spaces()
        .insights(&query(14), TODAY, &TimeZone::UTC)
        .unwrap();
    let grill = &insights.grill;

    assert_eq!((grill.closed, grill.rounds, grill.open_rounds), (1, 2, 1));
    assert_eq!((grill.answered, grill.questions, grill.accepted), (3, 4, 2));
    assert_eq!(grill.avg_hours, Some(24.0));
    assert_eq!(
        paths(&grill.items),
        [format!("{g}/round-02.md"), format!("{g}/round-01.md")]
    );
    assert_eq!(grill.items[0].title, "Grill: slate v1 #2");
    assert_eq!(grill.items[0].detail, "1 open");
    assert_eq!(grill.items[1].detail, "answered 2026-12-13");
}

#[test]
fn blocked_by_reason_groups_the_blocked_cards_by_their_reason() {
    let env = TempSpace::new();
    let blocked = |reason: &str| {
        format!("---\ntype: ticket\nstatus: blocked\nblocked_reason: {reason}\n---\n# T\n")
    };
    env.put("t/TICK-001.md", &blocked("waiting on the API key"));
    env.put("t/TICK-002.md", &blocked("waiting on the API key"));
    env.put("t/TICK-003.md", &blocked("needs a design"));
    env.put(
        "t/TICK-004.md",
        "---\ntype: ticket\nstatus: blocked\n---\n# T\n",
    );
    // A reason that reads "no reason" is still a reason, not none.
    env.put("t/TICK-006.md", &blocked("no reason"));
    // Not Blocked: an old reason there doesn't count.
    env.put(
        "t/TICK-005.md",
        "---\ntype: ticket\nstatus: doing\nblocked_reason: stale\n---\n# T\n",
    );

    let insights = env
        .spaces()
        .insights(&query(14), TODAY, &TimeZone::UTC)
        .unwrap();
    let blocked = &insights.blocked;

    let groups: Vec<(&str, usize)> = blocked
        .groups
        .iter()
        .map(|g| (g.reason.as_str(), g.count))
        .collect();
    assert_eq!(
        groups,
        [
            ("waiting on the API key", 2),
            ("needs a design", 1),
            ("no reason", 1),
            ("no reason", 1)
        ]
    );
    assert_eq!(
        paths(&blocked.items),
        [
            "t/TICK-001.md",
            "t/TICK-002.md",
            "t/TICK-003.md",
            "t/TICK-004.md",
            "t/TICK-006.md"
        ]
    );
    assert_eq!(blocked.items[3].detail, "no reason");
    // The card with none is in the last group; the literal one sorts as a reason.
    let none: Vec<bool> = blocked.groups.iter().map(|g| g.none).collect();
    assert_eq!(none, [false, false, false, true]);
}

#[test]
fn stale_cards_are_open_cards_whose_page_has_not_changed_in_n_days() {
    let env = repos(&["notes"]);
    let t = "projects/slate/tickets";
    commit(
        &env,
        "2026-12-05",
        "slate: 2 pages",
        &[
            (
                &format!("{t}/TICK-001.md"),
                &ticket("TICK-001", "todo", None),
            ),
            ("inbox/cards.md", "* [ ] Old card [status: blocked]\n"),
        ],
    );
    commit(
        &env,
        "2026-12-16",
        "slate: 1 page",
        &[(
            &format!("{t}/TICK-002.md"),
            &ticket("TICK-002", "doing", None),
        )],
    );
    commit(
        &env,
        "2026-12-20",
        "slate: 1 page",
        &[(
            &format!("{t}/TICK-003.md"),
            &ticket("TICK-003", "doing", None),
        )],
    );
    // Done, and committed long ago: not stale.
    commit(
        &env,
        "2026-11-01",
        "slate: 1 page",
        &[(
            &format!("{t}/TICK-004.md"),
            &ticket("TICK-004", "done", Some("2026-11-01")),
        )],
    );
    // Changed since its last commit: fresh.
    commit(
        &env,
        "2026-12-01",
        "slate: 1 page",
        &[(
            &format!("{t}/TICK-005.md"),
            &ticket("TICK-005", "todo", None),
        )],
    );
    env.put(
        &format!("{t}/TICK-005.md"),
        &ticket("TICK-005", "doing", None),
    );

    let insights = env
        .spaces()
        .insights(&query(14), TODAY, &TimeZone::UTC)
        .unwrap();
    let stale = &insights.stale;

    assert_eq!(stale.days, 7);
    let rows: Vec<(&str, &str)> = stale
        .items
        .iter()
        .map(|i| (i.title.as_str(), i.detail.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("Old card", "19d"),
            ("TICK-001: Work", "19d"),
            ("TICK-002: Work", "8d")
        ]
    );
    assert_eq!(stale.items[0].line, Some(1));
}

#[test]
fn per_project_counts_open_in_progress_blocked_and_done_in_the_range() {
    let env = TempSpace::new();
    env.put(
        "projects/alpha/t/TICK-001.md",
        &ticket("TICK-001", "todo", None),
    );
    env.put(
        "projects/alpha/t/TICK-002.md",
        &ticket("TICK-002", "review", None),
    );
    env.put(
        "projects/alpha/t/TICK-003.md",
        &ticket("TICK-003", "doing", None),
    );
    env.put(
        "projects/alpha/t/TICK-004.md",
        &ticket("TICK-004", "done", Some("2026-12-20")),
    );
    env.put(
        "projects/alpha/t/TICK-005.md",
        &ticket("TICK-005", "done", Some("2026-11-20")),
    );
    env.put(
        "projects/beta/t/TICK-001.md",
        &ticket("TICK-001", "blocked", None),
    );
    env.put("inbox/cards.md", "* [ ] Loose [status: in-progress]\n");

    let insights = env
        .spaces()
        .insights(&query(14), TODAY, &TimeZone::UTC)
        .unwrap();
    let rows: Vec<(&str, usize, usize, usize, usize)> = insights
        .projects
        .rows
        .iter()
        .map(|r| (r.project.as_str(), r.open, r.in_progress, r.blocked, r.done))
        .collect();
    assert_eq!(
        rows,
        [
            ("alpha", 2, 1, 0, 1),
            ("beta", 0, 0, 1, 0),
            ("no project", 0, 1, 0, 0)
        ]
    );
    let t = &insights.projects.total;
    assert_eq!((t.open, t.in_progress, t.blocked, t.done), (2, 2, 1, 1));
    assert_eq!(
        insights.projects.items.len(),
        6,
        "the open and done-in-range Cards"
    );
}

#[test]
fn insights_span_every_space_or_just_one() {
    let env = TempSpace::with(&["work", "home"]);
    env.put_in(
        "work",
        "t/TICK-001.md",
        &ticket("TICK-001", "done", Some("2026-12-24")),
    );
    env.put_in(
        "home",
        "t/TICK-002.md",
        &ticket("TICK-002", "done", Some("2026-12-24")),
    );

    let all = env
        .spaces()
        .insights(&query(7), TODAY, &TimeZone::UTC)
        .unwrap();
    assert_eq!(all.spaces, ["work", "home"]);
    assert_eq!(all.throughput.total, 2);
    assert_eq!(all.throughput.items[1].space, "home");

    let one = InsightsQuery {
        space: Some("home".to_string()),
        ..query(7)
    };
    let home = env.spaces().insights(&one, TODAY, &TimeZone::UTC).unwrap();
    assert_eq!(home.spaces, ["home"]);
    assert_eq!(paths(&home.throughput.items), ["t/TICK-002.md"]);
}

#[test]
fn a_space_without_git_has_no_history_numbers() {
    let env = TempSpace::new();
    env.put("t/TICK-001.md", &ticket("TICK-001", "todo", None));
    let insights = env
        .spaces()
        .insights(&query(14), TODAY, &TimeZone::UTC)
        .unwrap();
    assert_eq!(insights.cycle.median, None);
    // Its age comes from the file instead: written just now.
    assert!(insights.stale.items.is_empty());
}

fn weekly_fixture() -> TempSpace {
    let env = repos(&["notes"]);
    let t = "projects/slate/tickets";
    commit(
        &env,
        "2026-12-14",
        "slate: 1 page",
        &[(
            &format!("{t}/TICK-001.md"),
            &ticket("TICK-001", "doing", None),
        )],
    );
    commit(
        &env,
        "2026-12-22",
        "slate (claude): 2 pages",
        &[
            (
                &format!("{t}/TICK-001.md"),
                &ticket("TICK-001", "done", Some("2026-12-22")),
            ),
            ("notes/idea.md", "# Idea\n\none\ntwo\n"),
        ],
    );
    commit(
        &env,
        "2026-12-23",
        "slate: 1 page",
        &[(
            "projects/slate/plans/v1/grill/round-01.md",
            "---\ntype: grill-round\nstatus: answered\ndone: 2026-12-23\n---\n# Grill\n\n\
             * [x] **Q1** Which?\n  * suggestion: A\n  * answer:\n",
        )],
    );
    // Last week's: not in this week's review.
    env.put(
        &format!("{t}/TICK-002.md"),
        &ticket("TICK-002", "done", Some("2026-12-18")),
    );
    env.put(
        "inbox/cards.md",
        "* [x] Ship it [status: in-progress] [done: 2026-12-21]\n",
    );
    env
}

#[test]
fn the_weekly_review_page_lists_the_week_from_done_dates_grill_rounds_and_history() {
    let env = weekly_fixture();
    let space = env.spaces().default_space().clone();
    let (path, text) = space.weekly_review_page(TODAY, &TimeZone::UTC).unwrap();
    assert_eq!(path, "reviews/weekly/2026-W52.md");
    assert_eq!(
        text,
        "---\n\
         type: review\n\
         review: weekly\n\
         week: 2026-W52\n\
         created: 2026-12-24\n\
         ---\n\
         # Weekly review: 2026-W52\n\
         \n\
         Mon Dec 21 – Sun Dec 27, 2026 in `notes`. slate wrote this from Done dates, grill rounds and History; edit it as you like. `/sw:retro` reads it.\n\
         \n\
         ## Done (2)\n\
         \n\
         - [[projects/slate/tickets/TICK-001|TICK-001: Work]] · Tue Dec 22\n\
         - [[inbox/cards|Ship it]] · Mon Dec 21\n\
         \n\
         ## Grill rounds answered (1)\n\
         \n\
         - [[projects/slate/plans/v1/grill/round-01|Grill]] · 1 question, 1 suggestion accepted\n\
         \n\
         ## Pages created (2)\n\
         \n\
         - [[notes/idea]]\n\
         - [[projects/slate/plans/v1/grill/round-01]]\n\
         \n\
         ## Claude vs you\n\
         \n\
         - Claude: 7 lines in 1 commit\n\
         - You: 10 lines in 1 commit\n\
         \n\
         ## Notes\n\
         \n\
         - \n"
    );
}

#[test]
fn the_weekly_review_is_written_once_and_never_written_over() {
    let env = weekly_fixture();
    let space = env.spaces().default_space().clone();

    let first = space.write_weekly_review(TODAY, &TimeZone::UTC).unwrap();
    assert!(first.created);
    assert_eq!(first.path, "reviews/weekly/2026-W52.md");
    let written = env.contents("reviews/weekly/2026-W52.md");
    assert!(written.starts_with("---\ntype: review\n"));

    // Edited afterwards; a second run leaves it alone and says where it is.
    env.put("reviews/weekly/2026-W52.md", "# My own notes\n");
    let again = space
        .write_weekly_review(date(2026, 12, 26), &TimeZone::UTC)
        .unwrap();
    assert!(!again.created);
    assert_eq!(again.path, "reviews/weekly/2026-W52.md");
    assert_eq!(
        env.contents("reviews/weekly/2026-W52.md"),
        "# My own notes\n"
    );
}

#[test]
fn the_weekly_review_names_the_iso_week_across_a_year_end() {
    let env = TempSpace::new();
    let space = env.spaces().default_space().clone();
    let (path, text) = space
        .weekly_review_page(date(2027, 1, 1), &TimeZone::UTC)
        .unwrap();
    assert_eq!(path, "reviews/weekly/2026-W53.md");
    assert_eq!(text, support::block("weekly-review-empty", "Output"));
}

/// The Board rule: a line Card on a Page that is a Page card is counted
/// as the Page card, once.
#[test]
fn a_line_card_on_a_page_card_is_not_counted_again() {
    let env = TempSpace::new();
    env.put(
        "projects/alpha/t/TICK-001.md",
        &format!(
            "{}\n* [ ] Wire it [status: in-progress]\n* [x] Test it [status: in-progress] [done: 2026-12-24]\n",
            ticket("TICK-001", "doing", None)
        ),
    );
    env.put("inbox/cards.md", "* [ ] Loose [status: in-progress]\n");

    let insights = env
        .spaces()
        .insights(&query(14), TODAY, &TimeZone::UTC)
        .unwrap();

    let t = &insights.projects.total;
    assert_eq!((t.open, t.in_progress, t.done), (0, 2, 0));
    assert_eq!(insights.throughput.total, 0);
    assert_eq!(
        paths(&insights.projects.items),
        ["projects/alpha/t/TICK-001.md", "inbox/cards.md"]
    );
}

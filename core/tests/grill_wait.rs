//! Waiting for a grill round's answers, on a real temp Space with real file
//! events; only the watcher's timing is faked (`ManualTiming`), so the
//! debounce and the timeout pass when the test moves the clock.

mod support;

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use slate_core::grill::{QuestionState, parse_round};
use slate_core::grill_wait::{WaitOutcome, WaitResult, WaitUntil, check_round};
use slate_core::watcher::ManualTiming;
use support::TempSpace;

const DEBOUNCE: Duration = Duration::from_millis(150);
const ROUND: &str = "plans/v1/grill/round-01.md";

fn round(q1: &str, q2: &str) -> String {
    format!(
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill — round 1\n\n\
         * [{q1}\n  * suggestion: SQLite\n  * answer:\n\
         * [{q2}\n  * suggestion: NIST\n  * answer:\n"
    )
}

const OPEN: (&str, &str) = (" ] **Q1 — Which database?**", " ] **Q2 — Password rules?**");

/// The tests that wait on real file events run one at a time, so their
/// watchers don't compete for the file system's events.
static FILE_EVENTS: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    FILE_EVENTS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts a wait, returning once it is ready: its watcher is watching and
/// it has looked at the round once, so any change from here on is seen.
fn start(
    space: &TempSpace,
    until: WaitUntil,
    timeout: Duration,
    timing: Arc<ManualTiming>,
) -> JoinHandle<WaitResult> {
    start_seeing(space, until, timeout, timing).0
}

/// [`start`], also handing back what the wait saw each time it looked at
/// the round after a change: `Some(open questions)`, or `None` when the
/// file wasn't a round (half-written).
fn start_seeing(
    space: &TempSpace,
    until: WaitUntil,
    timeout: Duration,
    timing: Arc<ManualTiming>,
) -> (JoinHandle<WaitResult>, Receiver<Option<usize>>) {
    let s = space.spaces().default_space().clone();
    let (ready, is_ready) = std::sync::mpsc::channel();
    let (seen, saw) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        s.wait_for_answers_with(
            ROUND,
            until,
            timeout,
            DEBOUNCE,
            timing,
            move || {
                let _ = ready.send(());
            },
            move |round| {
                let open = round.map(|r| {
                    r.questions
                        .iter()
                        .filter(|q| q.state == QuestionState::Open)
                        .count()
                });
                let _ = seen.send(open);
            },
        )
        .unwrap()
    });
    is_ready
        .recv_timeout(Duration::from_secs(30))
        .expect("the wait never got ready");
    (handle, saw)
}

/// Moves the clock past the debounce until the wait has looked at the round
/// and seen `want` (file events can land late), at most for 10s of real time.
fn until_seen(timing: &ManualTiming, saw: &Receiver<Option<usize>>, want: Option<usize>) {
    for _ in 0..200 {
        timing.advance(DEBOUNCE);
        while let Ok(seen) = saw.recv_timeout(Duration::from_millis(50)) {
            if seen == want {
                return;
            }
        }
    }
    panic!("the wait never saw {want:?}");
}

/// Moves the clock past the debounce a few times while real file events land.
fn pass_debounce(timing: &ManualTiming) {
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(50));
        timing.advance(DEBOUNCE);
    }
}

/// Moves the clock by `step` until the wait ends (file events can land
/// late), at most for 10s of real time; returns how far it moved.
fn until_done(timing: &ManualTiming, wait: &JoinHandle<WaitResult>, step: Duration) -> Duration {
    let mut moved = Duration::ZERO;
    for _ in 0..200 {
        if wait.is_finished() {
            return moved;
        }
        std::thread::sleep(Duration::from_millis(50));
        timing.advance(step);
        moved += step;
    }
    panic!("the wait never ended");
}

#[test]
fn the_wait_ends_when_the_last_question_is_answered_with_the_answers() {
    let _serial = serial();
    let space = TempSpace::new();
    space.put(ROUND, &round(OPEN.0, OPEN.1));
    let timing = Arc::new(ManualTiming::new());
    let wait = start(
        &space,
        WaitUntil::All,
        Duration::from_secs(600),
        timing.clone(),
    );

    space.put(ROUND, &round("x] **Q1 — Which database?**", OPEN.1));
    pass_debounce(&timing);
    assert!(!wait.is_finished(), "one question is still open");
    space.put(
        ROUND,
        &round("x] **Q1 — Which database?**", "x] **Q2 — Password rules?**").replace(
            "  * suggestion: NIST\n  * answer:",
            "  * suggestion: NIST\n  * answer: 12 characters",
        ),
    );
    until_done(&timing, &wait, DEBOUNCE);
    let result = wait.join().unwrap();

    assert_eq!(result.outcome, WaitOutcome::Answered);
    assert_eq!((result.open, result.total), (0, 2));
    assert_eq!(result.newly_answered, ["Q1", "Q2"]);
    let answers: Vec<(&str, &str, bool)> = result
        .answers
        .iter()
        .map(|a| (a.id.as_str(), a.answer.as_str(), a.accepted))
        .collect();
    assert_eq!(
        answers,
        [("Q1", "SQLite", true), ("Q2", "12 characters", false)]
    );
}

#[test]
fn a_rephrase_request_ends_the_wait() {
    let _serial = serial();
    let space = TempSpace::new();
    space.put(ROUND, &round(OPEN.0, OPEN.1));
    let timing = Arc::new(ManualTiming::new());
    let wait = start(
        &space,
        WaitUntil::All,
        Duration::from_secs(600),
        timing.clone(),
    );

    space.put(
        ROUND,
        &round(OPEN.0, OPEN.1).replace(
            "  * suggestion: NIST\n  * answer:\n",
            "  * suggestion: NIST\n  * answer:\n  * rephrase: please\n",
        ),
    );
    until_done(&timing, &wait, DEBOUNCE);
    let result = wait.join().unwrap();

    assert_eq!(result.outcome, WaitOutcome::Rephrase);
    assert_eq!(result.rephrase, ["Q2"]);
}

#[test]
fn until_any_ends_at_the_first_answer() {
    let _serial = serial();
    let space = TempSpace::new();
    space.put(ROUND, &round(OPEN.0, OPEN.1));
    let timing = Arc::new(ManualTiming::new());
    let wait = start(
        &space,
        WaitUntil::Any,
        Duration::from_secs(600),
        timing.clone(),
    );

    space.put(ROUND, &round(OPEN.0, "x] **Q2 — Password rules?**"));
    until_done(&timing, &wait, DEBOUNCE);
    let result = wait.join().unwrap();

    assert_eq!(result.outcome, WaitOutcome::Changed);
    assert_eq!(result.newly_answered, ["Q2"]);
    assert_eq!(result.open, 1);
}

#[test]
fn a_half_written_round_keeps_the_wait_waiting() {
    let _serial = serial();
    let space = TempSpace::new();
    space.put(ROUND, &round(OPEN.0, OPEN.1));
    let timing = Arc::new(ManualTiming::new());
    let (wait, saw) = start_seeing(
        &space,
        WaitUntil::All,
        Duration::from_secs(600),
        timing.clone(),
    );

    // Another editor truncates the file before writing it again: once the
    // wait has looked at it (and found no round), it is still waiting.
    space.put(ROUND, "---\ntype: gri");
    until_seen(&timing, &saw, None);
    assert!(!wait.is_finished(), "a half-written round isn't an error");
    space.put(
        ROUND,
        &round("x] **Q1 — Which database?**", "x] **Q2 — Password rules?**"),
    );
    until_done(&timing, &wait, DEBOUNCE);

    assert_eq!(wait.join().unwrap().outcome, WaitOutcome::Answered);
}

#[test]
fn the_wait_times_out_on_the_fake_clock_so_it_can_be_called_again() {
    let _serial = serial();
    let space = TempSpace::new();
    space.put(ROUND, &round(OPEN.0, OPEN.1));
    let timing = Arc::new(ManualTiming::new());
    let wait = start(
        &space,
        WaitUntil::All,
        Duration::from_secs(60),
        timing.clone(),
    );

    let moved = until_done(&timing, &wait, Duration::from_secs(1));
    let result = wait.join().unwrap();

    assert!(moved >= Duration::from_secs(60), "ended after {moved:?}");
    assert_eq!(result.outcome, WaitOutcome::Timeout);
    assert_eq!((result.open, result.total), (2, 2));
}

#[test]
fn an_answered_round_returns_at_once() {
    let space = TempSpace::new();
    space.put(
        ROUND,
        &round("x] **Q1 — Which database?**", "x] **Q2 — Password rules?**"),
    );
    let s = space.spaces().default_space().clone();

    let result = s
        .wait_for_answers(
            ROUND,
            WaitUntil::All,
            Duration::from_secs(600),
            DEBOUNCE,
            Arc::new(ManualTiming::new()),
        )
        .unwrap();

    assert_eq!(result.outcome, WaitOutcome::Answered);
    assert_eq!(result.newly_answered, ["Q1", "Q2"]);
}

#[test]
fn a_page_that_isnt_a_round_is_an_error() {
    let space = TempSpace::new();
    space.put("plans/v1/plan.md", "# V1\n");
    let s = space.spaces().default_space().clone();

    let err = s
        .wait_for_answers(
            "plans/v1/plan.md",
            WaitUntil::All,
            Duration::from_secs(1),
            DEBOUNCE,
            Arc::new(ManualTiming::new()),
        )
        .unwrap_err();

    assert_eq!(
        err.to_string(),
        "`plans/v1/plan.md` isn't a grill round (frontmatter `type: grill-round`)"
    );
}

#[test]
fn check_round_compares_with_the_round_at_the_start() {
    let before = parse_round(&round(OPEN.0, OPEN.1)).unwrap();
    let after = parse_round(&round("x] **Q1 — Which database?**", OPEN.1)).unwrap();

    assert_eq!(check_round(&before, &after, WaitUntil::All), None);
    assert_eq!(
        check_round(&before, &after, WaitUntil::Any).map(|r| r.outcome),
        Some(WaitOutcome::Changed)
    );
}

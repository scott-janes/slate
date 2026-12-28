//! Waiting for a grill round's answers (MCP `wait_for_answers`): instead
//! of the user typing `next` in Claude, Claude waits, driven by the Space
//! watcher, until the round is answered or a question asks for a
//! rephrase, and gets what changed. A wait gives up at its timeout, so the
//! caller can simply wait again.

use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::grill::{GrillError, QuestionState, Round, parse_round};
use crate::spaces::Space;
use crate::watcher::{Timing, Watcher};

/// What ends a wait besides a rephrase request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaitUntil {
    /// Every question is answered.
    #[default]
    All,
    /// Any question is answered.
    Any,
}

/// Why a wait ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WaitOutcome {
    /// Every question is answered.
    Answered,
    /// A question has a `rephrase:` line.
    Rephrase,
    /// (`until: any`) a question was answered.
    Changed,
    /// Nothing of that happened before the timeout: wait again.
    Timeout,
}

/// One answered question: its id, text, and the answer (the suggestion
/// when it was accepted).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaitAnswer {
    pub id: String,
    pub question: String,
    pub answer: String,
    /// The suggestion was accepted rather than answered in the user's words.
    pub accepted: bool,
}

/// What a wait found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaitResult {
    pub outcome: WaitOutcome,
    pub open: usize,
    pub total: usize,
    /// Every answered question.
    pub answers: Vec<WaitAnswer>,
    /// The ids of questions answered since the wait began.
    pub newly_answered: Vec<String>,
    /// The ids of questions asking for a rephrase.
    pub rephrase: Vec<String>,
}

/// The result if `now` ends a wait that began at `before`, else `None`.
pub fn check_round(before: &Round, now: &Round, until: WaitUntil) -> Option<WaitResult> {
    let outcome = if !now.questions.is_empty() && now.open() == 0 {
        WaitOutcome::Answered
    } else if now.questions.iter().any(|q| q.rephrase) {
        WaitOutcome::Rephrase
    } else if until == WaitUntil::Any && !newly_answered(before, now).is_empty() {
        WaitOutcome::Changed
    } else {
        return None;
    };
    Some(result(outcome, before, now))
}

fn newly_answered(before: &Round, now: &Round) -> Vec<String> {
    now.questions
        .iter()
        .filter(|q| q.state != QuestionState::Open)
        .filter(|q| {
            before
                .questions
                .iter()
                .find(|b| b.id == q.id)
                .is_none_or(|b| b.state == QuestionState::Open)
        })
        .map(|q| q.id.clone())
        .collect()
}

fn result(outcome: WaitOutcome, before: &Round, now: &Round) -> WaitResult {
    WaitResult {
        outcome,
        open: now.open(),
        total: now.questions.len(),
        answers: now
            .questions
            .iter()
            .filter(|q| q.state != QuestionState::Open)
            .map(|q| WaitAnswer {
                id: q.id.clone(),
                question: q.text.clone(),
                accepted: q.state == QuestionState::Accepted,
                answer: if q.state == QuestionState::Accepted {
                    q.suggestion.clone().unwrap_or_default()
                } else {
                    q.answer.clone()
                },
            })
            .collect(),
        newly_answered: newly_answered(before, now),
        rephrase: now
            .questions
            .iter()
            .filter(|q| q.rephrase)
            .map(|q| q.id.clone())
            .collect(),
    }
}

impl Space {
    /// Waits until the grill round at `path` is answered (or with
    /// `until: Any`, any question is), or a question asks for a rephrase:
    /// at once if that is so already. Watches the Space for changes to the
    /// round (`debounce`, on `timing`); gives up with
    /// [`WaitOutcome::Timeout`] once `timeout` has passed on `timing`.
    pub fn wait_for_answers(
        &self,
        path: &str,
        until: WaitUntil,
        timeout: Duration,
        debounce: Duration,
        timing: Arc<dyn Timing>,
    ) -> Result<WaitResult, GrillError> {
        self.wait_for_answers_with(path, until, timeout, debounce, timing, || {}, |_| {})
    }

    /// [`Space::wait_for_answers`], calling `ready` once the watcher is
    /// watching and the round has been looked at once (any change after
    /// that is seen), and `processed` each time a change to the round has
    /// been looked at and the wait goes on, with what it found: the round,
    /// or `None` when it couldn't be read as one (a write caught half-way,
    /// a file gone mid-rename).
    /// Tests move their clock only after `ready`, and wait on `processed`
    /// instead of sleeping.
    #[allow(clippy::too_many_arguments)]
    pub fn wait_for_answers_with(
        &self,
        path: &str,
        until: WaitUntil,
        timeout: Duration,
        debounce: Duration,
        timing: Arc<dyn Timing>,
        ready: impl FnOnce(),
        mut processed: impl FnMut(Option<&Round>),
    ) -> Result<WaitResult, GrillError> {
        let deadline = timing.now() + timeout;
        let read = || -> Result<(String, Round), GrillError> {
            let page = self.read(path)?;
            let round = parse_round(page.text()).ok_or_else(|| GrillError::NotARound {
                page: page.path().to_string(),
            })?;
            Ok((page.path().to_string(), round))
        };
        let (page, before) = read()?;
        let at_start = Round {
            questions: Vec::new(),
            ..before.clone()
        };
        if let Some(done) = check_round(&before, &before, WaitUntil::All) {
            // Already answered (or asking for a rephrase): every answer is new.
            return Ok(result(done.outcome, &at_start, &before));
        }
        let (tx, rx) = channel();
        let watched = page.clone();
        let _watcher = Watcher::start(self, debounce, timing.clone(), move |batch| {
            if batch.iter().any(|c| c.path == watched) {
                let _ = tx.send(());
            }
        })
        .map_err(|e| GrillError::Watch(e.to_string()))?;
        // From here on, a round that can't be read or isn't a round yet (a
        // write caught half-way, a file replaced) is "not yet": look again.
        let look = || read().ok().map(|(_, now)| now);
        // A change made while the watcher started is in no batch: look once.
        let mut last = before.clone();
        if let Some(now) = look() {
            if let Some(done) = check_round(&before, &now, until) {
                return Ok(done);
            }
            last = now;
        }
        ready();
        loop {
            // Real time only paces the looks; the deadline is on `timing`.
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(()) => {
                    let now = look();
                    if let Some(now) = &now
                        && let Some(done) = check_round(&before, now, until)
                    {
                        return Ok(done);
                    }
                    processed(now.as_ref());
                    if let Some(now) = now {
                        last = now;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if timing.now() >= deadline {
                break;
            }
        }
        let now = look().unwrap_or(last);
        Ok(check_round(&before, &now, until)
            .unwrap_or_else(|| result(WaitOutcome::Timeout, &before, &now)))
    }
}

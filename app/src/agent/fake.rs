//! A fake [`ProcessRunner`] for the agent tests: records each process's
//! stdin; the test plays its output.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use slate_core::agents::CommandLine;

use super::*;

pub(crate) type Stdin = Arc<Mutex<Vec<String>>>;

/// A fake process: records its stdin; the test plays its output.
#[derive(Default)]
pub(crate) struct FakeRunner {
    pub(crate) spawned: Mutex<Vec<(CommandLine, Stdin)>>,
    pub(crate) sinks: Mutex<Vec<Arc<EventSink>>>,
    pub(crate) killed: Arc<Mutex<Vec<usize>>>,
    pub(crate) outputs: Mutex<Vec<CommandLine>>,
    pub(crate) answers: Mutex<HashMap<String, (i32, String)>>,
    /// The same command's answers, one per call (a poller asks again):
    /// the `answers` map takes over when they run out.
    pub(crate) sequences: Mutex<HashMap<String, std::collections::VecDeque<(i32, String)>>>,
    /// Each process exits at once, on its own thread, and takes a while
    /// to take its first line (a pipe that's slow to fill).
    pub(crate) exits_at_once: std::sync::atomic::AtomicBool,
}

struct FakeProcess {
    n: usize,
    stdin: Arc<Mutex<Vec<String>>>,
    killed: Arc<Mutex<Vec<usize>>>,
    slow: bool,
}

impl Process for FakeProcess {
    fn write_line(&mut self, line: &str) -> Result<(), String> {
        if self.slow {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        self.stdin.lock().unwrap().push(line.to_string());
        Ok(())
    }
    fn kill(&mut self) {
        self.killed.lock().unwrap().push(self.n);
    }
}

impl ProcessRunner for FakeRunner {
    fn spawn(&self, command: &CommandLine, events: EventSink) -> Result<Box<dyn Process>, String> {
        let stdin = Arc::new(Mutex::new(Vec::new()));
        let mut spawned = self.spawned.lock().unwrap();
        spawned.push((command.clone(), stdin.clone()));
        let events = Arc::new(events);
        self.sinks.lock().unwrap().push(events.clone());
        let slow = self.exits_at_once.load(Ordering::SeqCst);
        if slow {
            std::thread::spawn(move || events(ProcessEvent::Exit(Some(1))));
        }
        Ok(Box::new(FakeProcess {
            n: spawned.len() - 1,
            stdin,
            killed: self.killed.clone(),
            slow,
        }))
    }
    fn output(&self, command: &CommandLine) -> Result<(i32, String), String> {
        self.outputs.lock().unwrap().push(command.clone());
        let line = command.to_string();
        let mut next = None;
        {
            let mut sequences = self.sequences.lock().unwrap();
            let hit = sequences
                .keys()
                .find(|k| line.ends_with(k.as_str()))
                .cloned();
            if let Some(key) = hit {
                let empty = if let Some(queue) = sequences.get_mut(&key) {
                    next = queue.pop_front();
                    queue.is_empty()
                } else {
                    false
                };
                if empty {
                    sequences.remove(&key);
                }
            }
        }
        if let Some(answer) = next {
            return Ok(answer);
        }
        let answers = self.answers.lock().unwrap();
        Ok(answers
            .iter()
            .find(|(k, _)| line.ends_with(k.as_str()))
            .map(|(_, v)| v.clone())
            .unwrap_or((0, String::new())))
    }
}

impl FakeRunner {
    /// Queues `answers` for the command whose line ends with `key`, one
    /// per call; `answers` takes over when they run out.
    pub(crate) fn sequence(&self, key: &str, answers: Vec<(i32, String)>) {
        self.sequences
            .lock()
            .unwrap()
            .insert(key.to_string(), answers.into());
    }

    pub(crate) fn play(&self, n: usize, event: ProcessEvent) {
        let sink = self.sinks.lock().unwrap()[n].clone();
        sink(event);
    }
    pub(crate) fn stdin(&self, n: usize) -> Vec<String> {
        self.spawned.lock().unwrap()[n].1.lock().unwrap().clone()
    }
    pub(crate) fn spawned(&self) -> Vec<String> {
        self.spawned
            .lock()
            .unwrap()
            .iter()
            .map(|(c, _)| c.to_string())
            .collect()
    }
}

//! A fake [`ProcessRunner`] for the agent tests: records each process's
//! stdin; the test plays its output.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use slate_core::agents::CommandLine;

use super::*;

pub(super) type Stdin = Arc<Mutex<Vec<String>>>;

/// A fake process: records its stdin; the test plays its output.
#[derive(Default)]
pub(super) struct FakeRunner {
    pub(super) spawned: Mutex<Vec<(CommandLine, Stdin)>>,
    pub(super) sinks: Mutex<Vec<Arc<EventSink>>>,
    pub(super) killed: Arc<Mutex<Vec<usize>>>,
    pub(super) outputs: Mutex<Vec<CommandLine>>,
    pub(super) answers: Mutex<HashMap<String, (i32, String)>>,
    /// Each process exits at once, on its own thread, and takes a while
    /// to take its first line (a pipe that's slow to fill).
    pub(super) exits_at_once: std::sync::atomic::AtomicBool,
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
        let answers = self.answers.lock().unwrap();
        Ok(answers
            .iter()
            .find(|(k, _)| line.ends_with(k.as_str()))
            .map(|(_, v)| v.clone())
            .unwrap_or((0, String::new())))
    }
}

impl FakeRunner {
    pub(super) fn play(&self, n: usize, event: ProcessEvent) {
        let sink = self.sinks.lock().unwrap()[n].clone();
        sink(event);
    }
    pub(super) fn stdin(&self, n: usize) -> Vec<String> {
        self.spawned.lock().unwrap()[n].1.lock().unwrap().clone()
    }
    pub(super) fn spawned(&self) -> Vec<String> {
        self.spawned
            .lock()
            .unwrap()
            .iter()
            .map(|(c, _)| c.to_string())
            .collect()
    }
}

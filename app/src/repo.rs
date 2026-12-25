//! Ticket repo status for the Board and the stack view: slate-core's
//! `Space::repo_status` (git and gh through a `CommandRunner`), kept a short
//! while per ticket so the Board's many cards don't run git each time it
//! reads. Asked for off the main thread (an async command), so the Board
//! never waits on it.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};

use slate_core::sync::Locked;
use std::time::{Duration, Instant};

use slate_core::repo_status::RepoStatus;
use slate_core::runner::CommandRunner;
use slate_core::spaces::Space;

/// How long an answer is kept.
pub const REPO_STATUS_TTL: Duration = Duration::from_secs(20);

type Answer = Result<Option<RepoStatus>, String>;
type Key = (String, String);

/// A lookup running now: the others asking for its ticket wait for it.
#[derive(Default)]
struct Flight {
    answer: Mutex<Option<Answer>>,
    done: Condvar,
}

#[derive(Default)]
struct Entries {
    /// (Space, ticket path) → when it was read, and what.
    kept: HashMap<Key, (Instant, Answer)>,
    /// The lookups running now.
    running: HashMap<Key, Arc<Flight>>,
    /// Bumped by `clear`: a lookup started before it isn't kept.
    generation: u64,
}

pub struct RepoStatusCache {
    runner: Arc<dyn CommandRunner>,
    ttl: Duration,
    entries: Mutex<Entries>,
}

impl RepoStatusCache {
    pub fn new(runner: Arc<dyn CommandRunner>, ttl: Duration) -> Self {
        Self {
            runner,
            ttl,
            entries: Mutex::new(Entries::default()),
        }
    }

    /// The repo status of the ticket at `path` in `space`, read again when
    /// the kept one is older than the TTL at `now` (errors are kept too, so
    /// a broken repo isn't asked again on every read). A lookup of a ticket
    /// already running is waited for, not run again; one that was running
    /// when the cache was cleared is answered but not kept.
    pub fn get(&self, space: &Space, path: &str, home: &Path, now: Instant) -> Answer {
        let key = (space.name().to_string(), path.to_string());
        let (flight, generation) = {
            let mut entries = self.entries.locked();
            if let Some((at, answer)) = entries.kept.get(&key)
                && now.saturating_duration_since(*at) < self.ttl
            {
                return answer.clone();
            }
            if let Some(flight) = entries.running.get(&key).cloned() {
                drop(entries);
                return wait(&flight);
            }
            let flight = Arc::new(Flight::default());
            entries.running.insert(key.clone(), flight.clone());
            (flight, entries.generation)
        };
        // Not holding the lock while git and gh run.
        let answer = space
            .repo_status(path, home, self.runner.as_ref())
            .map_err(|e| e.to_string());
        {
            let mut entries = self.entries.locked();
            if entries.generation == generation {
                entries.running.remove(&key);
                entries.kept.insert(key, (now, answer.clone()));
            }
        }
        *flight.answer.locked() = Some(answer.clone());
        flight.done.notify_all();
        answer
    }

    /// Forgets every kept answer (a refresh asked for); lookups running now
    /// aren't kept when they end.
    pub fn clear(&self) {
        let mut entries = self.entries.locked();
        entries.kept.clear();
        entries.running.clear();
        entries.generation += 1;
    }
}

/// The answer of a lookup another caller is running.
fn wait(flight: &Flight) -> Answer {
    let mut answer = flight.answer.locked();
    loop {
        if let Some(answer) = answer.as_ref() {
            return answer.clone();
        }
        answer = flight
            .done
            .wait(answer)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slate_core::runner::Ran;
    use slate_core::spaces::SpacesConfig;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Counts calls; every program fails.
    #[derive(Default)]
    struct Counting(AtomicUsize);

    impl CommandRunner for Counting {
        fn run(&self, _: &str, _: &[&str], _: &Path) -> Result<Ran, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(Ran {
                code: 128,
                stdout: String::new(),
                stderr: "not a git repository".into(),
            })
        }
    }

    fn space(dir: &Path) -> Space {
        let notes = dir.join("notes");
        let repo = dir.join("home/git/app");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::create_dir_all(notes.join("projects/app/plans/p/tickets")).unwrap();
        std::fs::write(
            notes.join("_config.md"),
            "| Repo path | Slug | Flow |\n|---|---|---|\n| ~/git/app | app | trunk |\n",
        )
        .unwrap();
        std::fs::write(
            notes.join("projects/app/plans/p/tickets/TICK-001-a.md"),
            "---\ntype: ticket\n---\n# A\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(
            dir.join("config/config.toml"),
            format!(
                "[[space]]\nname = \"notes\"\npath = \"{}\"\n",
                notes.display()
            ),
        )
        .unwrap();
        let config = SpacesConfig::new(dir.join("config"), dir.join("home"));
        config.load().unwrap().get(Some("notes")).unwrap().clone()
    }

    #[test]
    fn an_answer_is_kept_for_the_ttl_then_read_again_and_clear_forgets_it() {
        let dir = tempfile::TempDir::new().unwrap();
        let space = space(dir.path());
        let home = dir.path().join("home");
        let runner = Arc::new(Counting::default());
        let cache = RepoStatusCache::new(runner.clone(), Duration::from_secs(20));
        let t0 = Instant::now();
        let ticket = "projects/app/plans/p/tickets/TICK-001-a.md";

        let first = cache.get(&space, ticket, &home, t0);
        assert!(first.unwrap_err().contains("not a git repository"));
        let ran = runner.0.load(Ordering::SeqCst);
        assert!(ran > 0);

        assert!(
            cache
                .get(&space, ticket, &home, t0 + Duration::from_secs(19))
                .is_err()
        );
        assert_eq!(runner.0.load(Ordering::SeqCst), ran);

        let _ = cache.get(&space, ticket, &home, t0 + Duration::from_secs(21));
        assert_eq!(runner.0.load(Ordering::SeqCst), ran * 2);

        cache.clear();
        let _ = cache.get(&space, ticket, &home, t0 + Duration::from_secs(22));
        assert_eq!(runner.0.load(Ordering::SeqCst), ran * 3);
    }

    /// Counts calls and holds each until the gate opens; every program fails.
    #[derive(Default)]
    struct Gated {
        calls: AtomicUsize,
        open: Mutex<bool>,
        opened: std::sync::Condvar,
    }

    impl Gated {
        fn open(&self) {
            *self.open.lock().unwrap() = true;
            self.opened.notify_all();
        }

        fn wait_for_a_call(&self) {
            let start = Instant::now();
            while self.calls.load(Ordering::SeqCst) == 0 {
                assert!(start.elapsed() < Duration::from_secs(10), "no call");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    impl CommandRunner for Gated {
        fn run(&self, _: &str, _: &[&str], _: &Path) -> Result<Ran, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let mut open = self.open.lock().unwrap();
            while !*open {
                open = self.opened.wait(open).unwrap();
            }
            Ok(Ran {
                code: 128,
                stdout: String::new(),
                stderr: "not a git repository".into(),
            })
        }
    }

    /// How many runs one lookup of the ticket takes.
    fn runs_per_lookup(space: &Space, home: &Path, ticket: &str) -> usize {
        let runner = Arc::new(Counting::default());
        let _ = RepoStatusCache::new(runner.clone(), REPO_STATUS_TTL).get(
            space,
            ticket,
            home,
            Instant::now(),
        );
        runner.0.load(Ordering::SeqCst)
    }

    #[test]
    fn a_lookup_that_was_running_when_the_cache_was_cleared_isnt_kept() {
        let dir = tempfile::TempDir::new().unwrap();
        let space = space(dir.path());
        let home = dir.path().join("home");
        let ticket = "projects/app/plans/p/tickets/TICK-001-a.md";
        let per = runs_per_lookup(&space, &home, ticket);
        let runner = Arc::new(Gated::default());
        let cache = Arc::new(RepoStatusCache::new(runner.clone(), REPO_STATUS_TTL));
        let t0 = Instant::now();

        let stale = std::thread::spawn({
            let (cache, space, home) = (cache.clone(), space.clone(), home.clone());
            move || cache.get(&space, ticket, &home, t0)
        });
        runner.wait_for_a_call();
        cache.clear();
        runner.open();
        let _ = stale.join().unwrap();

        let _ = cache.get(&space, ticket, &home, t0);
        assert_eq!(
            runner.calls.load(Ordering::SeqCst),
            per * 2,
            "the refresh reads again: the stale answer wasn't stored"
        );
    }

    #[test]
    fn two_lookups_of_one_ticket_at_once_run_git_once() {
        let dir = tempfile::TempDir::new().unwrap();
        let space = space(dir.path());
        let home = dir.path().join("home");
        let ticket = "projects/app/plans/p/tickets/TICK-001-a.md";
        let per = runs_per_lookup(&space, &home, ticket);
        let runner = Arc::new(Gated::default());
        let cache = Arc::new(RepoStatusCache::new(runner.clone(), REPO_STATUS_TTL));
        let t0 = Instant::now();

        let lookup = || {
            std::thread::spawn({
                let (cache, space, home) = (cache.clone(), space.clone(), home.clone());
                move || cache.get(&space, ticket, &home, t0)
            })
        };
        let first = lookup();
        runner.wait_for_a_call();
        let second = lookup();
        std::thread::sleep(Duration::from_millis(100));
        runner.open();
        let (a, b) = (first.join().unwrap(), second.join().unwrap());

        assert_eq!(a, b);
        assert_eq!(runner.calls.load(Ordering::SeqCst), per);
    }
}

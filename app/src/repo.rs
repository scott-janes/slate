//! Ticket repo status for the Board and the stack view: slate-core's
//! `Space::repo_status` (git and gh through a `CommandRunner`), kept a short
//! while per ticket so the Board's many cards don't run git each time it
//! reads. Asked for off the main thread (an async command), so the Board
//! never waits on it.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use slate_core::repo_status::RepoStatus;
use slate_core::runner::CommandRunner;
use slate_core::spaces::Space;

/// How long an answer is kept.
pub const REPO_STATUS_TTL: Duration = Duration::from_secs(20);

type Answer = Result<Option<RepoStatus>, String>;

pub struct RepoStatusCache {
    runner: Arc<dyn CommandRunner>,
    ttl: Duration,
    /// (Space, ticket path) → when it was read, and what.
    entries: Mutex<HashMap<(String, String), (Instant, Answer)>>,
}

impl RepoStatusCache {
    pub fn new(runner: Arc<dyn CommandRunner>, ttl: Duration) -> Self {
        Self {
            runner,
            ttl,
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// The repo status of the ticket at `path` in `space`, read again when
    /// the kept one is older than the TTL at `now` (errors are kept too, so
    /// a broken repo isn't asked again on every read).
    pub fn get(&self, space: &Space, path: &str, home: &Path, now: Instant) -> Answer {
        let key = (space.name().to_string(), path.to_string());
        if let Some((at, answer)) = self.entries.lock().unwrap().get(&key)
            && now.saturating_duration_since(*at) < self.ttl
        {
            return answer.clone();
        }
        // Not holding the lock while git and gh run.
        let answer = space
            .repo_status(path, home, self.runner.as_ref())
            .map_err(|e| e.to_string());
        self.entries
            .lock()
            .unwrap()
            .insert(key, (now, answer.clone()));
        answer
    }

    /// Forgets every kept answer (a refresh asked for).
    pub fn clear(&self) {
        self.entries.lock().unwrap().clear();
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
}

//! Watching a Space for changes, on real temp dirs with real file events.
//! Only the watcher's timing is faked (`ManualTiming`): the debounce runs
//! when the test moves the clock, never on its own.

mod support;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use slate_core::pages::Author;
use slate_core::watcher::{Change, ChangeKind, ManualTiming, Origin, Watcher};
use support::TempSpace;

const DEBOUNCE: Duration = Duration::from_millis(200);

struct Watching {
    env: TempSpace,
    timing: Arc<ManualTiming>,
    watcher: Watcher,
    batches: Receiver<Vec<Change>>,
}

/// A Space holding `pages`, watched with a faked clock.
fn watch(pages: &[(&str, &str)]) -> Watching {
    let env = TempSpace::new();
    for (path, text) in pages {
        env.put(path, text);
    }
    let timing = Arc::new(ManualTiming::new());
    let (tx, batches) = channel();
    let space = env.spaces().default_space().clone();
    let watcher = Watcher::start(&space, DEBOUNCE, timing.clone(), move |batch| {
        let _ = tx.send(batch);
    })
    .unwrap();
    Watching {
        env,
        timing,
        watcher,
        batches,
    }
}

impl Watching {
    /// Waits (in real time) until the file events for `paths` have reached
    /// the watcher, then a little longer for stragglers.
    fn seen(&self, paths: &[&str]) {
        let until = Instant::now() + Duration::from_secs(10);
        while !paths
            .iter()
            .all(|p| self.watcher.pending().iter().any(|q| q == p))
        {
            assert!(
                Instant::now() < until,
                "the watcher never saw {paths:?}; pending: {:?}",
                self.watcher.pending()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(150));
    }

    /// Lets real file events settle when none are expected to be pending.
    fn settle(&self) {
        std::thread::sleep(Duration::from_millis(400));
    }

    fn next_batch(&self) -> Vec<Change> {
        self.batches
            .recv_timeout(Duration::from_secs(5))
            .expect("a batch of changes")
    }

    fn no_batch(&self) {
        assert_eq!(
            self.batches.recv_timeout(Duration::from_millis(150)).ok(),
            None
        );
    }
}

fn change(path: &str, kind: ChangeKind, origin: Origin) -> Change {
    Change {
        path: path.to_string(),
        kind,
        origin,
    }
}

#[test]
fn an_outside_write_is_one_change_per_page_once_the_debounce_has_passed() {
    let w = watch(&[("a.md", "# A\n")]);

    w.env.put("a.md", "# A, once\n");
    w.env.put("a.md", "# A, twice\n");
    w.env.put("plans/b.md", "# B\n");
    w.seen(&["a.md", "plans/b.md"]);

    w.timing.advance(DEBOUNCE - Duration::from_millis(1));
    w.no_batch();
    w.timing.advance(Duration::from_millis(1));

    assert_eq!(
        w.next_batch(),
        vec![
            change("a.md", ChangeKind::Changed, Origin::Outside),
            change("plans/b.md", ChangeKind::Added, Origin::Outside),
        ]
    );
    w.timing.advance(DEBOUNCE);
    w.no_batch();
}

#[test]
fn a_new_event_restarts_the_debounce() {
    let w = watch(&[("a.md", "# A\n")]);

    w.env.put("a.md", "# A, once\n");
    w.seen(&["a.md"]);
    w.timing.advance(DEBOUNCE / 2);
    w.env.put("b.md", "# B\n");
    w.seen(&["b.md"]);
    w.timing.advance(DEBOUNCE / 2);
    w.no_batch();

    w.timing.advance(DEBOUNCE / 2);
    assert_eq!(
        w.next_batch(),
        vec![
            change("a.md", ChangeKind::Changed, Origin::Outside),
            change("b.md", ChangeKind::Added, Origin::Outside),
        ]
    );
}

#[test]
fn slates_own_write_is_marked_own() {
    let w = watch(&[("a.md", "---\nuid: k3f9x2qa\n---\n# A\n")]);
    let space = w.env.spaces().default_space().clone();

    let written = space.write("a.md", "# A, edited\n", Author::User).unwrap();
    w.watcher.wrote(&written);
    w.seen(&["a.md"]);
    w.timing.advance(DEBOUNCE);

    assert_eq!(
        w.next_batch(),
        vec![change("a.md", ChangeKind::Changed, Origin::Own)]
    );
}

#[test]
fn an_outside_write_after_slates_own_is_outside() {
    let w = watch(&[("a.md", "# A\n")]);
    let space = w.env.spaces().default_space().clone();

    let written = space.write("a.md", "# A, mine\n", Author::User).unwrap();
    w.watcher.wrote(&written);
    w.env.put("a.md", "# A, theirs\n");
    w.seen(&["a.md"]);
    w.timing.advance(DEBOUNCE);

    assert_eq!(
        w.next_batch(),
        vec![change("a.md", ChangeKind::Changed, Origin::Outside)]
    );
}

#[test]
fn hidden_folders_git_and_other_files_are_ignored() {
    let w = watch(&[("a.md", "# A\n")]);

    w.env.put(".git/HEAD", "ref: refs/heads/main\n");
    w.env.put(".git/notes.md", "# not a Page\n");
    w.env.put(".hidden.md", "# hidden\n");
    w.env.put(".obsidian/workspace.md", "# hidden\n");
    w.env.put("photo.png", "png");
    w.env.put("notes.txt", "text");
    w.settle();
    w.timing.advance(DEBOUNCE);

    w.no_batch();
    assert_eq!(w.watcher.pending(), Vec::<String>::new());
}

#[test]
fn touching_a_page_without_changing_it_is_no_change() {
    let w = watch(&[("a.md", "# A\n")]);

    w.env.put("a.md", "# A\n");
    w.settle();
    w.timing.advance(DEBOUNCE);

    w.no_batch();
}

#[test]
fn a_rename_outside_removes_the_old_page_and_adds_the_new() {
    let w = watch(&[("a.md", "# A\n"), ("plans/x.md", "# X\n")]);

    std::fs::rename(w.env.dir().join("a.md"), w.env.dir().join("c.md")).unwrap();
    std::fs::rename(w.env.dir().join("plans"), w.env.dir().join("done")).unwrap();
    w.settle();
    w.timing.advance(DEBOUNCE);

    assert_eq!(
        w.next_batch(),
        vec![
            change("a.md", ChangeKind::Removed, Origin::Outside),
            change("c.md", ChangeKind::Added, Origin::Outside),
            change("done/x.md", ChangeKind::Added, Origin::Outside),
            change("plans/x.md", ChangeKind::Removed, Origin::Outside),
        ]
    );
}

#[test]
fn a_deleted_page_is_removed() {
    let w = watch(&[("a.md", "# A\n"), ("b.md", "# B\n")]);

    std::fs::remove_file(w.env.dir().join("a.md")).unwrap();
    w.seen(&["a.md"]);
    w.timing.advance(DEBOUNCE);

    assert_eq!(
        w.next_batch(),
        vec![change("a.md", ChangeKind::Removed, Origin::Outside)]
    );
}

#[test]
fn a_page_slate_moved_is_its_own_change_at_both_ends() {
    let w = watch(&[("a.md", "# A\n"), ("b.md", "# B\n")]);
    let space = w.env.spaces().default_space().clone();

    let written = space.move_page("a.md", "done/a.md", Author::User).unwrap();
    w.watcher.wrote(&written);
    w.watcher.removed("a.md");
    let gone = space.delete_page("b.md").unwrap();
    w.watcher.removed(gone.as_str());
    w.seen(&["a.md", "b.md"]);
    w.settle();
    w.timing.advance(DEBOUNCE);

    assert_eq!(
        w.next_batch(),
        vec![
            change("a.md", ChangeKind::Removed, Origin::Own),
            change("b.md", ChangeKind::Removed, Origin::Own),
            change("done/a.md", ChangeKind::Added, Origin::Own),
        ]
    );
}

#[test]
fn a_page_deleted_outside_after_slate_wrote_it_is_outside() {
    let w = watch(&[("a.md", "# A\n")]);
    let space = w.env.spaces().default_space().clone();

    let written = space.write("a.md", "# A, mine\n", Author::User).unwrap();
    w.watcher.wrote(&written);
    std::fs::remove_file(w.env.dir().join("a.md")).unwrap();
    w.seen(&["a.md"]);
    w.timing.advance(DEBOUNCE);

    assert_eq!(
        w.next_batch(),
        vec![change("a.md", ChangeKind::Removed, Origin::Outside)]
    );
}

#[test]
fn a_write_still_waiting_for_the_disk_when_its_change_is_seen_is_own() {
    let w = watch(&[("a.md", "# A\n"), ("b.md", "# B\n"), ("c.md", "# C\n")]);
    let space = w.env.spaces().default_space().clone();

    // The whole batch comes before the writer is back to call `wrote`.
    let batch = w.watcher.during(|| {
        space.write("a.md", "# A, mine\n", Author::User).unwrap();
        space.move_page("b.md", "done/b.md", Author::User).unwrap();
        space.delete_page("c.md").unwrap();
        space.create_page("d.md", "# D\n", Author::User).unwrap();
        w.seen(&["a.md", "b.md", "c.md", "d.md"]);
        w.settle();
        w.timing.advance(DEBOUNCE);
        w.next_batch()
    });

    assert_eq!(
        batch,
        vec![
            change("a.md", ChangeKind::Changed, Origin::Own),
            change("b.md", ChangeKind::Removed, Origin::Own),
            change("c.md", ChangeKind::Removed, Origin::Own),
            change("d.md", ChangeKind::Added, Origin::Own),
            change("done/b.md", ChangeKind::Added, Origin::Own),
        ]
    );

    // Only what slate writes, and only until it is done.
    space.write("a.md", "# A, again\n", Author::User).unwrap();
    w.seen(&["a.md"]);
    w.timing.advance(DEBOUNCE);
    assert_eq!(
        w.next_batch(),
        vec![change("a.md", ChangeKind::Changed, Origin::Outside)]
    );
}

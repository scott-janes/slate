//! Writing from a command. A write waits for the disk (`slate_core`'s
//! `durable`), seconds on a busy one, so it never happens on the main
//! thread or under the windows' and watchers' locks: reads, windows and the
//! editor go on meanwhile. Writes take turns instead, in the order asked.

use std::sync::Condvar;

use super::*;

/// Whose turn it is to write, first come, first served.
#[derive(Default)]
pub struct Turns {
    /// The next number to give out, and the one whose turn it is.
    numbers: Mutex<(u64, u64)>,
    moved: Condvar,
}

/// A turn, until dropped.
pub struct Turn<'a>(&'a Turns);

impl Turns {
    /// Waits until every turn taken before this one is over.
    pub fn take(&self) -> Turn<'_> {
        let mut numbers = self.numbers.locked();
        let mine = numbers.0;
        numbers.0 += 1;
        while numbers.1 != mine {
            numbers = self
                .moved
                .wait(numbers)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        Turn(self)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.numbers.locked().1 += 1;
        self.0.moved.notify_all();
    }
}

/// Runs `f`, a write, in its turn. Call it from a `command(async)`, off the
/// main thread; the other async commands go on while it waits.
pub(super) fn writing<T>(state: &State, f: impl FnOnce() -> T) -> T {
    tokio::task::block_in_place(|| {
        let _turn = state.writing.take();
        f()
    })
}

/// Waits for the writes under way, before slate quits. One asked for as the
/// last window closed (its unsaved text) may only be starting.
pub(super) fn finish_writing(state: &State) {
    std::thread::sleep(std::time::Duration::from_millis(100));
    drop(state.writing.take());
}

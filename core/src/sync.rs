//! `Locked`: locking a `Mutex` without `unwrap()`. A lock is poisoned only
//! when a thread panicked holding it; slate's guarded state (windows,
//! caches, run bookkeeping, a watcher's pending paths) is whole after each
//! step, so the data is taken back rather than every later caller
//! panicking too. Used by slate-core, slate-mcp and the app alike.

use std::sync::{Mutex, MutexGuard, PoisonError};

pub trait Locked<T> {
    /// Locks, recovering the data if a panicking thread poisoned the lock.
    fn locked(&self) -> MutexGuard<'_, T>;
}

impl<T> Locked<T> for Mutex<T> {
    fn locked(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

//! Locks for code that runs inside the game, which has to go on after a panic.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Locks it, also if a panic happened while it was locked before.
pub fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

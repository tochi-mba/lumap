//! A one-place mailbox between a thread that makes things and the app that takes them.
//!
//! A live input's thread makes frames as fast as its sender does, and the app reads them only
//! when it polls content, which it skips for whole seconds during a scan, an align or a
//! put-back. A channel would keep every frame made meanwhile (hundreds of megabytes a second at
//! 1080p); [`Newest`] keeps one: the newest replaces an unread one and the reader takes it.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Holds at most one value: the newest put in and not yet taken.
#[derive(Debug)]
pub struct Newest<T> {
    value: Mutex<Option<T>>,
}

impl<T> Default for Newest<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Newest<T> {
    /// An empty mailbox.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            value: Mutex::new(None),
        }
    }

    /// Makes `value` the newest and returns the unread one it replaces, so the writer can reuse
    /// what that one held.
    pub fn put(&self, value: T) -> Option<T> {
        self.lock().replace(value)
    }

    /// Takes the newest value, leaving the mailbox empty; `None` when nothing new was put in
    /// since the last take.
    pub fn take(&self) -> Option<T> {
        self.lock().take()
    }

    /// True while a value waits to be taken.
    #[must_use]
    pub fn is_waiting(&self) -> bool {
        self.lock().is_some()
    }

    /// Locks the value, carrying on with it if a panicking thread poisoned the lock.
    fn lock(&self) -> MutexGuard<'_, Option<T>> {
        self.value.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_thousand_unread_values_leave_one_and_the_reader_gets_the_newest() {
        let mailbox = Arc::new(Newest::new());
        let writer = Arc::clone(&mailbox);
        let replaced = std::thread::spawn(move || {
            (0..1000u32).filter_map(|n| writer.put(vec![n; 16])).count()
        })
        .join()
        .unwrap();
        assert_eq!(replaced, 999, "every put after the first replaces one");
        assert!(mailbox.is_waiting());
        assert_eq!(mailbox.take().unwrap(), vec![999; 16]);
        assert!(mailbox.take().is_none(), "only the newest was kept");
        assert!(!mailbox.is_waiting());
    }

    #[test]
    fn an_empty_mailbox_gives_nothing_and_a_put_after_a_take_is_read_again() {
        let mailbox = Newest::default();
        assert!(mailbox.take().is_none());
        assert!(mailbox.put(1).is_none());
        assert_eq!(mailbox.take(), Some(1));
        assert!(mailbox.put(2).is_none(), "the taken value is not replaced");
        assert_eq!(mailbox.take(), Some(2));
    }
}

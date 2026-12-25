//! Ending a camera's ffmpeg without waiting for it on the thread that stops it.
//!
//! A camera's stream is stopped, and dropped, on the frame thread (the camera hub's watches,
//! camera content's quiet watch, a camera nobody uses any more). ffmpeg is killed there at once,
//! but waiting for it to be gone is left to a thread of its own, one for each stop that owns
//! the child from then on and is never joined: a process held by a camera driver (Windows
//! `DirectShow` does it) can take seconds to go, and that used to hold the frame.
//!
//! Most cameras take one opener at a time, so the next attempt to open the same camera waits
//! for the old ffmpeg to be gone ([`wait_gone`]) before it starts a new one. That wait happens
//! on the opener's thread, never on the frame's, and it has a limit: a process that never goes
//! is not waited for for ever.

use super::lock;
use std::collections::HashMap;
use std::process::Child;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long an attempt to open a camera waits for the camera's last ffmpeg to be gone before it
/// tries anyway (and is refused as busy, like any other camera in use, and tried again later).
pub(super) const GONE_WAIT: Duration = Duration::from_secs(10);

/// A process being ended: killed at once, then waited for.
pub(super) trait Ending: Send {
    /// Asks it to end now. Never waits.
    fn kill(&mut self);
    /// Waits until it has gone.
    fn wait(&mut self);
}

impl Ending for Child {
    fn kill(&mut self) {
        let _ = Child::kill(self);
    }
    fn wait(&mut self) {
        let _ = Child::wait(self);
    }
}

/// How many processes of one camera are still being ended.
#[derive(Default)]
struct Dying {
    count: Mutex<usize>,
    gone: Condvar,
}

impl Dying {
    fn done(&self) {
        let mut count = lock(&self.count);
        *count = count.saturating_sub(1);
        self.gone.notify_all();
    }
}

fn dying(camera: &str) -> Arc<Dying> {
    static DYING: OnceLock<Mutex<HashMap<String, Arc<Dying>>>> = OnceLock::new();
    let mut all = lock(DYING.get_or_init(Mutex::default));
    Arc::clone(all.entry(camera.to_string()).or_default())
}

/// Kills `child`, a process of `camera`, and leaves waiting for it to a thread of its own.
/// Returns at once.
pub(super) fn end_aside(camera: &str, mut child: Box<dyn Ending>) {
    child.kill();
    let dying = dying(camera);
    *lock(&dying.count) += 1;
    let reaper = Arc::clone(&dying);
    let spawned = std::thread::Builder::new()
        .name("lumap-camera-reap".into())
        .spawn(move || {
            child.wait();
            drop(child);
            reaper.done();
        });
    if let Err(e) = spawned {
        // The child went with the closure, killed but not waited for: nothing waits for it.
        log::warn!("a camera's ffmpeg was stopped but nothing could wait for it to end ({e})");
        dying.done();
    }
}

/// How many processes of `camera` are still being ended.
#[cfg(test)]
pub(super) fn still_ending(camera: &str) -> usize {
    *lock(&dying(camera).count)
}

/// Waits until every process of `camera` being ended has gone, for `limit` at most. True when
/// they all have. Call it only off the frame thread: an opener's.
pub(super) fn wait_gone(camera: &str, limit: Duration) -> bool {
    let dying = dying(camera);
    let deadline = Instant::now() + limit;
    let mut count = lock(&dying.count);
    while *count > 0 {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            log::warn!("a camera's last ffmpeg has not ended yet: opening it anyway");
            return false;
        }
        count = dying
            .gone
            .wait_timeout(count, left)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
    true
}

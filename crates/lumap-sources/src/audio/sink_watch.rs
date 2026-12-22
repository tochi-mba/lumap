//! Watching the writes to the player, so one it no longer takes cannot hold the mixer for ever.
//!
//! `ffplay` plays what is written to its pipe. When the sound device goes away it can stop
//! reading without ending, and a write to a full pipe then waits for ever: the mixer's thread
//! stood still, the sound never came back, and that `ffplay` was left running after lumap let go
//! of the mixer. Now a thread of its own watches every write. One held for [`STALL`], or for
//! [`STOP_GRACE`] once the mixer is told to stop, has its player stopped, which closes the pipe
//! and ends the write. The sink is then lost: that is said once, in the log and to whoever asks
//! the mixer for its trouble, and another sink is opened after the usual wait, so the sound
//! comes back when the device does.

use super::close::Stopper;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a write may be held before its player is taken as lost. A player that plays
/// empties its pipe all the time; a pipe holds about a third of a second of sound.
pub const STALL: Duration = Duration::from_secs(2);
/// How long a write may be held once the mixer is told to stop: never long, so letting go of
/// the mixer is never held up by a player that will not take its sound.
pub(super) const STOP_GRACE: Duration = Duration::from_millis(100);
/// How often the watching thread looks.
const POLL: Duration = Duration::from_millis(20);
/// How long a sink must take its sound well before a later loss is said again.
pub(super) const HEALED: Duration = Duration::from_secs(10);

/// What a person is told when the sound stopped reaching the speakers.
pub const SOUND_LOST: &str = "The sound stopped reaching the speakers, so lumap started it again. \
If they were unplugged or switched off, plug them back in and the sound comes back by itself.";

/// What a person is told when no sound output would open at all.
pub const NO_SPEAKERS: &str = "lumap cannot reach the speakers and keeps trying. \
Check that they are on and chosen in the computer's sound settings.";

/// What the watching thread sees of the feeding thread's writes.
#[derive(Default)]
pub(super) struct Watch {
    /// When the write under way began, and how to stop the player it goes to.
    writing: Mutex<Option<(Instant, Option<Stopper>)>>,
    /// Set when the watcher stopped a player whose write was held for [`STALL`].
    stalled: AtomicBool,
    /// Set when the watcher stopped a player because the mixer is let go of: no loss.
    quitting: AtomicBool,
    /// A loss was said, and the sound has not played well since.
    told: AtomicBool,
    /// The feeding thread has ended: the watcher ends too.
    done: AtomicBool,
}

impl Watch {
    fn writing(&self) -> MutexGuard<'_, Option<(Instant, Option<Stopper>)>> {
        self.writing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `write` while the watcher looks on, stopping the player through `stopper` should
    /// the write be held too long.
    pub(super) fn during<T>(&self, stopper: Option<&Stopper>, write: impl FnOnce() -> T) -> T {
        *self.writing() = Some((Instant::now(), stopper.cloned()));
        let out = write();
        *self.writing() = None;
        out
    }

    /// Why a sink was lost: held and stopped by the watcher, or what its write said. `None`
    /// when it was stopped because the mixer is let go of, which is no loss.
    pub(super) fn why_lost(&self, said: &str) -> Option<String> {
        if self.quitting.load(Ordering::SeqCst) {
            return None;
        }
        Some(if self.stalled.swap(false, Ordering::SeqCst) {
            format!("it took no sound for {} s and was stopped", STALL.as_secs())
        } else {
            said.to_string()
        })
    }

    /// True for the first sink lost since the sound last played well: the loss is said then,
    /// and not again each time another sink is tried and lost too.
    pub(super) fn first_loss(&self) -> bool {
        !self.told.swap(true, Ordering::SeqCst)
    }

    /// The sound plays well again: a later loss is said.
    pub(super) fn healed(&self) {
        self.told.store(false, Ordering::SeqCst);
    }

    /// Watches the writes until the feeding thread has ended, stopping the player of one held
    /// for [`STALL`], or for [`STOP_GRACE`] once `stop` is set.
    pub(super) fn watch(&self, stop: &AtomicBool) {
        while !self.done.load(Ordering::SeqCst) {
            let stopping = stop.load(Ordering::Relaxed);
            let limit = if stopping { STOP_GRACE } else { STALL };
            let held = self
                .writing()
                .as_ref()
                .filter(|(at, _)| at.elapsed() >= limit)
                .map(|(_, stopper)| stopper.clone());
            if let Some(stopper) = held {
                let why = if stopping {
                    &self.quitting
                } else {
                    &self.stalled
                };
                why.store(true, Ordering::SeqCst);
                if let Some(stop_player) = stopper {
                    stop_player();
                }
            }
            std::thread::sleep(POLL);
        }
    }
}

/// Ends the watcher when the feeding thread ends, however it ends.
pub(super) struct Done<'a>(pub(super) &'a Watch);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        self.0.done.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    #[test]
    fn a_write_held_past_the_grace_after_stop_has_its_player_stopped_and_is_not_a_loss() {
        let watch = Watch::default();
        let stop = AtomicBool::new(true);
        let stops = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&stops);
        let stopper: Stopper = Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        std::thread::scope(|s| {
            s.spawn(|| watch.watch(&stop));
            let _done = Done(&watch);
            watch.during(Some(&stopper), || {
                let deadline = Instant::now() + Duration::from_secs(10);
                while stops.load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
                    std::thread::sleep(POLL);
                }
            });
        });
        assert!(stops.load(Ordering::SeqCst) > 0, "the held write was ended");
        assert_eq!(watch.why_lost("pipe closed"), None, "quitting is no loss");
    }

    #[test]
    fn a_loss_is_said_once_until_the_sound_plays_well_again() {
        let watch = Watch::default();
        assert!(watch.first_loss());
        assert!(!watch.first_loss(), "another sink lost too: not said again");
        watch.healed();
        assert!(watch.first_loss());
        watch.stalled.store(true, Ordering::SeqCst);
        assert_eq!(
            watch.why_lost("broken pipe").as_deref(),
            Some("it took no sound for 2 s and was stopped")
        );
        assert_eq!(
            watch.why_lost("broken pipe").as_deref(),
            Some("broken pipe")
        );
    }
}

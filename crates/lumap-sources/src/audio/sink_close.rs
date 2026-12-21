//! Letting the player go without cutting off what it was last sent.
//!
//! When nothing played any more, the mixer's thread killed `ffplay` at once. What had been
//! written and not yet heard (the blocks kept ahead of the clock, and what `ffplay` holds in its
//! own buffers) was lost with it, so the last moment of every song, and of the last sound in the
//! room, was never heard. Now a little silence is sent after the last sound, the pipe is closed,
//! `ffplay -autoexit` plays what it has and ends by itself, and a thread of its own waits a
//! bounded time for that before stopping it. The thread that feeds the mix never waits.

use super::super::mixer::SAMPLE_RATE;
use super::PcmSink;
use std::process::Child;
use std::time::{Duration, Instant};

/// Silence sent after the last sound before the pipe is closed, so whatever the player drops
/// as it ends is silence and not the end of a song.
pub(super) const TAIL: Duration = Duration::from_millis(200);
/// Time allowed beyond what is still to be heard for the player to end by itself.
const MARGIN: Duration = Duration::from_millis(500);
/// The longest a player is ever waited for after its pipe was closed.
pub(super) const CLOSE_MAX: Duration = Duration::from_secs(3);
/// How often the closing thread looks whether the player has ended.
const POLL: Duration = Duration::from_millis(10);

/// Stops a sink's player from another thread, so a write it no longer takes returns.
pub(crate) type Stopper = std::sync::Arc<dyn Fn() + Send + Sync>;

/// A sink the mixer's thread plays through, that can be let go of gently.
pub(crate) trait OutSink: PcmSink {
    /// Closes the pipe with `unheard` frames still to be heard, and lets the player finish them
    /// before it is stopped. Never waits.
    fn close(self: Box<Self>, unheard: usize);
    /// How to stop the player from another thread while a write to it is held (see
    /// `sink_watch.rs`); `None` when it cannot be.
    fn stopper(&self) -> Option<Stopper> {
        None
    }
}

/// A player process, as the closing thread sees it.
pub(super) trait Player: Send + 'static {
    /// True once the player has ended (or can no longer be asked).
    fn ended(&mut self) -> bool;
    /// Stops the player for good.
    fn stop(&mut self);
}

impl Player for Child {
    fn ended(&mut self) -> bool {
        !matches!(self.try_wait(), Ok(None))
    }

    fn stop(&mut self) {
        let _ = self.kill();
        let _ = self.wait();
    }
}

/// How long a player whose pipe closed with `unheard` frames still to play may take to end by
/// itself: those frames and a margin, never more than [`CLOSE_MAX`].
#[must_use]
pub(super) fn close_within(unheard: usize) -> Duration {
    let still = Duration::from_secs_f64(unheard as f64 / f64::from(SAMPLE_RATE));
    (still + TAIL + MARGIN).min(CLOSE_MAX)
}

/// Waits up to `within` for `player` to end by itself, and stops it when it has not. True when
/// it ended by itself.
pub(super) fn wait_then_stop(player: &mut impl Player, within: Duration) -> bool {
    let since = Instant::now();
    loop {
        if player.ended() {
            return true;
        }
        if since.elapsed() >= within {
            player.stop();
            return false;
        }
        std::thread::sleep(POLL);
    }
}

/// Lets `player`, whose pipe has been closed, finish on a thread of its own, stopping it after
/// `within`. Never waits. Should no thread start, the player still ends by itself: its pipe is
/// closed and it was told to end with it.
pub(super) fn let_finish(mut player: impl Player, within: Duration) {
    let _ = std::thread::Builder::new()
        .name("lumap-sink-close".into())
        .spawn(move || {
            let _ = wait_then_stop(&mut player, within);
        });
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    /// A player that ends when the test says so, and counts how often it was stopped.
    #[derive(Clone, Default)]
    struct Held {
        done: Arc<AtomicBool>,
        stopped: Arc<AtomicUsize>,
    }

    impl Player for Held {
        fn ended(&mut self) -> bool {
            self.done.load(Ordering::SeqCst)
        }
        fn stop(&mut self) {
            self.stopped.fetch_add(1, Ordering::SeqCst);
            self.done.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn what_is_still_to_be_heard_is_waited_for_within_a_bound() {
        assert_eq!(close_within(0), TAIL + MARGIN);
        assert_eq!(close_within(48_000), Duration::from_secs(1) + TAIL + MARGIN);
        assert_eq!(close_within(usize::MAX), CLOSE_MAX, "never for ever");
    }

    #[test]
    fn a_player_that_ends_by_itself_is_never_stopped_and_one_that_does_not_is() {
        let mut finishing = Held::default();
        finishing.done.store(true, Ordering::SeqCst);
        assert!(wait_then_stop(&mut finishing, Duration::from_secs(5)));
        assert_eq!(finishing.stopped.load(Ordering::SeqCst), 0);

        let mut stuck = Held::default();
        assert!(!wait_then_stop(&mut stuck, Duration::from_millis(30)));
        assert_eq!(stuck.stopped.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn letting_a_player_finish_never_waits_for_it() {
        let player = Held::default();
        let (done, stopped) = (Arc::clone(&player.done), Arc::clone(&player.stopped));
        // The player cannot end until the test lets it, and the bound is long: this returns
        // all the same.
        let_finish(player, Duration::from_mins(1));
        assert!(!done.load(Ordering::SeqCst), "still playing its last sound");
        done.store(true, Ordering::SeqCst);
        std::thread::sleep(POLL * 5);
        assert_eq!(stopped.load(Ordering::SeqCst), 0, "it ended by itself");
    }

    /// What a sink was sent, and how it was let go of.
    #[derive(Default)]
    struct Sent {
        samples: Vec<i16>,
        closed: Option<usize>,
        dropped: bool,
    }

    /// A sink with no clock that keeps what it is sent.
    struct Kept(Arc<std::sync::Mutex<Sent>>);

    impl PcmSink for Kept {
        fn write_s16(&mut self, bytes: &[u8]) -> Result<(), String> {
            let mut sent = self.0.lock().unwrap();
            for c in bytes.chunks_exact(2) {
                sent.samples.push(i16::from_le_bytes([c[0], c[1]]));
            }
            Ok(())
        }
    }

    impl OutSink for Kept {
        fn close(self: Box<Self>, unheard: usize) {
            self.0.lock().unwrap().closed = Some(unheard);
        }
    }

    impl Drop for Kept {
        fn drop(&mut self) {
            let mut sent = self.0.lock().unwrap();
            sent.dropped = sent.closed.is_none();
        }
    }

    #[test]
    fn the_last_sound_is_sent_whole_and_its_sink_closed_gently_not_killed() {
        use super::super::{pump_with, MixerEngine, PcmClip};
        // 3000 frames: the sound ends part way through a block.
        let frames = 3000;
        let engine = std::sync::Mutex::new(MixerEngine::default());
        engine.lock().unwrap().add_clip(
            PcmClip::from_stereo(vec![0.5; frames * 2]),
            false,
            1.0,
            0.0,
        );
        let sent = Arc::new(std::sync::Mutex::new(Sent::default()));
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            s.spawn(|| {
                pump_with(&engine, &stop, &|_, _| {
                    Ok(Box::new(Kept(Arc::clone(&sent))) as Box<dyn OutSink>)
                });
            });
            let deadline = Instant::now() + Duration::from_secs(20);
            loop {
                let ended = {
                    let sent = sent.lock().unwrap();
                    sent.closed.is_some() || sent.dropped
                };
                if ended || Instant::now() > deadline {
                    break;
                }
                std::thread::sleep(POLL);
            }
            stop.store(true, Ordering::SeqCst);
        });
        let sent = sent.lock().unwrap();
        assert!(!sent.dropped, "the sink was killed, not closed");
        let unheard = sent
            .closed
            .expect("the sink was let go of once nothing played");
        let loud = sent.samples.iter().filter(|&&s| s != 0).count();
        assert_eq!(loud, frames * 2, "every sample of the sound was sent");
        assert_eq!(
            unheard,
            sent.samples.len() / 2,
            "a sink with no clock has heard nothing yet, and is given all of it to play"
        );
    }
}

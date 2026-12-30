//! What the game sounds have to say when the speakers cannot be reached.

use super::GameSfxPlayer;

impl GameSfxPlayer {
    /// Why the game sounds stopped reaching the room's speakers, once a loss, for the status
    /// line. A controller's speaker is played on by a player that cannot tell.
    pub fn take_trouble(&self) -> Option<String> {
        self.out
            .take_trouble()
            .map(|why| format!("Game sounds: {why}"))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::audio::player::{AudioOut, FakeOut, Play, Voice};
    use crate::audio::sink::SOUND_LOST;
    use lumap_core::arcade::ArcadeSfx;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Instant;

    #[test]
    fn lost_game_sounds_are_said_once_and_by_name() {
        let dir = tempfile::tempdir().unwrap();
        let out = FakeOut::new(0.0);
        let player = GameSfxPlayer::new(Arc::new(out.clone()), dir.path().join("clips"));
        assert_eq!(player.take_trouble(), None);
        out.tell_trouble(SOUND_LOST);
        assert_eq!(
            player.take_trouble(),
            Some(format!("Game sounds: {SOUND_LOST}"))
        );
        assert_eq!(player.take_trouble(), None, "said once");
    }

    #[test]
    fn play_all_uses_non_blocking_available_now() {
        struct PendingOut {
            asked_now: AtomicBool,
            started: AtomicBool,
        }
        impl AudioOut for PendingOut {
            fn start(&self, _: &Path, _: &Play) -> Result<Box<dyn Voice>, String> {
                self.started.store(true, Ordering::Relaxed);
                Err("unavailable".into())
            }
            fn available(&self) -> bool {
                panic!("play_all must not call blocking available()");
            }
            fn available_now(&self) -> bool {
                self.asked_now.store(true, Ordering::Relaxed);
                false
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let out = Arc::new(PendingOut {
            asked_now: AtomicBool::new(false),
            started: AtomicBool::new(false),
        });
        let mut player = GameSfxPlayer::new(
            Arc::clone(&out) as Arc<dyn AudioOut>,
            dir.path().join("clips"),
        );
        player.play_all(&[ArcadeSfx::PaddleBounce], false, Instant::now());
        assert!(out.asked_now.load(Ordering::Relaxed));
        assert!(!out.started.load(Ordering::Relaxed));
    }
}

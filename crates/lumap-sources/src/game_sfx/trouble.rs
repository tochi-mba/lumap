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
    use crate::audio::player::FakeOut;
    use crate::audio::sink::SOUND_LOST;
    use std::sync::Arc;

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
}

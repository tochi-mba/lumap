//! The one door to the companion's voice (`Editor::speak_line`), and the only place that asks
//! whether `M` has muted a live show before a line is spoken.
//!
//! Every line carries whether it is a safety alert's own words. No caller can claim that: it is
//! no argument, but what `Editor::safety_alert_acts` says at that moment, which is true only while
//! the rules of a source the owner listed as a safety source are carried out. A notification's
//! source is the name its sender gives, which nothing proves yet. While `M` is on, nothing else
//! gets in, and a line that is refused is not kept for later.
//!
//! [`CompanionVoice`] keeps the player to itself, so no other file can hand it a line.

use super::Editor;
use lumap_core::room_sound::Place;
use lumap_sources::voice::{SpokenLine, VoicePlayer, VoiceTick};

/// The companion's voice as the rest of lumap may use it: to stop it, place it and look at it.
/// Giving it a line goes through `Editor::speak_line`.
#[derive(Debug)]
pub struct CompanionVoice {
    player: VoicePlayer,
    /// The log has said that this mute refuses lines.
    refusal_logged: bool,
}

impl From<VoicePlayer> for CompanionVoice {
    fn from(player: VoicePlayer) -> Self {
        Self {
            player,
            refusal_logged: false,
        }
    }
}

impl CompanionVoice {
    /// Pre-warms the speech helper when the companion is enabled.
    pub fn warm_up(&mut self) {
        self.player.warm_up();
    }

    /// Drops what is being said and what waits, at once.
    pub fn stop(&mut self) {
        self.player.stop();
    }

    /// True while a line is said, made or waiting.
    #[must_use]
    pub fn is_speaking(&self) -> bool {
        self.player.is_speaking()
    }

    /// True while songs and ambient sound should duck under the voice.
    #[must_use]
    pub fn ducking(&self) -> bool {
        self.player.ducking()
    }

    /// Warning for the companion card when the voice does not work.
    #[must_use]
    pub fn status_warning(&self) -> Option<&str> {
        self.player.status_warning()
    }

    /// Where the voice comes from, and how bright it is.
    pub fn set_place(&mut self, place: Place, lowpass_hz: f64) {
        self.player.set_place(place, lowpass_hz);
    }

    /// Moves the voice on by a frame.
    pub fn tick(&mut self) -> VoiceTick {
        self.player.tick()
    }
}

impl Editor {
    /// Gives the companion's voice a line to say; `stream` joins it to a streamed one that
    /// waits. While `M` has muted the show only a safety alert's own words get in: any other
    /// line is dropped, and `false` says so.
    pub(super) fn speak_line(&mut self, text: &str, stream: bool) -> bool {
        let alert = self.safety_alert_acts();
        if self.show_is_muted() && !alert {
            // Once a mute: a program that goes on asking must not fill the log. Never the words.
            if !std::mem::replace(&mut self.companion.voice.refusal_logged, true) {
                log::debug!("refused what the companion was to say: the show's sound is muted");
            }
            return false;
        }
        self.companion.voice.player.give(SpokenLine {
            text: text.to_string(),
            stream,
            alert,
        });
        true
    }

    /// Takes back what the voice was given before `M` was pressed: it falls silent but for a
    /// safety alert's own words, said or waiting. Called when `M` is pressed and every frame.
    pub(super) fn keep_the_voice_to_the_mute(&mut self) {
        if self.show_is_muted() {
            self.companion.voice.player.keep_only_alerts();
        } else {
            self.companion.voice.refusal_logged = false;
        }
    }
}

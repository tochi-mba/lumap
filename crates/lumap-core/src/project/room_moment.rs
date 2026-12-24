//! What each room effect does when somebody asks for its big moment.

use super::RoomEffect;

impl RoomEffect {
    /// What happens on the wall when a person asks this effect for its big moment, in a
    /// sentence, or `None` for an effect that has none: that one gets no button.
    ///
    /// `lumap-session`'s `every_effect_with_a_moment_answers_a_press_and_no_other_does` holds
    /// this against what the effects really draw.
    #[must_use]
    pub fn moment(self) -> Option<&'static str> {
        match self {
            Self::RoomArcs => Some("A burst of lightning strikes between the edges of the room."),
            Self::Kintsugi => Some("A new wave of gold runs through the seams of the room."),
            Self::ShadowVines => Some("Flowers open all over the vines."),
            Self::AcousticRipples => Some("A big drop falls into the water and sends out a wave."),
            Self::Fireflies => Some("A ring of light spreads out through the fireflies."),
            Self::SecondAgo => Some("Everybody on the wall moves as one, then falls apart again."),
            Self::KeepShadow => None,
            Self::Stillness => None,
            _ => None,
        }
    }
}

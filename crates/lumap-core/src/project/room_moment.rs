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
            Self::Trace => Some("A front of light runs out over every edge of the room."),
            Self::Letters => Some("The letters blow away and find their way back."),
            Self::ShadowFill => Some("A wave of stars and rings bursts across the wall."),
            Self::ShadowMonsters => Some("Every monster opens wide and roars together."),
            Self::Snow => Some("A gust blows snow drifts across the room."),
            Self::Bounce => Some("The balls wind together into one point and burst."),
            Self::MarbleRun => Some("A cascade of glowing marbles pours down the ledges."),
            Self::Topography => Some("A ring of light heaves across the contour map."),
            Self::RoomArcs => Some("A burst of lightning strikes between the edges of the room."),
            Self::Kintsugi => Some("A new wave of gold runs through the seams of the room."),
            Self::ShadowPortals => Some("A portal flares open and throws embers across the wall."),
            Self::Waterfall => Some("A flood of white water pours over every ledge."),
            Self::ShadowVines => Some("Flowers open all over the vines."),
            Self::AcousticRipples => Some("A big drop falls into the water and sends out a wave."),
            Self::Fireflies => Some("A ring of light spreads out through the fireflies."),
            Self::Tide => Some("The wall floods and foam climbs every real edge."),
            Self::Blueprint => Some("The finished blueprint lights up and unfolds toward you."),
            Self::LaserSweep => Some("A second laser sheet crosses the first and flares white."),
            Self::Frost => {
                Some("Everything freezes at once and white light cracks along every fern.")
            }
            Self::WindowLight => Some("Something passes outside the sunlit window."),
            Self::Lanterns => Some("A gust sets every lantern swinging one after another."),
            Self::Peekaboo => Some("All the creatures peek out in a wave across the room."),
            Self::Cobwebs => Some("A spider lets itself down to the shelf below."),
            Self::BlackHole => Some("The black hole swells, bends the room in, and bursts."),
            Self::Thunderstorm => Some("Lightning strikes and every real thing throws a shadow."),
            Self::ChristmasRoom => Some("The room goes dark, the star catches, and it snows gold."),
            Self::GlassLagoon => {
                Some("A shoal of glass bubbles rises from every ledge and the sky ribbons glow.")
            }
            Self::SecondAgo => Some("Everybody on the wall moves as one, then falls apart again."),
            Self::RoomApart => {
                Some("Come apart now: the room breaks into points and returns home.")
            }
            Self::KeepShadow => Some("A ring of light closes and your shadow stays on the wall."),
            Self::Stillness => Some("Every flower opens, then they all let go at once."),
            Self::River => Some("The river turns to gold and every flower it passes opens."),
            Self::FadeTheRoom => None,
        }
    }
}

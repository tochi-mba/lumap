//! The Library's lights in the room: what they are told of the evening, and the controllers that
//! glow as one of them does.

use crate::state::Editor;
use lumap_core::game::LampMode;
use lumap_core::haptics::LightbarConfig;
use lumap_core::lamps::{matched_light, LightSettings};
use lumap_core::project::Project;
use lumap_sources::light_shapes::LightRoom;

/// The controllers matching a light, as it is running.
#[derive(Debug, Clone, Default)]
pub struct LightMatch {
    /// The light on show the controllers were given to, and what the lamp was set to then.
    held: Option<(String, LampSet)>,
    /// The lamp was set to something else since: it is not the light's any more.
    taken: bool,
}

/// What the Room Lamp is set to, apart from its brightness (which dims a matched light too).
#[derive(Debug, Clone, Copy, PartialEq)]
struct LampSet(LightbarConfig);

impl LampSet {
    fn of(lamp: &LightbarConfig) -> Self {
        Self(LightbarConfig {
            brightness: 100,
            ..*lamp
        })
    }
}

/// Where the controllers stand with the light they were asked to match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchState {
    /// They glow as it does.
    Matching,
    /// The light is not on the wall, so they went back to their own light.
    NotShown,
    /// A cue, a show or a person set the lamp since.
    Taken,
    /// The Room Lamp is switched off.
    LampOff,
}

/// The evening laid over the wall now: how warm, and how bright the picture may be.
struct Evening {
    warmth: f32,
    cap: f32,
}

impl Editor {
    /// The evening as it reaches the projector now: the one rule every picture goes through
    /// ([`Editor::lay_night_over`]), tried on an empty show.
    fn evening(&self) -> Evening {
        let mut probe = Project {
            night_mode: self.project.night_mode.clone(),
            ..Project::default()
        };
        self.lay_night_over(&mut probe);
        let night = probe.night_mode.sanitised();
        if night.enabled {
            // In steps an eye cannot see, so a light redraws a few times a minute in the ramp.
            Evening {
                warmth: (night.warmth * 256.0).round() / 256.0,
                cap: night.max_luminance.clamp(0.0, 1.0),
            }
        } else {
            Evening {
                warmth: 0.0,
                cap: 1.0,
            }
        }
    }

    /// Tells the lights what the evening does to the picture this frame, so they can warm
    /// themselves instead of being tinted.
    pub fn tell_lights(&mut self) {
        let room = LightRoom {
            night_warmth: Some(self.evening().warmth),
            calm: self.sources.light_room().calm,
        };
        self.sources.set_light_room(room);
    }

    /// Holds every light still (reduced motion), or lets them live.
    pub fn hold_lights_still(&mut self, calm: bool) {
        let room = LightRoom {
            calm,
            ..self.sources.light_room()
        };
        self.sources.set_light_room(room);
    }

    /// How much of the light `id` is on show now, `0..=1`: 0 when nothing shows it. The Master
    /// fader and the evening dim what is on show; they do not take it off the wall.
    #[must_use]
    pub fn light_on_the_wall(&self, id: &str) -> f64 {
        let p = &self.project;
        let lit = |o: &str| p.output(o).is_some_and(|o| o.enabled);
        let mix = self.ambient_mix().clamp(0.0, 1.0);
        let show = p
            .surfaces
            .iter()
            .filter(|s| s.source == id && s.visible && lit(&s.output))
            .map(|s| s.opacity * s.level * (1.0 - mix))
            .fold(0.0, f64::max);
        let scene = if self.ambient.showing() {
            p.ambient_pieces_at_with_sun(self.ambient_drawn_hour(), self.today_sun())
                .into_iter()
                .filter(|(piece, _)| piece.source == id)
                .map(|(piece, _)| piece.opacity * mix)
                .fold(0.0, f64::max)
        } else {
            0.0
        };
        let share = show.max(scene);
        if p.blackout || !share.is_finite() {
            0.0
        } else {
            share.clamp(0.0, 1.0)
        }
    }

    /// Where the controllers stand with the light they were asked to match; `None` when they
    /// were not asked to match one.
    #[must_use]
    pub fn light_match(&self) -> Option<MatchState> {
        let (id, _, _) = matched_light(&self.project)?;
        let lamp = &self.project.game.lightbar;
        Some(if lamp.lamp_mode == LampMode::Off {
            MatchState::LampOff
        } else if self.light_on_the_wall(id) <= 0.0 {
            MatchState::NotShown
        } else if self.game.light_match.taken_from(id, lamp) {
            MatchState::Taken
        } else {
            MatchState::Matching
        })
    }

    /// Gives the controllers back to the light they match, after something else took them.
    pub fn match_light_again(&mut self) {
        self.game.light_match = LightMatch::default();
    }

    /// The colour of the light the controllers match at `time_s`, or `None` when they have their
    /// own light. Called once a frame: it notices the light leaving the wall and the lamp being
    /// set to something else.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(crate) fn matched_lamp(&mut self, time_s: f64) -> Option<[u8; 3]> {
        let found = matched_light(&self.project).map(|(id, color, light)| (id.to_string(), color, light));
        let Some((id, color, light)) = found else {
            self.match_light_again();
            return None;
        };
        match self.light_match()? {
            MatchState::Matching => {}
            MatchState::Taken => {
                self.game.light_match.taken = true;
                return None;
            }
            MatchState::NotShown | MatchState::LampOff => {
                // It starts afresh when the light, or the lamp, comes back.
                self.match_light_again();
                return None;
            }
        }
        if self.game.light_match.held.is_none() {
            let lamp = LampSet::of(&self.project.game.lightbar);
            self.game.light_match.held = Some((id.clone(), lamp));
        }
        Some(self.light_in_hand(&id, color, light, time_s))
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn light_in_hand(&self, id: &str, color: [f32; 4], light: LightSettings, t: f64) -> [u8; 3] {
        let evening = self.evening();
        let share = (self.light_on_the_wall(id) * self.project.master) as f32 * evening.cap;
        let life = light.shape.life(t, self.sources.light_room().calm);
        light
            .in_hand(color, life, share, Some(evening.warmth))
            .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
}

impl LightMatch {
    fn taken_from(&self, id: &str, lamp: &LightbarConfig) -> bool {
        self.held
            .as_ref()
            .is_some_and(|(held, set)| held == id && (self.taken || *set != LampSet::of(lamp)))
    }
}

#[cfg(test)]
#[path = "room_lights_tests.rs"]
mod tests;

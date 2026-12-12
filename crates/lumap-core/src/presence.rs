//! Camera-motion-driven ambient room presence: wake with a greeting wave when someone enters,
//! stay active while people move around, fade down to a quiet clock-only rest look when empty,
//! and go dark after extended absence to save the projector lamp.

use serde::{Deserialize, Serialize};

/// Settings controlling when ambient content rests, dims dark, and wakes on camera motion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresenceConfig {
    /// Enable camera-motion wake, rest, and extended-absence lamp-save states.
    pub enabled: bool,
    /// Minimum normalized camera motion score (`0.0..=1.0`) treated as room presence.
    pub motion_threshold: f64,
    /// Seconds of stillness before fading to `rest_level` (`Resting`).
    pub rest_after_secs: f64,
    /// Seconds of stillness before fading completely dark (`Dark`, `0.0`) to save the lamp.
    pub dark_after_secs: f64,
    /// Ambient brightness multiplier while `Resting` (`0.05..=0.9`).
    pub rest_level: f64,
    /// Fade duration in seconds when entering or leaving rest/dark.
    pub fade_secs: f64,
    /// Greeting pulse duration in seconds when waking from rest/dark.
    pub greet_secs: f64,
}

impl Default for PresenceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            motion_threshold: 0.06,
            rest_after_secs: 180.0,
            dark_after_secs: 900.0,
            rest_level: 0.28,
            fade_secs: 4.0,
            greet_secs: 3.0,
        }
    }
}

impl PresenceConfig {
    /// True when unchanged from defaults (omitted from saved project TOML files).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Room presence state driving ambient brightness, clock-only rest, and greeting motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PresenceState {
    /// Someone is in the room or presence detection is disabled.
    #[default]
    Active,
    /// Someone just walked in after rest/dark; drives a brief greeting pulse along edges.
    Greeting,
    /// Quiet spell: dim glow / clock-only rest look.
    Resting,
    /// Extended absence: projector content fades black to save the lamp.
    Dark,
}

impl PresenceState {
    /// Machine-readable state name for telemetry & lab inspection.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Greeting => "greeting",
            Self::Resting => "resting",
            Self::Dark => "dark",
        }
    }
}

/// Per-frame output from [`PresenceFlow::tick`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresenceOutput {
    /// Current presence state.
    pub state: PresenceState,
    /// Smoothly faded brightness multiplier (`0.0..=1.0`).
    pub level_scale: f64,
    /// Greeting pulse intensity (`0.0..=1.0`) while [`PresenceState::Greeting`] is active.
    pub greeting_strength: f64,
    /// True when non-clock ambient backdrops/art should rest so only the clock stays visible.
    pub clock_only: bool,
}

impl Default for PresenceOutput {
    fn default() -> Self {
        Self {
            state: PresenceState::Active,
            level_scale: 1.0,
            greeting_strength: 0.0,
            clock_only: false,
        }
    }
}

/// Pure, time-driven state machine tracking camera motion history (`Active` / `Greeting` / `Resting` / `Dark`).
#[derive(Debug, Clone, PartialEq)]
pub struct PresenceFlow {
    last_motion_at: Option<f64>,
    last_tick: Option<f64>,
    state: PresenceState,
    level: f64,
    greet_until: Option<f64>,
    greet_dur: f64,
    last_pos: Option<[f64; 2]>,
}

impl Default for PresenceFlow {
    fn default() -> Self {
        Self {
            last_motion_at: None,
            last_tick: None,
            state: PresenceState::Active,
            level: 1.0,
            greet_until: None,
            greet_dur: 3.0,
            last_pos: None,
        }
    }
}

impl PresenceFlow {
    /// Advances the presence flow at timestamp `now` (seconds) with camera motion magnitude
    /// `motion` (`0..=1`) and optional normalized room position `pos`.
    pub fn tick(
        &mut self,
        now: f64,
        motion: f64,
        pos: Option<[f64; 2]>,
        cfg: &PresenceConfig,
    ) -> PresenceOutput {
        if !cfg.enabled {
            self.state = PresenceState::Active;
            self.level = 1.0;
            self.greet_until = None;
            self.last_tick = Some(now);
            return PresenceOutput::default();
        }
        let dt = self
            .last_tick
            .map_or(0.0, |prev| (now - prev).clamp(0.0, 60.0));
        self.last_tick = Some(now);
        let thresh = cfg.motion_threshold.clamp(0.005, 0.5);
        let rest_lvl = cfg.rest_level.clamp(0.05, 0.9);
        let rest_after = cfg.rest_after_secs.max(1.0);
        let dark_after = cfg.dark_after_secs.max(rest_after + 1.0);
        let fade_secs = cfg.fade_secs.max(0.05);

        let detected = motion.is_finite() && motion >= thresh;
        if detected {
            if let Some(p) = pos {
                self.last_pos = Some([p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)]);
            }
            let was_asleep = matches!(self.state, PresenceState::Resting | PresenceState::Dark);
            self.last_motion_at = Some(now);
            if was_asleep {
                let dur = cfg.greet_secs.clamp(0.5, 15.0);
                self.greet_dur = dur;
                self.greet_until = Some(now + dur);
                self.state = PresenceState::Greeting;
            } else if !self.greet_until.is_some_and(|u| now < u) {
                self.greet_until = None;
                self.state = PresenceState::Active;
            }
        } else {
            let last = *self.last_motion_at.get_or_insert(now);
            let quiet = (now - last).max(0.0);
            if quiet >= dark_after {
                self.greet_until = None;
                self.state = PresenceState::Dark;
            } else if quiet >= rest_after {
                self.greet_until = None;
                self.state = PresenceState::Resting;
            } else if self.greet_until.is_some_and(|u| now < u) {
                self.state = PresenceState::Greeting;
            } else {
                self.greet_until = None;
                self.state = PresenceState::Active;
            }
        }

        let target = match self.state {
            PresenceState::Active | PresenceState::Greeting => 1.0,
            PresenceState::Resting => rest_lvl,
            PresenceState::Dark => 0.0,
        };
        if dt > 0.0 {
            let step = (dt / fade_secs).clamp(0.0, 1.0);
            if self.level < target {
                self.level = (self.level + step).min(target);
            } else if self.level > target {
                self.level = (self.level - step).max(target);
            }
        }
        let greeting_strength = match self.greet_until {
            Some(until) if now < until && self.greet_dur > 0.0 => {
                let frac = 1.0 - ((until - now) / self.greet_dur).clamp(0.0, 1.0);
                (std::f64::consts::PI * frac).sin().clamp(0.0, 1.0)
            }
            _ => 0.0,
        };
        PresenceOutput {
            state: self.state,
            level_scale: self.level.clamp(0.0, 1.0),
            greeting_strength,
            clock_only: self.state == PresenceState::Resting,
        }
    }

    /// Last detected person coordinates in normalized room space `[0, 1]^2`.
    #[must_use]
    pub fn last_pos(&self) -> Option<[f64; 2]> {
        self.last_pos
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_motion_series_walks_active_resting_dark_greeting_and_back() {
        let cfg = PresenceConfig {
            enabled: true,
            motion_threshold: 0.05,
            rest_after_secs: 10.0,
            dark_after_secs: 25.0,
            rest_level: 0.25,
            fade_secs: 2.0,
            greet_secs: 4.0,
        };
        let mut flow = PresenceFlow::default();

        // Motion at t = 0 keeps room active at full brightness.
        let o0 = flow.tick(0.0, 0.2, Some([0.3, 0.5]), &cfg);
        assert_eq!(o0.state, PresenceState::Active);
        assert_eq!(o0.level_scale, 1.0);
        assert_eq!(flow.last_pos(), Some([0.3, 0.5]));

        // Quiet for 12s -> Resting, fading down to rest_level with clock_only.
        let _ = flow.tick(10.0, 0.0, None, &cfg);
        let o_rest = flow.tick(13.0, 0.0, None, &cfg);
        assert_eq!(o_rest.state, PresenceState::Resting);
        assert!(o_rest.clock_only);
        assert!((o_rest.level_scale - 0.25).abs() < 1e-9, "{o_rest:?}");

        // Quiet past 25s -> Dark, fading down to 0.0.
        let _ = flow.tick(25.0, 0.0, None, &cfg);
        let o_dark = flow.tick(28.0, 0.0, None, &cfg);
        assert_eq!(o_dark.state, PresenceState::Dark);
        assert!(!o_dark.clock_only);
        assert_eq!(o_dark.level_scale, 0.0);

        // Person returns at t = 30 -> Greeting with positive pulse, fading back toward 1.0.
        let _ = flow.tick(30.0, 0.4, Some([0.75, 0.6]), &cfg);
        let o_greet = flow.tick(32.0, 0.0, None, &cfg);
        assert_eq!(o_greet.state, PresenceState::Greeting);
        assert!(o_greet.greeting_strength > 0.5, "{o_greet:?}");
        assert_eq!(o_greet.level_scale, 1.0);
        assert_eq!(flow.last_pos(), Some([0.75, 0.6]));

        // Once greet window expires, returns to Active.
        let o_active = flow.tick(35.0, 0.0, None, &cfg);
        assert_eq!(o_active.state, PresenceState::Active);
        assert_eq!(o_active.greeting_strength, 0.0);
    }
}

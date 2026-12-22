//! Camera-motion-driven ambient room presence: wake with a greeting wave when someone enters,
//! stay active while people move around, fade down to a quiet clock-only rest look when empty,
//! and go dark after extended absence to save the projector lamp.
//!
//! Like a smart home's motion sensor it is debounced (a single noisy frame never wakes a dark
//! room: motion has to last [`PresenceConfig::wake_secs`]) and has hysteresis (waking needs
//! [`PresenceConfig::motion_threshold`], staying awake only the lower
//! [`PresenceConfig::stay_threshold`], so someone sitting still with small movements is not
//! dimmed on). The editor's manual override pauses what this decides.

use crate::params::ParamValue;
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
    /// Lower motion score (`0.0..=1.0`) that keeps an awake room awake: the hysteresis under
    /// `motion_threshold`, so small movements of someone already there still count.
    pub stay_threshold: f64,
    /// Seconds motion has to last before a resting or dark room wakes (debounce).
    pub wake_secs: f64,
    /// Seconds the room must be empty before a manual override ends by itself and automation
    /// resumes; `0` keeps an override until it is released by hand.
    pub override_expiry_secs: f64,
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
            stay_threshold: 0.03,
            wake_secs: 0.4,
            override_expiry_secs: 600.0,
        }
    }
}

impl PresenceConfig {
    /// True when unchanged from defaults (omitted from saved project TOML files).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Reads `/ambient/presence/<what>`.
    #[must_use]
    pub fn param(&self, what: &str) -> Option<ParamValue> {
        use ParamValue::Number;
        Some(match what {
            "enabled" => ParamValue::Bool(self.enabled),
            "motion_threshold" => Number(self.motion_threshold),
            "stay_threshold" => Number(self.stay_threshold),
            "wake_secs" => Number(self.wake_secs),
            "rest_after_secs" => Number(self.rest_after_secs),
            "dark_after_secs" => Number(self.dark_after_secs),
            "rest_level" => Number(self.rest_level),
            "fade_secs" => Number(self.fade_secs),
            "greet_secs" => Number(self.greet_secs),
            "override_expiry_secs" => Number(self.override_expiry_secs),
            _ => return None,
        })
    }

    /// Writes `/ambient/presence/<what>`, each value kept to its range. `None`: no such
    /// address; `Some(false)`: the value is the wrong type or not a finite number.
    pub fn apply(&mut self, what: &str, value: &ParamValue) -> Option<bool> {
        if what == "enabled" {
            return Some(value.as_bool().map(|v| self.enabled = v).is_some());
        }
        let (_, field, lo, hi) = self.numbers_mut().into_iter().find(|n| n.0 == what)?;
        Some(
            value
                .as_f64()
                .filter(|v| v.is_finite())
                .map(|v| *field = v.clamp(lo, hi))
                .is_some(),
        )
    }

    /// Every number of the settings as `(name, value, lowest, highest)`: the one list a live
    /// change and opening a show file both hold these numbers to.
    pub fn numbers_mut(&mut self) -> [(&'static str, &mut f64, f64, f64); 9] {
        [
            ("motion_threshold", &mut self.motion_threshold, 0.005, 0.5),
            ("stay_threshold", &mut self.stay_threshold, 0.0, 0.5),
            ("wake_secs", &mut self.wake_secs, 0.0, 10.0),
            ("rest_after_secs", &mut self.rest_after_secs, 1.0, 86_400.0),
            ("dark_after_secs", &mut self.dark_after_secs, 2.0, 86_400.0),
            ("rest_level", &mut self.rest_level, 0.05, 0.9),
            ("fade_secs", &mut self.fade_secs, 0.05, 120.0),
            ("greet_secs", &mut self.greet_secs, 0.5, 15.0),
            (
                "override_expiry_secs",
                &mut self.override_expiry_secs,
                0.0,
                86_400.0,
            ),
        ]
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

    /// The word the status badge shows.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Greeting => "Greeting",
            Self::Resting => "Resting",
            Self::Dark => "Dark",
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

impl PresenceOutput {
    /// How bright the ambient scene is drawn (`0.0..=1.0`): the faded level, lifted by the
    /// greeting pulse so someone walking into a dark room is answered at once rather than
    /// after the whole fade.
    #[must_use]
    pub fn shown_level(&self) -> f64 {
        self.level_scale.max(self.greeting_strength).clamp(0.0, 1.0)
    }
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
    /// Since when motion strong enough to wake has lasted, while asleep (the debounce).
    wake_since: Option<f64>,
    /// Dark from the start ([`Self::starting_dark`]) until somebody is seen.
    dark_until_seen: bool,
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
            wake_since: None,
            dark_until_seen: false,
        }
    }
}

impl PresenceFlow {
    /// A room that starts `Dark` and stays so until somebody is seen by the usual rules: what
    /// a restart in the night comes back as. The quiet spell counts from the start, so nothing
    /// that waits for an empty room hears of minutes nobody watched.
    #[must_use]
    pub fn starting_dark() -> Self {
        Self {
            state: PresenceState::Dark,
            level: 0.0,
            dark_until_seen: true,
            ..Self::default()
        }
    }

    /// True from [`Self::starting_dark`] until somebody is seen.
    #[must_use]
    pub const fn is_dark_until_seen(&self) -> bool {
        self.dark_until_seen
    }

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
            // The quiet spell starts again once it is switched back on (or the camera returns).
            self.last_motion_at = None;
            self.wake_since = None;
            self.dark_until_seen = false;
            return PresenceOutput::default();
        }
        let dt = self
            .last_tick
            .map_or(0.0, |prev| (now - prev).clamp(0.0, 60.0));
        self.last_tick = Some(now);
        // A NaN threshold from a file would make the bound of `stay_threshold` NaN.
        let thresh = if cfg.motion_threshold.is_finite() {
            cfg.motion_threshold.clamp(0.005, 0.5)
        } else {
            PresenceConfig::default().motion_threshold
        };
        let rest_lvl = cfg.rest_level.clamp(0.05, 0.9);
        let rest_after = cfg.rest_after_secs.max(1.0);
        let dark_after = cfg.dark_after_secs.max(rest_after + 1.0);
        let fade_secs = cfg.fade_secs.max(0.05);

        let detected = self.detected(now, motion, thresh, cfg);
        if detected {
            if let Some(p) = pos {
                self.last_pos = Some([p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)]);
            }
            let was_asleep = matches!(self.state, PresenceState::Resting | PresenceState::Dark);
            self.last_motion_at = Some(now);
            self.dark_until_seen = false;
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
            if self.dark_until_seen || quiet >= dark_after {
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

    /// The camera is busy with something else (a scan, a position check): the time until `now` is
    /// not counted, neither as quiet nor as anybody being there, and everything stays as it was.
    /// Only a camera that is gone starts the quiet spell again ([`Self::tick`] with it switched
    /// off).
    pub fn pause(&mut self, now: f64) {
        let skipped = self.last_tick.map_or(0.0, |t| (now - t).max(0.0));
        self.last_tick = Some(now);
        for t in [&mut self.last_motion_at, &mut self.greet_until] {
            *t = t.map(|t| t + skipped);
        }
        self.wake_since = None;
    }

    /// Whether `motion` counts as somebody there: an awake room stays awake on the lower
    /// `stay_threshold`; a resting or dark one wakes only once `motion_threshold` has lasted
    /// `wake_secs`.
    fn detected(&mut self, now: f64, motion: f64, thresh: f64, cfg: &PresenceConfig) -> bool {
        if !motion.is_finite() {
            self.wake_since = None;
            return false;
        }
        let asleep = matches!(self.state, PresenceState::Resting | PresenceState::Dark);
        if !asleep {
            self.wake_since = None;
            return motion >= cfg.stay_threshold.clamp(0.0, thresh);
        }
        if motion < thresh {
            self.wake_since = None;
            return false;
        }
        let since = *self.wake_since.get_or_insert(now);
        now - since >= cfg.wake_secs.clamp(0.0, 10.0)
    }

    /// Seconds since the camera last saw somebody (`0` before anything was seen).
    #[must_use]
    pub fn quiet_for(&self, now: f64) -> f64 {
        self.last_motion_at.map_or(0.0, |t| (now - t).max(0.0))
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
            wake_secs: 0.0,
            ..PresenceConfig::default()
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

    fn quick() -> PresenceConfig {
        PresenceConfig {
            enabled: true,
            motion_threshold: 0.1,
            stay_threshold: 0.03,
            wake_secs: 1.0,
            rest_after_secs: 10.0,
            dark_after_secs: 20.0,
            fade_secs: 1.0,
            ..PresenceConfig::default()
        }
    }

    #[test]
    fn a_room_that_starts_dark_waits_for_somebody_and_counts_no_quiet_before_it() {
        let cfg = quick();
        let mut flow = PresenceFlow::starting_dark();
        for t in 0..30 {
            let o = flow.tick(f64::from(t), 0.0, None, &cfg);
            assert_eq!((o.state, o.shown_level()), (PresenceState::Dark, 0.0));
        }
        assert_eq!(flow.quiet_for(29.0), 29.0, "from the start on");
        assert!(flow.is_dark_until_seen());
        assert_eq!(flow.tick(30.0, 0.5, None, &cfg).state, PresenceState::Dark);
        let woke = flow.tick(31.0, 0.5, None, &cfg);
        assert_eq!(woke.state, PresenceState::Greeting);
        assert!(!flow.is_dark_until_seen());
        // From then on it is a room like any other.
        let _ = flow.tick(40.0, 0.0, None, &cfg);
        assert_eq!(
            flow.tick(42.0, 0.0, None, &cfg).state,
            PresenceState::Resting
        );
    }

    #[test]
    fn a_single_noisy_frame_never_wakes_a_dark_room_but_lasting_motion_does() {
        let cfg = quick();
        let mut flow = PresenceFlow::default();
        let _ = flow.tick(0.0, 0.0, None, &cfg);
        let dark = flow.tick(25.0, 0.0, None, &cfg);
        assert_eq!(dark.state, PresenceState::Dark);
        assert_eq!(flow.quiet_for(25.0), 25.0);
        // One flicker, then nothing: still dark, and the debounce starts again.
        assert_eq!(flow.tick(26.0, 0.5, None, &cfg).state, PresenceState::Dark);
        assert_eq!(flow.tick(26.5, 0.0, None, &cfg).state, PresenceState::Dark);
        assert_eq!(flow.tick(27.0, 0.5, None, &cfg).state, PresenceState::Dark);
        // Motion that lasts a second wakes it with a greeting.
        let woke = flow.tick(28.0, 0.5, Some([0.2, 0.8]), &cfg);
        assert_eq!(woke.state, PresenceState::Greeting);
        assert_eq!(flow.quiet_for(28.0), 0.0);
        // Below the wake threshold nothing wakes, however long it lasts.
        let mut other = PresenceFlow::default();
        let _ = other.tick(0.0, 0.0, None, &cfg);
        let _ = other.tick(15.0, 0.0, None, &cfg);
        for t in 16..20 {
            let o = other.tick(f64::from(t), 0.05, None, &cfg);
            assert_eq!(o.state, PresenceState::Resting, "t = {t}");
        }
    }

    #[test]
    fn small_movements_keep_an_awake_room_awake_below_the_wake_threshold() {
        let cfg = quick();
        let mut flow = PresenceFlow::default();
        let _ = flow.tick(0.0, 0.5, None, &cfg);
        // Someone sitting still: 0.05 is under the wake threshold but over the stay one.
        for t in 1..40 {
            let o = flow.tick(f64::from(t), 0.05, None, &cfg);
            assert_eq!(o.state, PresenceState::Active, "t = {t}");
        }
        // Not even that: it rests after the quiet delay.
        let _ = flow.tick(40.0, 0.0, None, &cfg);
        assert_eq!(
            flow.tick(51.0, 0.0, None, &cfg).state,
            PresenceState::Resting
        );
        // A NaN from a broken camera is no motion.
        assert_eq!(
            flow.tick(52.0, f64::NAN, None, &cfg).state,
            PresenceState::Resting
        );
    }

    #[test]
    fn switching_it_off_wakes_the_room_and_restarts_the_quiet_spell() {
        let cfg = quick();
        let off = PresenceConfig {
            enabled: false,
            ..cfg.clone()
        };
        let mut flow = PresenceFlow::default();
        let _ = flow.tick(0.0, 0.0, None, &cfg);
        assert_eq!(flow.tick(25.0, 0.0, None, &cfg).state, PresenceState::Dark);
        let o = flow.tick(26.0, 0.0, None, &off);
        assert_eq!(o, PresenceOutput::default());
        assert_eq!(flow.quiet_for(26.0), 0.0);
        // Back on (the camera came back): the wait starts now, not from long ago.
        assert_eq!(
            flow.tick(27.0, 0.0, None, &cfg).state,
            PresenceState::Active
        );
        assert_eq!(
            flow.tick(36.0, 0.0, None, &cfg).state,
            PresenceState::Active
        );
        assert_eq!(
            flow.tick(38.0, 0.0, None, &cfg).state,
            PresenceState::Resting
        );
    }

    #[test]
    fn a_busy_camera_pauses_the_quiet_spell_and_never_forgets_it() {
        let cfg = quick();
        let mut flow = PresenceFlow::default();
        // Somebody leaves at 0 s. Every 4 s the camera is busy for 2 s.
        let _ = flow.tick(0.0, 0.5, None, &cfg);
        let mut now = 0.0;
        let mut watched = 0.0;
        let mut seen = Vec::new();
        while watched < 22.0 {
            for _ in 0..2 {
                now += 1.0;
                watched += 1.0;
                seen.push((watched, flow.tick(now, 0.0, None, &cfg).state));
            }
            flow.pause(now + 1.0);
            now += 2.0;
            flow.pause(now);
            assert!((flow.quiet_for(now) - watched).abs() < 1e-9, "{now}");
        }
        for (watched, state) in seen {
            let due = if watched >= 20.0 {
                PresenceState::Dark
            } else if watched >= 10.0 {
                PresenceState::Resting
            } else {
                PresenceState::Active
            };
            assert_eq!(state, due, "after {watched} s of looking");
        }
        // A pause before anything was seen is harmless.
        let mut flow = PresenceFlow::default();
        flow.pause(5.0);
        assert_eq!(flow.quiet_for(6.0), 0.0);
    }

    #[test]
    fn the_greeting_lifts_the_shown_level_and_states_have_words() {
        let out = PresenceOutput {
            state: PresenceState::Greeting,
            level_scale: 0.2,
            greeting_strength: 0.9,
            clock_only: false,
        };
        assert!((out.shown_level() - 0.9).abs() < 1e-12);
        assert!((PresenceOutput::default().shown_level() - 1.0).abs() < 1e-12);
        for s in [
            PresenceState::Active,
            PresenceState::Greeting,
            PresenceState::Resting,
            PresenceState::Dark,
        ] {
            assert!(s.label().is_ascii());
            assert_eq!(s.label().to_ascii_lowercase(), s.name());
        }
    }

    #[test]
    fn every_setting_has_an_address_kept_to_its_range() {
        let mut cfg = PresenceConfig::default();
        let names = [
            "enabled",
            "motion_threshold",
            "stay_threshold",
            "wake_secs",
            "rest_after_secs",
            "dark_after_secs",
            "rest_level",
            "fade_secs",
            "greet_secs",
            "override_expiry_secs",
        ];
        for name in names {
            assert!(cfg.param(name).is_some(), "{name}");
        }
        assert_eq!(cfg.param("colour"), None);
        assert_eq!(cfg.apply("enabled", &ParamValue::Bool(true)), Some(true));
        assert!(cfg.enabled);
        assert_eq!(
            cfg.apply("rest_level", &ParamValue::Number(5.0)),
            Some(true)
        );
        assert!((cfg.rest_level - 0.9).abs() < 1e-12, "clamped");
        assert_eq!(
            cfg.apply("override_expiry_secs", &ParamValue::Number(0.0)),
            Some(true)
        );
        assert_eq!(cfg.override_expiry_secs, 0.0);
        assert_eq!(
            cfg.apply("fade_secs", &ParamValue::Number(f64::NAN)),
            Some(false)
        );
        assert_eq!(
            cfg.apply("fade_secs", &ParamValue::Text("slow".into())),
            Some(false)
        );
        assert_eq!(cfg.apply("colour", &ParamValue::Number(1.0)), None);
        assert!(!cfg.is_empty());
        // Through the project's own addresses.
        let mut p = crate::project::demo_project();
        let address = crate::params::ParamAddress::parse("/ambient/presence/dark_after_secs");
        let address = address.unwrap_or_else(|e| panic!("{e}"));
        p.apply_patch(&crate::params::ParamPatch {
            address: address.clone(),
            value: ParamValue::Number(120.0),
        })
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(p.get_param(&address), Some(ParamValue::Number(120.0)));
    }

    #[test]
    fn resting_clock_only_keeps_the_clocks_and_dark_draws_the_pieces_black() {
        use crate::project::{ClockFace, Piece, Source, SourceKind};
        let mut p = crate::project::demo_project();
        let surface = p.surfaces[0].id.clone();
        p.sources.push(Source {
            id: "rest-clock".into(),
            kind: SourceKind::Clock {
                face: ClockFace::Digital,
                seconds: false,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            },
        });
        let other = p.sources[0].id.clone();
        assert!(!matches!(p.sources[0].kind, SourceKind::Clock { .. }));
        p.ambient.pieces = vec![
            Piece::new("art", &surface, &other),
            Piece::new("clock", &surface, "rest-clock"),
        ];
        let resting = PresenceOutput {
            state: PresenceState::Resting,
            level_scale: 0.25,
            greeting_strength: 0.0,
            clock_only: true,
        };
        let ids = |q: &crate::project::Project| -> Vec<String> {
            q.surfaces
                .iter()
                .filter(|s| s.id.starts_with("ambient-piece-"))
                .map(|s| s.id.clone())
                .collect()
        };
        let all = p.with_ambient_present(1.0, None, None, &PresenceOutput::default());
        assert_eq!(ids(&all), ["ambient-piece-art", "ambient-piece-clock"]);
        let rest = p.with_ambient_present(1.0, None, None, &resting);
        assert_eq!(ids(&rest), ["ambient-piece-clock"]);
        let clock = rest
            .surfaces
            .iter()
            .find(|s| s.id == "ambient-piece-clock")
            .unwrap_or_else(|| panic!("the clock stays"));
        let full = all
            .surfaces
            .iter()
            .find(|s| s.id == "ambient-piece-clock")
            .unwrap_or_else(|| panic!("the clock is drawn"));
        assert!((clock.level - full.level * 0.25).abs() < 1e-9);
        // A scene without a clock rests as a dim glow of everything.
        p.ambient.pieces.retain(|piece| piece.id == "art");
        assert_eq!(
            ids(&p.with_ambient_present(1.0, None, None, &resting)),
            ["ambient-piece-art"]
        );
        // Dark: drawn black, and the show under it stays faded out.
        let dark = PresenceOutput {
            state: PresenceState::Dark,
            level_scale: 0.0,
            greeting_strength: 0.0,
            clock_only: false,
        };
        let black = p.with_ambient_present(1.0, None, None, &dark);
        for s in &black.surfaces {
            if s.id.starts_with("ambient-piece-") {
                assert_eq!(s.level, 0.0);
            } else {
                assert_eq!(s.opacity, 0.0, "{}", s.id);
            }
        }
    }
}

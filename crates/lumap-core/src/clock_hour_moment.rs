//! Aspect-preserving clock fitting, legacy `Digits` -> `Pulse` mapping, and calm bedroom-safe
//! hour-moment scheduling for every [`ClockFace`].
//!
//! Covers all three pure-logic pieces of `clocks-with-an-hour-moment`:
//! 1. Keeps every clock dial round and every digit unstretched on tall (`1:3` door) and wide
//!    (`3:1` shelf) surfaces.
//! 2. Maps saved `Digits` (`ClockFace::Digital`) faces onto [`ClockFace::Pulse`] with
//!    [`PulseStyle::DigitsOnly`] while keeping `"Digits"` searchable.
//! 3. Fires one calm, sub-6-second visual moment on the exact top of the hour (never during
//!    night hours unless `also_at_night` is on, never while a cue holds the clock, never full
//!    white, no sound unless enabled, and leaving the face identical once finished).

use crate::project::ClockFace;
use serde::{Deserialize, Serialize};

/// Hard maximum duration (seconds) for any clock hour moment.
pub const MAX_HOUR_MOMENT_SECS: f64 = 6.0;
/// Default duration (seconds) for a calm hour moment.
pub const DEFAULT_HOUR_MOMENT_SECS: f64 = 4.5;
/// Maximum gentle brightness boost (`0.0..=1.0`) during an hour moment (never full white).
pub const MAX_MOMENT_BRIGHTNESS_BOOST: f64 = 0.25;
/// Maximum allowed brightness rises per second (strictly under 3 Hz).
pub const MAX_MOMENT_HZ: f64 = 1.0;

/// UI switch label for enabling the hour moment.
pub const MARK_THE_HOUR_LABEL: &str = "Mark the hour";
/// UI switch label for allowing the hour moment during night hours.
pub const ALSO_AT_NIGHT_LABEL: &str = "Also at night";

/// Visual style choice for faces that support choosing how the hour is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HourMomentStyle {
    /// A calm traveling sweep across the face.
    #[default]
    Sweep,
    /// A soft swelling chime of light.
    LightChime,
}

impl HourMomentStyle {
    /// Plain-word label shown in the clock settings card.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sweep => "a sweep",
            Self::LightChime => "a chime of light",
        }
    }
}

/// Style variant inside [`ClockFace::Pulse`] after folding in legacy `Digits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PulseStyle {
    /// Standard Pulse digits with ticking colon and countdown dots.
    #[default]
    Full,
    /// Legacy `Digits` appearance preserved identically on load.
    DigitsOnly,
}

/// Each face's calm signature motion at the top of the hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MomentKind {
    /// Gentle sweep of the second/minute hand glow.
    HandSweep,
    /// Quiet wave running around the Orbit rim dots.
    RimWave,
    /// Soft expanding pulse through the countdown dots.
    PulseRing,
    /// Warm glow across the lit hour words.
    WordGlow,
    /// Sequential calm ripple across the split-flap tiles.
    FlapCascade,
    /// Slow shimmer along the sun-horizon arc.
    HorizonArc,
    /// Quarter-circle Bauhaus wedge breathes out and back.
    WedgeTurn,
}

/// Returns the signature hour-moment kind for `face`.
#[must_use]
pub const fn moment_kind_for(face: ClockFace) -> MomentKind {
    match face {
        ClockFace::Analog => MomentKind::HandSweep,
        ClockFace::Orbit => MomentKind::RimWave,
        ClockFace::Pulse | ClockFace::Digital => MomentKind::PulseRing,
        ClockFace::Word => MomentKind::WordGlow,
        ClockFace::SplitFlip => MomentKind::FlapCascade,
        ClockFace::SolarHorizon => MomentKind::HorizonArc,
        ClockFace::Bauhaus => MomentKind::WedgeTurn,
    }
}

/// Maps a legacy saved face name (such as `"digital"` / `"Digits"`) to `(ClockFace, PulseStyle)`.
#[must_use]
pub fn resolve_face_and_style(raw_face: &str) -> Option<(ClockFace, PulseStyle)> {
    let face = ClockFace::parse(raw_face)?;
    match face {
        ClockFace::Digital => Some((ClockFace::Pulse, PulseStyle::DigitsOnly)),
        other => Some((other, PulseStyle::Full)),
    }
}

/// Returns `true` if `query` should match `face` in Library search or Ctrl+K (keeping
/// `"Digits"` discoverable inside [`ClockFace::Pulse`]).
#[must_use]
pub fn matches_clock_search(query: &str, face: ClockFace) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    if face.label().to_ascii_lowercase().contains(&q)
        || face.name().to_ascii_lowercase().contains(&q)
    {
        return true;
    }
    face == ClockFace::Pulse && "digits".contains(&q)
}

/// Pixel rectangle keeping a clock unstretched inside a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FittedRect {
    /// Left edge offset inside the surface.
    pub x: f64,
    /// Top edge offset inside the surface.
    pub y: f64,
    /// Fitted width in pixels.
    pub width: f64,
    /// Fitted height in pixels.
    pub height: f64,
}

/// Fits `face` inside a `(surface_w, surface_h)` box without stretching dials or digits.
#[must_use]
pub fn fit_clock_rect(face: ClockFace, surface_w: f64, surface_h: f64) -> FittedRect {
    if !surface_w.is_finite() || !surface_h.is_finite() || surface_w <= 0.0 || surface_h <= 0.0 {
        return FittedRect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
    }
    let nat_aspect = match face {
        ClockFace::Analog | ClockFace::Orbit | ClockFace::Word | ClockFace::Bauhaus => 1.0,
        ClockFace::SolarHorizon => 1.6,
        ClockFace::Digital | ClockFace::Pulse | ClockFace::SplitFlip => 2.2,
    };
    let surf_aspect = surface_w / surface_h;
    let (w, h) = if surf_aspect > nat_aspect {
        (surface_h * nat_aspect, surface_h)
    } else {
        (surface_w, surface_w / nat_aspect)
    };
    FittedRect {
        x: 0.5 * (surface_w - w),
        y: 0.5 * (surface_h - h),
        width: w,
        height: h,
    }
}

/// User settings for a clock's hour moment.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HourMomentSettings {
    /// Whether the clock marks the top of each hour (on by default).
    pub mark_the_hour: bool,
    /// Whether the hour moment may also run during room night hours.
    pub also_at_night: bool,
    /// Visual style for faces that offer a choice.
    pub style: HourMomentStyle,
    /// Duration in seconds (clamped to `0.5..=MAX_HOUR_MOMENT_SECS`).
    pub duration_secs: f64,
    /// Optional clock sound (off unless the room's clock sound switch is on).
    pub sound_enabled: bool,
}

impl Default for HourMomentSettings {
    fn default() -> Self {
        Self {
            mark_the_hour: true,
            also_at_night: false,
            style: HourMomentStyle::Sweep,
            duration_secs: DEFAULT_HOUR_MOMENT_SECS,
            sound_enabled: false,
        }
    }
}

/// Instantaneous visual state returned for one drawn frame of a clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HourMomentFrame {
    /// True while an hour moment is actively animating.
    pub active: bool,
    /// Progress through the moment, `0.0..=1.0` (`0.0` when idle).
    pub progress: f64,
    /// Calm brightness boost, `0.0..=MAX_MOMENT_BRIGHTNESS_BOOST` (`0.0` when idle).
    pub brightness_boost: f64,
    /// Signature motion for this clock face.
    pub kind: MomentKind,
    /// True only on the first frame of the moment when `sound_enabled` is true.
    pub trigger_sound: bool,
}

impl HourMomentFrame {
    /// Exact resting frame leaving the clock untouched.
    #[must_use]
    pub const fn idle(face: ClockFace) -> Self {
        Self {
            active: false,
            progress: 0.0,
            brightness_boost: 0.0,
            kind: moment_kind_for(face),
            trigger_sound: false,
        }
    }
}

/// Stateful per-clock tracker detecting exact hour crossings cleanly once per hour.
#[derive(Debug, Clone, Default)]
pub struct HourMomentState {
    last_local_hour: Option<u32>,
    active_elapsed: Option<f64>,
    last_total_secs: Option<f64>,
}

impl HourMomentState {
    /// Creates a fresh idle tracker.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_local_hour: None,
            active_elapsed: None,
            last_total_secs: None,
        }
    }

    /// True while an hour moment is mid-animation.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active_elapsed.is_some()
    }

    /// Advances the tracker using local seconds since midnight (`0.0..86400.0`).
    ///
    /// Fires strictly once when `hour` changes from `last_local_hour`, never exceeds
    /// [`MAX_HOUR_MOMENT_SECS`], and leaves the face untouched when idle or suppressed.
    pub fn step(
        &mut self,
        face: ClockFace,
        local_secs_of_day: f64,
        settings: &HourMomentSettings,
        in_night_hours: bool,
        cue_holding_clock: bool,
    ) -> HourMomentFrame {
        if !local_secs_of_day.is_finite() {
            return HourMomentFrame::idle(face);
        }
        let secs = local_secs_of_day.rem_euclid(86_400.0);
        let hour = ((secs / 3600.0).floor() as u32) % 24;
        let dt = match self.last_total_secs {
            Some(prev) => {
                let raw = secs - prev;
                let wrapped = if raw < -43_200.0 { raw + 86_400.0 } else { raw };
                if wrapped.is_finite() && wrapped >= 0.0 {
                    wrapped.min(1.0)
                } else {
                    0.0
                }
            }
            None => 0.0,
        };
        let duration = if settings.duration_secs.is_finite() {
            settings.duration_secs.clamp(0.5, MAX_HOUR_MOMENT_SECS)
        } else {
            DEFAULT_HOUR_MOMENT_SECS
        };
        let blocked = !settings.mark_the_hour
            || cue_holding_clock
            || (in_night_hours && !settings.also_at_night);
        let crossed_hour = match self.last_local_hour {
            Some(prev_h) => prev_h != hour,
            None => false,
        };
        self.last_local_hour = Some(hour);
        self.last_total_secs = Some(secs);

        if blocked {
            self.active_elapsed = None;
            return HourMomentFrame::idle(face);
        }
        let mut trigger_sound = false;
        if crossed_hour {
            self.active_elapsed = Some(0.0);
            trigger_sound = settings.sound_enabled;
        } else if let Some(elapsed) = self.active_elapsed {
            let next = elapsed + dt;
            if next >= duration {
                self.active_elapsed = None;
            } else {
                self.active_elapsed = Some(next);
            }
        }
        let Some(elapsed) = self.active_elapsed else {
            return HourMomentFrame::idle(face);
        };
        let progress = (elapsed / duration).clamp(0.0, 1.0);
        // Single smooth raised-sine swell: strictly <= 1 cycle per moment, never flashes.
        let shape = match settings.style {
            HourMomentStyle::Sweep => (progress * std::f64::consts::PI).sin(),
            HourMomentStyle::LightChime => {
                let s = (progress * std::f64::consts::PI).sin();
                s * s
            }
        };
        HourMomentFrame {
            active: true,
            progress,
            brightness_boost: shape * MAX_MOMENT_BRIGHTNESS_BOOST,
            kind: moment_kind_for(face),
            trigger_sound,
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn fit_clock_rect_keeps_round_dials_round_on_1_to_3_and_3_to_1_surfaces() {
        for (sw, sh) in [(300.0, 900.0), (900.0, 300.0)] {
            let r = fit_clock_rect(ClockFace::Orbit, sw, sh);
            assert!(
                (r.width - r.height).abs() < 1e-6,
                "dial stretched on {sw}x{sh}: {r:?}"
            );
            assert!(r.width <= sw + 1e-6 && r.height <= sh + 1e-6);
            assert!(r.x >= -1e-6 && r.y >= -1e-6);

            let p = fit_clock_rect(ClockFace::Pulse, sw, sh);
            assert!(
                (p.width / p.height - 2.2).abs() < 1e-6,
                "digits stretched on {sw}x{sh}: {p:?}"
            );
        }
    }

    #[test]
    fn legacy_digits_maps_to_pulse_and_stays_searchable() {
        assert_eq!(
            resolve_face_and_style("digital"),
            Some((ClockFace::Pulse, PulseStyle::DigitsOnly))
        );
        assert_eq!(
            resolve_face_and_style("Digits"),
            Some((ClockFace::Pulse, PulseStyle::DigitsOnly))
        );
        assert_eq!(
            resolve_face_and_style("pulse"),
            Some((ClockFace::Pulse, PulseStyle::Full))
        );
        assert!(matches_clock_search("digits", ClockFace::Pulse));
        assert!(!matches_clock_search("digits", ClockFace::Orbit));
    }

    #[test]
    fn hour_moment_fires_across_12_59_59_to_13_00_10_and_restores_face() {
        let mut state = HourMomentState::new();
        let settings = HourMomentSettings::default();
        let base = 12.0 * 3600.0 + 59.0 * 60.0 + 59.0;
        let pre = state.step(ClockFace::Orbit, base, &settings, false, false);
        assert!(!pre.active);
        assert_eq!(pre.brightness_boost, 0.0);

        let mut saw_active = false;
        let mut last = pre;
        for step in 1..=11 {
            let f = state.step(
                ClockFace::Orbit,
                base + f64::from(step),
                &settings,
                false,
                false,
            );
            if f.active {
                saw_active = true;
            }
            assert!(f.brightness_boost <= MAX_MOMENT_BRIGHTNESS_BOOST + 1e-9);
            assert!(!f.trigger_sound);
            last = f;
        }
        assert!(saw_active, "expected moment to fire on 13:00:00");
        assert!(!last.active, "expected moment to end before 13:00:10");
        assert_eq!(last, HourMomentFrame::idle(ClockFace::Orbit));
    }

    #[test]
    fn hour_moment_respects_night_hours_switch_off_and_cue_hold() {
        let settings = HourMomentSettings::default();
        let before = 12.0 * 3600.0 + 59.0 * 60.0 + 59.5;
        let on_hour = 13.0 * 3600.0;

        let mut night = HourMomentState::new();
        let _ = night.step(ClockFace::Analog, before, &settings, true, false);
        assert!(
            !night
                .step(ClockFace::Analog, on_hour, &settings, true, false)
                .active
        );

        let mut night_ok = HourMomentState::new();
        let ok_set = HourMomentSettings {
            also_at_night: true,
            ..settings
        };
        let _ = night_ok.step(ClockFace::Analog, before, &ok_set, true, false);
        assert!(
            night_ok
                .step(ClockFace::Analog, on_hour, &ok_set, true, false)
                .active
        );

        let mut held = HourMomentState::new();
        let _ = held.step(ClockFace::Analog, before, &settings, false, true);
        assert!(
            !held
                .step(ClockFace::Analog, on_hour, &settings, false, true)
                .active
        );

        let mut off = HourMomentState::new();
        let off_set = HourMomentSettings {
            mark_the_hour: false,
            ..settings
        };
        let _ = off.step(ClockFace::Analog, before, &off_set, false, false);
        assert!(
            !off.step(ClockFace::Analog, on_hour, &off_set, false, false)
                .active
        );
    }

    #[test]
    fn hour_moment_envelope_is_calm_and_never_exceeds_six_seconds() {
        let mut state = HourMomentState::new();
        let settings = HourMomentSettings {
            duration_secs: 20.0, // clamped to MAX_HOUR_MOMENT_SECS (6.0 s)
            style: HourMomentStyle::LightChime,
            ..HourMomentSettings::default()
        };
        let _ = state.step(ClockFace::Word, 3599.5, &settings, false, false);
        assert!(
            state
                .step(ClockFace::Word, 3600.0, &settings, false, false)
                .active
        );
        for s in 1..=6 {
            let f = state.step(
                ClockFace::Word,
                3600.0 + f64::from(s),
                &settings,
                false,
                false,
            );
            assert!(f.brightness_boost <= MAX_MOMENT_BRIGHTNESS_BOOST + 1e-9);
            if s == 6 {
                assert!(!f.active);
            }
        }
    }

    #[test]
    fn every_clock_face_has_its_own_moment_and_no_sound_by_default() {
        assert!(!HourMomentSettings::default().sound_enabled);
        for &face in &ClockFace::ALL {
            let idle = HourMomentFrame::idle(face);
            assert!(!idle.active);
            assert_eq!(idle.brightness_boost, 0.0);
        }
        assert_ne!(
            moment_kind_for(ClockFace::Analog),
            moment_kind_for(ClockFace::Word)
        );
        assert_ne!(
            moment_kind_for(ClockFace::Orbit),
            moment_kind_for(ClockFace::Bauhaus)
        );
    }
}

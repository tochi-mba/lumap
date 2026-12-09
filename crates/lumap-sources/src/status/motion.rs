//! What the styles share: the palettes, each state's motion and brightness, and the short
//! animation that marks a change. Every motion repeats a whole number of times in [`LOOP`],
//! so the panel loops without a seam.

use super::canvas::{mix, Canvas, Ink, Rgb};
use super::state::State;
use lumap_core::project::StatusStyle;
use std::f32::consts::{PI, TAU};

/// Every steady motion repeats within this many seconds.
pub const LOOP: f64 = 12.0;
/// How long the animation of a change lasts, in seconds.
pub const CHANGE: f64 = 1.2;
/// The critical pulse's period, in seconds: once a second, well under three a second.
pub const CRITICAL_PERIOD: f32 = 1.0;
const _: () = assert!(
    1.0 / CRITICAL_PERIOD < 3.0,
    "the critical pulse stays under 3 Hz"
);

/// A style's colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// The main colour: outlines and rims.
    pub base: Rgb,
    /// Energy: charging, the flow.
    pub accent: Rgb,
    /// Full.
    pub full: Rgb,
    /// The big numbers.
    pub text: Rgb,
    /// Labels and quiet parts.
    pub muted: Rgb,
    /// Low: amber.
    pub low: Rgb,
    /// Critical: red.
    pub critical: Rgb,
    /// Dark items: offline, unknown.
    pub dim: Rgb,
}

impl Palette {
    /// A style's own palette, its main colours replaced by `color` when given.
    #[must_use]
    pub fn of(style: StatusStyle, color: Option<[f32; 4]>) -> Self {
        let own = match style {
            StatusStyle::Orb => Self {
                base: [0.47, 0.55, 1.0],
                accent: [1.0, 0.69, 0.33],
                full: [1.0, 0.86, 0.6],
                text: [1.0, 0.91, 0.77],
                muted: [0.42, 0.48, 0.8],
                low: [1.0, 0.6, 0.22],
                critical: [1.0, 0.24, 0.2],
                dim: [0.3, 0.32, 0.46],
            },
            StatusStyle::Minimal => Self {
                base: [0.88, 0.92, 1.0],
                accent: [0.42, 1.0, 0.76],
                full: [0.42, 1.0, 0.76],
                text: [0.95, 0.97, 1.0],
                muted: [0.5, 0.55, 0.64],
                low: [1.0, 0.66, 0.24],
                critical: [1.0, 0.26, 0.24],
                dim: [0.26, 0.28, 0.34],
            },
            StatusStyle::Neon => Self {
                base: [1.0, 0.26, 0.72],
                accent: [0.24, 0.9, 1.0],
                full: [0.24, 0.9, 1.0],
                text: [1.0, 0.72, 0.92],
                muted: [0.66, 0.3, 0.62],
                low: [1.0, 0.58, 0.14],
                critical: [1.0, 0.14, 0.22],
                dim: [0.34, 0.12, 0.3],
            },
            StatusStyle::Retro => Self {
                base: [0.52, 1.0, 0.48],
                accent: [0.72, 1.0, 0.56],
                full: [0.72, 1.0, 0.56],
                text: [0.6, 1.0, 0.54],
                muted: [0.32, 0.62, 0.3],
                low: [1.0, 0.7, 0.2],
                critical: [1.0, 0.26, 0.14],
                dim: [0.14, 0.28, 0.14],
            },
        };
        let Some(c) = color else {
            return own;
        };
        let c = [
            c[0].clamp(0.0, 1.0),
            c[1].clamp(0.0, 1.0),
            c[2].clamp(0.0, 1.0),
        ];
        let white = [1.0; 3];
        Self {
            base: c,
            accent: mix(c, white, 0.35),
            full: mix(c, white, 0.35),
            text: mix(c, white, 0.6),
            muted: c.map(|v| v * 0.6),
            dim: c.map(|v| v * 0.32),
            ..own
        }
    }

    /// The colour for an item in `state`.
    #[must_use]
    pub fn tone(&self, state: State) -> Rgb {
        match state {
            State::Charging => self.accent,
            State::Full => self.full,
            State::Low => self.low,
            State::Critical => self.critical,
            State::Offline | State::NotLinked | State::Unknown => self.dim,
            State::Normal | State::Unplugged | State::Strong | State::Fine | State::Weak => {
                self.base
            }
        }
    }
}

/// When, for one item: the loop's time and how long its state has lasted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// Seconds into the loop, 0 to [`LOOP`].
    pub t: f32,
    /// Seconds since its state began.
    pub age: f32,
    /// What it was before, if it changed.
    pub from: Option<State>,
    /// What it is.
    pub state: State,
    /// How lit the whole item is just now (a neon tube flickers when it changes), 0 to 1.
    pub gain: f32,
}

impl Moment {
    /// The moment at frame-clock time `t` for an item in `state` since `since`.
    #[must_use]
    pub fn at(t: f64, state: State, from: Option<State>, since: f64) -> Self {
        let age = if since.is_finite() {
            (t - since).max(0.0)
        } else {
            f64::MAX
        };
        Self {
            t: t.rem_euclid(LOOP) as f32,
            age: age.min(1e6) as f32,
            from,
            state,
            gain: 1.0,
        }
    }

    /// Whether the change into this state is still being shown, and how far through it is
    /// (0 to 1).
    #[must_use]
    pub fn changing(&self) -> Option<f32> {
        let p = self.age / CHANGE as f32;
        (self.from.is_some() && p < 1.0).then_some(p)
    }

    /// How strongly the state shows itself just now, 0 to 1: a slow breath when low, a pulse
    /// once a second when critical, calm when full, a slow fade in and out when dark.
    #[must_use]
    pub fn intensity(&self) -> f32 {
        let t = self.t;
        let k = match self.state {
            State::Low => 0.5 + 0.5 * wave(t, 4.0),
            State::Critical => critical_pulse(t),
            State::Full => 0.86 + 0.14 * wave(t, 6.0),
            State::Weak => stutter(t),
            State::Offline | State::NotLinked => 0.45 + 0.35 * wave(t, 6.0),
            State::Unknown => 0.55,
            _ => 1.0,
        };
        k * self.gain
    }
}

/// 0 to 1 and back, smoothly, once every `period` seconds (a whole fraction of [`LOOP`]).
#[must_use]
pub fn wave(t: f32, period: f32) -> f32 {
    0.5 - 0.5 * (TAU * t / period).cos()
}

/// How far through its cycle of `period` seconds `t` is, 0 to 1.
#[must_use]
pub fn phase(t: f32, period: f32) -> f32 {
    (t / period).rem_euclid(1.0)
}

/// The critical pulse: a swell once every [`CRITICAL_PERIOD`], from a glow to full and back,
/// never dark, never a hard flash.
#[must_use]
pub fn critical_pulse(t: f32) -> f32 {
    0.32 + 0.68 * wave(t, CRITICAL_PERIOD).powi(3)
}

/// A weak link's stutter: mostly lit, with quick uneven drops. Smooth, and repeating every
/// six seconds.
#[must_use]
pub fn stutter(t: f32) -> f32 {
    let s = (TAU * t / 0.75).sin() + 0.8 * (TAU * t / 1.2).sin() + 0.6 * (TAU * t / 3.0).sin();
    let drop = ((s - 1.1) / 0.5).clamp(0.0, 1.0);
    1.0 - 0.75 * drop * drop * (3.0 - 2.0 * drop)
}

/// A neon tube's flicker as it changes state, `p` 0 to 1 through the change: it stutters and
/// catches, then holds steady.
#[must_use]
pub fn flicker(p: f32) -> f32 {
    if p >= 1.0 {
        return 1.0;
    }
    let step = (p * 14.0).floor();
    let n = ((step * 12.9898).sin() * 43_758.547).fract().abs();
    let settle = p * p;
    let k = if n < 0.45 { 0.3 } else { 1.0 };
    k + (1.0 - k) * settle
}

/// A small, steady hash of `i`, 0 to 1: where a bubble rises, which drop falls.
#[must_use]
pub fn scatter(i: u32) -> f32 {
    ((i as f32 * 78.233 + 1.37).sin() * 43_758.547)
        .fract()
        .abs()
}

/// The ink a style draws its text with.
#[must_use]
pub fn text_ink(style: StatusStyle, color: Rgb, alpha: f32, size: f32) -> Ink {
    match style {
        StatusStyle::Neon => Ink::new(color, alpha).glow(0.55, size * 0.28),
        StatusStyle::Retro => Ink::new(color, alpha).glow(0.25, size * 0.12),
        StatusStyle::Orb => Ink::new(color, alpha).glow(0.18, size * 0.16),
        StatusStyle::Minimal => Ink::new(color, alpha),
    }
}

/// The animation of a change, drawn round an icon of side `s` centred on `(cx, cy)`. A plug
/// in sends a spark up into the icon and a ring out of it; a pull from the charger draws a
/// ring in; a connection sweeps a ring out; going dark folds one in; a warning rings once in
/// its colour.
pub fn change(c: &mut Canvas, palette: &Palette, m: &Moment, (cx, cy, s): (f32, f32, f32)) {
    let Some(p) = m.changing() else {
        return;
    };
    let from = m.from.unwrap_or(State::Unknown);
    let tone = palette.tone(m.state);
    let fade = (1.0 - p).powi(2);
    let reach = s * 0.06;
    match m.state {
        State::Charging | State::Full if !matches!(from, State::Charging | State::Full) => {
            // The spark: up from below the icon to its middle in the first half, then a ring.
            let rise = (p / 0.45).min(1.0);
            if p < 0.5 {
                let y = cy + s * 0.75 - rise * rise * s * 0.75;
                let ink = Ink::new(mix(palette.accent, [1.0; 3], 0.5), 0.9 * (1.0 - p))
                    .glow(0.8, s * 0.1);
                c.disc(cx, y, s * 0.028, ink);
                c.line((cx, y), (cx, y + s * 0.16), s * 0.012, ink.times(0.5));
            }
            if p > 0.35 {
                let q = (p - 0.35) / 0.65;
                let ink = Ink::new(palette.accent, 0.7 * (1.0 - q)).glow(0.5, reach);
                c.ring(cx, cy, s * (0.2 + 0.45 * q), s * 0.018, ink);
            }
        }
        State::Unplugged | State::Offline | State::NotLinked | State::Unknown => {
            // Folding in.
            let ink = Ink::new(tone, 0.6 * fade).glow(0.4, reach);
            c.ring(cx, cy, s * (0.62 - 0.4 * p), s * 0.014, ink);
        }
        State::Low | State::Critical => {
            let ink = Ink::new(tone, 0.75 * fade).glow(0.5, reach);
            c.ring(cx, cy, s * (0.3 + 0.35 * p), s * 0.02, ink);
        }
        State::Strong | State::Fine | State::Weak if from.is_dark() => {
            // Connected: two arcs sweep out and up.
            for k in 0..2 {
                let q = (p - k as f32 * 0.2).clamp(0.0, 1.0);
                if q <= 0.0 {
                    continue;
                }
                let ink = Ink::new(tone, 0.7 * (1.0 - q)).glow(0.5, reach);
                c.arc(
                    cx,
                    cy + s * 0.3,
                    s * (0.15 + 0.5 * q),
                    s * 0.02,
                    -PI * 0.75,
                    PI * 0.5,
                    ink,
                );
            }
        }
        _ => {
            let ink = Ink::new(tone, 0.45 * fade).glow(0.4, reach);
            c.ring(cx, cy, s * (0.4 + 0.2 * p), s * 0.012, ink);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn every_motion_repeats_within_the_loop() {
        let lp = LOOP as f32;
        for t in [0.0, 0.37, 2.5, 5.9, 11.2] {
            for f in [critical_pulse, stutter] {
                assert!((f(t) - f(t + lp)).abs() < 1e-3);
            }
            for period in [1.0, 1.5, 2.0, 3.0, 4.0, 6.0] {
                assert!((wave(t, period) - wave(t + lp, period)).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn the_critical_pulse_swells_once_a_second_and_never_goes_dark() {
        let samples: Vec<f32> = (0..1200).map(|i| critical_pulse(i as f32 * 0.01)).collect();
        let peaks = samples
            .windows(3)
            .filter(|w| w[1] > w[0] && w[1] >= w[2] && w[1] > 0.9)
            .count();
        // Twelve seconds, a peak a second: under three a second by far.
        assert!(peaks <= 12, "{peaks} peaks in 12 s");
        assert!(peaks as f32 / 12.0 < 3.0);
        assert!(samples.iter().all(|&v| v >= 0.3));
    }

    #[test]
    fn a_stutter_drops_but_never_out_and_a_flicker_settles() {
        let s: Vec<f32> = (0..600).map(|i| stutter(i as f32 * 0.01)).collect();
        assert!(s.iter().any(|&v| v < 0.5), "it drops");
        assert!(s.iter().all(|&v| v >= 0.25));
        assert_eq!(flicker(1.0), 1.0);
        assert!((0..100).any(|i| flicker(i as f32 / 100.0) < 0.5));
    }

    #[test]
    fn a_colour_of_its_own_keeps_the_warnings() {
        let own = Palette::of(StatusStyle::Neon, None);
        let red = Palette::of(StatusStyle::Neon, Some([0.0, 1.0, 0.0, 1.0]));
        assert_eq!(red.base, [0.0, 1.0, 0.0]);
        assert_eq!(red.critical, own.critical);
        assert_eq!(red.low, own.low);
        assert_eq!(own.tone(State::Critical), own.critical);
        assert_eq!(own.tone(State::Offline), own.dim);
    }
}

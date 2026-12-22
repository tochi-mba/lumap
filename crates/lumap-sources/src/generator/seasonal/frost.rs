//! A six-fold frost crystal in the middle of the dark: six arms with branches and a hexagonal
//! plate at its heart. It grows out from its heart along its own lines and melts back the same
//! way, so what has frozen stays where it is until it melts.
//!
//! What a place's light can do is held by how it is drawn. A place freezes and melts once in a
//! round of 18 s, and one slow glint passes it every ten seconds: at speed 10 that is at most
//! one rise of each in any second. The music only swells the soft edges of the lines, by under
//! a tenth of full light, too little to add a rise of its own.

use super::super::canvas::{cover, off_line, Canvas};
use super::super::helpers::{Timed, TimedLayer};
use crate::Frame;
use std::f64::consts::{PI, TAU};

/// How many side branches each arm has.
const BRANCHES: usize = 6;
/// How long an arm is when the crystal is full grown, in the square measure, and how much of
/// it is left when it has melted back.
const FULL: f64 = 0.44;
const LEAST: f64 = 0.08;
/// Seconds from one full crystal to the next.
const ROUND: f64 = 18.0;
/// How far behind the growing tip a line is fully frozen.
const SOFT: f64 = 0.03;
/// How far the soft light round a line reaches.
const HAZE: f64 = 0.006;
/// How fast the glint turns, in radians a second at speed 1.
const GLINT_TURN: f64 = 0.6;
/// How much the glint, the bar's swell and a beat each lift the soft part of the light.
const GLINT: f64 = 0.7;
const SWELL: f64 = 0.08;
const BEAT: f64 = 0.12;
/// The brightest any point gets, so nothing is pure white.
const BRIGHTEST: f64 = 0.95;

const _: () = assert!(
    GLINT_TURN * 10.0 < TAU && ROUND / 10.0 > 1.0,
    "at speed 10 a place glints and freezes at most once a second each"
);
const _: () = assert!(GLINT + SWELL + BEAT < 1.0, "more frost is never dimmer");

/// The full crystal, worked out once for a size. The clock of this layer is how long the arms
/// have grown ([`reach`]), not seconds: a crystal that grows and melts runs it up and down.
static CRYSTAL: TimedLayer = TimedLayer::new();

/// How far from its heart the crystal has grown at time `t`: it swells from [`LEAST`] to
/// [`FULL`] and back in a [`ROUND`]. It is most of the way out as the look is switched on.
fn reach(t: f64) -> f64 {
    LEAST + (FULL - LEAST) * (0.5 - 0.5 * (TAU * t / ROUND + 2.0).cos())
}

/// How far the point `(x, y)` (folded into one half-arm: `x` along the arm, `y >= 0` across
/// it) is from the nearest line of the full crystal, and how far along the lines from the
/// heart that place is: its arm, the side branches that leave it at 60 degrees and the
/// hexagonal plate round its heart.
fn nearest(x: f64, y: f64) -> (f64, f64) {
    let mut near = (off_line(x, y, (0.0, 0.0), (FULL, 0.0)), x.clamp(0.0, FULL));
    for k in 0..BRANCHES {
        let from = FULL * (0.22 + 0.13 * k as f64);
        // No longer than keeps it inside its own half-arm (a 30 degree wedge).
        let long = ((FULL - from) * 0.62).min(from * 0.95);
        let to = (from + 0.5 * long, 0.866 * long);
        let off = off_line(x, y, (from, 0.0), to);
        if off < near.0 {
            let along = ((x - from) * 0.5 + y * 0.866).clamp(0.0, long);
            near = (off, from + along);
        }
    }
    let plate = (x * (PI / 6.0).cos() + y * (PI / 6.0).sin() - 0.16 * FULL).abs();
    if plate < near.0 {
        near = (plate, x.hypot(y));
    }
    near
}

/// Works out the full crystal for canvas `c`: how far it must have grown for each pixel to
/// freeze, and how bright the pixel is then.
fn crystal(c: &Canvas) -> Timed {
    let width = 0.0042_f64.max(0.9 * c.px);
    Timed::new(c, |u, v| {
        let (px, py) = c.sq(u, v);
        let r = px.hypot(py);
        let folded = (py.atan2(px) + PI / 6.0).rem_euclid(PI / 3.0) - PI / 6.0;
        let (fy, fx) = folded.sin_cos();
        let (off, along) = nearest(r * fx, r * fy.abs());
        let line = 0.9 * cover(width - off, c.px) + 0.3 * (-(off / HAZE).powi(2)).exp();
        (along - 0.01, line * c.vignette(u, v))
    })
}

/// The crystal at time `t`. The bar's swell and a beat soften its lines a little wider.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], bass: f64, hit: f64) -> Frame {
    let crystal = CRYSTAL.get(&c, crystal);
    let grown = reach(t);
    let music = SWELL * bass + BEAT * hit;
    c.paint(color, move |x, y| {
        let lit = crystal.lit((y * c.w + x) as usize, grown, SOFT);
        if lit <= 0.0 {
            return [0.0; 3];
        }
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        // One ring of light at a time runs from the heart out to the tips.
        let turn = t * GLINT_TURN - px.hypot(py) * 14.0;
        let glint = GLINT * (0.5 + 0.5 * turn.sin()).powi(8);
        // It lifts the soft part of the light: the dark stays dark and a full line stays full.
        let lum = (lit + (glint + music) * lit * (1.0 - lit)).min(BRIGHTEST);
        [(0.78 + 0.22 * lit) * lum, (0.9 + 0.1 * lit) * lum, lum]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::super::helpers::rises::{hostile, most_rises, RATE};
    use super::super::super::{render_live, render_sized};
    use super::*;
    use crate::AudioPulse;
    use lumap_core::project::GeneratorKind;

    const WHITE: [f32; 4] = [1.0; 4];
    const KIND: GeneratorKind = GeneratorKind::FrostCrystal;
    /// When the crystal is melted back furthest, and when it is next full grown.
    const SMALLEST: f64 = 12.27;
    const FULLEST: f64 = 21.27;

    /// The light of every pixel: its blue, which this look lights most.
    fn blue(f: &Frame) -> Vec<u8> {
        f.rgba.chunks_exact(4).map(|p| p[2]).collect()
    }

    #[test]
    fn what_has_frozen_stays_while_the_crystal_grows() {
        let at = |t: f64| blue(&render_sized(KIND, t, WHITE, 256, 256));
        let early = at(14.5);
        let frozen = early.iter().filter(|b| **b > 150).count();
        assert!(frozen > 100, "{frozen}");
        let mut lit = early.iter().filter(|b| **b > 100).count();
        for t in [15.5, 17.0, 18.5, 20.0, FULLEST] {
            let now = at(t);
            // Only the glint has moved on.
            let least = early.iter().zip(&now).filter(|(e, _)| **e > 150);
            let least = least.map(|(_, n)| *n).min().unwrap();
            assert!(least > 90, "{least} at {t} s");
            let more = now.iter().filter(|b| **b > 100).count();
            assert!(more > lit, "{more} after {lit} at {t} s");
            lit = more;
        }
    }

    #[test]
    fn it_never_goes_out_and_is_never_pure_white() {
        let loud = AudioPulse {
            env: 1.0,
            bass: 1.0,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        for t in [0.0, 4.0, SMALLEST, 16.0, FULLEST] {
            for pulse in [AudioPulse::QUIET, loud] {
                let most = blue(&render_live(KIND, t, WHITE, 256, 256, pulse));
                let most = most.into_iter().max().unwrap();
                assert!((200..=243).contains(&most), "{most} at {t} s");
            }
        }
    }

    #[test]
    fn the_whole_crystal_fits_a_door_a_square_and_a_wide_wall() {
        for (w, h) in [(181, 362), (256, 256), (512, 128)] {
            let lit = blue(&render_sized(KIND, FULLEST, WHITE, w, h));
            let (mut across, mut down) = ((u32::MAX, 0), (u32::MAX, 0));
            for (i, _) in lit.iter().enumerate().filter(|(_, b)| **b > 40) {
                let (x, y) = (i as u32 % w, i as u32 / w);
                across = (across.0.min(x), across.1.max(x));
                down = (down.0.min(y), down.1.max(y));
            }
            let short = f64::from(w.min(h));
            let across = f64::from(across.1 - across.0 + 1) / short;
            let down = f64::from(down.1 - down.0 + 1) / short;
            assert!((across - 0.89).abs() < 0.03, "{w}x{h}: {across} across");
            assert!((down - 0.775).abs() < 0.03, "{w}x{h}: {down} down");
        }
    }

    #[test]
    fn no_place_brightens_more_than_three_times_a_second_whatever_the_speed_and_the_music() {
        for speed in [10.0, -10.0, 3.0] {
            for loud in [false, true] {
                let n = most_rises(|i| {
                    let pulse = if loud { hostile(i) } else { AudioPulse::QUIET };
                    let t = i as f64 / RATE as f64 * speed;
                    render_live(KIND, t, WHITE, 64, 64, pulse)
                });
                assert!((1..=3).contains(&n), "{n} at speed {speed}, music {loud}");
            }
        }
    }
}

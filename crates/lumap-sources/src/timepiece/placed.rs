//! The stroke faces (hands, digits, Orbit, Pulse) as large as the surface they are shown on has
//! room for, at its shape: a round face stays round in the middle, digits stand in a row where
//! it is wide and one above another on a door.
//!
//! They are drawn on the widgets' stage ([`crate::widget::stage`]), so when the second turns
//! only the hand or the dots that moved are painted again.

use super::modern::{self, PulseOpts};
use super::{analog, digit_strokes, digital, glyphs, shown, units, Look, Stroke, RIM};
use crate::room_light::LightAdaptation;
use crate::status::canvas::Ink;
use crate::widget::stage::{Scene, SHORT};
use lumap_core::project::ClockFace;

/// Wider than this, Pulse has its row of dots tucked under the digits.
const WIDE: f64 = 1.2;
/// Narrower than this, digits stand one above another.
const NARROW: f64 = 0.8;

/// A face to be fitted: its strokes and how bright each is, a rim (how far out and how thick
/// either side), and the box it takes, all in units of its own.
struct Face {
    strokes: Vec<(Stroke, f64)>,
    rim: Option<(f64, f64)>,
    /// Left, top, right, bottom.
    takes: [f64; 4],
}

/// The box a dial takes in its unit square.
const DIAL: [f64; 4] = [0.02, 0.02, 0.98, 0.98];

fn full(strokes: Vec<Stroke>) -> Vec<(Stroke, f64)> {
    strokes.into_iter().map(|s| (s, 1.0)).collect()
}

/// Hours above minutes, digits one unit wide, and under them the seconds smaller, or Pulse's
/// row of dots going out as the minute runs down.
fn stacked(s: f64, seconds: bool, hours24: bool, dots: bool) -> Face {
    let all = glyphs(s, seconds && !dots, hours24);
    let across = units(&all[..2]);
    let mut strokes = Vec::new();
    let mut row = |digits: &[Option<u8>], top: f64, w: f64| {
        let digits = shown(digits);
        let mut x = (across - units(digits) * w) / 2.0;
        for digit in digits.iter().flatten() {
            strokes.extend(full(digit_strokes(*digit, x, top, w, w * 0.085)));
            x += 1.3 * w;
        }
    };
    row(&all[..2], 0.0, 1.0);
    row(&all[3..5], 2.45, 1.0);
    let mut bottom = 4.45;
    if let Some(small) = all.get(6..8) {
        row(small, bottom + 0.4, 0.5);
        bottom += 1.4;
    }
    if dots && seconds {
        let now = s.rem_euclid(60.0).floor();
        for j in 0..12 {
            let fill = ((f64::from(5 * j + 5) - now) / 5.0).clamp(0.0, 1.0);
            let x = 0.1 + (across - 0.2) * f64::from(j) / 11.0;
            let (r, lum) = if fill > 0.0 {
                (0.07, 0.3 + 0.7 * fill)
            } else {
                (0.03, 0.15)
            };
            strokes.push((Stroke::dot(x, bottom + 0.45, r), lum));
        }
        bottom += 0.52;
    }
    Face {
        strokes,
        rim: None,
        takes: [0.0, 0.0, across, bottom],
    }
}

/// The face of `look` at `s` seconds since midnight for a surface `aspect` times as wide as it
/// is tall.
fn face(look: Look, s: f64, aspect: f64, fine: bool) -> Face {
    let stack = match look.face {
        ClockFace::Digital => aspect < WIDE,
        ClockFace::Pulse => aspect < NARROW,
        _ => false,
    };
    if stack {
        let seconds = look.seconds && fine;
        return stacked(s, seconds, look.hours24, look.face == ClockFace::Pulse);
    }
    match look.face {
        ClockFace::Digital => {
            let seconds = look.seconds && fine;
            let tall = 0.88 / units(&glyphs(s, seconds, look.hours24));
            Face {
                strokes: full(digital(s, seconds, look.hours24)),
                rim: None,
                takes: [0.06, 0.5 - tall, 0.94, 0.5 + tall],
            }
        }
        ClockFace::Pulse => {
            let wide = aspect > WIDE;
            let opts = PulseOpts {
                seconds: look.seconds,
                hours24: look.hours24,
                fine,
                wide,
            };
            Face {
                strokes: modern::pulse(s, opts),
                rim: None,
                takes: match (wide, look.seconds) {
                    (true, true) => [0.15, 0.33, 0.85, 0.64],
                    (true, false) => [0.15, 0.33, 0.85, 0.57],
                    (false, true) => [0.07, 0.28, 0.93, 0.74],
                    (false, false) => [0.07, 0.28, 0.93, 0.6],
                },
            }
        }
        ClockFace::Orbit => Face {
            strokes: modern::orbit(s, look.seconds, fine),
            rim: None,
            takes: if look.seconds {
                DIAL
            } else {
                [0.09, 0.09, 0.91, 0.91]
            },
        },
        _ => Face {
            strokes: full(analog(s, look.seconds, !fine)),
            rim: Some(RIM),
            takes: DIAL,
        },
    }
}

/// The scene of a stroke face at `s` seconds since midnight in a picture `size` pixels.
pub(super) fn scene(look: Look, s: f64, size: (u32, u32), light: Option<LightAdaptation>) -> Scene {
    let adapt = light.unwrap_or_default();
    let mut scene = Scene::new(size.0, size.1);
    let short = f64::from(size.0.min(size.1).max(1));
    let unit = f64::from(SHORT);
    let (w, h) = (
        f64::from(size.0) / short * unit,
        f64::from(size.1) / short * unit,
    );
    let face = face(look, s, w / h, !adapt.drop_fine_detail);
    let [l, t, r, b] = face.takes;
    let scale = (0.9 * w / (r - l)).min(0.88 * h / (b - t));
    let place = |p: (f64, f64)| {
        (
            (w / 2.0 + (p.0 - f64::midpoint(l, r)) * scale) as f32,
            (h / 2.0 + (p.1 - f64::midpoint(t, b)) * scale) as f32,
        )
    };
    let tame = |v: f32| {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let glow = tame(look.glow);
    let color = [0, 1, 2].map(|i| tame(look.color[i]));
    let ink = |lum: f64| {
        let lum = lum.clamp(0.0, 1.0) as f32;
        // The canvas rolls bright light off: a full stroke is given enough to stay full.
        let lift = 1.0 + 1.2 * lum.powi(3);
        let ink = Ink::new(color, tame(look.color[3]) * lum * lift);
        if glow > 0.0 {
            ink.glow(0.6 * glow / lift, 11.0)
        } else {
            ink
        }
    };
    let weight = scale * f64::from(adapt.stroke_scale);
    for (stroke, lum) in &face.strokes {
        let thick = (2.0 * stroke.r * weight) as f32;
        scene.line(place(stroke.a), place(stroke.b), thick, ink(*lum));
    }
    if let Some((radius, half)) = face.rim {
        let (cx, cy) = place((0.5, 0.5));
        let thick = (2.0 * half * weight) as f32;
        scene.ring(cx, cy, (radius * scale) as f32, thick, ink(1.0));
    }
    scene
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::widget::stage::Stage;
    use crate::Frame;
    use std::sync::Arc;

    fn look(face: ClockFace) -> Look {
        Look {
            face,
            seconds: true,
            hours24: true,
            color: [1.0, 0.8, 0.4, 1.0],
            glow: 0.0,
            wide: false,
        }
    }

    /// The box the light of `f` takes: left, top, right, bottom.
    fn lit_box(f: &Frame) -> [u32; 4] {
        let mut b = [u32::MAX, u32::MAX, 0, 0];
        for (i, p) in f.rgba.chunks_exact(4).enumerate() {
            if p[3] > 60 {
                let (x, y) = (i as u32 % f.width, i as u32 / f.width);
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
        }
        b
    }

    #[test]
    fn a_clock_fills_every_shape_and_a_dial_stays_round() {
        let at = 10.0 * 3600.0 + 8.0 * 60.0 + 32.0;
        for face in [
            ClockFace::Analog,
            ClockFace::Digital,
            ClockFace::Orbit,
            ClockFace::Pulse,
        ] {
            for size in [(640, 360), (260, 600), (360, 360), (1600, 200)] {
                let scene = scene(look(face), at, size, None);
                let f = Stage::default().paint(scene, size, None, 1.0, (0, 0));
                let [l, t, r, b] = lit_box(&f);
                let (w, h) = (r - l, b - t);
                let short = size.0.min(size.1);
                assert!(
                    w.min(h) * 10 >= short * 3,
                    "{face:?} on {size:?} is only {w} by {h}"
                );
                assert!(l > 0 && t > 0 && r < size.0 - 1 && b < size.1 - 1);
                if matches!(face, ClockFace::Analog) {
                    assert!(w.abs_diff(h) <= 2, "round on {size:?}: {w} by {h}");
                }
            }
        }
    }

    #[test]
    fn a_second_on_the_dial_paints_little_and_the_same_as_a_fresh_picture() {
        let size = (800, 450);
        let l = look(ClockFace::Analog);
        let mut stage = Stage::default();
        let first = stage.paint(scene(l, 3600.0, size, None), size, None, 1.0, (0, 0));
        let all = stage.painted();
        let next = stage.paint(scene(l, 3601.0, size, None), size, None, 1.0, (0, 0));
        assert!(!Arc::ptr_eq(&first, &next));
        assert!(stage.painted() * 2 < all, "{} of {all}", stage.painted());
        let fresh = Stage::default().paint(scene(l, 3601.0, size, None), size, None, 1.0, (0, 0));
        assert_eq!(*next, *fresh);
    }
}

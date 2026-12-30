//! Wheels that turn: a panel of still wheels that the edge of the eye sees turning, except the
//! one that is looked at (peripheral drift, as in Kitaoka's "Rotating Snakes").
//!
//! Every ring is steps of black, dark grey, white and light grey, over and over in that order,
//! and the eye sees it turn the way the order runs. Neighbouring rings run opposite ways.
//! Nothing in the picture moves. Once a minute its contrast sinks slowly to one even grey and
//! comes back, which keeps the effect fresh; between two such fades every frame is the same.

use super::super::canvas::{cover, smoothstep, Canvas};
use crate::{AudioPulse, Frame};
use std::f64::consts::TAU;

/// How much light each of the four steps gives, 0 to 1, in the order they come round a ring.
/// They are chosen as light and not as byte values, so they stay apart on a wall: the two greys
/// are about 30 % and 70 % of the white, which is where the effect is strongest. The white is
/// held well under full light.
const LEVELS: [f64; 4] = [0.0, 0.22, 0.75, 0.52];
/// The light of the whole ring taken together, and of every step of it once the contrast has
/// gone: a fade makes the wall neither brighter nor darker.
const MEAN: f64 = (LEVELS[0] + LEVELS[1] + LEVELS[2] + LEVELS[3]) / 4.0;
/// The colour of the light grey step, as light: warm, and blue every other ring.
const WARM: [f64; 3] = [1.0, 0.80, 0.50];
const BLUE: [f64; 3] = [0.55, 0.75, 1.0];
/// How far the white step leans towards its ring's colour.
const WHITE_LEANS: f64 = 0.35;

/// How many wheels lie along the picture's side for each time its short side goes into it: two
/// across a box, and six down a door two and a half times as tall as it is wide.
const WHEELS: f64 = 2.4;
/// A wheel's radius, as a share of its cell's shorter side.
const RADIUS: f64 = 0.48;
/// Where the rings begin and end, from the rim inwards, in shares of the wheel's radius. Each
/// is as much narrower as it is smaller, so its steps keep their shape. Inside the last is
/// black.
const RINGS: [f64; 4] = [1.0, 0.72, 0.52, 0.37];
/// Steps round a ring: the four, six times over.
const STEPS: f64 = 24.0;

/// Seconds from one fade to the next at speed 1.
const MINUTE: f64 = 60.0;
/// When in the minute the contrast is gone, and how long it takes to go and to come back. The
/// return ends two seconds into the next minute, so a picture held at its very start (speed 0)
/// shows the wheels too.
const FADED_AT: f64 = 56.0;
const FADE: f64 = 6.0;

/// How much of the wheels' contrast is there at time `t`, 0 to 1: all of it for 48 seconds of
/// every minute.
fn contrast(t: f64) -> f64 {
    let half = MINUTE / 2.0;
    let from_faded = ((t - FADED_AT + half).rem_euclid(MINUTE) - half).abs();
    smoothstep(0.0, FADE, from_faded)
}

/// How much light a colour gives, its parts given as light.
fn luminance(rgb: [f64; 3]) -> f64 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

/// The brightness a projector is sent to give this much light (the sRGB curve).
fn sent(light: f64) -> f64 {
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

/// The four steps of a ring of colour `hue`, ready to draw, with `contrast` of their contrast.
fn steps(hue: [f64; 3], contrast: f64) -> [[f64; 3]; 4] {
    let grey = [1.0; 3];
    let pale = hue.map(|part| 1.0 + (part - 1.0) * WHITE_LEANS);
    let hues = [grey, grey, pale, hue];
    std::array::from_fn(|i| {
        let gain = LEVELS[i] / luminance(hues[i]);
        hues[i].map(|part| sent(MEAN + (part * gain - MEAN) * contrast))
    })
}

/// How many columns and rows of wheels a picture of this shape has.
fn grid(c: &Canvas) -> (f64, f64) {
    ((WHEELS * c.ax).round(), (WHEELS * c.ay).round())
}

/// Draws the wheels at time `t`. Loud music gently breathes their contrast around the same mean
/// light, so resting frames and peak brightness stay safe.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let p = pulse.clamped();
    let boost = f64::from((p.beat_hit * 0.28 + p.env * 0.16).clamp(0.0, 0.35));
    let there = contrast(t) * (1.0 - boost * 0.55);
    let inks = [steps(WARM, there), steps(BLUE, there)];
    let (across, down) = grid(&c);
    let (cell_w, cell_h) = (c.ax / across, c.ay / down);
    let radius = RADIUS * cell_w.min(cell_h);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (gu, gv) = (u * across, v * down);
        let (col, row) = (gu.floor(), gv.floor());
        let (dx, dy) = ((gu - col - 0.5) * cell_w, (gv - row - 0.5) * cell_h);
        let r = dx.hypot(dy);
        let within = |ring: &[f64]| r <= ring[0] * radius && r > ring[1] * radius;
        let Some(ring) = RINGS.windows(2).position(within) else {
            return [0.0; 3];
        };
        // A hair of black between two rings, a pixel soft on either side.
        let edge = (RINGS[ring] * radius - r).min(r - RINGS[ring + 1] * radius);
        let lit = cover(edge - 0.5 * c.px, c.px);
        // The order runs one way round in one ring and the other way in the next, and
        // neighbouring wheels start opposite.
        let turn = (dy.atan2(dx) / TAU + 0.5) * STEPS;
        let odd = (col as i64 + row as i64 + ring as i64).rem_euclid(2) == 1;
        let place = if odd { -turn } else { turn };
        let step = place.floor();
        let into = place - step;
        let ink = |step: f64| inks[ring % 2][(step as i64).rem_euclid(4) as usize];
        // Where two steps meet, the pixel is part of each.
        let beside = ink(if into < 0.5 { step - 1.0 } else { step + 1.0 });
        let own = cover(into.min(1.0 - into) * TAU * r / STEPS, c.px);
        let here = ink(step);
        std::array::from_fn(|i| (beside[i] + (here[i] - beside[i]) * own) * lit)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::super::{render_live, render_sized, GeneratorSource};
    use super::*;
    use crate::FrameSource;
    use lumap_core::project::GeneratorKind;

    const KIND: GeneratorKind = GeneratorKind::WheelsThatTurn;
    const WHITE: [f32; 4] = [1.0; 4];

    /// How much light a pixel gives, 0 to 1.
    fn light(p: [u8; 4]) -> f64 {
        let part = |byte: u8| {
            let v = f64::from(byte) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        luminance([part(p[0]), part(p[1]), part(p[2])])
    }

    /// The light of the picture averaged over all of it.
    fn mean_light(f: &Frame) -> f64 {
        let sum: f64 = f
            .rgba
            .chunks_exact(4)
            .map(|p| light([p[0], p[1], p[2], p[3]]))
            .sum();
        sum / f64::from(f.width * f.height)
    }

    /// The light of the middle of each step round ring `ring` of the top left wheel of a square
    /// picture `size` pixels a side, clockwise as it is seen.
    fn round_a_ring(f: &Frame, ring: usize) -> Vec<f64> {
        let cell = f64::from(f.width) / 2.0;
        let r = 0.5 * (RINGS[ring] + RINGS[ring + 1]) * RADIUS * cell;
        (0..STEPS as usize)
            .map(|k| {
                let a = ((k as f64 + 0.5) / STEPS - 0.5) * TAU;
                let (x, y) = (0.5 * cell + r * a.cos(), 0.5 * cell + r * a.sin());
                light(f.pixel(x.floor() as i64, y.floor() as i64))
            })
            .collect()
    }

    #[test]
    fn the_four_levels_come_in_order_round_every_ring_and_the_next_runs_the_other_way() {
        let f = render_sized(KIND, 10.0, WHITE, 512, 512);
        for ring in 0..3 {
            let mut seen = round_a_ring(&f, ring);
            if ring % 2 == 1 {
                seen.reverse();
            }
            // Black, dark grey, white, light grey: read in light, not in bytes.
            for (k, got) in seen.iter().enumerate() {
                let want = [0.0, 0.22, 0.75, 0.52][k % 4];
                assert!(
                    (got - want).abs() < 0.02,
                    "ring {ring}, step {k}: {got:.3} for {want}"
                );
            }
        }
    }

    #[test]
    fn nothing_moves_while_the_contrast_holds() {
        let held = render_sized(KIND, 10.0, WHITE, 192, 108);
        for t in [2.0, 11.0, 30.5, 50.0, 70.0] {
            assert_eq!(render_sized(KIND, t, WHITE, 192, 108), held, "at {t} s");
        }
        assert_ne!(render_sized(KIND, 53.0, WHITE, 192, 108), held);
    }

    #[test]
    fn the_contrast_goes_and_comes_back_softly_once_a_minute() {
        assert_eq!(contrast(56.0), 0.0);
        assert!((contrast(53.0) - 0.5).abs() < 1e-9 && (contrast(59.0) - 0.5).abs() < 1e-9);
        assert!(
            contrast(0.0) > 0.7,
            "a picture held at its start shows them"
        );
        let mut low = 0;
        for i in 0..7200 {
            let t = f64::from(i) / 60.0;
            let (now, next) = (contrast(t), contrast(t + 1.0 / 60.0));
            assert!((now - next).abs() < 0.005, "a jump at {t} s");
            assert!(
                (now - contrast(t - 60.0)).abs() < 1e-9,
                "the same a minute on"
            );
            low += i32::from(now >= 0.5 && next < 0.5);
        }
        assert_eq!(low, 2, "one fade a minute");
    }

    #[test]
    fn at_the_fastest_speed_every_step_brightens_only_once_in_six_seconds() {
        // The test that looks at every generator stops after three seconds, before the fade.
        let mut wheels = GeneratorSource::new(KIND, 10.0, WHITE);
        wheels.size = (64, 64);
        let seen: Vec<Vec<f64>> = (0..360)
            .map(|i| round_a_ring(&wheels.frame(f64::from(i) / 30.0).unwrap(), 0))
            .collect();
        for k in 0..STEPS as usize {
            // Half way between the light it holds and the grey it fades to.
            let half = f64::midpoint(LEVELS[k % 4], MEAN);
            let rises = seen
                .windows(2)
                .filter(|pair| pair[0][k] < half && pair[1][k] >= half)
                .count();
            assert_eq!(rises, 2, "step {k} over twelve seconds");
        }
    }

    #[test]
    fn a_fade_leaves_one_even_grey_and_as_much_light_as_before() {
        let (held, gone) = (
            render_sized(KIND, 10.0, WHITE, 256, 256),
            render_sized(KIND, 56.0, WHITE, 256, 256),
        );
        for v in round_a_ring(&gone, 0) {
            assert!((v - MEAN).abs() < 0.01, "{v:.3}");
        }
        let (before, faded) = (mean_light(&held), mean_light(&gone));
        assert!(
            (before - faded).abs() < 0.03,
            "{before:.3} held, {faded:.3} faded"
        );
    }

    #[test]
    fn no_part_of_it_is_full_white_and_what_is_between_the_wheels_is_black() {
        for t in [0.0, 1.0, 10.0, 53.0, 56.0, 59.0] {
            for (w, h) in [(341, 192), (162, 405), (256, 256)] {
                let f = render_sized(KIND, t, WHITE, w, h);
                let most = f.rgba.chunks_exact(4).flat_map(|p| &p[..3]).max().unwrap();
                assert!(*most <= 240, "{most} on {w}x{h} at {t} s");
                assert!(*most > 100, "it shows on {w}x{h} at {t} s");
                assert!(mean_light(&f) < 0.35, "{} at {t} s", mean_light(&f));
                for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
                    assert_eq!(
                        f.pixel(i64::from(x), i64::from(y)),
                        [0, 0, 0, 255],
                        "the corner {x},{y} of {w}x{h}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_shape_of_the_surface_picks_how_many_wheels() {
        assert_eq!(grid(&Canvas::new(256, 256)), (2.0, 2.0), "two on a box");
        assert_eq!(grid(&Canvas::new(162, 405)), (2.0, 6.0), "six down a door");
        assert_eq!(grid(&Canvas::new(341, 192)), (4.0, 2.0));
        for (w, h) in [(2, 2), (3, 200), (400, 100), (100, 400)] {
            let f = render_sized(KIND, 10.0, WHITE, w, h);
            assert_eq!((f.width, f.height), (w, h));
        }
    }

    #[test]
    fn music_gently_breathes_contrast_and_the_same_moment_is_the_same_picture() {
        let beat = AudioPulse {
            env: 0.8,
            bass: 0.6,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        let plain = render_sized(KIND, 54.0, WHITE, 96, 64);
        assert_eq!(render_sized(KIND, 54.0, WHITE, 96, 64), plain);
        let reactive = render_live(KIND, 54.0, WHITE, 96, 64, beat);
        assert_eq!(render_live(KIND, 54.0, WHITE, 96, 64, beat), reactive);
        assert_ne!(reactive, plain);
        let most = reactive
            .rgba
            .chunks_exact(4)
            .flat_map(|p| &p[..3])
            .max()
            .unwrap();
        assert!(*most <= 240, "reactive max channel {most}");
    }
}

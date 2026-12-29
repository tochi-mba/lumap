//! Mirror ball spots: what a turning mirror ball throws on a wall. The ball hangs in front of
//! the middle of the wall and is lit from below. Every mirror in a row round it sends its beam
//! out at one height, and one turn of the ball carries that beam once round the room.
//!
//! The sums for where a beam lands are the true ones, and they do the look's work. A spot is
//! where a narrow round beam meets a flat wall: it races and stretches towards the ends of the
//! wall, its row bends away from the middle, and it dims as its light is spread wider.
//!
//! It is safe to stand in by how it is laid out, with nothing held back afterwards. The rows
//! are further apart than a beam is wide, so a place on the wall is only ever crossed by one
//! row, and [`TURN`] keeps that row under three crossings in any second at speed 10, the
//! fastest any look runs. Music lifts the spots slowly, by how loud the last bar has been
//! ([`SWELL`]); a beat does nothing, so it can add no rise to those a crossing makes.

use super::super::canvas::{smoothstep, Canvas};
use super::super::{hash, scratch};
use crate::{AudioPulse, Frame};
use std::f64::consts::{FRAC_PI_4, TAU};
use std::sync::Arc;

/// Default total spots on a square wall (`dial = None`).
const DEFAULT_SPOTS: f64 = 110.0;
/// How many seconds one turn of the ball lasts at speed 1. At speed 10 the fullest row
/// ([`AROUND`]) then crosses a place 2.5 times a second, and four crossings, each mirror as far
/// out of true as [`SLACK`] lets it be, still take more than a second.
const TURN: f64 = 72.0;
/// How many rows of mirrors throw their light on the wall.
const ROWS: usize = 9;
/// How many mirrors a row has where the ball is widest; a row nearer its foot has fewer. On a
/// square wall the nine rows come to about 110.
const AROUND: f64 = 18.0;
/// How far a mirror sits from its even place in the row, at most, as a share of the gap to the
/// next: set by hand, so no two gaps are quite the same.
const SLACK: f64 = 0.1;
/// How wide a beam is, as a share of the angle between two rows: under half to each side, so
/// rows never meet.
const BEAM: f64 = 0.42;
/// How far the ends of the wall are from its middle, in distances from the ball to the wall:
/// the corners are seen 58 degrees off the straight line.
const SPAN: f64 = 1.6;
/// Beams that lean further than this (83 degrees) land far past the corners.
const GRAZING: f64 = 1.45;
/// How bright a spot is in the middle of the wall. Never white: this is a room full of people.
const BRIGHT: f64 = 0.74;
/// How much the loudest bar adds to that. It lifts a white spot's light by 0.08 of full light,
/// under the tenth that counts as a flash, and changes with the bar, not with the beat.
const SWELL: f64 = 0.05;
/// How a spot dims as it leans. A flat wall gets the cube of the cosine of the lean, in light;
/// the picture's brightness is its 2.2nd root.
const DIMMING: f64 = 3.0 / 2.2;

/// Effective row count, mirror density, and turn period scaled from the spots dial.
/// `turn` slows proportionally when `around` grows so speed 10 stays under 3 crossings/s.
#[derive(Debug, Clone, Copy)]
struct Layout {
    rows: usize,
    around: f64,
    turn: f64,
}

impl Layout {
    fn from_dial(dial: Option<f32>) -> Self {
        let Some(value) = dial else {
            return Self {
                rows: ROWS,
                around: AROUND,
                turn: TURN,
            };
        };
        let spots = lumap_core::project::GeneratorKind::MirrorBallSpots
            .dial()
            .map_or(DEFAULT_SPOTS, |d| d.value(Some(value)));
        let scale = (spots / DEFAULT_SPOTS).sqrt();
        let rows = (ROWS as f64 * scale).round().clamp(5.0, 13.0) as usize;
        let around = (AROUND * scale).clamp(10.0, 25.0);
        let turn = TURN * (around / AROUND).max(1.0);
        Self { rows, around, turn }
    }
}

/// Where a ball in front of a wall of some shape throws its beams.
#[derive(Debug, Clone, Copy)]
struct Throw {
    /// How far the ball is from the wall, in the square measure.
    away: f64,
    /// The angle between two rows of beams, in radians.
    step: f64,
    /// Half the angle a beam spreads over, in radians.
    radius: f64,
    layout: Layout,
}

/// One beam's spot on the wall, in the square measure from the wall's middle.
#[derive(Debug, Clone, Copy)]
struct Spot {
    /// Where the middle of the beam lands, across and down.
    at: (f64, f64),
    /// How far the spot goes from there, across and down, at most.
    reach: (f64, f64),
    /// The way the beam goes, one long: across, down, and at the wall.
    way: [f64; 3],
    /// How much of a straight beam's brightness it keeps.
    keeps: f64,
}

impl Throw {
    /// The ball in front of canvas `c`: as far off as makes the corners lean the same whatever
    /// the wall's shape, with rows from its bottom to its top.
    fn new(c: &Canvas, layout: Layout) -> Self {
        let away = 0.5 * c.ax.hypot(c.ay) / SPAN;
        let step = 2.0 * (0.5 * c.ay / away).atan() / layout.rows as f64;
        Self {
            away,
            step,
            radius: BEAM * step,
            layout,
        }
    }

    /// How far above the ball's own height the beams of a row go, in radians.
    fn elevation(&self, row: usize) -> f64 {
        (row as f64 - 0.5 * (self.layout.rows as f64 - 1.0)) * self.step
    }

    /// The spot of a beam that goes out `azimuth` to the right of the wall's middle and
    /// `elevation` up, or `None` for one that lands far past the wall's ends or behind the ball.
    fn land(&self, azimuth: f64, elevation: f64) -> Option<Spot> {
        let (sin_e, cos_e) = elevation.sin_cos();
        // The beam's far side: a beam that goes up covers more of the way round.
        let side = (self.radius.sin() / cos_e).min(1.0).asin();
        let far = azimuth.abs() + side;
        if far > GRAZING {
            return None;
        }
        let (sin_a, cos_a) = azimuth.sin_cos();
        let at = (
            self.away * sin_a / cos_a,
            -self.away * sin_e / (cos_e * cos_a),
        );
        // It stretches most on its far side; a tenth more, so that no edge is ever cut.
        let across = self.away * far.tan() - at.0.abs();
        let down = self.away * (elevation.abs() + self.radius).tan() / far.cos() - at.1.abs();
        Some(Spot {
            at,
            reach: (1.1 * across, 1.1 * down),
            way: [cos_e * sin_a, -sin_e, cos_e * cos_a],
            keeps: (cos_e * cos_a).powf(DIMMING),
        })
    }

    /// Lays a spot into `layer`, `gain` bright in its middle before it dims for its lean, with
    /// a soft edge. Where two meet the brighter one shows: light never adds up past `gain`.
    fn lay(&self, c: &Canvas, layer: &mut [f64], spot: &Spot, gain: f64) {
        let gain = gain * spot.keeps;
        let wide = self.radius.sin().powi(2);
        let middle = (spot.at.0 / c.ax + 0.5, spot.at.1 / c.ay + 0.5);
        c.around(middle, spot.reach, |i, dx, dy| {
            // How far the way from the ball to this pixel is from the middle of the beam: the
            // square of the sine of the angle between them.
            let (x, y) = (spot.at.0 + dx, spot.at.1 + dy);
            let long = x * x + y * y + self.away * self.away;
            let along = x * spot.way[0] + y * spot.way[1] + self.away * spot.way[2];
            let off = (long - along * along) / (long * wide);
            if off < 1.0 {
                layer[i] = layer[i].max(gain * smoothstep(1.0, 0.3, off));
            }
        });
    }
}

/// How many mirrors a row has: fewer the nearer the ball's foot they sit, as on a ball. Lit
/// from straight below, the row that throws `elevation` up is `(90 - elevation) / 2` degrees
/// under the ball's middle, so the high rows are the full ones.
fn mirrors(around: f64, elevation: f64) -> usize {
    (around * (FRAC_PI_4 - 0.5 * elevation).cos())
        .round()
        .max(1.0) as usize
}

/// Which way mirror `k` of `count` in a row sends its beam at `t`, in radians to the right of
/// the wall's middle, in `-PI..PI`. It comes round again behind the ball, out of sight.
fn azimuth(row: usize, k: usize, count: usize, t: f64, turn: f64) -> f64 {
    let start = hash(row as i64 + 1, 149, 1);
    let set = SLACK * (2.0 * hash((row * 64 + k) as i64 + 1, 151, 2) - 1.0);
    let share = (k as f64 + start + set) / count as f64 + t / turn;
    (share.rem_euclid(1.0) - 0.5) * TAU
}

/// The spots of a turning mirror ball sweeping across the wall, a little brighter while the
/// music is loud.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let gain = BRIGHT + SWELL * f64::from(pulse.bass);
    let layout = Layout::from_dial(dial);
    let throw = Throw::new(&c, layout);
    let mut layer = c.layer();
    for row in 0..layout.rows {
        let elevation = throw.elevation(row);
        let count = mirrors(layout.around, elevation);
        for k in 0..count {
            if let Some(spot) = throw.land(azimuth(row, k, count, t, layout.turn), elevation) {
                throw.lay(&c, &mut layer, &spot, gain);
            }
        }
    }
    let layer = Arc::new(layer);
    let wide = c.w as usize;
    let drawn = {
        let layer = Arc::clone(&layer);
        c.shade(color, move |x, y| {
            let lit = layer[y as usize * wide + x as usize];
            if lit <= 0.0 {
                return 0.0;
            }
            // A spot fades in as it comes onto the wall and out as it leaves.
            let (u, v) = c.uv(x, y);
            lit * c.vignette(u, v)
        })
    };
    scratch::give_layer(layer);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::super::{render_live, render_sized};
    use super::*;
    use lumap_core::project::GeneratorKind;

    const KIND: GeneratorKind = GeneratorKind::MirrorBallSpots;
    const WHITE: [f32; 4] = [1.0; 4];
    /// A beat in the loudest bar.
    const BEAT: AudioPulse = AudioPulse {
        env: 1.0,
        bass: 1.0,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };
    /// A square, a wide wall, a door, and the longest and tallest a show draws.
    const SHAPES: [(u32, u32); 5] = [(256, 256), (341, 192), (181, 362), (512, 128), (128, 512)];

    fn brightest(f: &Frame) -> u8 {
        f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap()
    }

    fn black_share(f: &Frame) -> f64 {
        let black = f
            .rgba
            .chunks_exact(4)
            .filter(|p| p[..3] == [0, 0, 0])
            .count();
        black as f64 / f64::from(f.width * f.height)
    }

    /// The most any byte differs between two pictures of one size.
    fn most_apart(a: &Frame, b: &Frame) -> u8 {
        assert_eq!((a.width, a.height), (b.width, b.height));
        let apart = a.rgba.iter().zip(&b.rgba).map(|(p, q)| p.abs_diff(*q));
        apart.max().unwrap()
    }

    #[test]
    fn it_is_soft_spots_on_black_at_any_shape_and_never_white() {
        for (w, h) in SHAPES {
            for t in [0.0, 5.3, 40.0] {
                for pulse in [AudioPulse::QUIET, BEAT] {
                    let f = render_live(KIND, t, WHITE, w, h, pulse);
                    assert_eq!((f.width, f.height), (w, h));
                    let top = brightest(&f);
                    // 0.79 of 255 in the loudest bar, white tint and all.
                    assert!((90..=203).contains(&top), "{top} at {w}x{h}, {t} s");
                    let black = black_share(&f);
                    assert!(black > 0.55, "{black} black at {w}x{h}, {t} s");
                    assert!(black < 0.97, "{black} black at {w}x{h}, {t} s");
                }
            }
        }
        for (w, h) in [(2, 2), (16, 16), (300, 2), (2, 300)] {
            assert!(render_sized(KIND, 1.0, WHITE, w, h).is_consistent());
        }
    }

    #[test]
    fn the_same_moment_is_the_same_picture_and_loud_music_only_swells_it() {
        let quiet = render_sized(KIND, 9.5, WHITE, 128, 128);
        assert_eq!(quiet, render_sized(KIND, 9.5, WHITE, 128, 128));
        let loud = render_live(KIND, 9.5, WHITE, 128, 128, BEAT);
        assert_eq!(loud, render_live(KIND, 9.5, WHITE, 128, 128, BEAT));
        assert!(brightest(&loud) > brightest(&quiet));
        // The beat itself does nothing: between two of them it is the same picture.
        let between = AudioPulse {
            beat_phase: 0.5,
            beat_hit: 0.0,
            ..BEAT
        };
        assert_eq!(loud, render_live(KIND, 9.5, WHITE, 128, 128, between));
        // 0.05 of 255, and the rounding of each.
        assert!(most_apart(&quiet, &loud) <= 14);
    }

    #[test]
    fn a_spot_leaves_one_side_and_comes_back_at_the_other_after_one_turn() {
        let c = Canvas::new(192, 192);
        let layout = Layout::from_dial(None);
        let throw = Throw::new(&c, layout);
        let (row, steps) = (ROWS / 2, 7200);
        let elevation = throw.elevation(row);
        let count = mirrors(layout.around, elevation);
        // Where one mirror's spot is across the wall, while any of it is on the wall.
        let seen: Vec<Option<f64>> = (0..steps)
            .map(|i| {
                let t = TURN * f64::from(i) / f64::from(steps);
                throw
                    .land(azimuth(row, 0, count, t, layout.turn), elevation)
                    .filter(|s| s.at.0.abs() - s.reach.0 < 0.5 * c.ax)
                    .map(|s| s.at.0)
            })
            .collect();
        let (mut came, mut went) = (Vec::new(), Vec::new());
        for i in 0..seen.len() {
            match (seen[i], seen[(i + 1) % seen.len()]) {
                (None, Some(at)) => came.push(at),
                (Some(at), None) => went.push(at),
                (Some(a), Some(b)) => assert!(b > a && b - a < 0.01, "{a} to {b}"),
                (None, None) => {}
            }
        }
        assert_eq!((came.len(), went.len()), (1, 1), "once a turn");
        assert!(came[0] < -0.5 * c.ax, "in from past the left: {}", came[0]);
        assert!(went[0] > 0.5 * c.ax, "out past the right: {}", went[0]);
        // The whole picture is back where it was after a turn, and not half way through one.
        let at = |t: f64| render_sized(KIND, t, WHITE, 192, 192);
        assert!(most_apart(&at(5.0), &at(5.0 + TURN)) <= 1);
        assert!(most_apart(&at(5.0), &at(5.0 + 0.5 * TURN)) > 100);
    }

    #[test]
    fn a_spot_races_and_stretches_to_the_ends_and_gives_the_same_light() {
        let c = Canvas::new(1024, 256);
        let throw = Throw::new(&c, Layout::from_dial(None));
        let straight = throw.land(0.0, 0.0).unwrap();
        let leaning = throw.land(FRAC_PI_4, 0.0).unwrap();
        let across = leaning.reach.0 / straight.reach.0;
        let down = leaning.reach.1 / straight.reach.1;
        assert!((1.9..2.3).contains(&across), "{across} times as wide");
        assert!((1.3..1.6).contains(&down), "{down} times as tall");
        let moved =
            |a: f64| throw.land(a + 0.01, 0.0).unwrap().at.0 - throw.land(a, 0.0).unwrap().at.0;
        assert!(moved(FRAC_PI_4) > 1.9 * moved(0.0), "it races");
        // The light on the wall, summed over the spot: spread wider, and no more of it.
        let light = |spot: &Spot| -> f64 {
            let mut layer = vec![0.0; 1024 * 256];
            throw.lay(&c, &mut layer, spot, BRIGHT);
            layer.iter().map(|v| v.powf(2.2)).sum()
        };
        let share = light(&leaning) / light(&straight);
        assert!((0.95..1.05).contains(&share), "{share} of the light");
        assert!(leaning.keeps < 0.65, "and dimmer: {}", leaning.keeps);
    }

    #[test]
    fn the_rows_never_meet_and_no_row_is_over_full() {
        for (w, h) in SHAPES {
            let layout = Layout::from_dial(None);
            let throw = Throw::new(&Canvas::new(w, h), layout);
            assert!(2.0 * throw.radius < throw.step, "{w}x{h}");
            for row in 0..layout.rows {
                let count = mirrors(layout.around, throw.elevation(row));
                assert!((3..=18).contains(&count), "{count} in row {row}, {w}x{h}");
                // Three gaps in a row, the mirrors at their ends as close as they may sit: how
                // long four crossings of one place take at speed 10.
                let four = (3.0 - 2.0 * SLACK) / count as f64 * layout.turn / 10.0;
                assert!(four > 1.0, "{four} s for row {row}, {w}x{h}");
            }
        }
    }

    #[test]
    fn the_spots_dial_scales_density_and_keeps_crossings_under_three_per_second() {
        let default = draw(5.0, Canvas::new(192, 192), WHITE, AudioPulse::QUIET, None);
        let at_110 = draw(
            5.0,
            Canvas::new(192, 192),
            WHITE,
            AudioPulse::QUIET,
            Some(70.0 / 160.0),
        );
        assert_eq!(default, at_110);

        let low = Layout::from_dial(Some(0.0));
        let high = Layout::from_dial(Some(1.0));
        assert!(low.rows < ROWS && high.rows > ROWS);
        assert!(high.turn > TURN);
        let c = Canvas::new(192, 192);
        for layout in [low, high] {
            let throw = Throw::new(&c, layout);
            assert!(2.0 * throw.radius < throw.step);
            for row in 0..layout.rows {
                let count = mirrors(layout.around, throw.elevation(row));
                let four = (3.0 - 2.0 * SLACK) / count as f64 * layout.turn / 10.0;
                assert!(four > 1.0, "{four} s for row {row} at {:?}", layout);
            }
        }
    }

    /// Pictures a second in the count below, and how many seconds are looked at.
    const RATE: usize = 60;
    const SECONDS: usize = 4;

    /// How much light a grey byte gives, 0 to 1 (WCAG's relative luminance).
    fn light(byte: u8) -> f64 {
        let c = f64::from(byte) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// The most times any one pixel's light rises, by a tenth of full light or more, within a
    /// second: the look at `speed`, with a song at `bpm` if one plays, every other bar of it
    /// silent and the rest as loud as can be.
    fn most_rises(speed: f64, bpm: Option<f64>) -> usize {
        let (w, h) = (80, 48);
        let pictures: Vec<Frame> = (0..RATE * SECONDS)
            .map(|i| {
                let t = i as f64 / RATE as f64;
                let pulse = bpm.map_or(AudioPulse::QUIET, |bpm| {
                    let beats = t * bpm / 60.0;
                    let phase = beats.fract();
                    AudioPulse {
                        bass: if beats.rem_euclid(8.0) < 4.0 {
                            1.0
                        } else {
                            0.0
                        },
                        beat_phase: phase as f32,
                        // A third left after 0.15 s, as the show's own pulse.
                        beat_hit: (-phase * 60.0 / bpm / 0.137).exp() as f32,
                        ..BEAT
                    }
                });
                render_live(KIND, t * speed, WHITE, w, h, pulse)
            })
            .collect();
        let mut most = 0;
        for i in 0..(w * h) as usize {
            let mut rises: Vec<usize> = Vec::new();
            // The last dip while it is down, the last peak while it is up.
            let (mut up, mut turn) = (false, light(pictures[0].rgba[4 * i]));
            for (n, f) in pictures.iter().enumerate() {
                let v = light(f.rgba[4 * i]);
                if up {
                    turn = turn.max(v);
                    if turn - v >= 0.1 {
                        (up, turn) = (false, v);
                    }
                } else {
                    turn = turn.min(v);
                    if v - turn >= 0.1 {
                        (up, turn) = (true, v);
                        rises.push(n);
                    }
                }
            }
            for from in &rises {
                let within = rises.iter().filter(|n| (*from..*from + RATE).contains(*n));
                most = most.max(within.count());
            }
        }
        most
    }

    #[test]
    fn no_place_brightens_more_than_three_times_a_second_at_any_speed_or_on_any_beat() {
        for speed in [1.0, 3.0, 10.0, -10.0] {
            for bpm in [None, Some(120.0), Some(178.0)] {
                let n = most_rises(speed, bpm);
                assert!(n <= 3, "{n} rises a second at speed {speed}, {bpm:?}");
            }
        }
        // The count does see them: spots do cross at speed 10, and three times as fast as
        // lumap ever runs a look they would cross too often.
        assert!(most_rises(10.0, None) >= 1);
        assert!(most_rises(30.0, None) > 3);
    }
}

//! Written in the steam: the surface is fogged glass, and a finger nobody has draws on it. A
//! heart, a smile and a flower appear at the speed of a hand, as clear dark lines with a bead
//! of water at the fingertip; drops gather under them and run down, cutting thin trails; and
//! over a few minutes the mist creeps back, and it is drawn again.
//!
//! The mist is held at about a third of full light, because it covers the whole surface. That is
//! under a tenth of full light as the eye counts it, so nothing the finger wipes or the mist
//! takes back is ever a flash, at any speed. The only brighter things are the small beads.

#[path = "steam_alphabet.rs"]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) mod alphabet;

use super::super::canvas::{off_line, smoothstep, Canvas};
use super::super::helpers::{Timed, TimedLayer};
use super::super::{hash, scratch, value_noise};
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::PI;
use std::sync::Arc;

/// A point: in a drawing's own box, `-0.5..0.5` each way and down positive, or in the canvas's
/// square measure.
type Point = (f64, f64);

/// Minutes from plain mist to plain mist again, for a look whose dial says nothing: what
/// `GeneratorKind::dial` starts at (a test here holds the two together).
const MINUTES: f64 = 4.0;
/// Seconds of plain mist before the finger comes.
const START: f64 = 0.8;
/// How fast the finger goes, in heights of a drawing a second.
const HAND: f64 = 0.75;
/// The least a stroke takes, in seconds, however short it is.
const LEAST: f64 = 0.45;
/// Seconds the finger is off the glass between two strokes.
const LIFT: f64 = 0.35;
/// Seconds more it waits before the next drawing.
const REST: f64 = 0.9;
/// When the mist starts to creep back: everything is drawn and every drop has run by then, and
/// it is well under the shortest the dial goes, a minute.
const BACK: f64 = 36.0;
/// Half the width of a line, in the square measure: a fingertip on a door-sized pane, and some
/// 30 pixels of a projector 1080 high.
const HALF: f64 = 0.014;
/// The thinnest and the thickest the mist is, as brightness. The thickest is under 0.085 of
/// full light; a swing of 0.1 is what counts as a flash.
const MIST: (f64, f64) = (0.24, 0.32);
/// The brightest any point may be, at the heart of a bead of water.
const BRIGHTEST: f64 = 0.75;

/// How many sizes of the still mist are kept.
const SIZES: usize = 8;
/// The still mist, worked out once for a size: a size always goes to the same place here, so a
/// wall, a door and a Library tile seldom push each other's out.
static STILL: [TimedLayer; SIZES] = [const { TimedLayer::new() }; SIZES];

/// One stroke of the finger, in the canvas's square measure.
pub(super) struct Stroke {
    /// Where the finger goes.
    path: Vec<Point>,
    /// When it touches the glass, in seconds from plain mist, and for how long.
    begins: f64,
    lasts: f64,
    /// Whether a drop runs down from its lowest point.
    drips: bool,
}

/// One drop of water running down.
struct Drip {
    path: Vec<Point>,
    begins: f64,
    lasts: f64,
}

/// `n` straight pieces along the curve `f`, which runs from 0 to 1.
fn trace(n: u32, f: impl Fn(f64) -> Point) -> Vec<Point> {
    (0..=n).map(|i| f(f64::from(i) / f64::from(n))).collect()
}

/// A round line about `middle`, `r` out, from the angle `from` to the angle `to`.
fn round(n: u32, middle: Point, r: f64, from: f64, to: f64) -> Vec<Point> {
    trace(n, |p| {
        let (s, c) = (from + (to - from) * p).sin_cos();
        (middle.0 + r * c, middle.1 + r * s)
    })
}

/// The three drawings, each its strokes in the order they are drawn, in the drawing's own box,
/// and whether a drop runs from each.
fn drawings() -> [Vec<(bool, Vec<Point>)>; 3] {
    let heart = trace(48, |p| {
        let a = 2.0 * PI * p;
        let up = 13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos();
        (16.0 * a.sin().powi(3) / 34.0, -(up + 2.5) / 34.0)
    });
    let eye = |x: f64| vec![(x, -0.2), (x, -0.07)];
    let petals = trace(60, |p| {
        let a = -0.5 * PI + 2.0 * PI * p;
        let r = 0.21 - 0.09 * (5.0 * a).sin();
        (r * a.cos(), -0.16 + r * a.sin())
    });
    let stem = trace(8, |p| (0.03 * (3.0 * p).sin(), 0.06 + 0.44 * p));
    let leaf = trace(16, |p| {
        let (s, c) = (2.0 * PI * p).sin_cos();
        let (along, across) = (0.11 * (1.0 - c), 0.05 * s);
        (
            0.02 + 0.87 * along + 0.5 * across,
            0.33 - 0.5 * along + 0.87 * across,
        )
    });
    [
        vec![(true, heart)],
        vec![
            (true, round(48, (0.0, 0.0), 0.46, -0.5 * PI, 1.5 * PI)),
            (false, eye(-0.16)),
            (false, eye(0.16)),
            (false, round(16, (0.0, 0.02), 0.27, 0.88 * PI, 0.12 * PI)),
        ],
        vec![
            (false, petals),
            (false, round(16, (0.0, -0.16), 0.065, -0.5 * PI, 1.5 * PI)),
            (true, stem),
            (false, leaf),
        ],
    ]
}

/// How big the drawings are and where their middles go, in the square measure: in a row on a
/// wide surface, one under the other on a tall one, and in a triangle on one near square.
fn places(c: &Canvas) -> (f64, [Point; 3]) {
    if c.ax >= 1.5 {
        let apart = (c.ax * 0.95 / 3.0).min(0.75);
        let size = (c.ax * 0.72 / 3.0).min(0.5);
        (size, [(-apart, -0.07), (0.0, -0.03), (apart, -0.08)])
    } else if c.ay >= 1.5 {
        let apart = (c.ay * 0.95 / 3.0).min(0.75);
        let size = (c.ay * 0.68 / 3.0).min(0.5);
        (
            size,
            [(-0.05, -apart - 0.03), (0.05, -0.03), (-0.03, apart - 0.03)],
        )
    } else {
        let (x, y) = (c.ax, c.ay);
        (
            0.4,
            [
                (-0.22 * x, -0.21 * y),
                (0.22 * x, -0.17 * y),
                (0.0, 0.2 * y),
            ],
        )
    }
}

/// How long a path is.
fn length(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
        .sum()
}

/// Hands `piece` each straight piece of `path` as far as `far` along it, the last one cut
/// short, and returns the point it came to.
fn walk(path: &[Point], far: f64, mut piece: impl FnMut(Point, Point)) -> Point {
    let mut left = far;
    let mut tip = path[0];
    for pair in path.windows(2) {
        if left <= 0.0 {
            break;
        }
        let (a, b) = (pair[0], pair[1]);
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        let part = if long > left { left / long } else { 1.0 };
        let to = (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part);
        piece(a, to);
        tip = to;
        left -= long;
    }
    tip
}

/// Every stroke on this canvas, in the order they are drawn.
fn plan(c: &Canvas) -> Vec<Stroke> {
    let (size, middles) = places(c);
    let mut strokes = Vec::new();
    let mut begins = START;
    for (drawing, middle) in drawings().into_iter().zip(middles) {
        for (drips, path) in drawing {
            let lasts = (length(&path) / HAND).max(LEAST);
            strokes.push(Stroke {
                path: path
                    .iter()
                    .map(|p| (middle.0 + size * p.0, middle.1 + size * p.1))
                    .collect(),
                begins,
                lasts,
                drips,
            });
            begins += lasts + LIFT;
        }
        begins += REST;
    }
    strokes
}

/// The drop that runs down from the lowest point of a stroke, a little after the finger has
/// been there, or `None` for a stroke that sheds none. `k` tells one drop from another.
fn drop_from(stroke: &Stroke, k: i64, c: &Canvas) -> Option<Drip> {
    if !stroke.drips {
        return None;
    }
    let (at, low) = stroke
        .path
        .iter()
        .enumerate()
        .max_by(|a, b| a.1 .1.total_cmp(&b.1 .1))?;
    let passed = length(&stroke.path[..=at]) / length(&stroke.path) * stroke.lasts;
    let luck = hash(k, 131, 7);
    // Never off the bottom of the surface.
    let reach = (0.14 + 0.12 * luck).min(0.5 * c.ay - 0.04 - low.1).max(0.0);
    let turn = k as f64;
    Some(Drip {
        path: trace(16, |p| {
            let sway = 0.007 * ((9.0 * p + turn).sin() - turn.sin());
            (low.0 + sway, low.1 + reach * p)
        }),
        begins: stroke.begins + passed + 1.2 + 1.5 * luck,
        lasts: 7.0 + 3.0 * luck,
    })
}

/// The pane as it is wiped: for every pixel how far inside a line it is (0 at the outer edge, 1
/// in the middle of a finger's stroke) and how much the water on it shines. The third value is
/// not used: the layer is one of [`Canvas::dots`], which are kept between frames.
struct Pane {
    c: Canvas,
    half: f64,
    marks: Vec<[f64; 3]>,
}

impl Pane {
    /// A point of the square measure as `0..1` across and down.
    fn uv(&self, p: Point) -> Point {
        (p.0 / self.c.ax + 0.5, p.1 / self.c.ay + 0.5)
    }

    /// Wipes the straight line from `a` to `b`, `half` to each side of it.
    fn wipe(&mut self, a: Point, b: Point, half: f64) {
        let c = self.c;
        let middle = (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
        let to = (b.0 - middle.0, b.1 - middle.1);
        let edge = half + 0.5 * c.px;
        let full = self.half + 0.5 * c.px;
        let reach = (to.0.abs() + edge, to.1.abs() + edge);
        let at = self.uv(middle);
        let marks = &mut self.marks;
        c.around(at, reach, |i, dx, dy| {
            let inside = (edge - off_line(dx, dy, (-to.0, -to.1), to)) / full;
            marks[i][0] = marks[i][0].max(inside);
        });
    }

    /// Lays a bead of water `r` across at `at`: a highlight up and to the left, and the light
    /// it gathers at its lower edge.
    fn bead(&mut self, at: Point, r: f64, shine: f64) {
        let c = self.c;
        for (across, down, size, gain) in [(-0.3, -0.35, 0.45, 0.5), (0.25, 0.4, 0.4, 0.25)] {
            let spot = self.uv((at.0 + across * r, at.1 + down * r));
            let wide = size * r;
            let marks = &mut self.marks;
            c.around(spot, (3.0 * wide, 3.0 * wide), |i, dx, dy| {
                let d2 = (dx * dx + dy * dy) / (wide * wide);
                if d2 < 9.0 {
                    marks[i][1] += shine * gain * (-d2).exp();
                }
            });
        }
    }
}

/// How thick the still mist is at a point, as brightness: cloudy, with a fine grain.
fn mist(c: &Canvas, u: f64, v: f64) -> f64 {
    let (x, y) = c.sq(u, v);
    let cloud = value_noise(x * 4.0 + 20.0, y * 4.0 + 20.0, 3.5);
    let grain = value_noise(x * 40.0 + 90.0, y * 40.0 + 90.0, 8.5);
    MIST.0 + (MIST.1 - MIST.0) * (0.7 * cloud + 0.3 * grain)
}

#[cfg_attr(not(test), allow(dead_code))]
type TextPlan = (Vec<Stroke>, f64, Vec<char>);

/// Every stroke for a custom message on `c`, in writing order, along with its stroke half-width
/// and any skipped characters. Returns `Ok(None)` when `text` is blank (caller uses [`plan`]).
///
/// # Errors
/// Returns [`alphabet::TOO_LONG_MESSAGE`] if strokes would fall below 4 projector pixels.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn plan_text(
    text: &str,
    c: &Canvas,
) -> Result<Option<TextPlan>, &'static str> {
    let Some(layout) = alphabet::layout_words(text, c)? else {
        return Ok(None);
    };
    let mut strokes = Vec::with_capacity(layout.strokes.len());
    let mut begins = START;
    let mut prev_char: Option<usize> = None;
    for ws in layout.strokes {
        if let Some(prev) = prev_char {
            if ws.char_index != prev {
                begins += REST * 0.25;
            }
        }
        prev_char = Some(ws.char_index);
        let lasts = (length(&ws.path) / (HAND * layout.glyph_height.max(0.08))).max(LEAST * 0.55);
        strokes.push(Stroke {
            path: ws.path,
            begins,
            lasts,
            drips: ws.drips,
        });
        begins += lasts + LIFT * 0.45;
    }
    Ok(Some((strokes, layout.stroke_half, layout.skipped)))
}

/// Renders the steam look with optional custom `text`. Blank text draws the default heart, smile,
/// and flower; text that is too long to stay readable returns [`alphabet::TOO_LONG_MESSAGE`].
///
/// # Errors
/// Returns [`alphabet::TOO_LONG_MESSAGE`] if `text` would produce strokes thinner than 4 px.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn draw_text(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
    text: &str,
) -> Result<(Frame, Vec<char>), &'static str> {
    let Some((strokes, half, skipped)) = plan_text(text, &c)? else {
        return Ok((draw(t, c, color, pulse, dial), Vec::new()));
    };
    Ok((
        render_strokes(t, c, color, pulse, dial, &strokes, half),
        skipped,
    ))
}

/// Draws the look, its dial (how many minutes the mist takes to come back) at `dial`. The slow
/// swell of the music fills the bead at the fingertip a little; a beat alone changes nothing,
/// so no song can make it flicker.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let half = HALF.max(c.px);
    let strokes = plan(&c);
    render_strokes(t, c, color, pulse, dial, &strokes, half)
}

fn render_strokes(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
    strokes: &[Stroke],
    half: f64,
) -> Frame {
    let minutes = GeneratorKind::WrittenInTheSteam
        .dial()
        .map_or(MINUTES, |d| d.value(dial));
    let cycle = 60.0 * minutes;
    let clock = t.rem_euclid(cycle);
    let mut pane = Pane {
        c,
        half,
        marks: c.dots(),
    };
    for (k, stroke) in (1_i64..).zip(strokes) {
        let gone = clock - stroke.begins;
        if gone <= 0.0 {
            break;
        }
        let far = length(&stroke.path) * (gone / stroke.lasts).min(1.0);
        let tip = walk(&stroke.path, far, |a, b| pane.wipe(a, b, half));
        // The bead comes and goes with the finger's touch, softly.
        let touch = smoothstep(0.0, 0.25, gone) * smoothstep(0.0, 0.25, stroke.lasts - gone);
        if touch > 0.0 {
            let r = 1.5 * half * (1.0 + 0.25 * f64::from(pulse.bass));
            pane.bead(tip, r, touch);
        }
        let Some(drop) = drop_from(stroke, k, &c) else {
            continue;
        };
        let run = clock - drop.begins;
        if run <= 0.0 {
            continue;
        }
        // It sticks and slips, but never goes back up.
        let p = smoothstep(0.0, drop.lasts, run);
        let p = p - 0.8 * (4.0 * PI * p).sin() / (4.0 * PI);
        let thin = (0.4 * half).max(0.6 * c.px);
        let tip = walk(&drop.path, length(&drop.path) * p, |a, b| {
            pane.wipe(a, b, thin);
        });
        let shine = smoothstep(0.0, 0.6, run) * smoothstep(drop.lasts + 3.0, drop.lasts, run);
        if shine > 0.0 {
            pane.bead(tip, 0.7 * half, shine);
        }
    }

    let still = STILL[(c.w as usize + 3 * c.h as usize) % SIZES]
        .get(&c, |c| Timed::new(c, |u, v| (0.0, mist(c, u, v))));
    let marks = Arc::new(pane.marks);
    // The mist closes a line from its edges in, and at the very last covers what is left of it.
    let back = smoothstep(BACK, cycle, clock);
    let soft = c.px / (half + 0.5 * c.px);
    let kept = 1.0 - smoothstep(0.6, 1.0, back);
    let wide = c.w as usize;
    let frame = {
        let marks = Arc::clone(&marks);
        c.shade(color, move |x, y| {
            let i = y as usize * wide + x as usize;
            let [inside, shine, _] = marks[i];
            let clear = smoothstep(back, back + soft, inside) * kept;
            (still.lit(i, 0.0, 0.0) * (1.0 - clear) + shine).min(BRIGHTEST)
        })
    };
    scratch::give_dots(marks);
    frame
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::super::helpers::{render_tuned, Tuning};
    use super::super::super::{render_live, render_sized, GeneratorSource};
    use super::*;
    use crate::FrameSource;
    use lumap_core::project::SourceKind;

    const KIND: GeneratorKind = GeneratorKind::WrittenInTheSteam;
    const WHITE: [f32; 4] = [1.0; 4];
    /// Seconds from plain mist to plain mist with the dial where it starts.
    const CYCLE: f64 = 60.0 * MINUTES;
    /// The brightest byte the mist alone may give.
    const THICKEST: u8 = 82;

    fn at(t: f64, w: u32, h: u32) -> Frame {
        render_sized(KIND, t, WHITE, w, h)
    }

    /// The look as a project holds it, white, at this speed and with its dial here.
    fn dialled(speed: f32, dial: f32) -> SourceKind {
        SourceKind::Generator {
            pattern: KIND,
            speed,
            color: WHITE,
            audio_reactive: false,
            beats_per_cycle: None,
            dial: Some(dial),
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        }
    }

    /// The red of the pixel a point of the square measure falls in.
    fn seen(f: &Frame, c: &Canvas, p: Point) -> u8 {
        let x = (p.0 / c.ax + 0.5) * f64::from(c.w);
        let y = (p.1 / c.ay + 0.5) * f64::from(c.h);
        f.pixel(x.floor() as i64, y.floor() as i64)[0]
    }

    fn sum(f: &Frame) -> u64 {
        f.rgba.chunks_exact(4).map(|p| u64::from(p[0])).sum()
    }

    /// The point `share` of the way along a path.
    fn along(path: &[Point], share: f64) -> Point {
        walk(path, share * length(path), |_, _| {})
    }

    #[test]
    fn strokes_appear_in_order_and_nothing_clears_before_the_finger_comes() {
        for (w, h) in [(256, 256), (341, 192), (181, 362)] {
            let c = Canvas::new(w, h);
            let strokes = plan(&c);
            assert_eq!(
                strokes.len(),
                9,
                "a heart, a face of four, a flower of four"
            );
            let mut last = 0.0;
            for (i, s) in strokes.iter().enumerate() {
                assert!(s.begins > last, "stroke {i} waits for the one before");
                last = s.begins + s.lasts;
                // Not half way: the heart is half drawn at its tip, where the drop gathers.
                let point = along(&s.path, 0.4);
                let before = seen(&at(s.begins - 0.01, w, h), &c, point);
                assert!(before > 50, "stroke {i} on {w}x{h}: {before} before it");
                let after = seen(&at(last + 0.01, w, h), &c, point);
                assert!(after < 10, "stroke {i} on {w}x{h}: {after} after it");
            }
            // Half way through the heart its start is clear and its end is still mist.
            let heart = &strokes[0];
            let f = at(heart.begins + 0.5 * heart.lasts, w, h);
            assert!(seen(&f, &c, along(&heart.path, 0.25)) < 10);
            assert!(seen(&f, &c, along(&heart.path, 0.75)) > 50);
        }
    }

    #[test]
    fn drops_run_down_from_the_lines_and_stay_on_the_surface() {
        for (w, h) in [(256, 256), (341, 192), (181, 362)] {
            let c = Canvas::new(w, h);
            let drops: Vec<Drip> = (1_i64..)
                .zip(plan(&c))
                .filter_map(|(k, s)| drop_from(&s, k, &c))
                .collect();
            assert_eq!(drops.len(), 3, "the heart, the face and the stem");
            for d in &drops {
                assert!(d.path.windows(2).all(|p| p[1].1 > p[0].1), "down");
                assert!(d.path[16].1 < 0.5 * c.ay, "not off the bottom");
                assert!(
                    d.begins + d.lasts < BACK,
                    "it has run before the mist is back"
                );
                let middle = along(&d.path, 0.5);
                assert!(seen(&at(d.begins, w, h), &c, middle) > 50);
                assert!(seen(&at(d.begins + d.lasts, w, h), &c, middle) < 40);
            }
        }
    }

    #[test]
    fn the_mist_is_low_and_only_a_bead_of_water_is_brighter() {
        for (w, h) in [(256, 256), (341, 192), (181, 362)] {
            let plain = at(0.0, w, h);
            assert!(plain
                .rgba
                .chunks_exact(4)
                .all(|p| (55..=THICKEST).contains(&p[0])));
            for t in [2.5, 7.0, 16.0, 30.0, 120.0] {
                let f = at(t, w, h);
                let bright = f.rgba.chunks_exact(4).filter(|p| p[0] > THICKEST);
                let share = bright.count() as f64 / f64::from(w * h);
                assert!(share < 0.01, "{share} of {w}x{h} is over the mist at {t} s");
                let top = f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap();
                assert!(top <= 192, "{top} at {t} s on {w}x{h}");
            }
        }
        // Fifteen in a hundred under the swing that counts as a flash, as the eye counts light.
        let light = ((f64::from(THICKEST) / 255.0 + 0.055) / 1.055).powf(2.4);
        assert!(light < 0.085, "{light}");
        let bead = at(2.5, 256, 256);
        assert!(bead.rgba.chunks_exact(4).any(|p| p[0] > THICKEST + 20));
        // The clear lines are true black.
        let drawn = at(30.0, 256, 256);
        let black = drawn.rgba.chunks_exact(4).filter(|p| p[0] == 0).count();
        assert!((2_000..15_000).contains(&black), "{black} black pixels");
    }

    /// The most times any one pixel brightens within one second, over `n` pictures `rate` to
    /// the second. A rise is a tenth of full brightness up from the last low.
    fn most_rises(rate: usize, n: usize, mut picture: impl FnMut(usize) -> Arc<Frame>) -> usize {
        const STEP: u8 = 26;
        let pixels = picture(0).rgba.len() / 4;
        let mut low = vec![u8::MAX; pixels];
        let mut high = vec![0_u8; pixels];
        let mut rising = vec![false; pixels];
        let mut rises: Vec<Vec<usize>> = vec![Vec::new(); pixels];
        for n in 0..n {
            for (i, p) in picture(n).rgba.chunks_exact(4).enumerate() {
                let v = p[0];
                if rising[i] {
                    high[i] = high[i].max(v);
                    if high[i] - v >= STEP {
                        (rising[i], low[i]) = (false, v);
                    }
                } else {
                    low[i] = low[i].min(v);
                    if v - low[i] >= STEP {
                        (rising[i], high[i]) = (true, v);
                        rises[i].push(n);
                    }
                }
            }
        }
        let within = |r: &[usize]| r.iter().filter(|n| **n < r[0] + rate).count();
        rises
            .iter()
            .flat_map(|r| (0..r.len()).map(move |k| within(&r[k..])))
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn no_point_brightens_more_than_three_times_a_second_at_full_speed() {
        // All of the writing and every drop, ten times as fast, under music that swells, looked
        // at 120 times a second.
        const RATE: usize = 120;
        let most = most_rises(RATE, RATE * 7 / 2, |n| {
            let now = n as f64 / RATE as f64;
            let pulse = AudioPulse {
                env: 0.8,
                bass: (0.5 + 0.5 * (4.0 * PI * now).sin()) as f32,
                beat_phase: 0.0,
                beat_hit: if n % 40 < 8 { 1.0 } else { 0.0 },
            };
            Arc::new(render_live(KIND, now * 10.0, WHITE, 64, 64, pulse))
        });
        assert!((1..=3).contains(&most), "{most} rises in a second");
    }

    #[test]
    fn dragging_the_dial_end_to_end_in_a_second_is_no_flash() {
        // Three minutes into a show at full speed, with the drawings up: the dial goes from one
        // end to the other in a second, then is left alone for two while it draws again.
        const RATE: usize = 60;
        let mut g = GeneratorSource::new(KIND, 10.0, WHITE);
        g.size = (64, 64);
        let before = g.frame(180.0).unwrap();
        let most = most_rises(RATE, 3 * RATE, |n| {
            if n == 0 {
                return Arc::clone(&before);
            }
            let dial = (n - 1) as f32 / (RATE - 2) as f32;
            FrameSource::configure(&mut g, &dialled(10.0, dial.min(1.0)));
            g.frame(180.0 + n as f64 / RATE as f64).unwrap()
        });
        // The lines close once, at the first step; a jump at every step would be four or more.
        assert!((1..=3).contains(&most), "{most} rises in a second");
    }

    #[test]
    fn the_mist_creeps_back_and_it_starts_again_without_a_jump() {
        let light: Vec<u64> = [BACK, 90.0, 130.0, 170.0, 239.0]
            .iter()
            .map(|t| sum(&at(*t, 128, 128)))
            .collect();
        assert!(light.windows(2).all(|p| p[0] < p[1]), "{light:?}");
        let plain = at(0.0, 128, 128);
        for t in [CYCLE - 0.02, CYCLE, CYCLE + 0.02] {
            let f = at(t, 128, 128);
            let apart = f.rgba.iter().zip(&plain.rgba).map(|(a, b)| a.abs_diff(*b));
            assert!(apart.max().unwrap() <= 1, "at {t} s");
        }
        assert_eq!(at(CYCLE + 7.0, 64, 64), at(7.0, 64, 64), "the same again");
    }

    #[test]
    fn the_dial_is_the_minutes_the_mist_takes_to_come_back() {
        let dial = KIND.dial().unwrap();
        assert_eq!(dial.value(None), MINUTES);
        assert_eq!((dial.value(Some(0.0)), dial.value(Some(1.0))), (1.0, 15.0));
        // As the show draws it, through the dial's own way in.
        let set = |minutes: f64, t: f64| {
            let tuning = Tuning {
                dial: Some(dial.at(minutes)),
                hour: None,
            };
            render_tuned(KIND, t, WHITE, 128, 128, AudioPulse::QUIET, tuning)
        };
        let plain = at(0.0, 128, 128);
        assert_eq!(set(1.0, 60.0), plain, "a minute, and it starts again");
        assert_eq!(set(15.0, 900.0), plain);
        assert_eq!(set(4.0, 100.0), at(100.0, 128, 128), "where it starts");
        let light = [1.0, 4.0, 15.0].map(|minutes| sum(&set(minutes, 55.0)));
        assert!(light[0] > light[1] && light[1] > light[2], "{light:?}");
    }

    #[test]
    fn moving_the_dial_starts_it_again_from_plain_mist() {
        let mut g = GeneratorSource::new(KIND, 1.0, WHITE);
        assert_eq!(*g.frame(100.0).unwrap(), at(100.0, 256, 256));
        FrameSource::configure(&mut g, &dialled(1.0, 1.0));
        let plain = at(0.0, 256, 256);
        assert_eq!(*g.frame(100.0).unwrap(), plain);
        // Told the same again, as it is every frame of a show, it runs on.
        FrameSource::configure(&mut g, &dialled(1.0, 1.0));
        assert_ne!(*g.frame(110.0).unwrap(), plain);
    }

    #[test]
    fn music_fills_the_bead_and_a_beat_alone_changes_nothing() {
        let plain = at(2.5, 128, 128);
        let heard = |bass, beat_hit| {
            let pulse = AudioPulse {
                env: 0.0,
                bass,
                beat_phase: 0.0,
                beat_hit,
            };
            render_live(KIND, 2.5, WHITE, 128, 128, pulse)
        };
        assert_eq!(heard(0.0, 1.0), plain);
        assert!(sum(&heard(1.0, 0.0)) > sum(&plain));
    }

    #[test]
    fn it_draws_the_same_picture_twice_and_fits_any_shape() {
        for (w, h) in [
            (341, 192),
            (181, 362),
            (256, 256),
            (600, 60),
            (60, 600),
            (2, 2),
        ] {
            let f = at(9.0, w, h);
            assert_eq!((f.width, f.height), (w, h));
            // Another size that is kept in the same place, so the mist is worked out afresh.
            let _ = at(9.0, w + 8, h + 8);
            assert_eq!(f, at(9.0, w, h), "{w}x{h}");
            // Every line keeps clear of the edges.
            let c = Canvas::new(w, h);
            for s in plan(&c) {
                assert!(s
                    .path
                    .iter()
                    .all(|p| p.0.abs() < 0.5 * c.ax && p.1.abs() < 0.5 * c.ay));
            }
        }
    }

    #[test]
    fn custom_words_appear_in_writing_order_and_blank_falls_back() {
        let (w, h) = (640, 360);
        let c = Canvas::new(w, h);
        // Blank text matches default heart, smile, and flower bit-for-bit.
        let (blank, skipped) = draw_text(5.0, c, WHITE, AudioPulse::QUIET, None, "   ").unwrap();
        assert!(skipped.is_empty());
        assert_eq!(blank, at(5.0, w, h));

        let (strokes, half, skipped) = plan_text("Sam + Alex", &c).unwrap().unwrap();
        assert!(skipped.is_empty());
        assert!(half * 2.0 >= c.px * alphabet::MIN_STROKE_PX);
        let first = &strokes[0];
        let last = strokes.last().unwrap();
        assert!(last.begins > first.begins);
        let p_first = along(&first.path, 0.5);
        let p_last = along(&last.path, 0.5);
        // Before writing starts: mist everywhere.
        let (f0, _) = draw_text(0.0, c, WHITE, AudioPulse::QUIET, None, "Sam + Alex").unwrap();
        assert!(seen(&f0, &c, p_first) > 50);
        assert!(seen(&f0, &c, p_last) > 50);
        // Right after first stroke finishes: first letter is clear, last letter is still mist.
        let t_mid = first.begins + first.lasts + 0.05;
        let (fm, _) = draw_text(t_mid, c, WHITE, AudioPulse::QUIET, None, "Sam + Alex").unwrap();
        assert!(seen(&fm, &c, p_first) < 15);
        assert!(seen(&fm, &c, p_last) > 50);
        // After last stroke finishes: both are clear.
        let t_end = last.begins + last.lasts + 0.05;
        let (fe, _) = draw_text(t_end, c, WHITE, AudioPulse::QUIET, None, "Sam + Alex").unwrap();
        assert!(seen(&fe, &c, p_first) < 15);
        assert!(seen(&fe, &c, p_last) < 15);
    }
}

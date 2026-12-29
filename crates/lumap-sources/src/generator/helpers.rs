//! What a look gets besides the time, the tint and the music: its one dial
//! ([`GeneratorKind::dial`]) and the hour of the show ([`ShowHour`]), and two drawing helpers
//! for the looks that use them.
//!
//! A look draws with these only when it is told them. Told nothing (a render, a preview, a
//! golden test: [`Tuning::default`]) every look draws exactly the picture it drew before it had
//! them, so [`render_tuned`] with no tuning is [`super::render_live`].
//!
//! The helpers keep a look cheap: about half a millisecond a frame for a light one and never
//! over three, because a room may show twenty at once and they are drawn on the processor.
//!
//! - [`Timed`]: a layer worked out once for a size, which each frame only compares with the
//!   clock. Something that grows (a web, writing, a vine) knows when every pixel lights, so a
//!   frame costs one comparison a pixel however long the growing took to work out.
//! - [`relief`]: a shallow height map shaded by a soft light from the upper left. A few
//!   centimetres of drawn depth hold from every seat in a room; deep holes do not.

use super::canvas::{smoothstep, Canvas};
use super::{architectural, door, library, nature, render_live, window};
use crate::{AudioPulse, Frame, ShowHour};
use lumap_core::project::GeneratorKind;
use std::sync::{Arc, Mutex, PoisonError};

/// What a look is told besides the time, the tint and the music.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Tuning {
    /// Where its dial is set, 0 to 1 (`None`: the look's own default).
    pub dial: Option<f32>,
    /// What time it is in the show (`None`: nothing has said).
    pub hour: Option<ShowHour>,
}

/// Renders a pattern as [`render_live`] does, with its dial and the hour of the show. With no
/// tuning, or a kind that uses neither, it is exactly [`render_live`].
pub(super) fn render_tuned(
    kind: GeneratorKind,
    t: f64,
    color: [f32; 4],
    width: u32,
    height: u32,
    pulse: AudioPulse,
    tuning: Tuning,
) -> Frame {
    match (kind, tuning) {
        (GeneratorKind::Stars, Tuning { dial: Some(_), .. }) => {
            let count = kind
                .dial()
                .map_or(nature::STARS, |d| d.value(tuning.dial) as usize);
            // The sky does not answer the beat itself: it breathes with the song as every
            // such look does, through the pump.
            let pulse = pulse.clamped();
            let gain = if pulse.is_quiet() { 1.0 } else { pulse.pump() };
            let tint = [color[0] * gain, color[1] * gain, color[2] * gain, color[3]];
            nature::starry(t, &Canvas::new(width, height), tint, count)
        }
        (GeneratorKind::SunShafts, Tuning { hour: Some(_), .. }) => architectural::shafts(
            t,
            Canvas::new(width, height),
            color,
            pulse.clamped(),
            tuning.hour,
        ),
        (GeneratorKind::WindowLight, Tuning { dial, hour }) if dial.is_some() || hour.is_some() => {
            // As `render_live` hands it the music: nothing at all while nothing plays.
            let pulse = pulse.clamped();
            let pulse = if pulse.is_quiet() {
                AudioPulse::QUIET
            } else {
                pulse
            };
            window::light(
                t,
                Canvas::new(width, height),
                color,
                pulse,
                window::hour_for(kind.dial(), dial, hour),
            )
        }
        // It draws a quiet pulse as a lamp, as `render_live` would.
        (GeneratorKind::SomebodysInThere, Tuning { dial: Some(_), .. }) => {
            door::light(t, Canvas::new(width, height), color, pulse, tuning.dial)
        }
        // A look of the Library's folder that has a dial or reads the hour takes them itself;
        // any other kind falls through to `render_live`, as it always did.
        _ if tuning.dial.is_some() || tuning.hour.is_some() => library::render_told(
            kind,
            t,
            Canvas::new(width, height),
            color,
            pulse.clamped(),
            tuning,
        )
        .map_or_else(
            || render_live(kind, t, color, width, height, pulse),
            |frame| super::finish_frame(kind, frame),
        ),
        _ => render_live(kind, t, color, width, height, pulse),
    }
}

/// A layer worked out once for a size: when each pixel lights, on the look's own clock, and
/// how bright it is once lit. A frame only compares those with the clock.
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "groundwork: the looks waiting on it use it")
)]
pub(super) struct Timed {
    w: u32,
    h: u32,
    /// When each pixel lights, in seconds, row by row (`f32::INFINITY`: never).
    at: Vec<f32>,
    /// How bright each pixel is once it is lit, `0..=1`.
    lum: Vec<f32>,
}

#[cfg_attr(
    not(test),
    allow(dead_code, reason = "groundwork: the looks waiting on it use it")
)]
impl Timed {
    /// Works the layer out for canvas `c`: `pixel` says, for the middle of each pixel (`0..1`
    /// across and down), when it lights and how bright it is then.
    pub(super) fn new(c: &Canvas, pixel: impl Fn(f64, f64) -> (f64, f64)) -> Self {
        let n = c.w as usize * c.h as usize;
        let (mut at, mut lum) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for y in 0..c.h {
            for x in 0..c.w {
                let (u, v) = c.uv(x, y);
                let (when, bright) = pixel(u, v);
                at.push(if when.is_nan() {
                    f32::INFINITY
                } else {
                    when as f32
                });
                lum.push(bright.clamp(0.0, 1.0) as f32);
            }
        }
        Self {
            w: c.w,
            h: c.h,
            at,
            lum,
        }
    }

    /// How bright pixel `i` (row by row) is at `clock` seconds: dark until its time, then
    /// lighting up over `soft` seconds.
    #[inline]
    pub(super) fn lit(&self, i: usize, clock: f64, soft: f64) -> f64 {
        let at = f64::from(self.at[i]);
        if clock < at {
            return 0.0;
        }
        let rise = if soft > 0.0 {
            smoothstep(at, at + soft, clock)
        } else {
            1.0
        };
        f64::from(self.lum[i]) * rise
    }
}

/// Where a look keeps its [`Timed`] layer between frames: worked out again only when the size
/// it is drawn at changes. One per look, in a `static`.
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "groundwork: the looks waiting on it use it")
)]
pub(super) struct TimedLayer(Mutex<Option<Arc<Timed>>>);

#[cfg_attr(
    not(test),
    allow(dead_code, reason = "groundwork: the looks waiting on it use it")
)]
impl TimedLayer {
    /// An empty place, for a `static`.
    pub(super) const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// The layer for canvas `c`, worked out with `make` only if the one kept is for another
    /// size (or there is none yet).
    pub(super) fn get(&self, c: &Canvas, make: impl FnOnce(&Canvas) -> Timed) -> Arc<Timed> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match kept.as_ref() {
            Some(layer) if (layer.w, layer.h) == (c.w, c.h) => Arc::clone(layer),
            _ => {
                let layer = Arc::new(make(c));
                *kept = Some(Arc::clone(&layer));
                layer
            }
        }
    }
}

/// How lit each pixel of a shallow relief is under a soft light from the upper left: 1 where
/// it is flat, brighter on a slope that faces the light, darker on one turned away, never
/// under a third. `height` is one value a pixel of canvas `c`, row by row, in units of the
/// picture's short side: keep it shallow, a few hundredths, the way a few centimetres of drawn
/// depth hold from every seat. The result is a layer of the canvas (give it back with
/// `scratch::give_layer` when done).
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "groundwork: the looks waiting on it use it")
)]
pub(super) fn relief(c: &Canvas, height: &[f64]) -> Vec<f64> {
    /// Towards the light: up and to the left, and well above the picture.
    const LIGHT: (f64, f64, f64) = (-0.5, -0.5, std::f64::consts::FRAC_1_SQRT_2);
    /// How much of the light reaches a slope turned right away: the soft part.
    const AMBIENT: f64 = 1.0 / 3.0;
    let (w, h) = (c.w as usize, c.h as usize);
    let mut out = c.layer();
    if height.len() != w * h {
        out.fill(1.0);
        return out;
    }
    let at = |x: usize, y: usize| height[y * w + x];
    for y in 0..h {
        let (up, down) = (y.saturating_sub(1), (y + 1).min(h - 1));
        for x in 0..w {
            let (left, right) = (x.saturating_sub(1), (x + 1).min(w - 1));
            // The slope in height a unit of the square measure, from the pixels either side.
            let sx = (at(right, y) - at(left, y)) / ((right - left).max(1) as f64 * c.px);
            let sy = (at(x, down) - at(x, up)) / ((down - up).max(1) as f64 * c.px);
            // The surface's normal is (-sx, -sy, 1); facing the light as much as flat is 1.
            let facing = (-sx * LIGHT.0 - sy * LIGHT.1 + LIGHT.2)
                / (sx.mul_add(sx, sy * sy) + 1.0).sqrt()
                / LIGHT.2;
            out[y * w + x] = 1.0 - (1.0 - AMBIENT) * (1.0 - facing.max(0.0));
        }
    }
    out
}

/// What the dial, the hour and the helpers cost at the size a show draws a look, for the
/// ignored `generator_costs` test: the best of a few tries.
#[cfg(test)]
pub(super) fn costs() -> Vec<(&'static str, std::time::Duration)> {
    let best = |draw: &dyn Fn(f64)| {
        (0..5)
            .map(|i| {
                let start = std::time::Instant::now();
                draw(1.0 + f64::from(i) * 0.37);
                start.elapsed()
            })
            .min()
            .unwrap_or_default()
    };
    let c = Canvas::new(super::GENERATOR_SIZE, super::GENERATOR_SIZE);
    let size = super::GENERATOR_SIZE;
    let noon = ShowHour {
        seconds: 12.0 * 3600.0,
        date: (2026, 3, 20),
        sun: crate::timepiece::DEFAULT_SUN,
    };
    let grown = |c: &Canvas| Timed::new(c, |u, v| (u * 10.0 + v, 1.0));
    let kept = TimedLayer::new();
    let _ = kept.get(&c, grown);
    let bumps: Vec<f64> = (0..size * size)
        .map(|i| 0.02 * (f64::from(i % size) * 0.1).sin())
        .collect();
    // A look drawn as a show draws it, with its dial and the hour.
    let tuned = |kind, dial, hour| {
        best(&|t| {
            let f = render_tuned(
                kind,
                t,
                [1.0; 4],
                size,
                size,
                AudioPulse::QUIET,
                Tuning { dial, hour },
            );
            std::hint::black_box(f);
        })
    };
    let chase = super::render_sized(GeneratorKind::EdgeChase, 1.0, [1.0; 4], size, size);
    vec![
        (
            "Stars, dial at most",
            tuned(GeneratorKind::Stars, Some(1.0), None),
        ),
        (
            "SunShafts, at noon",
            tuned(GeneratorKind::SunShafts, None, Some(noon)),
        ),
        (
            "WindowLight, told 18:00",
            tuned(
                GeneratorKind::WindowLight,
                None,
                Some(noon.with_seconds(18.0 * 3600.0)),
            ),
        ),
        (
            "NeonSubway, fitted to a 16:9 wall",
            best(&|t| {
                let kind = GeneratorKind::NeonSubway;
                let (w, h) = super::size_for(kind, Some(16.0 / 9.0));
                std::hint::black_box(super::render_sized(kind, t, [1.0; 4], w, h));
            }),
        ),
        (
            "the glow alone, on a copy of EdgeChase",
            best(&|_| {
                std::hint::black_box(super::finish_frame(GeneratorKind::EdgeChase, chase.clone()));
            }),
        ),
        (
            "helper: timed layer, worked out",
            best(&|_| {
                std::hint::black_box(grown(&c));
            }),
        ),
        (
            "helper: timed layer, a frame",
            best(&|t| {
                let layer = kept.get(&c, grown);
                let f = c.shade([1.0; 4], move |x, y| {
                    layer.lit((y * size + x) as usize, t, 0.5)
                });
                std::hint::black_box(f);
            }),
        ),
        (
            "helper: relief",
            best(&|_| {
                let shaded = relief(&c, &bumps);
                std::hint::black_box(&shaded);
                super::scratch::give_layer(Arc::new(shaded));
            }),
        ),
    ]
}

#[cfg(test)]
#[path = "helpers_tests.rs"]
mod tests;

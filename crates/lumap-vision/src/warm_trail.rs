//! Warm trail: where somebody walked, the wall glows like embers and cools over seconds.
//!
//! This is light in a place where people are, so it keeps four promises, for a camera that may
//! be seconds late. They are about safety: do not trade them for looks.
//!
//! * **It stays off whoever the camera has found.** A person's shadow is where the light lands
//!   on them. No light is within [`KEEP_OFF`] of a shadow, nor within the way somebody can walk
//!   ([`WALK`]) in the time the camera is late: they may have turned back since. With a late
//!   camera the trail therefore lights once people are well clear of it, or gone.
//! * **It is dim.** At its hottest it gives no more light than the backlight of the shadow
//!   effects ([`WASH`]), whatever its tint. Somebody who comes into the picture stands in it
//!   until the camera has seen them, and nothing here can know sooner.
//! * **It never flashes.** A place lights only after [`WAIT`] seconds with nobody near, then
//!   over [`RISE`] seconds, whatever the mask does. Only going out is quick ([`OUT`]).
//! * **It lights only where a shadow was seen**, or a few pixels beside it.
//!
//! With no camera a warm spot wanders over the wall by itself.

use crate::image::{Gray, Rgba};
use crate::paint::light;
use crate::physics::rng::hash01;
use crate::room_fields::distance;
use crate::room_fx::nature::share;
use crate::shadowplay::WASH;
use std::f32::consts::TAU;

/// The least distance between the trail and a shadow, as a share of the picture's shorter side.
pub const KEEP_OFF: f32 = 0.04;
/// How far somebody walks in a second, as a share of the picture's shorter side: a brisk 1.2
/// metres a second in front of a picture 1.5 metres high. Too little for somebody who runs, or
/// whose shadow is thrown from well before the wall: `todo/warm-trail-keeps-off-a-fast-shadow.md`.
pub const WALK: f32 = 0.8;
/// How late a camera is taken to be when nobody knows, in seconds.
pub const LATE_UNKNOWN: f32 = 4.0;
/// Seconds a place must have been clear of people before it may light.
pub const WAIT: f32 = 1.0;
/// Seconds a place takes to light in full.
pub const RISE: f32 = 2.0;
/// Seconds a lit place takes to go dark when somebody comes near.
pub const OUT: f32 = 0.25;
/// The shortest and the longest the trail may take to cool, in seconds.
pub const COOLS: (f32, f32) = (5.0, 60.0);
/// The most opaque an ember is.
const HOTTEST: f32 = 0.5;
/// Seconds of somebody standing in the light that warm the wall in full: about what a person
/// walking past takes to clear a place.
const SOAK: f32 = 0.4;
/// How far the warmth spreads past a shadow, as a share of the shorter side. Less than
/// [`KEEP_OFF`].
const SPREAD: f32 = 0.03;
/// The least warmth kept: too little to show in 8 bits.
const COLD: f32 = 0.004;
/// How much darker the darkest ember is than the brightest, 0 to 1.
const GRAIN: f32 = 0.4;
/// How much an ember's light sinks and swells, 0 to 1, and the seconds one breath takes.
const BREATH: (f32, f32) = (0.2, 5.0);

/// What the camera says of the people in front of the projector.
#[derive(Debug, Clone, Copy)]
pub struct Watch<'a> {
    /// People's shadows on the picture (anything above 0), at its size. The trail stays dark
    /// while this has any other size.
    pub people: &'a Gray,
    /// How many seconds late that is, all told; `None` when it is not known.
    pub late: Option<f32>,
}

/// The warmth people leave on the wall. See the module's notes for what it promises.
#[derive(Debug, Clone)]
pub struct WarmTrail {
    w: u32,
    h: u32,
    /// How warm each pixel is, 0 to 1, whether or not it may show.
    heat: Vec<f32>,
    /// How long nobody has been near each pixel, in seconds, up to [`WAIT`].
    clear: Vec<f32>,
    /// How much each pixel glows now, 0 to 1.
    shown: Vec<f32>,
    /// The grain of the embers, 0 to 1.
    grain: Vec<f32>,
    /// Whether a camera watched at the last step.
    watched: bool,
    clock: f64,
}

impl WarmTrail {
    /// A cold wall, for pictures `w` by `h` pixels.
    #[must_use]
    pub fn new(w: u32, h: u32) -> Self {
        let n = w as usize * h as usize;
        Self {
            w,
            h,
            heat: vec![0.0; n],
            clear: vec![0.0; n],
            shown: vec![0.0; n],
            grain: grain(w, h),
            watched: false,
            clock: 0.0,
        }
    }

    /// The picture's shorter side, in pixels.
    fn short(&self) -> f32 {
        self.w.min(self.h) as f32
    }

    /// Moves it on by `dt` seconds, the trail cooling over `cools` seconds ([`COOLS`]).
    /// `watch` is `None` only where no camera is used at all. One that stopped must not go on
    /// giving its last mask: give it one of no size, and the wall stays dark until it is back.
    pub fn step(&mut self, watch: Option<Watch<'_>>, cools: f32, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.25);
        self.clock += f64::from(dt);
        if watch.is_some() != self.watched {
            // Where people are is not what it was a moment ago: start from a cold, dark wall.
            self.watched = watch.is_some();
            self.heat.fill(0.0);
            self.clear.fill(0.0);
        }
        let wanderer;
        let (people, keep_off) = if let Some(watch) = watch {
            let late = watch.late.filter(|s| s.is_finite());
            let late = late.unwrap_or(LATE_UNKNOWN).max(0.0);
            (watch.people, KEEP_OFF + WALK * (late + OUT))
        } else {
            wanderer = self.wanderer();
            (&wanderer, KEEP_OFF)
        };
        let fits = people.width == self.w && people.height == self.h && people.is_consistent();
        let anyone = fits && people.data.iter().any(|&v| v > 0);
        let away = anyone.then(|| distance(people).dt);
        let (keep_off, spread) = (keep_off * self.short(), SPREAD * self.short());
        let cools = if cools.is_finite() {
            cools.clamp(COOLS.0, COOLS.1)
        } else {
            COOLS.1
        };
        // A twentieth is left after `cools` seconds.
        let keep = (-3.0 * dt / cools).exp();
        for i in 0..self.heat.len() {
            let away = away.as_ref().map(|a| a.data[i]);
            let stood = away.map_or(0.0, |d| share(1.0 - d / spread.max(1.0)));
            let heat = &mut self.heat[i];
            if stood > *heat {
                *heat = (*heat + dt / SOAK).min(stood);
            } else {
                *heat *= keep;
                if *heat < COLD {
                    *heat = 0.0;
                }
            }
            let near = !fits || away.is_some_and(|d| d <= keep_off);
            let clear = &mut self.clear[i];
            *clear = if near { 0.0 } else { (*clear + dt).min(WAIT) };
            let goal = if *clear >= WAIT { *heat } else { 0.0 };
            let shown = &mut self.shown[i];
            *shown = if goal > *shown {
                (*shown + dt / RISE).min(goal)
            } else {
                (*shown - dt / OUT).max(goal)
            };
        }
    }

    /// Where the warm spot that wanders by itself is now, as a mask.
    fn wanderer(&self) -> Gray {
        let turn = |seconds: f64| (self.clock / seconds * std::f64::consts::TAU).sin();
        let x = (0.5 + 0.35 * turn(47.0)) * f64::from(self.w);
        let y = (0.6 + 0.15 * turn(31.0)) * f64::from(self.h);
        let r = 0.1 * f64::from(self.short());
        Gray::from_fn(self.w, self.h, |px, py| {
            let d = (f64::from(px) + 0.5 - x).hypot(f64::from(py) + 0.5 - y);
            if d <= r {
                255
            } else {
                0
            }
        })
    }

    /// Draws it into `out` (resized to the picture and cleared) in `color`, straight RGBA in
    /// `0..=1`, `intensity` (0 to 1) as strong as it may be. Hot embers have the tint, cooler
    /// ones go toward red.
    pub fn render(&self, out: &mut Rgba, color: [f32; 4], intensity: f32) {
        out.clear_resize(self.w, self.h);
        let (rgb, alpha) = light::split(color);
        let most = brightest(rgb) * alpha * share(intensity);
        let turn = (self.clock / f64::from(BREATH.1)).fract() as f32 * TAU;
        for (i, px) in out.data.chunks_exact_mut(4).enumerate() {
            let (hot, grain) = (self.shown[i], self.grain[i]);
            if hot <= 0.0 {
                continue;
            }
            let breath = 0.5 + 0.5 * (turn + grain * TAU).sin();
            let a = most * hot * (1.0 - GRAIN * grain) * (1.0 - BREATH.0 * breath);
            let a = (a * 255.0).round() as u8;
            if a > 0 {
                let c = [
                    rgb[0],
                    rgb[1] * (0.35 + 0.65 * hot),
                    rgb[2] * (0.1 + 0.9 * hot),
                ];
                let c = c.map(|v| (v * 255.0).round() as u8);
                px.copy_from_slice(&[c[0], c[1], c[2], a]);
            }
        }
    }
}

/// How opaque light of colour `rgb` may be: [`HOTTEST`], or less for a colour that would give
/// more light than a grey as bright as [`WASH`].
fn brightest(rgb: [f32; 3]) -> f32 {
    let light: f32 = rgb
        .iter()
        .zip([0.2126, 0.7152, 0.0722])
        .map(|(c, part)| part * c.powf(2.2))
        .sum();
    (WASH / light.powf(1.0 / 2.2).max(1e-3)).min(HOTTEST)
}

/// A soft, unmoving grain for a picture `w` by `h`: random values on a lattice, blended.
fn grain(w: u32, h: u32) -> Vec<f32> {
    let cell = (f64::from(w.min(h)) / 30.0).max(2.0);
    let at = |x: f64, y: f64| hash01(x as u64, y as u64) as f32;
    let mut out = Vec::with_capacity(w as usize * h as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (f64::from(x) / cell, f64::from(y) / cell);
            let (tx, ty) = (u.fract() as f32, v.fract() as f32);
            let top = at(u, v) + (at(u + 1.0, v) - at(u, v)) * tx;
            let low = at(u, v + 1.0) + (at(u + 1.0, v + 1.0) - at(u, v + 1.0)) * tx;
            out.push(top + (low - top) * ty);
        }
    }
    out
}

#[cfg(test)]
#[path = "warm_trail_tests.rs"]
mod tests;

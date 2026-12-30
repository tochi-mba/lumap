//! Puts the points of The room comes apart on the frame: each a soft dot, drawn out along its
//! way when it is fast, wide and faint when it is far in front of the wall. The light is added
//! up in floating point, where forty faint dots on one pixel are as bright as they should be,
//! and bent into range at the end.

use crate::image::Rgba;
use crate::paint::light;
use crate::room_fx::fx_kit::FadeEnvelope;
use crate::room_fx::wonder_kit::cap_out_rgb;

/// The steps of the table a dot's falloff is read from.
const STEPS: usize = 256;
/// How many widths from its middle a dot ends.
const ENDS: f32 = 2.2;
/// The furthest a dot reaches from its middle, in pixels, and how many pixels that is across.
const WIDEST: f32 = 40.0;
const ACROSS: usize = 84;
/// The most dots a fast point is drawn as.
const TRAIL: f32 = 5.0;

/// The light of one frame.
#[derive(Debug, Clone)]
pub(super) struct Light {
    w: usize,
    h: usize,
    sum: Vec<[f32; 4]>,
    /// How much of its light a dot gives in this frame.
    gain: f32,
    falloff: [f32; STEPS + 1],
    /// The pixels written since the frame was begun: what a frame costs, whatever the clock.
    pub touched: usize,
    /// The most pixels a frame may write.
    pub most: usize,
    bloom: light::Bloom,
    fade: FadeEnvelope,
}

/// How long light lingers behind what moves, in seconds.
const LINGERS: f32 = 0.09;

/// One dot to draw.
#[derive(Debug, Clone, Copy)]
pub(super) struct Dot {
    pub at: [f32; 2],
    /// The way it came since the last tick.
    pub came: [f32; 2],
    pub rgb: [f32; 3],
    /// How bright its middle is, and how wide it is, in pixels.
    pub bright: f32,
    pub wide: f32,
}

impl Light {
    pub(super) fn new(w: u32, h: u32) -> Self {
        let n = w as usize * h as usize;
        Self {
            w: w as usize,
            h: h as usize,
            sum: vec![[0.0; 4]; n],
            gain: 1.0,
            falloff: std::array::from_fn(|i| {
                let d = i as f32 / STEPS as f32;
                let end = (1.0 - d).min(0.15) / 0.15;
                (-0.5 * (d * ENDS).powi(2)).exp() * end
            }),
            touched: 0,
            most: n * 14,
            bloom: light::Bloom::default(),
            fade: FadeEnvelope::started(),
        }
    }

    pub(super) fn set_active(&mut self, active: bool) {
        self.fade.set_active(active);
    }

    pub(super) fn cut_black(&mut self) {
        self.fade.cut_black();
    }

    /// Starts a frame `dt` seconds after the last. What moved is still faintly there, so it
    /// draws silk behind it; what stands still is as bright as ever. `fresh` forgets it all.
    pub(super) fn begin(&mut self, dt: f32, fresh: bool) {
        self.touched = 0;
        self.fade.step(dt, self.fade.is_active());
        let keep = if fresh { 0.0 } else { (-dt / LINGERS).exp() };
        self.gain = 1.0 - keep;
        for px in &mut self.sum {
            for v in px {
                // Under this nobody sees it, and tiny numbers are slow ones.
                let left = *v * keep;
                *v = if left < 1.0e-4 { 0.0 } else { left };
            }
        }
    }

    /// The bytes it holds: the same from one frame to the next.
    pub(super) fn holds(&self) -> usize {
        self.sum.capacity() * size_of::<[f32; 4]>() + self.bloom.capacity()
    }

    /// Adds `rgb` to pixel `i`.
    #[inline]
    pub(super) fn add(&mut self, i: usize, rgb: [f32; 3]) {
        if let Some(px) = self.sum.get_mut(i) {
            for (s, v) in px.iter_mut().zip(rgb) {
                *s += v * self.gain;
            }
        }
    }

    /// Adds a dot, drawn out along the way it came.
    pub(super) fn dot(&mut self, dot: &Dot) {
        let far = dot.came[0].hypot(dot.came[1]);
        let gap = dot.wide * 1.5;
        let steps = (far * 1.4 / gap).clamp(1.0, TRAIL).floor();
        if steps < 2.0 {
            self.splat(dot.at, dot.wide, dot.rgb.map(|c| c * dot.bright));
            return;
        }
        // The same light, laid along the way: brightest at its head.
        let share = 2.4 / (steps + 1.4);
        for i in 0..steps as u32 {
            let back = i as f32 / steps;
            let k = dot.bright * share * (1.0 - back * 0.85);
            let at = [
                dot.at[0] - dot.came[0] * back * 1.4,
                dot.at[1] - dot.came[1] * back * 1.4,
            ];
            self.splat(at, dot.wide * (1.0 - back * 0.3), dot.rgb.map(|c| c * k));
        }
    }

    fn splat(&mut self, at: [f32; 2], wide: f32, rgb: [f32; 3]) {
        let r = (wide * ENDS).min(WIDEST);
        let (x0, x1) = ((at[0] - r - 0.5).ceil(), (at[0] + r - 0.5).floor());
        let (y0, y1) = ((at[1] - r - 0.5).ceil(), (at[1] + r - 0.5).floor());
        if !(x1 >= 0.0 && y1 >= 0.0 && x0 < self.w as f32 && y0 < self.h as f32) {
            return;
        }
        let (x0, x1) = (x0.max(0.0) as usize, (x1 as usize).min(self.w - 1));
        let (y0, y1) = (y0.max(0.0) as usize, (y1 as usize).min(self.h - 1));
        if x0 > x1 || y0 > y1 || self.touched > self.most {
            return;
        }
        let across = x1 + 1 - x0;
        self.touched += across * (y1 + 1 - y0);
        // A round soft dot is one falloff across times the same one down.
        let to_step = STEPS as f32 / r;
        let fall = |d: f32| self.falloff[((d.abs() * to_step) as usize).min(STEPS)];
        let mut row_of = [0.0f32; ACROSS];
        let row_of = &mut row_of[..across.min(ACROSS)];
        for (i, k) in row_of.iter_mut().enumerate() {
            *k = fall((x0 + i) as f32 + 0.5 - at[0]);
        }
        for y in y0..=y1 {
            let k = fall(y as f32 + 0.5 - at[1]) * self.gain;
            let light = [rgb[0] * k, rgb[1] * k, rgb[2] * k, 0.0];
            let row = &mut self.sum[y * self.w + x0..=y * self.w + x1];
            for (px, k) in row.iter_mut().zip(&*row_of) {
                *px = [
                    px[0] + light[0] * k,
                    px[1] + light[1] * k,
                    px[2] + light[2] * k,
                    px[3] + light[3] * k,
                ];
            }
        }
    }

    /// Adds a soft ring of light round `at`, `r` pixels out and `wide` across, and a weaker
    /// wash inside it: light on the wall itself.
    pub(super) fn ring(&mut self, at: [f32; 2], r: f32, wide: f32, rgb: [f32; 3], inside: f32) {
        let (w, rgb) = (self.w, rgb.map(|c| c * self.gain));
        for (y, row) in self.sum.chunks_exact_mut(w.max(1)).enumerate() {
            let dy = y as f32 + 0.5 - at[1];
            for (x, px) in row.iter_mut().enumerate() {
                let d = ((x as f32 + 0.5 - at[0]).powi(2) + dy * dy).sqrt();
                let off = (d - r) / wide;
                let k = 1.0 / (1.0 + off * off * off * off) + if d < r { inside } else { 0.0 };
                for (s, v) in px.iter_mut().zip(rgb) {
                    *s += v * k;
                }
            }
        }
    }

    /// Bends the light into range, puts it in `out` and lays its glow round it.
    pub(super) fn finish(&mut self, out: &mut Rgba, strength: f32, glow: f32) {
        light::begin(out, self.w as u32, self.h as u32);
        for (px, sum) in out.data.chunks_exact_mut(4).zip(&self.sum) {
            let most = sum[0].max(sum[1]).max(sum[2]);
            if most <= 0.002 {
                continue;
            }
            // What is over full spills into the other colours: many dots on one place are white.
            let over = (most - 1.0).max(0.0) * 0.45;
            let lit: [f32; 3] = std::array::from_fn(|c| {
                let v = sum[c] + over;
                v / (1.0 + v * v).sqrt() * 1.12 * strength
            });
            let mut top = 0;
            for (d, v) in px.iter_mut().zip(lit) {
                *d = (v.min(1.0) * 255.0 + 0.5) as u8;
                top = top.max(*d);
            }
            px[3] = top;
        }
        self.bloom.finish(out, glow);
        cap_out_rgb(out);
        self.fade.apply(out);
    }
}

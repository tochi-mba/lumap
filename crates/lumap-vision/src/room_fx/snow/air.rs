//! What the air is drawn with in Snow that settles: the ribbons of a gust and the flakes that
//! wind round a lamp.

use super::{Snowfall, GUST_CROSSES, WARM};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fx::nature::share;
use crate::room_fx::nature_kit::{along, mix, shade, vec};
use crate::room_fx::Lamp;

/// The ribbons of fine snow in a gust.
const RIBBONS: usize = 46;
/// The flakes that wind round each lamp.
const WHIRL: usize = 84;

impl Snowfall {
    /// The gust itself: long ribbons of fine snow that stream across the wall with it, each on a
    /// bent way of its own.
    pub(super) fn draw_veil(&self, out: &mut Rgba, rgb: [f32; 3], alpha: f32) {
        let (w, u) = (self.width as f32, self.unit);
        if self.moments.since() > GUST_CROSSES + 3.0 {
            return;
        }
        let pale = mix(shade(rgb), rgb, 0.6);
        for k in 0..RIBBONS {
            let line = self.grain.line(k as i64 + 400);
            // Chances of its own: where it is, how long, how fast and how bright.
            let of = |i: usize| along(line, i as f32 * 5.0);
            let long = (70.0 + 170.0 * of(1)) * u;
            let speed = (420.0 + 300.0 * of(2)) * u;
            let head = of(3) * w + self.toward * speed * self.moments.since();
            let head = head.rem_euclid(w + long) - if self.toward > 0.0 { 0.0 } else { long };
            let y = (k as f32 + of(4)) / RIBBONS as f32 * self.height as f32;
            let bend = |x: f32| {
                let slow = (x / (95.0 * u) + of(5) * 9.0).sin() * 13.0;
                y + (slow + (x / (33.0 * u) + of(6) * 9.0).sin() * 3.5) * u
            };
            let wide = f64::from((0.8 + 1.7 * of(1)) * u);
            let steps = 9;
            for i in 0..steps {
                let at = |i: usize| head - self.toward * long * i as f32 / steps as f32;
                let (a, b) = (at(i), at(i + 1));
                let g = self.gust(f32::midpoint(a, b).clamp(0.0, w));
                let thin = 1.0 - i as f32 / steps as f32;
                let lit = alpha * 0.5 * g * thin * thin * (0.4 + 0.6 * of(4));
                if lit < 0.01 {
                    continue;
                }
                let (a, b) = (vec([a, bend(a)]), vec([b, bend(b)]));
                light::segment(out, a, b, wide * 2.4, true, |d, _| {
                    light::tint(pale, lit * light::glow(d, wide), 0.15)
                });
            }
        }
    }

    /// Snow caught in the warm air round a lamp: arms of flakes that wind in to it, as many arms
    /// as is its own and every second lamp's the other way.
    pub(super) fn draw_whirl(&self, out: &mut Rgba, lamp: &Lamp, tone: [f32; 3], alpha: f32) {
        let spin = if lamp.number.is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let arms = 2 + usize::from(lamp.number % 4);
        let line = self.grain.line(700 + i64::from(lamp.number));
        let fast = 1.0 + 1.6 * share(lamp.trigger);
        for k in 0..WHIRL {
            let own = along(line, k as f32 * 3.7);
            // Each winds in over a few seconds and starts again at the rim.
            let went = (self.time * (0.09 + 0.05 * own) * fast + k as f32 * 0.618).fract();
            let r = (WARM * (1.0 - went).powf(0.7) + 5.0) * self.unit;
            let arm = (k % arms) as f32 / arms as f32 * std::f32::consts::TAU;
            let turn = |back: f32| {
                let wound = 3.4 * went + back + 0.5 * (own - 0.5);
                spin * (wound * 1.9 + self.time * 0.35) + arm
            };
            let at = |back: f32| {
                let (s, c) = turn(back).sin_cos();
                [lamp.pos[0] + c * r, lamp.pos[1] + s * r * 0.86]
            };
            let fade = share(went * 6.0) * share((1.0 - went) * 5.0);
            let wide = f64::from((0.7 + 0.9 * own) * self.unit.max(0.6));
            let lit = alpha * fade * (0.35 + 0.65 * own);
            let tail = -0.1 - 0.06 * fast;
            light::segment(
                out,
                vec(at(tail)),
                vec(at(0.0)),
                wide * 2.4,
                true,
                |d, k| {
                    let k = (k * k) as f32;
                    light::tint(tone, lit * light::glow(d, wide) * (0.1 + 0.9 * k), 0.4 * k)
                },
            );
        }
    }
}

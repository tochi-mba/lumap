//! The dome as light: the glass and its foot (worked out once, when the dome moves), the
//! drifts, the flakes and the glint on the glass, added up as light inside the dome's own box.

use super::glass::DomeGeometry;
use super::{Drift, Flake, Place, SnowDomeSim, SHOWS, TURNS};
use crate::image::Rgba;
use crate::paint::light::smoothstep;
use crate::physics::rng::hash01;
use crate::room_fx::dome_guard::{DomeShape, MAX_DOME_BRIGHTNESS};
use lumap_core::snow_dome::DomeParticleKind;

/// The most light a dome gives, as a share of the whole picture lit white. A dome round a mug
/// gives about a hundredth; this is for one drawn round something as large as the wall.
pub(super) const MOST_LIGHT: f32 = 0.09;
/// Light over this bends toward full instead of being cut off there.
const KNEE: f32 = 0.7;
/// A glint comes this often, and lasts this long, in seconds.
const GLINTS_EVERY: f64 = 11.0;
const GLINT_LASTS: f64 = 1.6;

const GLASS: [f32; 3] = [0.72, 0.87, 1.0];
const WOOD: [f32; 3] = [1.0, 0.56, 0.24];

type Rgb = [f32; 3];

/// What does not change while the dome stands where it is, for each pixel of its box.
#[derive(Debug, Clone)]
pub(super) struct Glass {
    /// The rim, the thickness of the glass, the foot and the faint light inside.
    still: Vec<Rgb>,
    /// The window in the glass on the left, and the long reflection on the right.
    window: Vec<f32>,
    streak: Vec<f32>,
    /// 1 inside the glass, 0 outside, soft between.
    within: Vec<f32>,
}

/// A soft hill: 1 from `lo` to `hi`, gone `soft` beyond either.
fn band(x: f64, lo: f64, hi: f64, soft: f64) -> f64 {
    smoothstep(lo - soft, lo, x) * (1.0 - smoothstep(hi, hi + soft, x))
}

/// A soft line: 1 on it, gone a few `wide` away.
fn line(away: f64, wide: f64) -> f64 {
    let k = away / wide;
    (-k * k).exp()
}

fn put(px: &mut Rgb, color: Rgb, much: f64) {
    let much = much as f32;
    for (p, c) in px.iter_mut().zip(color) {
        *p += c * much;
    }
}

/// Whether snow lies on the object's edge at column `x`: 1 where it is level, 0 where it is
/// steep, and less toward either end of the edge so the drift is round.
pub(super) fn holds_snow(g: &DomeGeometry, x: f64) -> f64 {
    let reach = (0.02 * g.rx).max(1.0);
    let (Some(a), Some(b)) = (g.top_y_at(x - reach), g.top_y_at(x + reach)) else {
        return 0.0;
    };
    let slope = ((b - a) / (2.0 * reach)).abs();
    1.0 - smoothstep(0.5, 1.4, slope)
}

impl Glass {
    /// The glass and the foot of a dome.
    pub(super) fn of(g: &DomeGeometry) -> Self {
        let b = g.bounds;
        let n = b.w * b.h;
        let mut out = Self {
            still: vec![[0.0; 3]; n],
            window: vec![0.0; n],
            streak: vec![0.0; n],
            within: vec![0.0; n],
        };
        for i in 0..n {
            let x = (b.x + i % b.w) as f64 + 0.5;
            let y = (b.y + i / b.w) as f64 + 0.5;
            let inside = g.inside(x, y);
            let clear = 1.0 - f64::from(g.covered[i]);
            out.within[i] = (inside + 0.5).clamp(0.0, 1.0) as f32;
            foot(&mut out.still[i], g, x, y, 0.4 + 0.6 * clear);
            if inside > -1.0 {
                let (window, streak) = shines(g, x, y);
                let seen = f64::from(out.within[i]) * (0.3 + 0.7 * clear);
                out.window[i] = (window * seen) as f32;
                out.streak[i] = (streak * seen) as f32;
                glass(&mut out.still[i], g, [x, y, inside], clear);
            }
        }
        out
    }
}

/// The rim, a second line inside it for the thickness of the glass, and the glass catching
/// more light the more it turns away from you.
fn glass(px: &mut Rgb, g: &DomeGeometry, [x, y, inside]: [f64; 3], clear: f64) {
    let sides = g.tall - g.cap;
    let up = g.floor_y - y;
    // Which way the glass faces here, on the picture.
    let (nx, ny) = {
        let nx = (x - g.cx) / (g.rx * g.rx);
        let ny = if up > sides {
            (up - sides) / (g.cap * g.cap)
        } else if up < 0.0 {
            up / (g.depth * g.depth)
        } else {
            0.0
        };
        let len = nx.hypot(ny).max(1e-12);
        (nx / len, ny / len)
    };
    let key = (0.83 * ny - 0.56 * nx).max(0.0);
    let back = (0.95 * nx - 0.3 * ny).max(0.0);
    let lit = 0.13 + 0.6 * key.powf(1.8) + 0.2 * back.powi(4);
    let u = g.unit;
    // The front of the floor is snow and wood: only a thread of glass there.
    let low = if up < 0.0 { 0.35 } else { 1.0 };
    let rim = smoothstep(-1.0, -0.2, inside);
    put(
        px,
        GLASS,
        lit * low * rim * line(inside - 0.4 * u, 0.85 * u),
    );
    if inside < 0.0 {
        return;
    }
    let thick = 0.03 * g.rx + 1.2 * u;
    let second = 0.32 * lit * line(inside - thick, 0.7 * u);
    let turning = (0.045 + 0.10 * key + 0.05 * back) * (-inside / (0.07 * g.rx)).exp();
    put(px, [0.5, 0.74, 1.0], (second + turning) * low * clear);
    // A breath of blue over the snow, gone by the middle of the dome.
    let air = 0.05 * (-(up.max(0.0)) / (0.3 * g.tall)).exp();
    put(px, [0.35, 0.55, 1.0], air * clear);
}

/// The two reflections: a window with four panes high on the left with a long thin line
/// outside it, and a line down the right.
fn shines(g: &DomeGeometry, x: f64, y: f64) -> (f64, f64) {
    use std::f64::consts::FRAC_PI_2;
    let up = g.floor_y - y;
    if up <= 0.0 {
        return (0.0, 0.0);
    }
    let sides = g.tall - g.cap;
    let across = (x - g.cx) / g.rx;
    // How far out toward the glass, and how far round from the top.
    let (out, round) = if up > sides {
        let high = (up - sides) / g.cap;
        (across.hypot(high), across.abs().atan2(high))
    } else {
        let wide = g.half_width(up / g.tall);
        (across.abs() / wide, FRAC_PI_2 + (sides - up) / g.rx)
    };
    let hair = g.unit / g.rx;
    if across < 0.0 {
        let panes = band(out, 0.64, 0.84, 0.025) * band(round, 0.5, 1.16, 0.05);
        let bars = (1.0 - line(out - 0.735, 0.011 + 0.5 * hair))
            * (1.0 - line(round - 0.81, 0.02 + 0.8 * hair));
        let fade = 0.5 - 0.27 * smoothstep(0.5, 1.2, round);
        let tail = line(out - 0.915, 0.013 + 0.5 * hair)
            * smoothstep(0.25, 0.8, round)
            * (1.0 - smoothstep(1.3, 2.25, round));
        (panes * bars * fade + 0.34 * tail, 0.0)
    } else {
        let long = line(out - 0.89, 0.018 + 0.5 * hair)
            * smoothstep(0.95, 1.45, round)
            * (1.0 - smoothstep(1.6, 2.4, round));
        (0.0, 0.3 * long)
    }
}

/// The wooden foot under the glass: a low round step, lit from the left, dim enough not to
/// glare off a table.
fn foot(px: &mut Rgb, g: &DomeGeometry, x: f64, y: f64, seen: f64) {
    let half = g.floor_half() * 1.075;
    let across = (x - g.cx) / half;
    if across.abs() >= 1.0 {
        return;
    }
    let bow = (1.0 - across * across).sqrt();
    let front = g.floor_y + g.depth * 1.06 * bow;
    let below = y - front;
    let edge = smoothstep(1.0, 0.985, across.abs());
    // The top of the step, showing as a thin ring round the glass.
    let ring = if below < 0.0 && y > g.floor_y - g.depth * bow {
        let rim = -g.inside(x, y);
        band(rim, 0.0, g.unit * 4.0, 0.8) * 0.16
    } else {
        0.0
    };
    let body = (below + 0.5).clamp(0.0, 1.0) * (g.foot_h - below + 0.5).clamp(0.0, 1.0);
    let round = 0.34 + 0.66 * line(across + 0.36, 0.42);
    let down = (below / g.foot_h).clamp(0.0, 1.0);
    let lip = line(below - 0.6 * g.unit, 0.8 * g.unit);
    // Faint rings of the grain.
    let grain = 0.92 + 0.08 * (across * 23.0 + (down * 5.0).sin() * 1.3).sin();
    let wood = body * round * ((0.3 - 0.17 * down) * grain + 0.3 * lip);
    put(px, WOOD, (wood + ring * round) * edge * seen);
}

/// The colour of a kind of flake.
fn color_of(f: &Flake) -> Rgb {
    match f.kind {
        DomeParticleKind::Snow => [0.88, 0.95, 1.0],
        DomeParticleKind::Gold => [1.0, 0.70, 0.22],
        DomeParticleKind::Petals if f.size > 1.0 => [1.0, 0.72, 0.82],
        DomeParticleKind::Petals => [1.0, 0.46, 0.62],
        DomeParticleKind::Ash if is_ember(f) => [1.0, 0.36, 0.10],
        DomeParticleKind::Ash => [0.50, 0.48, 0.47],
    }
}

/// One in six flakes of ash still glows.
fn is_ember(f: &Flake) -> bool {
    f.phase < std::f64::consts::TAU / 6.0
}

/// The colour a drift is on its lit side and in its shade, from what lies in it. Petals and
/// gold lie as petals and glints, over a dimmer bed.
fn drift_colors(d: &Drift) -> (Rgb, Rgb) {
    const LIT: [Rgb; 4] = [
        [0.62, 0.69, 0.76],
        [0.46, 0.30, 0.09],
        [0.36, 0.18, 0.24],
        [0.24, 0.23, 0.23],
    ];
    const SHADE: [Rgb; 4] = [
        [0.17, 0.26, 0.42],
        [0.16, 0.08, 0.02],
        [0.13, 0.05, 0.09],
        [0.07, 0.06, 0.07],
    ];
    let mixed = |from: &[Rgb; 4]| {
        std::array::from_fn(|c| {
            (0..4)
                .map(|k| from[k][c] * d.mix[k] as f32)
                .sum::<f32>()
                .min(1.0)
        })
    };
    (mixed(&LIT), mixed(&SHADE))
}

impl SnowDomeSim {
    /// Draws the dome into `out`. Outside the glass and its foot every pixel is black with no
    /// light in it.
    pub fn render(&mut self, out: &mut Rgba) {
        let mut canvas = std::mem::take(&mut self.canvas);
        canvas.clear();
        canvas.extend_from_slice(&self.glass.still);
        self.light_glass(&mut canvas);
        self.light_floor(&mut canvas);
        self.light_cap(&mut canvas);
        for f in &self.flakes {
            self.light_flake(&mut canvas, f);
        }
        self.light_glint(&mut canvas);
        self.finish(&mut canvas, out);
        self.canvas = canvas;
    }

    /// The reflections, breathing a little as if a light in the room moved.
    fn light_glass(&self, canvas: &mut [Rgb]) {
        let t = self.time;
        let window = 1.0 + 0.10 * (t * 0.37).sin() as f32;
        let streak = 1.0 + 0.16 * (t * 0.29 + 1.4).sin() as f32;
        let shine = self.glass.window.iter().zip(&self.glass.streak);
        for (px, (w, s)) in canvas.iter_mut().zip(shine) {
            let much = w * window + s * streak;
            if much > 0.0 {
                px[0] += 0.86 * much;
                px[1] += 0.95 * much;
                px[2] += much;
            }
        }
    }

    /// The snow on the floor: a round bed seen from a little above, heaped up at the back and
    /// lying in front of the object's foot.
    fn light_floor(&self, canvas: &mut [Rgb]) {
        let g = &self.geom;
        let b = g.bounds;
        let half = g.floor_half();
        let (lit, shade) = drift_colors(&self.floor);
        let most = (0.085 * g.tall).min(0.16 * g.rx).min(26.0 * g.unit);
        for col in 0..b.w {
            let u = ((b.x + col) as f64 + 0.5 - g.cx) / half;
            if u.abs() >= 0.995 {
                continue;
            }
            let bow = (1.0 - u * u).sqrt();
            let deep = self.floor.at(u);
            if deep < 0.01 {
                continue;
            }
            let lumps = 0.85 + 0.15 * (u * 9.0 + 0.7).sin() * (u * 4.3 - 0.4).cos();
            let curve = f64::from(DomeShape::settled_snow_height(u as f32, deep as f32));
            if curve < 0.005 {
                continue;
            }
            let high = most * lumps * curve;
            let back = g.floor_y - g.depth * bow - high;
            let front = g.floor_y + g.depth * bow;
            // What lies in front of the object hides its foot a little.
            let near = g.floor_y + g.depth * bow * 0.35 - high * 0.45;
            let covers = smoothstep(0.0, 0.3, curve);
            // Lit from the left: the far side of each heap is in shade.
            let lean = self.floor.at(u + 0.06) - self.floor.at(u - 0.06);
            let turned = (0.92 + 1.1 * lean - 0.2 * u).clamp(0.5, 1.2);
            for row in rows(back, front, b.y, b.h) {
                let i = row * b.w + col;
                let y = (b.y + row) as f64 + 0.5;
                let on_object = f64::from(g.covered[i]);
                let top = back + (near - back) * on_object;
                let edge = (y - top + 0.5).clamp(0.0, 1.0) * (front - y + 0.5).clamp(0.0, 1.0);
                let down = ((y - top) / (front - top).max(1.0)).clamp(0.0, 1.0);
                let much = edge * covers * f64::from(self.glass.within[i]);
                let bright = turned * (1.0 - down).powf(1.4);
                put(&mut canvas[i], lit, much * bright);
                put(
                    &mut canvas[i],
                    shade,
                    much * (0.55 + 0.45 * down * (1.0 - down) * 4.0),
                );
            }
        }
    }

    /// The snow on the object's own top edge: a round cap that hangs over the rim a little.
    fn light_cap(&self, canvas: &mut [Rgb]) {
        let g = &self.geom;
        let b = g.bounds;
        let [min_x, max_x, min_y, max_y] = g.object;
        let wide = max_x - min_x;
        let (lit, shade) = drift_colors(&self.object);
        let most = (0.12 * wide)
            .min(0.16 * (max_y - min_y))
            .min(0.13 * g.rx)
            .min(22.0 * g.unit);
        for col in 0..b.w {
            let x = (b.x + col) as f64 + 0.5;
            let Some(top) = g.top_y_at(x) else {
                continue;
            };
            let place = (x - min_x) / wide;
            let round = (1.0 - (2.0 * place - 1.0).abs().powf(3.0)).max(0.0).sqrt();
            let deep = self.object.at((x - g.cx) / g.rx) * round * holds_snow(g, x);
            if deep < 0.02 {
                continue;
            }
            let lumps = 0.88 + 0.12 * (place * 13.0 + 1.1).sin() * (place * 5.0).cos();
            let high = most * deep * lumps;
            // It hangs over the rim in soft tongues.
            let hang =
                most * deep * (0.24 + 0.2 * (place * 21.0).sin() * (place * 8.0 + 2.0).sin());
            let (from, to) = (top - high, top + hang.max(0.5));
            for row in rows(from, to, b.y, b.h) {
                let i = row * b.w + col;
                let y = (b.y + row) as f64 + 0.5;
                let edge = (y - from + 0.5).clamp(0.0, 1.0) * (to - y + 0.5).clamp(0.0, 1.0);
                let down = ((y - from) / (to - from).max(1.0)).clamp(0.0, 1.0);
                let much = edge * smoothstep(0.02, 0.2, deep) * f64::from(self.glass.within[i]);
                let bright = (1.08 - 0.3 * place) * (1.0 - 0.75 * down * down);
                // The snow hides the glass behind it.
                for c in &mut canvas[i] {
                    *c *= 1.0 - 0.8 * much as f32;
                }
                put(&mut canvas[i], lit, much * bright);
                put(&mut canvas[i], shade, much * (0.3 + 0.7 * down));
            }
        }
    }

    /// How bright a flake is for its age: it comes and goes softly, also when it turns.
    fn shown(&self, f: &Flake) -> f64 {
        let come = smoothstep(0.0, SHOWS, self.time - f.shown_at);
        let go = f
            .turns_at
            .map_or(1.0, |at| smoothstep(0.0, TURNS, at - self.time));
        come * go
    }

    /// Where a flake at rest is drawn: on top of the drift it lies in.
    fn lies_at(&self, f: &Flake) -> Option<[f64; 2]> {
        let g = &self.geom;
        let at = g.seen_at(f.u, f.z, 0.0);
        if f.place == Place::Floor {
            let u = ((at.x - g.cx) / g.floor_half()).clamp(-1.0, 1.0);
            let bow = (1.0 - u * u).sqrt();
            let curve = f64::from(DomeShape::settled_snow_height(
                u as f32,
                self.floor.at(u) as f32,
            ));
            let high = (0.085 * g.tall).min(0.16 * g.rx) * curve;
            let y = g.floor_y + g.depth * bow * 0.8 * f.z;
            return Some([at.x, y - high * (0.45 - 0.4 * f.z)]);
        }
        let x = g.seen_at(f.u, 0.0, 0.0).x;
        let top = g.top_y_at(x)?;
        let high = (0.09 * g.rx).min(16.0 * g.unit) * self.object.at((x - g.cx) / g.rx);
        Some([x, top - high * hash01(f.phase.to_bits(), 7)])
    }

    fn light_flake(&self, canvas: &mut [Rgb], f: &Flake) {
        let g = &self.geom;
        let shown = self.shown(f);
        let air = f.place == Place::Air;
        if shown <= 0.01 || (!air && !lies_apart(f)) {
            return;
        }
        let near = 0.5 * (f.z + 1.0);
        let at = if air {
            let p = g.seen_at(f.u, f.z, f.v);
            [p.x, p.y]
        } else if let Some(at) = self.lies_at(f) {
            at
        } else {
            return;
        };
        let base = (0.0165 * g.rx).clamp(0.75 * g.unit, 2.1 * g.unit);
        let grow = if air { 0.6 + 1.25 * near * near } else { 0.8 };
        let kind = if f.kind == DomeParticleKind::Petals {
            1.55
        } else {
            1.0
        };
        let r = base * grow * f.size * kind;
        // Near flakes are out of focus: wider at the edge and no brighter for being larger.
        let soft = 0.55 + if air { 0.55 * near * near } else { 0.1 };
        let mut much = shown * self.glints(f) * if air { 0.42 + 0.5 * near.sqrt() } else { 0.55 };
        if air && near > 0.6 {
            much *= 1.0 - 0.45 * (near - 0.6) / 0.4;
        }
        let trail = if air && !self.calm {
            [-f.speed[0] * g.rx / 50.0, f.speed[2] * g.tall / 50.0]
        } else {
            [0.0; 2]
        };
        let shape = Shape {
            at,
            trail,
            r,
            soft,
            petal: (f.kind == DomeParticleKind::Petals).then(|| {
                let turn = f.phase + if air { self.time * f.spin } else { 0.0 };
                let tilt = 0.35 + 0.5 * (turn * 0.8 + f.phase).sin().abs();
                [turn.cos(), turn.sin(), tilt]
            }),
        };
        let behind = air && f.z < 0.0;
        self.stamp(canvas, &shape, color_of(f), much, behind);
    }

    /// How a flake catches the light as it turns.
    fn glints(&self, f: &Flake) -> f64 {
        let air = f.place == Place::Air;
        let turn = self.time * (0.9 + f.spin.abs()) + f.phase * 3.0;
        let wave = 0.5 + 0.5 * turn.sin();
        let (still, more) = match f.kind {
            DomeParticleKind::Gold if air => (0.4, 1.3 * wave.powi(6)),
            DomeParticleKind::Gold => (0.25, 1.1 * wave.powi(10)),
            DomeParticleKind::Ash if is_ember(f) => (0.65, 0.5 * wave),
            DomeParticleKind::Snow if !air => (0.0, 0.8 * wave.powi(12)),
            DomeParticleKind::Petals if !air => (0.75, 0.0),
            _ => (0.85, 0.15 * wave),
        };
        if self.calm {
            still + 0.3 * more.min(0.5)
        } else {
            still + more
        }
    }

    /// Adds one soft shape of light, inside the glass and, when it is `behind`, not on the
    /// object.
    fn stamp(&self, canvas: &mut [Rgb], s: &Shape, color: Rgb, much: f64, behind: bool) {
        let g = &self.geom;
        let b = g.bounds;
        let long = s.trail[0].hypot(s.trail[1]);
        let hold = if long > 6.0 * s.r {
            6.0 * s.r / long
        } else {
            1.0
        };
        let trail = [s.trail[0] * hold, s.trail[1] * hold];
        // The same light over a longer way is fainter.
        let much = much / (1.0 + 0.22 * long * hold / s.r);
        // A dot smaller than a pixel is a pixel, fainter.
        let r = s.r.max(0.8);
        let much = (much * (s.r / r).powi(2)) as f32;
        let reach = r * (1.0 + s.soft) + 0.5;
        let across = rows(
            s.at[0].min(s.at[0] + trail[0]) - reach,
            s.at[0].max(s.at[0] + trail[0]) + reach,
            b.x,
            b.w,
        );
        let down = rows(
            s.at[1].min(s.at[1] + trail[1]) - reach,
            s.at[1].max(s.at[1] + trail[1]) + reach,
            b.y,
            b.h,
        );
        let len2 = (trail[0] * trail[0] + trail[1] * trail[1]).max(1e-9);
        for row in down {
            let y = (b.y + row) as f64 + 0.5 - s.at[1];
            for col in across.clone() {
                let i = row * b.w + col;
                let mut seen = self.glass.within[i];
                if behind {
                    seen *= 1.0 - g.covered[i];
                }
                if seen <= 0.0 {
                    continue;
                }
                let x = (b.x + col) as f64 + 0.5 - s.at[0];
                let along = ((x * trail[0] + y * trail[1]) / len2).clamp(0.0, 1.0);
                let (dx, dy) = (x - trail[0] * along, y - trail[1] * along);
                let away = if let Some([cos, sin, tilt]) = s.petal {
                    let long = (dx * cos + dy * sin) / r;
                    let wide = (dy * cos - dx * sin) / (r * tilt);
                    long.hypot(wide)
                } else {
                    dx.hypot(dy) / r
                };
                let light = smoothstep(1.0 + s.soft, 1.0 - s.soft, away) as f32;
                if light > 0.0 {
                    let k = light * much * seen;
                    for (p, c) in canvas[i].iter_mut().zip(color) {
                        *p += c * k;
                    }
                }
            }
        }
    }

    /// Now and then a small star of light opens and closes somewhere on the lit rim.
    fn light_glint(&self, canvas: &mut [Rgb]) {
        if self.calm {
            return;
        }
        let turn = (self.time / GLINTS_EVERY).floor();
        let into = self.time - turn * GLINTS_EVERY;
        if into > GLINT_LASTS {
            return;
        }
        let g = &self.geom;
        let b = g.bounds;
        let open = (std::f64::consts::PI * into / GLINT_LASTS).sin().powi(2);
        let round = 0.35 + 0.75 * hash01(turn as u64, 0x61);
        let (sin, cos) = round.sin_cos();
        let at = [
            g.cx - g.rx * sin * 0.985,
            g.floor_y - (g.tall - g.cap) - g.cap * cos * 0.985,
        ];
        let long = (0.13 * g.rx).clamp(5.0 * g.unit, 16.0 * g.unit) * (0.6 + 0.4 * open);
        let thin = 0.75 * g.unit;
        for row in rows(at[1] - long, at[1] + long, b.y, b.h) {
            let dy = ((b.y + row) as f64 + 0.5 - at[1]).abs();
            for col in rows(at[0] - long, at[0] + long, b.x, b.w) {
                let i = row * b.w + col;
                let seen = f64::from(self.glass.within[i]);
                let dx = ((b.x + col) as f64 + 0.5 - at[0]).abs();
                let ray = |a: f64, c: f64| {
                    let left = (1.0 - a / long).max(0.0);
                    left * left * line(c, thin * (0.4 + 0.6 * left))
                };
                let star = ray(dx, dy).max(ray(dy, dx)) + 0.5 * line(dx.hypot(dy), 0.16 * long);
                put(&mut canvas[i], [0.9, 0.97, 1.0], star * open * seen);
            }
        }
    }

    /// Bends what is too bright toward [`MAX_DOME_BRIGHTNESS`], holds the whole dome to
    /// [`MOST_LIGHT`], keeps the outer 1-pixel border dark, and writes it out: colour at full,
    /// with how much of it there is in the alpha.
    pub(super) fn finish(&self, canvas: &mut [Rgb], out: &mut Rgba) {
        let g = &self.geom;
        let b = g.bounds;
        let mut all = 0.0f32;
        let room = (MAX_DOME_BRIGHTNESS - KNEE).max(1e-4);
        for px in canvas.iter_mut() {
            for c in px.iter_mut() {
                *c = if c.is_finite() {
                    c.clamp(0.0, 1e6)
                } else {
                    0.0
                };
            }
            let top = px[0].max(px[1]).max(px[2]);
            if top > KNEE {
                let bent = KNEE + room * (1.0 - (-(top - KNEE) / room).exp());
                let scale = (bent / top).min(MAX_DOME_BRIGHTNESS / top);
                for c in px.iter_mut() {
                    *c *= scale;
                }
            }
            all += px[0].max(px[1]).max(px[2]);
        }
        let mean = all / (g.width as f32 * g.height as f32).max(1.0);
        let hold = if !mean.is_finite() {
            0.0
        } else if mean > MOST_LIGHT {
            MOST_LIGHT / mean
        } else {
            1.0
        };
        let stride = g.width as usize * 4;
        out.width = g.width;
        out.height = g.height;
        out.data.clear();
        out.data.resize(stride * g.height as usize, 0);
        for (row, from) in canvas.chunks_exact(b.w).enumerate() {
            let y = b.y + row;
            if y == 0 || y + 1 >= g.height as usize {
                continue;
            }
            let start = y * stride + b.x * 4;
            let to = &mut out.data[start..start + b.w * 4];
            for (col, (px, c)) in to.chunks_exact_mut(4).zip(from).enumerate() {
                let x = b.x + col;
                if x == 0 || x + 1 >= g.width as usize {
                    continue;
                }
                let top = c[0].max(c[1]).max(c[2]);
                let alpha = (top * hold * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                if alpha == 0 || top <= 0.0 {
                    continue;
                }
                for (p, ch) in px.iter_mut().zip(c) {
                    *p = (ch / top * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                }
                px[3] = alpha;
            }
        }
    }
}

/// Which flakes at rest are drawn by themselves: every petal, most of the gold, a few of the
/// others for a glitter on the snow.
fn lies_apart(f: &Flake) -> bool {
    let share = match f.kind {
        DomeParticleKind::Petals => 1.0,
        DomeParticleKind::Gold => 0.8,
        DomeParticleKind::Snow => 0.3,
        DomeParticleKind::Ash => 0.25,
    };
    hash01(f.phase.to_bits(), 3) < share
}

/// One flake's shape on the picture.
struct Shape {
    at: [f64; 2],
    /// Where it was a moment ago, from `at`.
    trail: [f64; 2],
    r: f64,
    /// How soft its edge is, as a share of `r`.
    soft: f64,
    /// For a petal: which way it lies (cosine and sine) and how thin it looks.
    petal: Option<[f64; 3]>,
}

/// The rows (or columns) of a box that begins at `first` and has `count`, from `lo` to `hi`.
fn rows(lo: f64, hi: f64, first: usize, count: usize) -> std::ops::Range<usize> {
    let hold = |v: f64| (v - first as f64).clamp(0.0, count as f64) as usize;
    let from = hold(lo.floor());
    from..hold(hi.ceil() + 1.0).max(from)
}

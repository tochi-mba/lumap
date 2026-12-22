//! How a Last Light looks: worked out in linear light, in units of the picture's shorter side
//! so that round things are round on any surface, and dithered on the way to bytes so that a
//! slow fade shows no bands. Black is exactly black.

use super::plan::LastLightMoment;
use super::smoothstep;
use std::sync::OnceLock;

/// 2700 K, the last of the sun at the light line, in linear light.
const GOLD: [f32; 3] = [1.0, 0.417, 0.100];
/// What the gold turns to as the sunset ends.
const EMBER: [f32; 3] = [1.0, 0.23, 0.030];
/// The sky over the gold.
const ROSE: [f32; 3] = [1.0, 0.15, 0.10];
/// The top of the sky.
const DEEP_BLUE: [f32; 3] = [0.02, 0.03, 0.12];
/// The amber of the night glow and of a Path Light: no blue at all.
const AMBER: [f32; 3] = [1.0, 0.28, 0.0];

/// How bright the day's wash, the gold, the rose and the pools of light on ledges are.
const DAY_LEVEL: f32 = 0.45;
const GOLD_LEVEL: f32 = 0.62;
const ROSE_LEVEL: f32 = 0.40;
const POOL_LEVEL: f32 = 0.60;
/// The share of the sunset in which the day's wash turns to gold.
const DAY_TO_GOLD: f32 = 0.15;
/// How dim the light that is left has become when it goes, as a share of the picture's range.
const DIMMEST: f32 = 0.70;
/// How soft the light line is, as a share of the picture's height.
const LINE_SOFT: f32 = 0.34;
/// When the plain wall is dark, with ledges to hold the rest of the light.
const WALL_DARK_WITH_LEDGES: f32 = 0.62;
/// The most ledges that hold light: the longest ones.
const MOST_LEDGES: usize = 24;
/// How far the light of a ledge reaches, and how far it stays strong.
const POOL_REACH: f32 = 0.42;
const POOL_CORE: f32 = 0.10;
/// How far the night glow reaches.
const NIGHT_GLOW_RADIUS: f32 = 0.20;

/// How finely the curve from light to bytes is kept.
const CURVE_STEPS: f32 = 2048.0;

/// What the room's night (Evening wind-down and the Path Light) does to the picture after it is
/// drawn, so that nothing is dimmed twice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NightOver {
    /// What the picture is multiplied by afterwards (`1.0`: nothing).
    pub dims_to: f32,
    /// How bright a Path Light is on the wall now (`0.0`: none).
    pub path_light: f32,
}

impl Default for NightOver {
    fn default() -> Self {
        Self {
            dims_to: 1.0,
            path_light: 0.0,
        }
    }
}

impl NightOver {
    /// What to draw for a brightness of `own` on the wall, both as shares of the picture's
    /// range: the wall shows the dimmer of `own` and the night's, never one times the other.
    fn to_draw(self, own: f32) -> f32 {
        (own / self.dims_to.clamp(0.01, 1.0)).min(1.0)
    }
}

/// A ledge of the scan, in the picture's `[0, 1]^2`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LedgeSpan {
    /// One end.
    pub a: [f32; 2],
    /// The other end.
    pub b: [f32; 2],
    /// How sure the scan is of it (`0..=1`).
    pub score: f32,
}

/// What a Last Light knows of the wall it is on; nothing at all is a plain wall.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LastLightScan {
    /// The ledges, which hold the last light.
    pub ledges: Vec<LedgeSpan>,
    /// How far things stand off the wall, `(width, height, data in 0..=1)`.
    pub relief: Option<(u32, u32, Vec<f32>)>,
}

impl LastLightScan {
    /// A wall that was not scanned.
    #[must_use]
    pub fn plain() -> Self {
        Self::default()
    }

    /// How far the wall stands out at `[nx, ny]` (`0.0..=1.0`).
    #[must_use]
    pub fn sample_relief(&self, nx: f32, ny: f32) -> f32 {
        let Some((w, h, data)) = &self.relief else {
            return 0.0;
        };
        if *w == 0 || *h == 0 || data.len() != (*w as usize) * (*h as usize) {
            return 0.0;
        }
        // Between its points: the grid is coarse and its steps would show.
        let (fx, fy) = (
            nx.clamp(0.0, 1.0) * (*w as f32 - 1.0),
            ny.clamp(0.0, 1.0) * (*h as f32 - 1.0),
        );
        let (x0, y0) = (fx as usize, fy as usize);
        let at = |x: usize, y: usize| {
            let (x, y) = (x.min(*w as usize - 1), y.min(*h as usize - 1));
            data[y * (*w as usize) + x].clamp(0.0, 1.0)
        };
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let row = |y: usize| at(x0, y) + (at(x0 + 1, y) - at(x0, y)) * tx;
        row(y0) + (row(y0 + 1) - row(y0)) * ty
    }

    /// Draws `moment` as RGBA8, `width` by `height`, for a surface of that shape.
    #[must_use]
    pub fn render_rgba(&self, moment: &LastLightMoment, width: u32, height: u32) -> Vec<u8> {
        let (w, h) = (width.max(1), height.max(1));
        let short = w.min(h) as f32;
        let view = View::new(self, moment, [w as f32 / short, h as f32 / short]);
        let curve = curve();
        let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
        for y in 0..h {
            for x in 0..w {
                let at = [(x as f32 + 0.5) / short, (y as f32 + 0.5) / short];
                let light = view.light(at);
                let grain = grain(x, y);
                rgba.extend(light.map(|v| byte(curve, v, grain)));
                rgba.push(255);
            }
        }
        rgba
    }
}

/// A ledge as it is drawn now.
struct Pool {
    a: [f32; 2],
    b: [f32; 2],
    level: f32,
}

/// Everything about a picture that is the same for all of it.
struct View<'a> {
    scan: &'a LastLightScan,
    /// The picture's size in units of its shorter side.
    size: [f32; 2],
    day: [f32; 3],
    /// How much of the picture is the sunset's.
    sunset: f32,
    /// How high the light line is, as a share of the height.
    line: f32,
    gold: [f32; 3],
    pools: Vec<Pool>,
    glow: [f32; 3],
    glow_at: [f32; 2],
    path: [f32; 3],
}

impl<'a> View<'a> {
    fn new(scan: &'a LastLightScan, moment: &LastLightMoment, size: [f32; 2]) -> Self {
        let dark = moment.progress.clamp(0.0, 1.0);
        let over = moment.over;
        let day_share = 1.0 - smoothstep(dark / DAY_TO_GOLD);
        // Without ledges the plain wall keeps its light to the end.
        let ledges = !scan.ledges.is_empty();
        let wall_dark = if ledges { WALL_DARK_WITH_LEDGES } else { 1.0 };
        let climb = (dark / wall_dark).clamp(0.0, 1.0);
        let top = 0.90;
        let line = -LINE_SOFT + climb * (top + LINE_SOFT);
        let last = 1.0 - smoothstep((climb - 0.88) / 0.12);
        let level = light_of(over.to_draw(1.0 - (1.0 - DIMMEST) * dark));
        let mut held: Vec<&LedgeSpan> = scan.ledges.iter().collect();
        let long = |l: &LedgeSpan| (l.b[0] - l.a[0]).hypot(l.b[1] - l.a[1]);
        held.sort_by(|a, b| long(b).total_cmp(&long(a)));
        held.truncate(MOST_LEDGES);
        let pools = held
            .into_iter()
            .filter_map(|l| {
                let high = 1.0 - ((l.a[1] + l.b[1]) * 0.5).clamp(0.0, 1.0);
                // It shows as the line comes near, and lets go in its turn, the highest last.
                let comes = smoothstep((line - high + 0.35) / 0.35);
                let gone = 0.72 + 0.28 * high;
                let holds = 1.0 - smoothstep((dark - gone + 0.24) / 0.24);
                let sure = 0.6 + 0.4 * l.score.clamp(0.0, 1.0);
                let level = POOL_LEVEL * level * sure * comes * holds;
                let units = |p: [f32; 2]| [p[0] * size[0], p[1] * size[1]];
                (level > 1e-5).then(|| Pool {
                    a: units(l.a),
                    b: units(l.b),
                    level,
                })
            })
            .collect();
        let glow = light_of(over.to_draw(moment.night_glow_level.clamp(0.0, 0.15)))
            * smoothstep((dark - 0.6) / 0.4);
        let glow = if moment.night_glow_level > 1e-4 {
            glow
        } else {
            0.0
        };
        let path = if over.path_light > 1e-4 {
            light_of(over.to_draw(over.path_light))
        } else {
            0.0
        };
        // The whole of the glow is on the surface, wherever it was put.
        let glow_at = [0, 1].map(|k| {
            (moment.night_glow_pos[k] * size[k])
                .clamp(NIGHT_GLOW_RADIUS, size[k] - NIGHT_GLOW_RADIUS)
        });
        Self {
            scan,
            size,
            day: moment.day_rgb.map(|v| v * DAY_LEVEL * day_share),
            sunset: (1.0 - day_share) * level * last,
            line,
            gold: mix(GOLD, EMBER, smoothstep(dark)),
            pools,
            glow: AMBER.map(|v| v * glow),
            glow_at,
            path: AMBER.map(|v| v * path),
        }
    }

    /// The linear light at `at`, in units of the shorter side.
    fn light(&self, at: [f32; 2]) -> [f32; 3] {
        let mut sum = [0.0f32; 3];
        let mut add = |rgb: [f32; 3], by: f32| {
            for (s, v) in sum.iter_mut().zip(rgb) {
                *s += v * by;
            }
        };
        if self.day[0] > 0.0 {
            add(self.day, self.oval(at, false));
        }
        if self.sunset > 0.0 {
            let up = 1.0 - at[1] / self.size[1];
            let stands_out = if self.scan.relief.is_some() {
                self.scan
                    .sample_relief(at[0] / self.size[0], at[1] / self.size[1])
            } else {
                0.0
            };
            let over = up + stands_out * 0.05 - self.line;
            let line = smoothstep(over / LINE_SOFT);
            let lit = line * line * self.oval(at, true);
            if lit > 0.0 {
                add(self.sky(over), lit * self.sunset);
            }
        }
        if !self.pools.is_empty() {
            let (warmth, held) = self.pools_at(at);
            if held > 0.0 {
                add(mix(EMBER, self.gold, warmth), held * self.off_the_edges(at));
            }
        }
        if self.glow[0] > 0.0 {
            let d = (at[0] - self.glow_at[0]).hypot(at[1] - self.glow_at[1]);
            let near = fall_off(d / NIGHT_GLOW_RADIUS);
            add(self.glow, near * near.sqrt());
        }
        if self.path[0] > 0.0 {
            add(self.path, self.oval(at, false));
        }
        sum
    }

    /// The colour of the sky `over` the light line, in shares of the height.
    fn sky(&self, over: f32) -> [f32; 3] {
        let gold = self.gold.map(|v| v * GOLD_LEVEL);
        let rose = ROSE.map(|v| v * ROSE_LEVEL);
        let low = mix(gold, rose, smoothstep((over - 0.05) / 0.38));
        mix(low, DEEP_BLUE, smoothstep((over - 0.28) / 0.60))
    }

    /// 1 in the middle, falling softly to 0 before the picture's edges, with no corner to it.
    /// A `tall` one keeps its light almost to the top and the bottom.
    fn oval(&self, at: [f32; 2], tall: bool) -> f32 {
        let x = (2.0 * at[0] / self.size[0] - 1.0).abs();
        let y = (2.0 * at[1] / self.size[1] - 1.0).abs();
        let y3 = y * y * y;
        let out = x * x * x + if tall { y3 * y3 } else { y3 };
        let rest = (1.0 - out).max(0.0);
        rest * rest * if tall { 1.0 } else { rest }
    }

    /// 1 but close to the picture's edges, where it falls softly to 0.
    fn off_the_edges(&self, at: [f32; 2]) -> f32 {
        let near = |v: f32, size: f32| smoothstep(v.min(size - v) / 0.24);
        let inside = near(at[0], self.size[0]) * near(at[1], self.size[1]);
        inside * inside
    }

    /// How near the brightest ledge is (1 on it), and the light of all of them.
    fn pools_at(&self, at: [f32; 2]) -> (f32, f32) {
        let (mut nearest, mut unlit) = (0.0f32, 1.0f32);
        for pool in &self.pools {
            let (d, along) = above_ledge(at, pool);
            if d < POOL_REACH {
                // Brightest in the middle of the ledge: a pool of light, not a bar.
                let along = smoothstep((2.0 * along - 1.0).abs());
                let near = (1.0 - 0.65 * along) / (1.0 + (d / POOL_CORE).powi(2))
                    * fall_off(d / POOL_REACH);
                nearest = nearest.max(near);
                unlit *= 1.0 - near * pool.level;
            }
        }
        (nearest.sqrt(), 1.0 - unlit)
    }
}

/// How far `p` is from the ledge, farther below it, where its own shadow is; and how far along
/// it is (`0.0..=1.0`).
fn above_ledge(p: [f32; 2], pool: &Pool) -> (f32, f32) {
    let (dx, dy) = (pool.b[0] - pool.a[0], pool.b[1] - pool.a[1]);
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq <= 1e-8 {
        0.0
    } else {
        (((p[0] - pool.a[0]) * dx + (p[1] - pool.a[1]) * dy) / len_sq).clamp(0.0, 1.0)
    };
    let away = [p[0] - pool.a[0] - dx * t, p[1] - pool.a[1] - dy * t];
    let down = if away[1] > 0.0 {
        away[1] * 1.7
    } else {
        away[1]
    };
    (away[0].hypot(down), t)
}

/// 1 in the middle, 0 from `r` 1 on, level at both ends.
fn fall_off(r: f32) -> f32 {
    let rest = (1.0 - r * r).max(0.0);
    rest * rest
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// The light of a share of the picture's range (sRGB to linear).
fn light_of(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// What light is as a share of a byte's range, for the square root of the light: the curve is
/// read from here because working it out for every pixel is most of the work of a picture.
fn curve() -> &'static [f32] {
    static CURVE: OnceLock<Vec<f32>> = OnceLock::new();
    CURVE.get_or_init(|| {
        let encoded = |i: u16| {
            let v = (f32::from(i) / CURVE_STEPS).powi(2);
            if v <= 0.003_130_8 {
                v * 12.92
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            }
        };
        (0..=CURVE_STEPS as u16 + 1).map(encoded).collect()
    })
}

/// Linear light as a byte of the picture; `grain` (`0.0..1.0`) decides which way what is
/// between two bytes goes. Nothing at all stays 0.
fn byte(curve: &[f32], light: f32, grain: f32) -> u8 {
    if light <= 0.0 {
        return 0;
    }
    let at = light.min(1.0).sqrt() * CURVE_STEPS;
    let (i, part) = (at as usize, at.fract());
    let encoded = curve[i] + (curve[i + 1] - curve[i]) * part;
    (encoded * 255.0 + grain).min(255.0) as u8
}

/// A fixed grain without a pattern the eye finds (interleaved gradient noise), `0.0..1.0`.
fn grain(x: u32, y: u32) -> f32 {
    (52.982_918 * (0.067_110_56 * x as f32 + 0.005_837_15 * y as f32).fract()).fract()
}

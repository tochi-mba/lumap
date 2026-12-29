//! The drawing of the new pets: eleven kinds built from solid shapes that lie in front of each
//! other, lit from one side, with a pool of light where they stand.
//!
//! `motion` says how a pet holds itself, `kinds` (with `four`, `face` and `wear`) builds it out
//! of `shapes`, `light` colours it and this file puts it in the picture. Only the pet's own box
//! is worked out; everything else stays clear, which is black on a wall.

mod face;
mod four;
mod kinds;
mod light;
mod motion;
mod shapes;
mod wear;

use crate::Frame;
use light::{Dye, Part};
use lumap_core::pet::{PetBuild, PetConfig, PetKind, PetMade, PetMoment};
use motion::Bearing;
use shapes::{join, melted, mix, scale, step, Hit, Solid, V3};

/// How many body units high a pet stands, ears and all: what the size setting is measured by.
const TALL: f32 = 2.9;
/// How far its glow reaches, in body units.
const HALO: f32 = 0.55;
/// How far the light it stands in reaches, in the half widths the kinds give.
const POOL: f32 = 1.45;
/// How far round itself a part darkens what lies behind it, in body units.
const SHADE: f32 = 0.16;
/// Pixels worked out together: each block looks only at the parts that touch it.
const TILE: usize = 16;

/// A pet put together: its parts and lamps, and where it is off its place on the path.
pub(crate) struct Figure {
    parts: Vec<Part>,
    /// Small lights that shine around themselves: where, how far and in which colour.
    lamps: Vec<(V3, f32, V3)>,
    /// How far along the path and how high it is, in body units.
    shift: f32,
    lift: f32,
    /// Half the width of the light it stands in, and how bright that is.
    pool: [f32; 2],
    /// Where it is cut flat, above its lowest point, like a drop on a table; `None` it is not.
    cut: Option<f32>,
}

/// The picture a pet is drawn in.
struct Sheet {
    width: u32,
    height: u32,
    /// The pet's feet, one body unit in pixels, and the lean of its path.
    feet: [f32; 2],
    unit: f32,
    lean: (f32, f32),
}

impl Sheet {
    /// A pixel's place in body units, the feet at nought and up positive.
    fn world(&self, px: f32, py: f32) -> (f32, f32) {
        let (x, y) = (
            (px - self.feet[0]) / self.unit,
            (self.feet[1] - py) / self.unit,
        );
        let (s, c) = self.lean;
        (x * c + y * s, y * c - x * s)
    }
}

/// How steep a path may be before a pet stops leaning with it, in radians.
const LEAN: f64 = 0.6;

/// Draws `cfg`'s pet as it is at `moment` on a picture of this size. `t` is the frame clock.
pub fn draw(
    cfg: &PetConfig,
    build: &PetBuild,
    moment: &PetMoment,
    t: f64,
    (width, height): (u32, u32),
) -> Frame {
    let short = width.min(height) as f32;
    let share = if cfg.scale.is_finite() {
        cfg.scale.clamp(0.06, 0.5) as f32
    } else {
        0.3
    };
    let unit = share * short / TALL;
    let hold = Bearing::of(build.kind, moment, cfg.mood, t, share / TALL);
    let figure = kinds::build(build, &hold);
    let lean = (moment.slope.clamp(-LEAN, LEAN) as f32).sin_cos();
    let along = figure.shift * unit * moment.facing.signum() as f32;
    let up = moment.height as f32 * short;
    let sheet = Sheet {
        width,
        height,
        feet: [
            moment.at[0] as f32 * width as f32 + along * lean.1 - up * lean.0 * 0.3,
            moment.at[1] as f32 * height as f32 - along * lean.0 - up,
        ],
        unit,
        lean,
    };
    let ground = up / unit;
    paint(&sheet, build, figure, ground, cfg.color[3].clamp(0.0, 1.0))
}

/// The pet alone, in the middle of a small picture: for a tile or a button.
#[must_use]
pub fn portrait(cfg: &PetConfig, t: f64, width: u32, height: u32) -> Frame {
    let build = cfg.look.clone().unwrap_or_default().build(cfg.color);
    let still = PetConfig {
        pose: lumap_core::pet::PetPose::Idle,
        path: vec![[0.0, 0.9], [1.0, 0.9]],
        position: 0.5,
        ..cfg.clone()
    };
    let (width, height) = (width.clamp(16, 1024), height.clamp(16, 1024));
    let at = |t: f64| {
        let moment = still.moment(t, f64::from(width) / f64::from(height));
        kinds::build(
            &build,
            &Bearing::of(build.kind, &moment, cfg.mood, t, 0.86 / TALL),
        )
    };
    // As large as fits with everything it wears (hats, waving gills, and glow halo), measured
    // once so that it does not breathe in and out with the pet.
    let first = at(0.0);
    let [left, bottom, right, top] = first
        .parts
        .iter()
        .flat_map(|p| &p.solids)
        .fold([0.0; 4], |b, s| join(b, s.bounds()));
    let (w, h) = (width as f32, height as f32);
    let pad_x = 0.34;
    let pad_top = 0.28;
    let span_x = (right - left + pad_x * 2.0).max(0.1);
    let span_y = (top + first.lift - bottom.min(0.0) + pad_top).max(0.1);
    let unit = (w * 0.9 / span_x)
        .min(h * 0.84 / span_y)
        .min(w.min(h) * 1.05 / TALL);
    let figure = at(t);
    let sheet = Sheet {
        width,
        height,
        feet: [
            w * 0.5 - (left + right) * 0.5 * unit,
            h * 0.92 + bottom.min(0.0) * unit,
        ],
        unit,
        lean: (0.0, 1.0),
    };
    paint(&sheet, &build, figure, 0.0, cfg.color[3].clamp(0.0, 1.0))
}

/// The part of the picture that is worked out: left, top, width, height.
struct Window {
    left: usize,
    top: usize,
    wide: usize,
    high: usize,
}

impl Window {
    /// How far a pixel is from where the worked-out part ends, in pixels: the glow ends softly
    /// there, but not at the edge of the picture itself.
    fn margin(&self, sheet: &Sheet, x: usize, y: usize) -> f32 {
        let mut near = usize::MAX;
        if self.left > 0 {
            near = near.min(x);
        }
        if self.top > 0 {
            near = near.min(y);
        }
        if self.left + self.wide < sheet.width as usize {
            near = near.min(self.wide - 1 - x);
        }
        if self.top + self.high < sheet.height as usize {
            near = near.min(self.high - 1 - y);
        }
        near as f32
    }
}

fn window(sheet: &Sheet, bounds: [f32; 4], ground: f32, pool: f32) -> Window {
    let b = [
        bounds[0].min(-pool * POOL * 1.36) - HALO,
        bounds[1].min(-ground) - HALO,
        bounds[2].max(pool * POOL * 1.36) + HALO,
        bounds[3] + HALO,
    ];
    let (s, c) = sheet.lean;
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for (x, y) in [(b[0], b[1]), (b[2], b[1]), (b[0], b[3]), (b[2], b[3])] {
        let px = sheet.feet[0] + (x * c - y * s) * sheet.unit;
        let py = sheet.feet[1] - (y * c + x * s) * sheet.unit;
        lo = [lo[0].min(px), lo[1].min(py)];
        hi = [hi[0].max(px), hi[1].max(py)];
    }
    let fit = |v: f32, most: u32| v.clamp(0.0, most as f32) as usize;
    let (left, top) = (
        fit(lo[0].floor(), sheet.width),
        fit(lo[1].floor(), sheet.height),
    );
    Window {
        left,
        top,
        wide: fit(hi[0].ceil(), sheet.width).saturating_sub(left),
        high: fit(hi[1].ceil(), sheet.height).saturating_sub(top),
    }
}

fn paint(sheet: &Sheet, build: &PetBuild, figure: Figure, ground: f32, opacity: f32) -> Frame {
    let mut frame = Frame {
        width: sheet.width,
        height: sheet.height,
        rgba: vec![0; sheet.width as usize * sheet.height as usize * 4],
    };
    let figure = Figure {
        parts: figure
            .parts
            .into_iter()
            .map(|p| lifted(p, figure.lift))
            .collect(),
        lamps: figure
            .lamps
            .iter()
            .map(|(at, r, c)| ([at[0], at[1] + figure.lift, at[2]], *r, *c))
            .collect(),
        ..figure
    };
    let boxes: Vec<Vec<[f32; 4]>> = figure
        .parts
        .iter()
        .map(|p| p.solids.iter().map(Solid::bounds).collect())
        .collect();
    let shine: Vec<[f32; 4]> = figure
        .lamps
        .iter()
        .map(|(p, r, _)| [p[0] - r, p[1] - r, p[0] + r, p[1] + r])
        .collect();
    let all = boxes
        .iter()
        .flatten()
        .chain(&shine)
        .fold([0.0; 4], |a, b| join(a, *b));
    let win = window(sheet, all, ground, figure.pool[0]);
    if win.wide == 0 || win.high == 0 {
        return frame;
    }
    let body = body(sheet, build, &figure, (&boxes, &shine), &win);
    let halo = Halo::of(&body, &win, (HALO * sheet.unit * 0.42).max(2.0));
    let neon = build.made_of != PetMade::Fur;
    let strength = if neon { 0.95 } else { 0.42 };
    for y in 0..win.high {
        let row = (win.top + y) * sheet.width as usize + win.left;
        for x in 0..win.wide {
            let own = body[y * win.wide + x];
            let left = 1.0 - own[3];
            let mut c = [own[0], own[1], own[2]];
            let mut a = own[3];
            if left > 0.002 {
                let (wx, wy) = sheet.world((win.left + x) as f32 + 0.5, (win.top + y) as f32 + 0.5);
                let pool = pool(&figure, build, wx, wy + ground, ground);
                let edge = (win.margin(sheet, x, y) / (0.2 * sheet.unit)).min(1.0);
                let halo = halo.at(x, y);
                for i in 0..3 {
                    c[i] += left * (halo[i] * strength * edge + pool[i]);
                }
                a = a.max(c[0].max(c[1]).max(c[2]).min(1.0));
            }
            if a <= 1.0 / 510.0 {
                continue;
            }
            let at = (row + x) * 4;
            for (i, channel) in c.into_iter().enumerate() {
                frame.rgba[at + i] = (channel / a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            frame.rgba[at + 3] = (a * opacity * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    frame
}

fn lifted(mut part: Part, up: f32) -> Part {
    if up != 0.0 {
        part.place.at[1] += up;
        for s in &mut part.solids {
            match s {
                Solid::Egg { at, .. } => at[1] += up,
                Solid::Chain(p) => p.iter_mut().for_each(|(at, _)| at[1] += up),
                Solid::Rod { a, b, .. } => {
                    a[1] += up;
                    b[1] += up;
                }
                Solid::Block { place, .. } | Solid::Hoop { place, .. } => place.at[1] += up,
                Solid::Sheet { at, corners, .. } => {
                    at[1] += up;
                    for c in corners {
                        c[1] += up;
                    }
                }
            }
        }
    }
    part
}

/// The light it stands in, on the path below it: wider and weaker the higher it is.
fn pool(figure: &Figure, build: &PetBuild, x: f32, y: f32, ground: f32) -> V3 {
    let high = ground + figure.lift;
    let [wide, bright] = figure.pool;
    let wide = wide * POOL * (1.0 + 0.12 * high.min(3.0));
    let k = (x / wide) * (x / wide) + (y / 0.17) * (y / 0.17);
    if k >= 1.0 {
        return [0.0; 3];
    }
    // It ends by itself: nothing is left at the edge of what is worked out.
    let soft = (1.0 - k) * (1.0 - k) * (1.0 - k) * bright / (1.0 + 1.6 * high);
    scale(shapes::mix3(build.main, build.glow, 0.5), soft)
}

/// The pet itself: colour already weighed by how much of the pixel it covers, and that share.
fn body(
    sheet: &Sheet,
    build: &PetBuild,
    figure: &Figure,
    (boxes, shine): (&[Vec<[f32; 4]>], &[[f32; 4]]),
    win: &Window,
) -> Vec<[f32; 4]> {
    let dye = Dye {
        build,
        grain: match build.kind {
            PetKind::Mote | PetKind::Cat | PetKind::Dog | PetKind::Bunny | PetKind::Owl => 0.2,
            PetKind::Dragon => 0.08,
            _ => 0.0,
        },
        shine: match build.kind {
            PetKind::Slime | PetKind::Robot => 0.75,
            PetKind::Axolotl | PetKind::Octopus | PetKind::Dragon => 0.35,
            _ => 0.0,
        },
        clear: match build.kind {
            PetKind::Slime => 1.0,
            PetKind::Ghost => 0.8,
            PetKind::Axolotl | PetKind::Octopus => 0.35,
            _ => 0.0,
        },
    };
    let mut out = vec![[0.0; 4]; win.wide * win.high];
    let work = Work {
        sheet,
        win,
        figure,
        dye: &dye,
        boxes,
        shine,
    };
    // Whole rows of blocks to each thread.
    let workers = crate::workers_for(win.wide as u32, win.high as u32);
    let band = win.high.div_ceil(workers).next_multiple_of(TILE);
    if workers < 2 {
        work.fill(&mut out, 0);
        return out;
    }
    std::thread::scope(|scope| {
        let mut bands = out.chunks_mut(band * win.wide).enumerate();
        let first = bands.next();
        for (i, rows) in bands {
            let work = &work;
            scope.spawn(move || work.fill(rows, i * band));
        }
        if let Some((_, rows)) = first {
            work.fill(rows, 0);
        }
    });
    out
}

/// Everything a block of pixels is worked out from.
struct Work<'a> {
    sheet: &'a Sheet,
    win: &'a Window,
    figure: &'a Figure,
    dye: &'a Dye<'a>,
    /// Round each shape of each part, and round each lamp.
    boxes: &'a [Vec<[f32; 4]>],
    shine: &'a [[f32; 4]],
}

/// A part and those of its shapes that come near a block.
struct Near<'a> {
    part: &'a Part,
    solids: Vec<&'a Solid>,
}

impl Work<'_> {
    /// Works out whole rows of the window, `first` being the first of them.
    fn fill(&self, rows: &mut [[f32; 4]], first: usize) {
        let (wide, high) = (self.win.wide, rows.len() / self.win.wide);
        let world = |x: usize, y: usize, off: f32| {
            self.sheet.world(
                (self.win.left + x) as f32 + off,
                (self.win.top + first + y) as f32 + off,
            )
        };
        let soft = 1.0 / self.sheet.unit;
        for ty in (0..high).step_by(TILE) {
            for tx in (0..wide).step_by(TILE) {
                let near = self.near(world(tx, ty, TILE as f32 * 0.5));
                let Some(near) = near else {
                    continue;
                };
                for y in ty..(ty + TILE).min(high) {
                    for x in tx..(tx + TILE).min(wide) {
                        let (wx, wy) = world(x, y, 0.5);
                        rows[y * wide + x] = point(self.dye, &near, self.figure, wx, wy, soft);
                    }
                }
            }
        }
    }

    /// What comes near the block about `(cx, cy)`; `None` when nothing does.
    fn near(&self, (cx, cy): (f32, f32)) -> Option<Vec<Near<'_>>> {
        // Half a block's diagonal, and how far a part shades what lies behind it.
        let reach = TILE as f32 * 0.71 / self.sheet.unit + SHADE;
        let touches = |b: &[f32; 4], more: f32| {
            let r = reach + more;
            cx > b[0] - r && cx < b[2] + r && cy > b[1] - r && cy < b[3] + r
        };
        let near: Vec<Near<'_>> = self
            .figure
            .parts
            .iter()
            .zip(self.boxes)
            .filter_map(|(part, boxes)| {
                let solids: Vec<&Solid> = part
                    .solids
                    .iter()
                    .zip(boxes)
                    .filter(|(_, b)| touches(b, part.melt * 0.5))
                    .map(|(s, _)| s)
                    .collect();
                (!solids.is_empty()).then_some(Near { part, solids })
            })
            .collect();
        (!near.is_empty() || self.shine.iter().any(|b| touches(b, 0.0))).then_some(near)
    }
}

/// One point of the pet: its parts from front to back, each shading what lies close behind it.
fn point(dye: &Dye<'_>, near: &[Near<'_>], figure: &Figure, x: f32, y: f32, soft: f32) -> [f32; 4] {
    /// The most parts one point is made of; those further back are hidden anyway.
    const MOST: usize = 12;
    let mut hits: [(usize, Hit); MOST] = [(
        0,
        Hit {
            d: 9.0,
            z: -99.0,
            n: [0.0; 3],
        },
    ); MOST];
    let mut count = 0;
    for (i, p) in near.iter().enumerate() {
        let mut h = melted(&p.solids, p.part.melt, x, y);
        if let Some(cut) = figure.cut {
            h.d = h.d.max(figure.lift + cut - y);
        }
        if h.d < SHADE {
            // Kept in order, nearest first.
            if count < MOST {
                count += 1;
            } else if hits[MOST - 1].1.z >= h.z {
                continue;
            }
            let mut at = count - 1;
            while at > 0 && hits[at - 1].1.z < h.z {
                hits[at] = hits[at - 1];
                at -= 1;
            }
            hits[at] = (i, h);
        }
    }
    let hits = &hits[..count];
    // Where two parts pass through each other, the seam is as soft as an outline.
    let mut c = [0.0; 3];
    let mut left = 1.0_f32;
    let mut shade = 1.0_f32;
    for k in 0..hits.len() {
        let (i, h) = hits[k];
        let mut cover = (0.5 - h.d / soft).clamp(0.0, 1.0) * near[i].part.thick;
        if near[i].part.hem < 1.0 {
            cover *= mix(near[i].part.hem, 1.0, step(0.0, 1.1, y - figure.lift));
        }
        if cover > 0.0 {
            if let Some((_, next)) = hits.get(k + 1) {
                if next.d < 0.0 && left > 0.99 {
                    cover *= (0.55 + (h.z - next.z) / (3.0 * soft)).clamp(0.5, 1.0);
                }
            }
            let mut own = dye.colour(near[i].part, &h, x, y);
            if !matches!(near[i].part.paint, light::Paint::Lamp(_)) {
                own = scale(own, shade);
            }
            for j in 0..3 {
                c[j] += left * cover * own[j].min(1.0);
            }
            left *= 1.0 - cover;
            if left < 0.01 {
                break;
            }
        }
        if !matches!(near[i].part.paint, light::Paint::Lamp(_)) && h.d > 0.0 {
            // An eye sits in the face and throws next to nothing.
            let deep = if matches!(near[i].part.paint, light::Paint::Eye(_)) {
                0.14
            } else {
                0.4
            };
            shade *= 1.0 - deep * step(SHADE, 0.0, h.d) * near[i].part.thick;
        }
    }
    let mut a = 1.0 - left;
    for (at, r, colour) in &figure.lamps {
        let k = ((x - at[0]) * (x - at[0]) + (y - at[1]) * (y - at[1])) / (r * r);
        if k < 1.0 {
            let on = (1.0 - k) * (1.0 - k) * (1.0 - k);
            for j in 0..3 {
                c[j] = (c[j] + colour[j] * on).min(1.0);
            }
            a = a.max(c[0].max(c[1]).max(c[2]));
        }
    }
    [c[0], c[1], c[2], a]
}

/// The glow round a pet: its own colours spread softly, worked out at a quarter of the size.
struct Halo {
    wide: usize,
    high: usize,
    cells: Vec<V3>,
}

impl Halo {
    const CELL: usize = 4;

    fn of(body: &[[f32; 4]], win: &Window, spread: f32) -> Self {
        let (wide, high) = (win.wide.div_ceil(Self::CELL), win.high.div_ceil(Self::CELL));
        let mut cells = vec![[0.0; 3]; wide * high];
        for y in 0..win.high {
            for x in 0..win.wide {
                let p = body[y * win.wide + x];
                let cell = &mut cells[y / Self::CELL * wide + x / Self::CELL];
                for i in 0..3 {
                    cell[i] += p[i] / (Self::CELL * Self::CELL) as f32;
                }
            }
        }
        let r = ((spread / Self::CELL as f32).round() as usize).max(1);
        let mut other = vec![[0.0; 3]; wide * high];
        for _ in 0..2 {
            smear(&cells, &mut other, wide, high, r, true);
            smear(&other, &mut cells, wide, high, r, false);
        }
        Self { wide, high, cells }
    }

    fn at(&self, x: usize, y: usize) -> V3 {
        let place = |v: usize, most: usize| {
            let v = ((v as f32 + 0.5) / Self::CELL as f32 - 0.5).max(0.0);
            let i = (v as usize).min(most - 1);
            (i, (i + 1).min(most - 1), v.fract())
        };
        let ((x0, x1, u), (y0, y1, v)) = (place(x, self.wide), place(y, self.high));
        let c = |x: usize, y: usize| self.cells[y * self.wide + x];
        [0, 1, 2].map(|i| {
            mix(
                mix(c(x0, y0)[i], c(x1, y0)[i], u),
                mix(c(x0, y1)[i], c(x1, y1)[i], u),
                v,
            )
        })
    }
}

/// Evens `from` out over `r` cells each way, along rows or down columns.
fn smear(from: &[V3], to: &mut [V3], wide: usize, high: usize, r: usize, rows: bool) {
    let (lines, long) = if rows { (high, wide) } else { (wide, high) };
    let at = |line: usize, k: usize| {
        if rows {
            line * wide + k
        } else {
            k * wide + line
        }
    };
    let share = 1.0 / (2 * r + 1) as f32;
    for line in 0..lines {
        let mut sum = [0.0_f32; 3];
        for k in 0..r.min(long) {
            sum = shapes::add(sum, from[at(line, k)]);
        }
        for k in 0..long {
            if k + r < long {
                sum = shapes::add(sum, from[at(line, k + r)]);
            }
            if k > r {
                sum = shapes::sub(sum, from[at(line, k - r - 1)]);
            }
            to[at(line, k)] = sum.map(|v| (v * share).max(0.0));
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;

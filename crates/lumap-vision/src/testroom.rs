//! A drawn room with real depth, for proving what a scan makes of one without hardware: a wall
//! with boxes in front of it (shelves, a cabinet, a door's frame), paint on the wall that is
//! not a thing, a lamp, a projector that may hang askew, and a camera beside it.
//!
//! Everything is in metres: x to the right, y up, z out of the wall towards the camera. The
//! photos have what a real pair has and [`crate::studio`] lacks: a thing hides what is behind
//! it, casts the projector's shadow and the lamp's, and the projector's light lands past it.
//! The map reads in bands, as a scan's does. Because the room is drawn, where each edge lies
//! in the projector's picture is known, so what was found can be judged ([`DrawnRoom::judge`]).

use crate::correspondence::Correspondence;
use crate::lens::LensDistortion;
use crate::room_features::{FeatureKind, RoomFeature};
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;

mod people;
pub use people::*;

/// A place in the room, in metres.
pub type P3 = [f64; 3];

/// How bright a white wall square to the projector is under its white, of 255.
const FULL: f64 = 190.0;
/// The share of the projector's light that comes back from the rest of the room.
const BOUNCE: f64 = 0.04;
/// The readings across the projector's picture: each is the middle of one of them.
const BANDS: f64 = 240.0;
/// The least light a stripe needs to be read.
const READ_AT: f64 = 12.0;

pub(crate) fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn add(a: P3, b: P3, s: f64) -> P3 {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
pub(crate) fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(crate) fn unit(a: P3) -> P3 {
    let l = dot(a, a).sqrt().max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// A camera or a projector: a place, a direction and a picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pinhole {
    /// Where it stands.
    pub at: P3,
    right: P3,
    up: P3,
    forward: P3,
    focal: f64,
    /// Its picture, in pixels.
    pub size: (u32, u32),
}

impl Pinhole {
    /// One at `at` looking at `to`, whose picture is `across` metres wide there, turned
    /// `roll` degrees about its own axis (clockwise as it looks).
    #[must_use]
    pub fn new(at: P3, to: P3, across: f64, size: (u32, u32), roll: f64) -> Self {
        let forward = unit(sub(to, at));
        let right = unit(cross(forward, [0.0, 1.0, 0.0]));
        let up = cross(right, forward);
        let (s, c) = roll.to_radians().sin_cos();
        let away = dot(sub(to, at), sub(to, at)).sqrt();
        Self {
            at,
            right: add([right[0] * c, right[1] * c, right[2] * c], up, -s),
            up: add([up[0] * c, up[1] * c, up[2] * c], right, s),
            forward,
            focal: f64::from(size.0) * away / across.max(1e-6),
            size,
        }
    }

    /// The pixel the place `p` is seen at, whether or not it is inside the picture. `None`
    /// behind it.
    #[must_use]
    pub fn pixel(&self, p: P3) -> Option<Vec2> {
        let d = sub(p, self.at);
        let z = dot(d, self.forward);
        (z > 1e-6).then(|| {
            Vec2::new(
                f64::from(self.size.0) / 2.0 + self.focal * dot(d, self.right) / z,
                f64::from(self.size.1) / 2.0 - self.focal * dot(d, self.up) / z,
            )
        })
    }

    fn ray(&self, p: Vec2) -> P3 {
        let x = (p.x - f64::from(self.size.0) / 2.0) / self.focal;
        let y = (f64::from(self.size.1) / 2.0 - p.y) / self.focal;
        add(add(self.forward, self.right, x), self.up, y)
    }
}

/// A box standing in front of the wall, square to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    /// Its lowest corner in x, y and z.
    pub lo: P3,
    /// Its highest.
    pub hi: P3,
    /// How much light it gives back, 0 to 1.
    pub tone: f64,
}

/// Paint on the wall: an edge to the eye, and no thing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paint {
    /// Left, bottom, right, top.
    pub area: [f64; 4],
    /// How much light it gives back, 0 to 1.
    pub tone: f64,
}

/// An edge worth lighting, by name, with its two ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Worth {
    /// What it is.
    pub name: &'static str,
    /// Its ends in the room.
    pub ends: [P3; 2],
}

/// The room.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnRoom {
    /// What stands in front of the wall.
    pub blocks: Vec<Block>,
    /// What is painted on it.
    pub paint: Vec<Paint>,
    /// The edges a person would light.
    pub worth: Vec<Worth>,
    /// Where the lamp is.
    pub lamp: P3,
    /// How bright the room is without the projector, of 255 on white.
    pub room_light: f64,
    /// The projector.
    pub projector: Pinhole,
    /// The camera.
    pub camera: Pinhole,
    /// The projector's picture is this blurred at the wall, as a share of the stripes' contrast
    /// left at 4, 8, 16 and 32 px.
    pub focus: [u8; 4],
    /// People walking or standing in the room.
    pub people: Vec<Person>,
    /// Cats or low pets moving across the floor.
    pub cats: Vec<Cat>,
    /// Televisions that flicker over time beside the wall.
    pub tvs: Vec<Television>,
    /// Mirrors on the wall (`z = 0`).
    pub mirrors: Vec<Mirror>,
    /// Optional `(time_s, room_light)` keyframes for sunset or switched lamps.
    pub light_schedule: Vec<(f64, f64)>,
}

/// What the scan of a drawn room gives.
#[derive(Debug, Clone)]
pub struct DrawnScan {
    /// The camera's view with the projector white.
    pub white: Gray,
    /// The camera's view with the projector black.
    pub black: Gray,
    /// The white view in colour.
    pub color: Rgba,
    /// Camera pixel to projector pixel.
    pub corr: Correspondence,
    /// How sharp the projector is, at each camera pixel.
    pub sharp: Rgba,
}

/// How a list of features does against what the room really has.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Judged {
    /// The edges worth lighting that are in the list, each with how far (projector pixels) the
    /// worse of its two ends is from the real one.
    pub found: Vec<(&'static str, f64)>,
    /// The ones that are not.
    pub missed: Vec<&'static str>,
    /// Entries that lie along no real edge of the room.
    pub invented: usize,
    /// Entries for an edge another entry already stands for.
    pub twice: usize,
}

impl Judged {
    /// The worst end error of what was found, in projector pixels.
    #[must_use]
    pub fn worst_end(&self) -> f64 {
        self.found.iter().map(|f| f.1).fold(0.0, f64::max)
    }
}

/// What a camera ray meets.
#[derive(Clone, Copy)]
struct Hit {
    at: P3,
    normal: P3,
    tone: f64,
    /// Tells faces, paint and the bare wall apart.
    face: u32,
    emissive: f64,
}

fn bx(lo: P3, hi: P3, tone: f64) -> Block {
    Block { lo, hi, tone }
}
fn wt(name: &'static str, ends: [P3; 2]) -> Worth {
    Worth { name, ends }
}

impl DrawnRoom {
    fn base(blocks: Vec<Block>, paint: Vec<Paint>, worth: Vec<Worth>, turned: f64) -> Self {
        let p = Pinhole::new(
            [-0.12, 1.25, 3.0],
            [0.0, 1.3, 0.0],
            2.9,
            (1920, 1080),
            turned,
        );
        let c = Pinhole::new([0.12, 1.45, 3.1], [0.0, 1.3, 0.0], 3.6, (960, 540), 0.0);
        Self {
            blocks,
            paint,
            worth,
            lamp: [-1.9, 2.7, 2.2],
            room_light: 26.0,
            projector: p,
            camera: c,
            focus: [60, 88, 98, 100],
            people: vec![],
            cats: vec![],
            tvs: vec![],
            mirrors: vec![],
            light_schedule: vec![],
        }
    }

    /// Two shelves and a cabinet with clutter on it, a stripe painted on the wall, and the
    /// projector turned by `turned` degrees.
    #[must_use]
    pub fn shelves(turned: f64) -> Self {
        let sh = |x0, x1, y: f64, d| bx([x0, y - 0.035, 0.0], [x1, y, d], 0.62);
        let mut blocks = vec![
            sh(-0.95, 0.62, 1.78, 0.24),
            sh(0.20, 1.15, 1.36, 0.22),
            bx([-1.15, 0.2, 0.0], [-0.22, 1.02, 0.42], 0.5),
        ];
        // Clutter on the floor end of the wall: bottles, boxes and leads.
        for i in 0..26u32 {
            let h = |k: u32| (grain(i, k, 7) / 5.0 + 0.5).clamp(0.0, 1.0);
            let (x, y) = (0.42 + 0.62 * h(1), 0.56 + 0.34 * h(2));
            let hi = [
                x + 0.02 + 0.05 * h(3),
                y + 0.02 + 0.06 * h(4),
                0.06 + 0.1 * h(5),
            ];
            blocks.push(bx([x, y, 0.0], hi, 0.15 + 0.75 * h(6)));
        }
        let paint = vec![Paint {
            area: [-1.2, 1.30, -0.05, 1.36],
            tone: 0.45,
        }];
        let worth = vec![
            wt("long shelf", [[-0.95, 1.78, 0.24], [0.62, 1.78, 0.24]]),
            wt("short shelf", [[0.20, 1.36, 0.22], [1.15, 1.36, 0.22]]),
            wt("cabinet top", [[-1.15, 1.02, 0.42], [-0.22, 1.02, 0.42]]),
        ];
        Self::base(blocks, paint, worth, turned)
    }

    /// A doorway's raised frame and a mantelpiece beside it, with a picture painted between.
    #[must_use]
    pub fn doorway(turned: f64) -> Self {
        let tr = |x0, x1, y0, y1| bx([x0, y0, 0.0], [x1, y1, 0.10], 0.9);
        let blocks = vec![
            tr(-1.05, -0.93, 0.0, 1.95),
            tr(-0.23, -0.11, 0.0, 1.95),
            tr(-1.05, -0.11, 1.95, 2.02),
            bx([0.25, 1.12, 0.0], [1.2, 1.17, 0.26], 0.55),
        ];
        let paint = vec![Paint {
            area: [0.45, 1.45, 1.0, 1.85],
            tone: 0.35,
        }];
        let worth = vec![
            wt("left jamb", [[-0.93, 1.95, 0.10], [-0.93, 0.0, 0.10]]),
            wt("right jamb", [[-0.23, 1.95, 0.10], [-0.23, 0.0, 0.10]]),
            wt("mantelpiece", [[0.25, 1.17, 0.26], [1.2, 1.17, 0.26]]),
        ];
        Self::base(blocks, paint, worth, turned)
    }

    /// A bare wall with paint on it: nothing here is worth lighting.
    #[must_use]
    pub fn bare(turned: f64) -> Self {
        let pt = |area, tone| Paint { area, tone };
        Self::base(
            vec![],
            vec![
                pt([-1.1, 1.1, 1.1, 1.16], 0.4),
                pt([-0.4, 1.4, 0.5, 1.9], 0.6),
            ],
            vec![],
            turned,
        )
    }

    /// A long shelf high on the wall and a camera close enough that it runs along the top of the
    /// photo, nearly from side to side: where a wide lens bends an edge most.
    #[must_use]
    pub fn high_shelf() -> Self {
        let shelf = bx([-1.25, 1.915, 0.0], [1.25, 1.95, 0.2], 0.62);
        let edge = wt("high shelf", [[-1.25, 1.95, 0.2], [1.25, 1.95, 0.2]]);
        let mut room = Self::base(vec![shelf], vec![], vec![edge], 0.0);
        room.camera = Pinhole::new([0.12, 1.45, 3.1], [0.0, 1.3, 0.0], 3.0, (960, 540), 0.0);
        room
    }

    /// The same room from a projector with half as many pixels each way: quicker to work on.
    #[must_use]
    pub fn small(mut self) -> Self {
        let p = &mut self.projector;
        (p.size, p.focal) = ((p.size.0 / 2, p.size.1 / 2), p.focal / 2.0);
        self
    }

    /// Whether nothing stands between `p` and `light`.
    fn sees_at(&self, p: P3, light: P3, t: f64) -> bool {
        let d = sub(light, p);
        let blk = |e: &Ellipsoid| hit_e(e, p, d).is_some_and(|(u, _)| (1e-6..1.0).contains(&u));
        self.blocks
            .iter()
            .all(|b| enter(b, p, d).is_none_or(|(u, _, _)| !(1e-6..1.0).contains(&u)))
            && !self
                .people
                .iter()
                .any(|per| per.ellipsoids_at(t).iter().any(blk))
            && !self.cats.iter().any(|c| blk(&c.ellipsoid_at(t)))
    }

    /// Scans the room: the two photos, the map and how sharp the projector is.
    #[must_use]
    pub fn scan(&self) -> DrawnScan {
        let (w, h) = self.camera.size;
        self.scan_through(&LensDistortion::identity(w, h))
    }

    /// The same scan from a camera whose `lens` bends its picture.
    #[must_use]
    pub fn scan_through(&self, lens: &LensDistortion) -> DrawnScan {
        let ((w, h), (pw, ph)) = (self.camera.size, self.projector.size);
        let (wide, n) = (f64::from(pw) / BANDS, (w * h) as usize);
        let look = |x, y| {
            let ray = self.camera.ray(lens.undistort(Vec2::new(x, y)));
            self.hit_at(self.camera.at, ray, 0.0, 1)
        };
        let (mut proj, mut light, mut mark) =
            (vec![[f32::NAN; 2]; n], vec![(0.0, 0.0); n], vec![0u32; n]);
        for i in 0..n {
            let (x, y) = (i as u32 % w, i as u32 / w);
            let Some(hit) = look(f64::from(x) + 0.5, f64::from(y) + 0.5) else {
                continue;
            };
            let (r, b, px) = self.lit_with(&hit, None, 0.0);
            light[i] = (r, b);
            mark[i] = hit.face * 4
                + u32::from(px.is_some()) * 2
                + u32::from(r > self.room_light * hit.tone * 0.46);
            if let Some(p) = px.filter(|_| b > READ_AT) {
                let band = |v: f64| ((v / wide).floor() * wide + wide / 2.0) as f32;
                proj[i] = [band(p.x), band(p.y)];
            }
        }
        // Where a pixel holds more than one thing, the mean of sixteen places in it.
        for y in 1..h.saturating_sub(1) {
            for x in 1..w.saturating_sub(1) {
                let (i, row) = ((y * w + x) as usize, w as usize);
                if [i - 1, i + 1, i - row, i + row]
                    .iter()
                    .all(|j| mark[*j] == mark[i])
                {
                    continue;
                }
                light[i] = (0..16).fold((0.0, 0.0), |acc, k| {
                    let (ax, ay) = (
                        f64::from(x) + (f64::from(k % 4) + 0.5) / 4.0,
                        f64::from(y) + (f64::from(k / 4) + 0.5) / 4.0,
                    );
                    look(ax, ay).map_or(acc, |h| {
                        let (r, b, _) = self.lit_with(&h, None, 0.0);
                        (acc.0 + r / 16.0, acc.1 + b / 16.0)
                    })
                });
            }
        }
        let taps = [
            (0i64, 0i64, 4.0),
            (1, 0, 1.0),
            (-1, 0, 1.0),
            (0, 1, 1.0),
            (0, -1, 1.0),
        ];
        let photo = |seed: u32, lvl: &dyn Fn((f64, f64)) -> f64| {
            Gray::from_fn(w, h, |x, y| {
                // The lens: a pixel takes a little of its neighbours'.
                let s: f64 = taps
                    .into_iter()
                    .map(|(dx, dy, k)| {
                        let xx = (i64::from(x) + dx).clamp(0, i64::from(w) - 1) as usize;
                        let yy = (i64::from(y) + dy).clamp(0, i64::from(h) - 1) as usize;
                        k / 8.0 * lvl(light[yy * w as usize + xx])
                    })
                    .sum();
                (s + grain(x, y, seed)).round().clamp(0.0, 255.0) as u8
            })
        };
        let (white, black) = (photo(1, &|(r, b)| r + b), photo(2, &|(r, _)| r));
        let color = Rgba::from_fn(w, h, |x, y| {
            let v = f64::from(white.get(x, y));
            [v.min(255.0) as u8, (v * 0.97) as u8, (v * 0.91) as u8, 255]
        });
        let confidence = proj
            .iter()
            .map(|p| if p[0].is_finite() { 220 } else { 0 })
            .collect();
        let sharp = Rgba::from_fn(w, h, |x, y| {
            if proj[(y * w + x) as usize][0].is_finite() {
                self.focus
            } else {
                [crate::focus::UNKNOWN; 4]
            }
        });
        let corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: pw,
            proj_h: ph,
            proj,
            confidence,
            band: vec![],
        };
        DrawnScan {
            white,
            black,
            color,
            corr,
            sharp,
        }
    }

    /// Where the room's line `ends` lies in the projector's picture, cut off at its border.
    /// `None` when none of it is in the picture.
    #[must_use]
    pub fn in_projector(&self, ends: [P3; 2]) -> Option<[Vec2; 2]> {
        let (a, b) = (
            self.projector.pixel(ends[0])?,
            self.projector.pixel(ends[1])?,
        );
        crate::room_features::clip(
            a,
            b,
            (
                f64::from(self.projector.size.0),
                f64::from(self.projector.size.1),
            ),
        )
    }

    /// Judges `features` (normalised to the projector's picture) against the room.
    #[must_use]
    pub fn judge(&self, features: &[RoomFeature]) -> Judged {
        let (w, h) = (
            f64::from(self.projector.size.0),
            f64::from(self.projector.size.1),
        );
        let px = |p: Vec2| Vec2::new(p.x * w, p.y * h);
        let lines: Vec<_> = features
            .iter()
            .filter(|f| !matches!(f.kind, FeatureKind::Corner | FeatureKind::Clutter))
            .map(|f| (f.ends.map(px), f.thickness((w, h))))
            .collect();
        let real: Vec<_> = self
            .blocks
            .iter()
            .flat_map(block_edges)
            .filter_map(|e| self.in_projector(e))
            .collect();
        let mut out = Judged::default();
        for want in &self.worth {
            let Some(truth) = self.in_projector(want.ends) else {
                continue;
            };
            let mut hits: Vec<_> = lines
                .iter()
                .filter(|(l, t)| along(*l, truth, t + 10.0) >= 0.5)
                .map(|(l, _)| ends_apart(*l, truth))
                .collect();
            hits.sort_by(f64::total_cmp);
            match hits.first() {
                Some(e) => out.found.push((want.name, *e)),
                None => out.missed.push(want.name),
            }
            out.twice += hits.len().saturating_sub(1);
        }
        out.invented = lines
            .iter()
            .filter(|(l, t)| !real.iter().any(|r| along(*r, *l, t + 10.0) >= 0.5))
            .count();
        out
    }
}

/// Where a ray enters a box: how far along, through which axis, and from which side.
fn enter(b: &Block, from: P3, dir: P3) -> Option<(f64, usize, f64)> {
    let (mut near, mut far, mut axis, mut sign) = (f64::MIN, f64::MAX, 0, 0.0);
    for k in 0..3 {
        if dir[k].abs() < 1e-12 {
            if from[k] < b.lo[k] || from[k] > b.hi[k] {
                return None;
            }
            continue;
        }
        let (a, c) = ((b.lo[k] - from[k]) / dir[k], (b.hi[k] - from[k]) / dir[k]);
        if a.min(c) > near {
            (near, axis, sign) = (a.min(c), k, if dir[k] > 0.0 { -1.0 } else { 1.0 });
        }
        far = far.min(a.max(c));
    }
    (near <= far && near > 1e-6).then_some((near, axis, sign))
}

/// The twelve edges of a box.
fn block_edges(b: &Block) -> Vec<[P3; 2]> {
    let c = |k: usize| {
        [
            if k & 1 == 0 { b.lo[0] } else { b.hi[0] },
            if k & 2 == 0 { b.lo[1] } else { b.hi[1] },
            if k & 4 == 0 { b.lo[2] } else { b.hi[2] },
        ]
    };
    (0..8)
        .flat_map(|k| {
            [1, 2, 4]
                .into_iter()
                .filter(move |&bit| k & bit == 0)
                .map(move |bit| [c(k), c(k | bit)])
        })
        .collect()
}

/// The share of `line` that lies within `reach` of the segment `of`, when the two run the same
/// way (within four degrees), else 0.
fn along(of: [Vec2; 2], line: [Vec2; 2], reach: f64) -> f64 {
    let (d, e) = (of[1] - of[0], line[1] - line[0]);
    let (l, m) = (d.length().max(1e-9), e.length().max(1e-9));
    if (d.cross(e) / (l * m)).abs() > 4f64.to_radians().sin() {
        return 0.0;
    }
    let ok = |k| {
        let p = line[0].lerp(line[1], f64::from(k) / 40.0);
        p.distance(of[0].lerp(of[1], ((p - of[0]).dot(d) / (l * l)).clamp(0.0, 1.0))) <= reach
    };
    (0..=40).filter(|&k| ok(k)).count() as f64 / 41.0
}

/// How far the worse of a line's ends is from the nearer pairing of the other's, along it.
fn ends_apart(a: [Vec2; 2], b: [Vec2; 2]) -> f64 {
    let d = (b[1] - b[0]).scale(1.0 / (b[1] - b[0]).length().max(1e-9));
    let gap = |p: Vec2, q: Vec2| (p - q).dot(d).abs();
    let same = gap(a[0], b[0]).max(gap(a[1], b[1]));
    let turned = gap(a[0], b[1]).max(gap(a[1], b[0]));
    same.min(turned)
}

/// The camera's grain: up to two levels either way, different in each photo.
fn grain(x: u32, y: u32, seed: u32) -> f64 {
    let mut v =
        x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 12;
    v = v.wrapping_mul(0x297A_2D39);
    v ^= v >> 15;
    f64::from(v % 401) / 100.0 - 2.0
}

impl DrawnRoom {
    /// Room ambient light level at time `t` seconds.
    #[must_use]
    pub fn room_light_at(&self, t: f64) -> f64 {
        if self.light_schedule.is_empty() {
            return self.room_light;
        }
        let mut pts: Vec<_> = self
            .light_schedule
            .iter()
            .map(|&(k, v)| (k, [v, 0.0, 0.0]))
            .collect();
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        sample_path(&pts, t).0[0]
    }

    /// Ground truth (3D joints, projector pixels on bodies, faces and shadows) at `t` seconds.
    #[must_use]
    pub fn truth_at(&self, t: f64, step: u32) -> RoomTruth {
        let mut tr = RoomTruth {
            joints: self.people.iter().map(|p| (p.id, p.joints_at(t))).collect(),
            ..RoomTruth::default()
        };
        let ((pw, ph), st) = (self.projector.size, step.max(1) as usize);
        for py in (0..ph).step_by(st) {
            for px in (0..pw).step_by(st) {
                let ray = self
                    .projector
                    .ray(Vec2::new(f64::from(px) + 0.5, f64::from(py) + 0.5));
                let Some(h) = self.hit_at(self.projector.at, ray, t, 1) else {
                    continue;
                };
                if (1000..2000).contains(&h.face) {
                    if h.face % 2 == 1 {
                        tr.face_pixels.push([px, py]);
                    } else {
                        tr.body_pixels.push([px, py]);
                    }
                }
                if h.face >= 100 {
                    tr.shadow_pixels.push([px, py]);
                }
            }
        }
        tr
    }

    /// True if point `p` on the wall is occluded from the projector at time `t` seconds.
    #[must_use]
    pub fn wall_shadow_at(&self, t: f64, p: P3) -> bool {
        !self.sees_at(add(p, [0.0, 0.0, 1.0], 1e-4), self.projector.at, t)
    }

    fn hit_at(&self, from: P3, dir: P3, t: f64, depth: u8) -> Option<Hit> {
        let mut best: Option<(f64, Hit)> = None;
        if dir[2] < -1e-9 {
            let (d, at) = (-from[2] / dir[2], add(from, dir, -from[2] / dir[2]));
            let inside =
                |a: [f64; 4]| (a[0]..a[2]).contains(&at[0]) && (a[1]..a[3]).contains(&at[1]);
            if depth == 0 && self.mirrors.iter().any(|m| inside(m.area)) {
                if let Some(rh) = self.hit_at(
                    add(at, [0.0, 0.0, 1.0], 1e-3),
                    [dir[0], dir[1], -dir[2]],
                    t,
                    1,
                ) {
                    return Some(rh);
                }
            }
            let (tone, face) = self
                .paint
                .iter()
                .enumerate()
                .rev()
                .find(|(_, p)| inside(p.area))
                .map_or((0.85, 0), |(i, p)| (p.tone, 1 + i as u32));
            pick(&mut best, d, at, [0.0, 0.0, 1.0], tone, face, 0.0);
        }
        let mut pbox = |b: &Block, f0: u32, em: f64| {
            if let Some((d, ax, s)) = enter(b, from, dir) {
                let mut n = [0.0; 3];
                n[ax] = s;
                pick(
                    &mut best,
                    d,
                    add(from, dir, d),
                    n,
                    b.tone,
                    f0 + ax as u32 * 2 + u32::from(s > 0.0),
                    em,
                );
            }
        };
        for (i, b) in self.blocks.iter().enumerate() {
            pbox(b, 100 + i as u32 * 6, 0.0);
        }
        for (i, tv) in self.tvs.iter().enumerate() {
            let b = Block {
                lo: [tv.area[0], tv.area[1], 0.0],
                hi: [tv.area[2], tv.area[3], tv.z],
                tone: 0.2,
            };
            pbox(
                &b,
                3000 + i as u32 * 6,
                70.0 + 55.0 * (t * 4.7 + i as f64).sin(),
            );
        }
        for (pi, p) in self.people.iter().enumerate() {
            for e in p.ellipsoids_at(t) {
                if let Some((d, n)) = hit_e(&e, from, dir) {
                    pick(
                        &mut best,
                        d,
                        add(from, dir, d),
                        n,
                        e.tone,
                        1000 + pi as u32 * 2 + u32::from(e.is_face),
                        0.0,
                    );
                }
            }
        }
        for (ci, c) in self.cats.iter().enumerate() {
            let e = c.ellipsoid_at(t);
            if let Some((d, n)) = hit_e(&e, from, dir) {
                pick(
                    &mut best,
                    d,
                    add(from, dir, d),
                    n,
                    e.tone,
                    2000 + ci as u32,
                    0.0,
                );
            }
        }
        best.map(|(_, h)| h)
    }

    fn lit_with(&self, h: &Hit, projected: Option<&Gray>, t: f64) -> (f64, f64, Option<Vec2>) {
        let off = add(h.at, h.normal, 1e-4);
        let l = dot(h.normal, unit(sub(self.lamp, h.at))).max(0.0);
        let lamp = if l > 0.0 && self.sees_at(off, self.lamp, t) {
            l
        } else {
            0.0
        };
        let room = self.room_light_at(t) * h.tone * (0.45 + 0.75 * lamp);
        let (w, hh) = (
            f64::from(self.projector.size.0),
            f64::from(self.projector.size.1),
        );
        let facing = dot(h.normal, unit(sub(self.projector.at, h.at)));
        let px = (facing > 0.02)
            .then(|| self.projector.pixel(h.at))
            .flatten()
            .filter(|p| {
                (0.0..w).contains(&p.x)
                    && (0.0..hh).contains(&p.y)
                    && self.sees_at(off, self.projector.at, t)
            });
        let beam = px.map_or(0.0, |p| {
            let pat = projected.map_or(1.0, |g| g.sample(p.x, p.y) / 255.0);
            let (nx, ny) = (p.x / w * 2.0 - 1.0, p.y / hh * 2.0 - 1.0);
            FULL * pat * h.tone * facing * (1.0 - 0.14 * (nx * nx + ny * ny))
        });
        (room, beam + FULL * BOUNCE * h.tone, px)
    }
}

fn pick(
    best: &mut Option<(f64, Hit)>,
    dist: f64,
    at: P3,
    normal: P3,
    tone: f64,
    face: u32,
    emissive: f64,
) {
    if best.as_ref().is_none_or(|b| dist < b.0) {
        *best = Some((
            dist,
            Hit {
                at,
                normal,
                tone,
                face,
                emissive,
            },
        ));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_shelf_hides_the_wall_and_throws_the_projector_s_light_past_it() {
        let room = DrawnRoom::shelves(0.0);
        let scan = room.scan();
        // The shelf's front edge, and the wall just above it, as the camera sees them.
        let edge = room.camera.pixel([0.0, 1.78, 0.24]).unwrap();
        let at = |dy: f64| {
            let (x, y) = (edge.x as u32, (edge.y + dy) as u32);
            crate::outline::local_map(&scan.corr, Vec2::new(f64::from(x), f64::from(y)), 4.0)
        };
        assert!(at(-12.0).is_some() && at(3.0).is_some());
        // What lights a place is where the projector's own picture says it is.
        let p = [0.4, 2.0, 0.0];
        let c = room.camera.pixel(p).unwrap();
        let read = crate::outline::local_map(&scan.corr, c, 7.0).unwrap().0;
        assert!(
            read.distance(room.projector.pixel(p).unwrap()) < 2.5,
            "{read:?}"
        );
        // The projector's shadow of the shelf is dark in the white photo.
        let dark = scan.white.data.iter().zip(&scan.black.data);
        assert!(dark.filter(|(w, b)| **w < **b + 12).count() > 2000);
    }

    #[test]
    fn a_turned_projector_leans_the_room_in_its_own_picture() {
        for degrees in [0.0f64, 4.0, 12.0] {
            let room = DrawnRoom::shelves(degrees);
            let [a, b] = room.in_projector(room.worth[0].ends).unwrap();
            let lean = (b - a).y.atan2((b - a).x).to_degrees();
            assert!((lean.abs() - degrees).abs() < 1.0, "{degrees}: {lean}");
        }
    }

    #[test]
    fn walking_person_truth_and_delayed_faulty_cameras_work_without_sleeping() {
        let mut r = DrawnRoom::bare(0.0).small();
        r.people.push(Person::new(
            1,
            1.75,
            0.5,
            vec![(0.0, [-0.6, 0.0, 1.0]), (2.0, [0.6, 0.0, 1.0])],
        ));
        r.cats.push(Cat {
            path: vec![(0.0, [0.4, 0.0, 0.8]), (2.0, [0.5, 0.0, 0.8])],
            tone: 0.25,
        });
        r.tvs.push(Television {
            area: [-1.4, 0.8, -1.0, 1.2],
            z: 0.05,
        });
        r.mirrors.push(Mirror {
            area: [0.8, 0.6, 1.2, 1.5],
        });
        let tr = r.truth_at(1.0, 8);
        assert!(tr.joints.len() == 1 && tr.joints[0].1.head[0].abs() < 1e-6);
        assert!(
            !tr.body_pixels.is_empty()
                && !tr.face_pixels.is_empty()
                && r.wall_shadow_at(1.0, [0.0, 1.0, 0.0])
        );
        let proj = Gray::from_fn(r.projector.size.0, r.projector.size.1, |_, _| 255);
        let mut cam = SimCamera::new(r.camera);
        (cam.delay_s, cam.block_8x8, cam.mirrored) = (1.0, true, true);
        assert_eq!(
            cam.render(&r, &proj, 1.0, 0).map(|i| (i.width, i.height)),
            Some(r.camera.size)
        );
        cam.fault = Some(CameraFault::GoBlackAt(2.0));
        assert!(cam
            .render(&r, &proj, 2.5, 5)
            .unwrap()
            .data
            .iter()
            .all(|&b| b == 0 || b == 255));
        cam.fault = Some(CameraFault::NudgeAt(2.5, 5.0, 0.0));
        assert!(cam.render(&r, &proj, 2.6, 5).is_some());
        cam.fault = Some(CameraFault::UnplugAt(3.0));
        assert!(cam.render(&r, &proj, 3.5, 6).is_none());
    }
}

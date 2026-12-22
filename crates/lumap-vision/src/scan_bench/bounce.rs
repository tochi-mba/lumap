//! Light that lands on one thing and goes on to another, as from a bright wall to the side of a
//! box that stands on it. One bounce is worked out, from the places the projector lights to a
//! grid of places on every face; what stands between the two is not looked at.

use super::beam::Beam;
use super::photo::{arrives, straight};
use super::room::{Hit, Room};
use crate::testroom::{add, cross, dot, sub, P3};
use lumap_core::geom::Vec2;
use std::f64::consts::PI;

/// Parts the projector's picture is cut into, across and down.
const PARTS: (u32, u32) = (32, 18);
/// Places on the wall, and on every other face, across and up.
const ON_WALL: [usize; 2] = [40, 24];
const ON_THING: [usize; 2] = [8, 8];

/// A part of the picture where it lands.
#[derive(Debug)]
struct Source {
    face: usize,
    at: P3,
    normal: P3,
    /// Its size in square metres, and the projector's light on it.
    area: f64,
    direct: f64,
    /// Its middle and size in the projector's picture.
    from: [f32; 2],
}

/// The places on one face, in shares of its width and height.
#[derive(Debug, Clone, Copy, Default)]
struct Grid {
    first: usize,
    lo: [f32; 2],
    span: [f32; 2],
    many: [usize; 2],
}

/// How the light gets from every source to every place.
#[derive(Debug)]
pub(super) struct Bounce {
    sources: Vec<Source>,
    grids: Vec<Grid>,
    /// For each place in turn, what each source adds for paint that gives all light back.
    ways: Vec<f32>,
    wide: [f32; 2],
}

/// The least and the greatest place looked at on a face, in shares of its width and height.
pub(super) type Stretch = [[f32; 2]; 2];

impl Bounce {
    /// For the parts of the faces of `room` in `stretches`, one a face (`None` when it is not
    /// seen), with `strength` times the light there really is.
    pub fn new(room: &Room, stretches: &[Option<Stretch>], strength: f64) -> Self {
        let size = room.projector.size;
        let wide = [
            size.0 as f32 / PARTS.0 as f32,
            size.1 as f32 / PARTS.1 as f32,
        ];
        let sources = sources(room, wide);
        let mut out = Self {
            sources,
            grids: vec![Grid::default(); room.faces.len()],
            ways: Vec::new(),
            wide,
        };
        let mut places = 0;
        for (i, (face, stretch)) in room.faces.iter().zip(stretches).enumerate() {
            let Some([lo, hi]) = stretch else { continue };
            let many = if i == 0 { ON_WALL } else { ON_THING };
            let grid = Grid {
                first: places,
                lo: *lo,
                span: [hi[0] - lo[0], hi[1] - lo[1]],
                many,
            };
            for k in 0..many[0] * many[1] {
                let on = [k % many[0], k / many[0]];
                let [u, v] = [0, 1].map(|a| {
                    f64::from(grid.lo[a])
                        + f64::from(grid.span[a]) * on[a] as f64 / (many[a] - 1) as f64
                });
                let at = add(add(face.corner, face.across, u), face.up, v);
                out.ways.extend(
                    out.sources
                        .iter()
                        .map(|s| (strength * reaches(s, at, face.normal)) as f32),
                );
            }
            places += many[0] * many[1];
            out.grids[i] = grid;
        }
        out
    }

    /// The bounced light at every place, for `beam` on paint that gives back `tones`.
    pub fn light(&self, beam: &Beam, tones: &[f32]) -> Vec<f32> {
        let given: Vec<f32> = self
            .sources
            .iter()
            .map(|s| tones[s.face] * beam.over(s.from, self.wide, 0.0))
            .collect();
        self.ways
            .chunks_exact(given.len().max(1))
            .map(|ways| ways.iter().zip(&given).map(|(w, g)| w * g).sum())
            .collect()
    }

    /// The bounced light at the place `on` of `face`, between the places it was worked out for.
    pub fn at(&self, light: &[f32], face: usize, on: [f32; 2]) -> f32 {
        let grid = &self.grids[face];
        if light.is_empty() || grid.many[0] == 0 {
            return 0.0;
        }
        let [(x, tx), (y, ty)] = [0, 1].map(|a| {
            let last = (grid.many[a] - 1) as f32;
            let p = ((on[a] - grid.lo[a]) / grid.span[a].max(1e-6) * last).clamp(0.0, last);
            let i = (p as usize).min(grid.many[a] - 2);
            (i, p - i as f32)
        });
        let row = |y: usize| {
            let i = grid.first + y * grid.many[0] + x;
            light[i] * (1.0 - tx) + light[i + 1] * tx
        };
        row(y) * (1.0 - ty) + row(y + 1) * ty
    }
}

/// Where each part of the projector's picture lands.
fn sources(room: &Room, wide: [f32; 2]) -> Vec<Source> {
    let eye = &room.projector;
    let square = straight(room);
    (0..PARTS.0 * PARTS.1)
        .filter_map(|i| {
            let from = [
                ((i % PARTS.0) as f32 + 0.5) * wide[0],
                ((i / PARTS.0) as f32 + 0.5) * wide[1],
            ];
            let middle = Vec2::new(f64::from(from[0]), f64::from(from[1]));
            let hit: Hit = room.hit(eye.at, eye.ray(middle))?;
            let face = &room.faces[hit.face];
            let edge = |x: f64, y: f64| {
                let p = middle + Vec2::new(x * f64::from(wide[0]), y * f64::from(wide[1]));
                let ray = eye.ray(p);
                face.reach(eye.at, ray).map(|t| add(eye.at, ray, t))
            };
            let across = sub(edge(0.5, 0.0)?, edge(-0.5, 0.0)?);
            let down = sub(edge(0.0, 0.5)?, edge(0.0, -0.5)?);
            let area = cross(across, down);
            Some(Source {
                face: hit.face,
                at: hit.at,
                normal: face.normal,
                area: dot(area, area).sqrt(),
                direct: arrives(room, square, &hit).direct,
                from,
            })
        })
        .collect()
}

/// The share of the light `source` gives back that lands on `at`, which faces `normal`.
fn reaches(source: &Source, at: P3, normal: P3) -> f64 {
    let way = sub(at, source.at);
    let far = dot(way, way);
    // Both cosines still carry the distance, hence its square once more below.
    let leaves = dot(way, source.normal).max(0.0);
    let lands = -dot(way, normal).min(0.0);
    // A source is a patch, not a point: its own size keeps the light finite close by.
    source.direct * source.area * leaves * lands / (far.max(1e-9) * (PI * far + source.area))
}

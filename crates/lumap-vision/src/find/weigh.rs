//! What the photo, the light and the readings say about each shape. Nothing is thrown out or put
//! in order here: `worth` does that, from these numbers alone.

use super::lines::{self, Line};
use super::outline::{bounds, grown, middle, share};
use super::{ground, patches, FindSettings, Scene, Suggestion, SuggestionKind};
use crate::correspondence::Correspondence;
use crate::exposure;
use crate::features::{point_in_polygon, polygon_area, prepared::Prepared, shapes};
use crate::homography::{self, RansacSettings};
use crate::Gray;
use lumap_core::geom::{Homography, Vec2};

/// The most shapes weighed from the crossings of lines, and from the ground inside edges.
const CROSSED: usize = 160;
const CLOSED: usize = 60;
/// Ground that shares this much with a shape of lines backs it.
const BACKS: f64 = 0.7;
/// The most readings a plane is fitted to.
const READINGS: usize = 600;

/// How a shape was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Four lines that cross.
    Lines,
    /// The ground inside closed edges.
    Ground,
    /// A patch of one colour, one closed edge or a circle.
    Patch,
}

/// One shape and all that is known of it. Shares are 0 to 1.
#[derive(Debug, Clone)]
pub struct Weighed {
    /// Its outline in projector pixels, and its kind.
    pub offer: Suggestion,
    /// Its outline in the camera's picture.
    pub camera: Vec<Vec2>,
    /// How it was found.
    pub source: Source,
    /// The share of its outline that shows an edge.
    pub shown: f64,
    /// The share its weakest side shows.
    pub least: f64,
    /// The share of its corners that both sides run right up to.
    pub closed: f64,
    /// Whether the ground inside closed edges has it too.
    pub backed: bool,
    /// The step in brightness across its faintest side, and across the middle one, in grey levels.
    pub step: (f64, f64),
    /// The most of a way right across it that one line shows: it may be two things.
    pub across: f64,
    /// The share of its inside with a reading.
    pub read: f64,
    /// How much of the projector's light the middle place inside it gets, and the place that
    /// six in ten are brighter than; 1 is a well lit place. Both are 1 without a black photo.
    pub light: (f64, f64),
    /// The share of its readings, each weighed by how finely it was read, on one plane.
    pub on_plane: f64,
    /// How much larger the ground was whose readings placed it: under 1 is its own inside, 0 is
    /// each corner by the reading nearest it.
    pub placed: f64,
    /// How far its farthest corner fell outside the projector's picture, as a share of its width.
    pub beyond: f64,
    /// The sine of the angle between its opposite sides, the worse pair, in the camera's picture
    /// and in the projector's.
    pub lean: (f64, f64),
    /// The share of its outline that runs along the border of the projector's light.
    pub border: f64,
}

/// A shape in the photo, before it is carried to the projector.
struct Seen {
    camera: Vec<Vec2>,
    kind: SuggestionKind,
    score: f64,
    source: Source,
    shown: f64,
    least: f64,
    closed: f64,
    backed: bool,
}

/// How wide the part of the camera's picture with readings is, and the least shape worth having
/// there: a share of that part, not of a picture it may be a corner of.
fn lit_part(map: &Correspondence) -> Option<(f64, f64)> {
    let columns = || {
        (0..map.proj.len())
            .filter(|&i| map.proj[i][0].is_finite())
            .map(|i| i % map.cam_w as usize)
    };
    let across = (columns().max()? - columns().min()?) as f64;
    let picture = f64::from(map.cam_w) * f64::from(map.cam_h);
    Some((across, (0.002 * picture).min(0.004 * across * across)))
}

/// Every shape the photo gives that a place in the projector's picture could be found for, and
/// how many the photo gave.
pub(super) fn all(scene: &Scene<'_>, s: &FindSettings) -> (Vec<Weighed>, usize) {
    let Some((across, least)) = lit_part(scene.map) else {
        return (Vec::new(), 0);
    };
    let grey = Gray::from_rgba(scene.photo);
    let black = scene
        .black
        .filter(|b| b.is_consistent() && (b.width, b.height) == (grey.width, grey.height));
    let photos: Vec<&Gray> = std::iter::once(&grey).chain(black).collect();
    let lines = lines::find(&photos, across);
    let seen = seen(scene, s, &photos, &lines, least);
    let light = black.map(|b| Light::new(&grey, b, scene.map));
    let whole = f64::from(scene.map.proj_w) * f64::from(scene.map.proj_h);
    let sizes = s.min_area_fraction * whole..=s.max_area_fraction * whole;
    let count = seen.len();
    let out = seen
        .into_iter()
        .filter_map(|one| weigh(one, scene, &grey, &lines, light.as_ref()))
        .filter(|w| sizes.contains(&polygon_area(&w.offer.points)))
        .collect();
    (out, count)
}

/// The shapes in the photo, by all three ways of looking.
fn seen(
    scene: &Scene<'_>,
    s: &FindSettings,
    photos: &[&Gray],
    lines: &[Line],
    least: f64,
) -> Vec<Seen> {
    let mut closed: Vec<[Vec2; 4]> = photos
        .iter()
        .flat_map(|p| ground::shapes(p, least))
        .collect();
    closed.sort_by(|a, b| polygon_area(b).total_cmp(&polygon_area(a)));
    let backs = |outline: &[Vec2]| closed.iter().any(|g| share(g, outline) > BACKS);
    let mut out: Vec<Seen> = lines::shapes(lines, least, CROSSED)
        .into_iter()
        .map(|l| Seen {
            backed: backs(&l.corners),
            camera: l.corners.to_vec(),
            kind: SuggestionKind::Quad,
            score: l.shown,
            source: Source::Lines,
            shown: l.shown,
            least: l.least,
            closed: l.closed,
        })
        .collect();
    let prep = Prepared::grey(scene.photo);
    let new = |camera: Vec<Vec2>, kind, score, source, backed| {
        let sides = sides_shown(&prep, &camera);
        Seen {
            shown: shapes::edge_support(&prep, &camera),
            least: sides.iter().copied().fold(1.0, f64::min),
            closed: 1.0,
            camera,
            kind,
            score,
            source,
            backed,
        }
    };
    let mut alone: Vec<Seen> = Vec::new();
    for quad in &closed {
        let known = |list: &[Seen]| list.iter().any(|o| share(quad, &o.camera) > BACKS);
        if alone.len() < CLOSED && !known(&out) && !known(&alone) {
            let quad = quad.to_vec();
            alone.push(new(quad, SuggestionKind::Quad, 0.8, Source::Ground, true));
        }
    }
    out.append(&mut alone);
    let many = FindSettings {
        max: s.max.saturating_mul(3),
        ..*s
    };
    for p in patches::find_surfaces(scene.photo, Some(&scene.map.proj), &many) {
        let backed = p.kind == SuggestionKind::Quad && backs(&p.points);
        if (3..=12).contains(&p.points.len()) {
            out.push(new(p.points, p.kind, p.score, Source::Patch, backed));
        }
    }
    out
}

/// The share of each side that shows an edge.
fn sides_shown(prep: &Prepared, outline: &[Vec2]) -> Vec<f64> {
    sides(outline)
        .map(|(a, b)| shapes::edge_support(prep, &[a, b]))
        .collect()
}

fn sides(outline: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(a, b)| (*a, *b))
}

/// Carries one shape to the projector and measures it.
fn weigh(
    seen: Seen,
    scene: &Scene<'_>,
    grey: &Gray,
    lines: &[Line],
    light: Option<&Light>,
) -> Option<Weighed> {
    let map = scene.map;
    let carried = carry(&seen.camera, map)?;
    let size = Vec2::new(f64::from(map.proj_w), f64::from(map.proj_h));
    let mut beyond = 0.0f64;
    let points: Vec<Vec2> = carried
        .points
        .iter()
        .map(|p| {
            let inside = Vec2::new(p.x.clamp(0.0, size.x), p.y.clamp(0.0, size.y));
            beyond = beyond.max(inside.distance(*p) / size.x);
            inside
        })
        .collect();
    let around: f64 = sides(&points).map(|(a, b)| a.distance(b)).sum();
    let border: f64 = scene.reach.map_or(0.0, |reach| {
        sides(&points)
            .filter(|(a, b)| reach.hugs_border(*a, *b))
            .map(|(a, b)| a.distance(b))
            .sum()
    });
    Some(Weighed {
        shown: seen.shown,
        least: seen.least,
        closed: seen.closed,
        backed: seen.backed,
        source: seen.source,
        step: step(grey, &seen.camera),
        across: lines
            .iter()
            .map(|l| l.across(&grown(&seen.camera, 0.9)))
            .fold(0.0, f64::max),
        read: carried.read,
        light: light.map_or((1.0, 1.0), |l| l.inside(&seen.camera)),
        on_plane: carried.on_plane,
        placed: carried.placed,
        beyond,
        lean: (lean(&seen.camera), lean(&carried.points)),
        border: border / around.max(1e-9),
        offer: Suggestion {
            kind: seen.kind,
            points,
            score: seen.score,
            label: String::new(),
        },
        camera: seen.camera,
    })
}

/// The sine between the opposite sides of a quad, the worse pair; 0 for any other shape.
fn lean(outline: &[Vec2]) -> f64 {
    let [a, b, c, d] = outline else { return 0.0 };
    let sine = |u: Vec2, v: Vec2| u.cross(v).abs() / (u.length() * v.length()).max(1e-9);
    sine(*b - *a, *c - *d).max(sine(*c - *b, *d - *a))
}

/// The step in brightness across the faintest side and the middle one, three pixels in against
/// three out.
fn step(grey: &Gray, outline: &[Vec2]) -> (f64, f64) {
    let mut each: Vec<f64> = sides(outline)
        .map(|(a, b)| {
            let along = b - a;
            let out = Vec2::new(-along.y, along.x) * (3.0 / along.length().max(1e-9));
            let mut across: Vec<f64> = (0..15)
                .map(|k| {
                    let p = a.lerp(b, (f64::from(k) + 0.5) / 15.0);
                    let (q, r) = (p + out, p - out);
                    (grey.sample(q.x, q.y) - grey.sample(r.x, r.y)).abs()
                })
                .collect();
            across.sort_by(f64::total_cmp);
            across[7]
        })
        .collect();
    each.sort_by(f64::total_cmp);
    (
        each.first().copied().unwrap_or(0.0),
        each.get(each.len() / 2).copied().unwrap_or(0.0),
    )
}

/// The middles of evenly spread pixels inside an outline, some 1600 at the most.
fn places(outline: &[Vec2], size: (u32, u32)) -> Vec<(u32, u32)> {
    let (lo, hi) = bounds(outline);
    let step = ((hi.x - lo.x) * (hi.y - lo.y) / 1600.0).sqrt().max(1.0);
    let (x1, y1) = (hi.x.min(f64::from(size.0)), hi.y.min(f64::from(size.1)));
    let mut out = Vec::new();
    let mut y = lo.y.max(0.0);
    while y < y1 {
        let mut x = lo.x.max(0.0);
        while x < x1 {
            let (px, py) = (x.floor(), y.floor());
            if point_in_polygon(Vec2::new(px + 0.5, py + 0.5), outline) {
                out.push((px as u32, py as u32));
            }
            x += step;
        }
        y += step;
    }
    out
}

/// What the projector adds to the room's own light, in the camera's picture.
struct Light {
    size: (u32, u32),
    added: Vec<f32>,
    /// What a well lit place gets.
    full: f64,
}

impl Light {
    fn new(white: &Gray, black: &Gray, map: &Correspondence) -> Self {
        // A phone's exposure follows the projector: the white photo is darker where no light
        // falls, and is put back by what those places lost.
        let gain = exposure::anchor_white_gain(white, black).unwrap_or(1.0);
        let mut added = exposure::divide_f32(white, gain);
        for (a, b) in added.iter_mut().zip(&black.data) {
            *a = (*a - f32::from(*b)).max(0.0);
        }
        let mut read: Vec<f32> = (0..map.proj.len())
            .step_by(7)
            .filter(|&i| map.proj[i][0].is_finite())
            .filter_map(|i| added.get(i).copied())
            .collect();
        read.sort_by(f32::total_cmp);
        let full = read.get(read.len() * 3 / 4).copied().unwrap_or(0.0);
        // A place too bright to tell by how much is lit.
        for (a, w) in added.iter_mut().zip(&white.data) {
            if *w >= 250 {
                *a = a.max(full);
            }
        }
        Self {
            size: (white.width, white.height),
            added,
            full: f64::from(full).max(8.0),
        }
    }

    fn inside(&self, outline: &[Vec2]) -> (f64, f64) {
        let mut found: Vec<f32> = places(outline, self.size)
            .into_iter()
            .filter_map(|(x, y)| self.added.get((y * self.size.0 + x) as usize).copied())
            .collect();
        found.sort_by(f32::total_cmp);
        let at = |tenths: usize| {
            let v = found.get(found.len() * tenths / 10).copied();
            f64::from(v.unwrap_or(0.0)) / self.full
        };
        (at(5), at(4))
    }
}

/// A shape carried to the projector.
struct Carried {
    points: Vec<Vec2>,
    read: f64,
    on_plane: f64,
    placed: f64,
}

/// Carries a shape by the plane of its own readings, or where it has too few, of those just
/// around it, or else each corner by the reading nearest it.
fn carry(outline: &[Vec2], map: &Correspondence) -> Option<Carried> {
    let (mut read, mut on_plane) = (0.0, 0.0);
    for (turn, by) in [0.94, 1.3, 1.7].into_iter().enumerate() {
        let ground = places(&grown(outline, by), (map.cam_w, map.cam_h));
        let found: Vec<(Vec2, Vec2, u8)> = ground
            .iter()
            .filter_map(|&(x, y)| {
                let at = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                Some((at, map.get(x, y)?, map.band((y * map.cam_w + x) as usize)))
            })
            .collect();
        if turn == 0 {
            read = found.len() as f64 / ground.len().max(1) as f64;
        }
        if found.len() < (ground.len() / 25).clamp(12, 60) {
            continue;
        }
        let Some((plane, fits)) = plane(&found, map) else {
            continue;
        };
        if turn == 0 {
            on_plane = fits;
        }
        let points: Vec<Vec2> = outline.iter().filter_map(|&p| plane.map(p)).collect();
        if points.len() == outline.len() {
            return Some(Carried {
                points,
                read,
                on_plane,
                placed: by,
            });
        }
    }
    let centre = middle(outline);
    let points: Option<Vec<Vec2>> = outline.iter().map(|&p| near(map, p, centre)).collect();
    Some(Carried {
        points: points?,
        read,
        on_plane,
        placed: 0.0,
    })
}

/// The plane most of the readings lie on, and the share of them that do. A reading that missed
/// its finest stripes is the middle of a band: it weighs less and may be further off.
fn plane(found: &[(Vec2, Vec2, u8)], map: &Correspondence) -> Option<(Homography, f64)> {
    let every = found.len().div_ceil(READINGS).max(1);
    let some: Vec<&(Vec2, Vec2, u8)> = found.iter().step_by(every).collect();
    let near = (f64::from(map.proj_w.max(map.proj_h)) * 0.002).max(3.0);
    let pairs: Vec<(Vec2, Vec2)> = some.iter().map(|r| (r.0, r.1)).collect();
    let weights: Vec<f64> = some
        .iter()
        .map(|r| Correspondence::band_weight(r.2))
        .collect();
    let limits: Vec<f64> = some
        .iter()
        .map(|r| near.max(Correspondence::band_width(r.2) * 0.75))
        .collect();
    let settings = RansacSettings {
        threshold: near,
        iterations: 200,
        seed: 7,
    };
    let (plane, fits) = homography::ransac_weighted(&pairs, &weights, &limits, &settings)?;
    let all: f64 = weights.iter().sum();
    let on: f64 = weights
        .iter()
        .zip(&fits)
        .filter(|(_, fits)| **fits)
        .map(|(w, _)| w)
        .sum();
    Some((plane, on / all.max(1e-9)))
}

/// The reading at `p`, or up to three pixels from it towards `centre`.
fn near(map: &Correspondence, p: Vec2, centre: Vec2) -> Option<Vec2> {
    let way = centre - p;
    let far = way.length();
    [0.0, 1.0, 2.0, 3.0]
        .into_iter()
        .filter(|d| *d == 0.0 || *d < far)
        .find_map(|d| map.sample(p + way * (d / far.max(1e-9))))
}

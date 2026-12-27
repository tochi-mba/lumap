//! *Snap to edges* that does no harm: each side of an outline goes to a real edge only where
//! the photo proves it, and stays where it is otherwise.
//!
//! The strongest edge near a side is often the wrong one: a door has its leaf, its frame and
//! the frame's shadow within a hand's width. A person who drew an outline was near the edge
//! they meant, so a line counts for less the further off it is, and it has to show along most
//! of the side. When two lines are about as likely, or the other sides fit already and this
//! one would jump, the side is left alone and says why.
//!
//! Distances are weighed in projector pixels, which is how far a hand slips, while what the
//! photo can tell is a matter of camera pixels: one of them can cover four projector pixels.

pub(crate) mod lines;
pub use lines::{Line, Side};

use crate::correspondence::Correspondence;
use crate::homography::{self, RansacSettings};
use crate::image::Gray;
use crate::lens::LensDistortion;
use lines::{Beside, Patch};
use lumap_core::geom::{Homography, Vec2};

/// How far off a side an edge is looked for, in projector pixels.
const REACH: f64 = 26.0;
/// The same in camera pixels: never less than the first, never more than the second.
const REACH_CAMERA: (f64, f64) = (3.0, 40.0);
/// How far a hand slips: a line this far off counts for a third, in projector pixels.
const SLIP: f64 = 12.0;
/// What a lean of a projector pixel takes off a line.
const LEAN: f64 = 0.03;
/// How far a line may be from the photo's true edge, in camera pixels.
const DOUBT: f64 = 0.42;
/// The share of a side a line must show on.
const SHOWN: f64 = 0.75;
/// A line this share as strong as the strongest one near counts in full.
const FAINTER: f64 = 0.4;
/// How many times as likely as the next line a line must be.
const LIKELIER: f64 = 2.5;
/// The least a line must weigh to move a side at all.
const LEAST: f64 = 0.12;
/// How far a side may go to a line that shows all along it, in projector pixels.
const FARTHEST: f64 = 32.0;
/// How many doubts further than "on the edge" a side may go when one other side is on its edge
/// already, and when two are: they show that the hand was careful.
const CAREFUL: (f64, f64) = (3.0, 2.0);
/// A plane whose corners move this much when a quarter of its readings is left out does not
/// say where a side is, in camera pixels.
const SHAKY: f64 = 1.5;
/// The fewest readings a plane is fitted to.
const READINGS: usize = 12;
/// The most of them that are used.
const ENOUGH: usize = 2500;
/// The furthest any corner may go, in projector pixels.
const CORNER: f64 = 48.0;

/// Why a side was left where it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kept {
    /// The scan read too little round it to say where it is in the photo.
    Unread,
    /// Most of it is outside the camera's picture.
    OutOfPicture,
    /// The photo is burnt out along it.
    Burnt,
    /// No straight edge runs along it.
    NoEdge,
    /// Two edges are about as likely.
    TwoEdges,
    /// The only edge is too far off, or too faint, to be sure of.
    TooFar,
    /// Other sides are on their edges already, and this one would jump.
    OthersFit,
}

/// What became of one side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideSnap {
    /// It went to its edge.
    Moved,
    /// It was on its edge already.
    Right,
    /// It stayed where it was.
    Left(Kept),
}

/// An outline after snapping.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapped {
    /// Its corners in projector pixels, in the order they came. A corner between two sides
    /// that stayed is exactly the one that came.
    pub corners: Vec<Vec2>,
    /// What became of the side from each corner to the next.
    pub sides: Vec<SideSnap>,
}

impl Snapped {
    fn unmoved(outline: &[Vec2], why: Kept) -> Self {
        Self {
            corners: outline.to_vec(),
            sides: vec![SideSnap::Left(why); outline.len()],
        }
    }

    /// Whether any side moved.
    #[must_use]
    pub fn moved(&self) -> bool {
        self.sides.contains(&SideSnap::Moved)
    }
}

/// What a scan knows that snapping needs.
#[derive(Clone, Copy)]
pub struct Seen<'a> {
    /// Camera pixel to projector pixel.
    pub corr: &'a Correspondence,
    /// The camera's photo with the projector white.
    pub white: &'a Gray,
    /// And with it black: used where the white one is burnt out.
    pub black: &'a Gray,
    /// How the camera's lens bends its picture, when it does.
    pub lens: Option<&'a LensDistortion>,
    /// How far off camera pixel `i`'s reading may be, in projector pixels.
    pub error: &'a dyn Fn(usize) -> f64,
}

/// The plane an outline lies on, from the readings inside it.
struct Plane {
    /// Straightened camera pixels to projector pixels.
    map: Homography,
    /// The outline as the camera sees it on that plane.
    seen: Vec<Vec2>,
    /// How far each of those corners moves when a quarter of the readings is left out.
    shakes: Vec<f64>,
}

/// A side with what the photo shows beside it.
struct Looked {
    side: Side,
    /// Projector pixels to a camera pixel across it.
    scale: f64,
    /// A line this near, in camera pixels, is where the side is already.
    still: f64,
    beside: Option<Beside>,
}

fn holds(poly: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

fn plane(scan: &Seen<'_>, outline: &[Vec2]) -> Option<Plane> {
    let corr = scan.corr;
    let mut all: Vec<(usize, Vec2, Vec2)> = Vec::new();
    for y in 0..corr.cam_h {
        for x in 0..corr.cam_w {
            if let Some(p) = corr.get(x, y).filter(|p| holds(outline, *p)) {
                let cam = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let cam = scan.lens.map_or(cam, |l| l.undistort(cam));
                all.push((y as usize * corr.cam_w as usize + x as usize, cam, p));
            }
        }
    }
    if all.len() < READINGS {
        return None;
    }
    let every = all.len().div_ceil(ENOUGH);
    let used: Vec<_> = all.into_iter().step_by(every).collect();
    let pairs: Vec<(Vec2, Vec2)> = used.iter().map(|(_, c, p)| (*c, *p)).collect();
    let weights: Vec<f64> = used
        .iter()
        .map(|(i, _, _)| (scan.error)(*i).max(1.0).powi(-2))
        .collect();
    let limits: Vec<f64> = used
        .iter()
        .map(|(i, _, _)| Correspondence::band_tolerance(corr.band(*i)))
        .collect();
    let settings = RansacSettings {
        threshold: 4.0,
        iterations: 300,
        seed: 11,
    };
    let (map, on) = homography::ransac_weighted(&pairs, &weights, &limits, &settings)?;
    let kept: Vec<usize> = (0..pairs.len()).filter(|i| on[*i]).collect();
    if kept.len() < READINGS {
        return None;
    }
    let through = |h: &Homography| -> Option<Vec<Vec2>> {
        outline
            .iter()
            .map(|p| h.unmap(*p).filter(|c| c.is_finite()))
            .collect()
    };
    let seen = through(&map)?;
    let mx = middle(kept.iter().map(|i| pairs[*i].0.x).collect());
    let my = middle(kept.iter().map(|i| pairs[*i].0.y).collect());
    let mut shakes = vec![0.0f64; outline.len()];
    for quarter in 0..4u8 {
        let of = |c: Vec2| u8::from(c.x > mx) + 2 * u8::from(c.y > my);
        let rest: Vec<usize> = kept
            .iter()
            .copied()
            .filter(|i| of(pairs[*i].0) != quarter)
            .collect();
        let some: Vec<_> = rest.iter().map(|i| pairs[*i]).collect();
        let weigh: Vec<f64> = rest.iter().map(|i| weights[*i]).collect();
        let other = homography::fit_weighted(&some, &weigh).and_then(|h| through(&h));
        for (k, shake) in shakes.iter_mut().enumerate() {
            let by = other.as_ref().map_or(f64::MAX, |o| o[k].distance(seen[k]));
            *shake = shake.max(by);
        }
    }
    Some(Plane { map, seen, shakes })
}

fn side_of(seen: &[Vec2], i: usize, turn: f64) -> Option<Side> {
    let (a, b) = (seen[i], seen[(i + 1) % seen.len()]);
    let d = b - a;
    let len = d.length();
    (len > 1e-6 && len.is_finite()).then(|| Side {
        a,
        b,
        out: Vec2::new(d.y, -d.x).scale(turn / len),
    })
}

/// Every side with the lines beside it. `None` when the outline has no shape in the photo.
fn look(scan: &Seen<'_>, plane: &Plane, unit: f64, reach: Option<f64>) -> Option<Vec<Looked>> {
    let n = plane.seen.len();
    let area: f64 = (0..n)
        .map(|i| plane.seen[i].cross(plane.seen[(i + 1) % n]))
        .sum();
    let turn = if area < 0.0 { -1.0 } else { 1.0 };
    let bend = |p: Vec2| scan.lens.map_or(p, |l| l.distort(p));
    let in_photo: Vec<Vec2> = plane.seen.iter().map(|p| bend(*p)).collect();
    let far = reach.unwrap_or(REACH_CAMERA.1).min(REACH_CAMERA.1);
    let patch = Patch::new(scan.white, scan.black, &in_photo, far);
    (0..n)
        .map(|i| {
            let side = side_of(&plane.seen, i, turn)?;
            let mid = side.a.lerp(side.b, 0.5);
            let half = side.out.scale(0.5);
            let scale = plane
                .map
                .map(mid - half)?
                .distance(plane.map.map(mid + half)?);
            let shake = plane.shakes[i].max(plane.shakes[(i + 1) % n]);
            let known = shake <= SHAKY && scale.is_finite() && scale > 1e-6;
            let r = reach.unwrap_or((REACH * unit / scale).max(REACH_CAMERA.0));
            let beside = known.then(|| {
                patch.as_ref().map_or_else(Beside::default, |p| {
                    p.beside(side, r.min(REACH_CAMERA.1), &bend)
                })
            });
            Some(Looked {
                side,
                scale,
                still: 3.0 * DOUBT.hypot(0.5 * shake.min(SHAKY)),
                beside,
            })
        })
        .collect()
}

/// The line a side goes to, or what else becomes of it.
fn choose(at: &Looked, unit: f64) -> Result<Line, SideSnap> {
    let left = |why| Err(SideSnap::Left(why));
    let Some(beside) = &at.beside else {
        return left(Kept::Unread);
    };
    if beside.inside < 0.5 {
        return left(Kept::OutOfPicture);
    }
    let shown: Vec<&Line> = beside.lines.iter().filter(|l| l.shown >= SHOWN).collect();
    let strongest = shown.iter().map(|l| l.strength).fold(1.0, f64::max);
    let off = |l: &Line| at.scale / unit * l.a.hypot(l.b) / std::f64::consts::SQRT_2;
    let mut lines: Vec<(f64, &Line)> = shown
        .into_iter()
        .map(|l| {
            let lean = (l.b - l.a).abs() * at.scale / unit;
            let strong = (l.strength / (FAINTER * strongest)).min(1.0);
            let near = (-off(l) / SLIP - lean * LEAN).exp();
            (l.shown.powi(3) * strong * near, l)
        })
        .collect();
    lines.sort_by(|x, y| y.0.total_cmp(&x.0));
    let Some(&(weight, best)) = lines.first() else {
        let burnt = beside.burnt > 0.4;
        return left(if burnt { Kept::Burnt } else { Kept::NoEdge });
    };
    // The place it has is a good answer as soon as no other line is clearly better.
    if lines
        .iter()
        .any(|(w, l)| l.furthest() <= at.still && w * LIKELIER >= weight)
    {
        return Err(SideSnap::Right);
    }
    let rival = lines.iter().skip(1).find(|(_, l)| l.apart(best, 1.5));
    if rival.is_some_and(|(w, _)| weight < LIKELIER * w) {
        return left(Kept::TwoEdges);
    }
    // The better a line shows, the further a side may go to it.
    if off(best) > FARTHEST * (best.shown - 0.3) / 0.7 || weight < LEAST {
        return left(Kept::TooFar);
    }
    Ok(*best)
}

/// Where two lines cross, each a point and a direction.
fn crossing(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> Option<Vec2> {
    let turn = a.1.cross(b.1);
    // Under about 3 degrees the crossing says nothing.
    if turn.abs() < 0.05 * a.1.length() * b.1.length() {
        return None;
    }
    let p = a.0 + a.1.scale((b.0 - a.0).cross(b.1) / turn);
    p.is_finite().then_some(p)
}

/// The new corners, in projector pixels, or `None` when the lines do not make a shape like
/// the one that came.
fn crossed(
    plane: &Plane,
    looked: &[Looked],
    chosen: &[Option<Line>],
    outline: &[Vec2],
    unit: f64,
) -> Option<Vec<Vec2>> {
    let n = outline.len();
    let lines: Vec<(Vec2, Vec2)> = looked
        .iter()
        .zip(chosen)
        .map(|(at, line)| {
            let (a, b) = line.map_or((0.0, 0.0), |l| (l.a, l.b));
            let from = at.side.a + at.side.out.scale(a);
            (from, at.side.b + at.side.out.scale(b) - from)
        })
        .collect();
    let corners: Vec<Vec2> = (0..n)
        .map(|i| {
            let before = (i + n - 1) % n;
            if chosen[before].is_none() && chosen[i].is_none() {
                return Some(outline[i]);
            }
            let to = plane.map.map(crossing(lines[before], lines[i])?)?;
            (to.distance(outline[i]) <= CORNER * unit).then_some(to)
        })
        .collect::<Option<_>>()?;
    // Every corner still turns the way it did.
    let turns = |c: &[Vec2], i: usize| {
        let (p, q, r) = (c[(i + n - 1) % n], c[i], c[(i + 1) % n]);
        (q - p).cross(r - q)
    };
    (0..n)
        .all(|i| turns(outline, i) * turns(&corners, i) >= 0.0)
        .then_some(corners)
}

/// Puts each side of a closed `outline` (projector pixels, three corners or more) on the
/// straight edge it was meant for, where the photo tells which that is. `reach` is how far off
/// an edge is looked for in camera pixels; without one it is as far as a hand slips.
#[must_use]
pub fn snap(scan: &Seen<'_>, outline: &[Vec2], reach: Option<f64>) -> Snapped {
    let unread = || Snapped::unmoved(outline, Kept::Unread);
    if outline.len() < 3 || outline.iter().any(|p| !p.is_finite()) {
        return unread();
    }
    // A slip of the hand is a share of the picture: on a 4K projector it is twice the pixels.
    let unit = (f64::from(scan.corr.proj_w.max(scan.corr.proj_h)) / 1920.0).max(1.0);
    let Some(plane) = plane(scan, outline) else {
        return unread();
    };
    let Some(looked) = look(scan, &plane, unit, reach) else {
        return unread();
    };
    let mut sides: Vec<SideSnap> = Vec::new();
    let mut chosen: Vec<Option<Line>> = Vec::new();
    for at in &looked {
        let (side, line) = match choose(at, unit) {
            Ok(line) => (SideSnap::Moved, Some(line)),
            Err(side) => (side, None),
        };
        sides.push(side);
        chosen.push(line);
    }
    let right = sides.iter().filter(|s| **s == SideSnap::Right).count();
    let most = match right {
        0 => f64::INFINITY,
        1 => CAREFUL.0,
        _ => CAREFUL.1,
    };
    for ((side, line), at) in sides.iter_mut().zip(&mut chosen).zip(&looked) {
        if line.is_some_and(|l| l.furthest() > most * at.still) {
            *line = None;
            *side = SideSnap::Left(Kept::OthersFit);
        }
    }
    if let Some(corners) = crossed(&plane, &looked, &chosen, outline, unit) {
        return Snapped { corners, sides };
    }
    for side in &mut sides {
        if *side == SideSnap::Moved {
            *side = SideSnap::Left(Kept::TooFar);
        }
    }
    Snapped {
        corners: outline.to_vec(),
        sides,
    }
}

#[cfg(test)]
mod tests;

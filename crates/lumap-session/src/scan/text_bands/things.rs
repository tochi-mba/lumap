//! The things of a room text can lie on: the owner's own surfaces, what the scan found, and the
//! wall behind them.

use super::room::{bounds, Plane, Room};
use crate::state::surface_shape;
use lumap_core::geom::{Homography, Vec2};
use lumap_core::mask::{combined_coverage, Mask};
use lumap_core::project::Surface;
use lumap_vision::features::polygon_area;

/// A surface over this share of the picture is the whole picture, not one thing in the room.
const WHOLE_PICTURE: f64 = 0.85;
/// A thing under this share of another's size stands on it, and no text runs across it.
const STANDS_ON: f64 = 0.5;
/// A found face with this share of it under the owner's own surfaces is one of them again.
const SAME_THING: f64 = 0.6;
/// How far a found face's sides may lean from level and plumb, as the sine of the angle, for
/// text to follow them: about 12 degrees.
const LEAN: f64 = 0.2;

/// One thing text can lie on.
pub(super) struct Thing<'a> {
    /// What it is called after "On the".
    pub name: String,
    /// The owner's surface it is, `None` for what only the scan found.
    pub surface: Option<&'a Surface>,
    /// Its outline in projector pixels.
    pub outline: Mask,
    /// Its size in square projector pixels.
    pub area: f64,
    /// Its four corners, when it has four.
    corners: Option<[Vec2; 4]>,
    /// The wall itself, whose plane the scan has already found.
    wall: bool,
}

impl<'a> Thing<'a> {
    fn new(name: String, points: Vec<Vec2>, corners: Option<[Vec2; 4]>) -> Self {
        let area = polygon_area(&points);
        Self {
            name,
            surface: None,
            outline: Mask::window(points),
            area,
            corners,
            wall: false,
        }
    }

    /// The owner's surface `s` in a picture of `size` pixels.
    pub fn own(s: &'a Surface, size: Vec2) -> Self {
        let points = surface_shape(s)
            .outline
            .iter()
            .map(|p| Vec2::new(f64::from(p[0]) * size.x, f64::from(p[1]) * size.y))
            .collect();
        let corners = s
            .warp
            .outer_corners()
            .map(|c| Vec2::new(c.x * size.x, c.y * size.y));
        Self {
            surface: Some(s),
            ..Self::new(s.id.clone(), points, Some(corners))
        }
    }

    /// Something with `points` round it that nobody has named.
    pub fn found(name: String, points: &[Vec2]) -> Self {
        let corners = <[Vec2; 4]>::try_from(points).ok();
        Self::new(name, points.to_vec(), corners)
    }

    /// Whether the owner's surface shows its picture at projector point `at`: no cut-out there.
    pub fn shows(&self, at: Vec2, size: Vec2) -> bool {
        let Some(s) = self.surface.filter(|s| !s.masks.is_empty()) else {
            return true;
        };
        s.warp
            .output_to_uv(Vec2::new(at.x / size.x, at.y / size.y))
            .is_some_and(|uv| combined_coverage(&s.masks, uv) >= 0.99)
    }

    /// The plane it lies in.
    pub fn plane(&self, room: &Room<'_>) -> Option<Plane> {
        if let Some(wall) = room.scan.wall.as_ref().filter(|_| self.wall) {
            let read = wall.off.iter().flatten().count().max(1);
            let on = wall
                .cells
                .iter()
                .filter(|c| **c == lumap_vision::screen::Cell::Wall)
                .count();
            return Some(Plane {
                map: wall.map,
                flat: (on as f64 / read as f64).min(1.0),
            });
        }
        room.plane(&self.outline)
    }

    /// The box, in projector pixels, that places on it are cut from, its sides the way text runs:
    /// along the owner's surface; along a found face that stands square; and else level and plumb
    /// as the camera sees it.
    pub fn frame(&self, plane: &Plane) -> Option<[Vec2; 4]> {
        if let (Some(c), true) = (self.corners, self.surface.is_some()) {
            return Homography::unit_square_to(c).ok().map(|_| c);
        }
        if let Some(c) = self.corners.filter(|c| stands_square(c, plane)) {
            return Some(upright(c));
        }
        let seen: Vec<Vec2> = self
            .outline
            .points
            .iter()
            .map(|p| plane.map.unmap(*p))
            .collect::<Option<_>>()?;
        let (lo, hi) = bounds(&seen)?;
        let mut out = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
        for c in &mut out {
            *c = plane.map.map(*c).filter(|p| p.is_finite())?;
        }
        Some(upright(out))
    }
}

/// Whether a face's sides run level and plumb as the camera sees them.
fn stands_square(corners: &[Vec2; 4], plane: &Plane) -> bool {
    if Homography::unit_square_to(*corners).is_err() {
        return false;
    }
    let mut seen = [Vec2::ZERO; 4];
    for (slot, c) in seen.iter_mut().zip(corners) {
        match plane.map.unmap(*c).filter(|p| p.is_finite()) {
            Some(p) => *slot = p,
            None => return false,
        }
    }
    let square = |side: Vec2| side.x.abs().min(side.y.abs()) <= LEAN * side.length();
    square((seen[1] - seen[0]) + (seen[2] - seen[3]))
        && square((seen[3] - seen[0]) + (seen[2] - seen[1]))
}

/// The same four corners named so that a picture in them stands upright in the projector's
/// picture: top left, top right, bottom right, bottom left. A camera held on its side sees them
/// in another order.
pub(super) fn upright(mut c: [Vec2; 4]) -> [Vec2; 4] {
    let turn: f64 = (0..4).map(|i| c[i].cross(c[(i + 1) % 4])).sum();
    if turn < 0.0 {
        c.reverse();
    }
    let along = |k: usize| (c[(k + 1) % 4] - c[k]).x + (c[(k + 3) % 4] - c[k]).y;
    let first = (1..4).fold(0, |best, k| if along(k) > along(best) { k } else { best });
    std::array::from_fn(|i| c[(first + i) % 4])
}

/// Everything in the room text can lie on, the owner's own surfaces first. `showing` is the
/// surface that shows the text now: it is what moves, so it is neither offered nor in the way.
pub(super) fn all<'a>(
    room: &Room<'_>,
    surfaces: &'a [Surface],
    showing: Option<&str>,
    given: &dyn Fn(usize) -> Option<String>,
) -> Vec<Thing<'a>> {
    let size = room.size();
    let picture = size.x * size.y;
    let mut things: Vec<Thing<'a>> = surfaces
        .iter()
        .filter(|s| s.visible && s.output == room.scan.projector && showing != Some(s.id.as_str()))
        .map(|s| Thing::own(s, size))
        .filter(|t| t.area > 0.0 && t.area < WHOLE_PICTURE * picture)
        .collect();
    let own = things.len();
    for (i, f) in room.scan.found.iter().enumerate() {
        let name = given(i).unwrap_or_else(|| plain(&f.label));
        let thing = Thing::found(name, &f.points);
        if thing.area > 0.0 && !covered(&thing, &things[..own]) {
            things.push(thing);
        }
    }
    if room.scan.wall.is_some() {
        let corners = [
            Vec2::ZERO,
            Vec2::new(size.x, 0.0),
            size,
            Vec2::new(0.0, size.y),
        ];
        let mut wall = Thing::new("wall".into(), corners.to_vec(), None);
        wall.wall = true;
        things.push(wall);
    }
    things
}

/// What stands on `things[of]`: the owner's smaller surfaces, and on what only the scan found
/// the smaller faces it found too.
pub(super) fn standing_on(things: &[Thing<'_>], of: usize) -> Vec<Mask> {
    let host = &things[of];
    things
        .iter()
        .enumerate()
        .filter(|(i, t)| *i != of && t.area < STANDS_ON * host.area)
        .filter(|(_, t)| t.surface.is_some() || host.surface.is_none())
        .map(|(_, t)| t.outline.clone())
        .collect()
}

/// Whether most of `thing` lies under the owner's surfaces.
fn covered(thing: &Thing<'_>, own: &[Thing<'_>]) -> bool {
    const ACROSS: u32 = 12;
    let Some((lo, hi)) = bounds(&thing.outline.points) else {
        return true;
    };
    let share = |i: u32| (f64::from(i) + 0.5) / f64::from(ACROSS);
    let (mut all, mut under) = (0u32, 0u32);
    for j in 0..ACROSS {
        for i in 0..ACROSS {
            let at = Vec2::new(
                lo.x + (hi.x - lo.x) * share(i),
                lo.y + (hi.y - lo.y) * share(j),
            );
            if thing.outline.contains(at) {
                all += 1;
                under += u32::from(own.iter().any(|o| o.outline.contains(at)));
            }
        }
    }
    f64::from(under) >= SAME_THING * f64::from(all)
}

/// The scan's own name for a found face as it reads in a sentence: `"Tall panel, left"` is
/// `"tall panel (left)"`.
fn plain(label: &str) -> String {
    let label = label.trim();
    let mut letters = label.chars();
    let lower: String = match letters.next() {
        Some(first) => first.to_lowercase().chain(letters).collect(),
        None => return "found face".into(),
    };
    match lower.split_once(", ") {
        Some((what, place)) => format!("{what} ({place})"),
        None => lower,
    }
}

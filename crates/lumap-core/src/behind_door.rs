//! *Somebody's in there*: light round a closed door, as if a bright room were behind it.
//!
//! The look is put on a door's surface. It makes a second surface behind the door, a little
//! larger on every side, and shows the look's light there; the door itself shows black. So the
//! door's face stays dark and the light falls only on the wall and the floor round it.
//!
//! The larger surface is the door's own corner pin carried on outwards ([`grown`]): the door's
//! homography applied to a square that reaches [`REACH`] door widths past each side, and past
//! the top and the bottom by the same number of projector pixels. So in the larger surface's
//! picture the door sits at a known place, a margin of the same number of pixels all round,
//! and the look draws its light from exactly there. Even where the look's idea of the door is
//! a little off (two doors of different shapes share one look), the door's black is drawn on
//! top, so its face is never lit.

use crate::geom::{Homography, Vec2};
use crate::looks::Look;
use crate::project::{BlendMode, Crop, Fit, Project, Source, SourceKind, Surface};
use crate::warp::{Quad, WarpKind};

/// How far the light's surface reaches past each side of the door, in door widths. The look's
/// spill goes at most a quarter of the door's width and fades to nothing inside this, so the
/// light ends before the surface does.
pub const REACH: f64 = 0.3;

/// What the light's surface is called: the door's id with this after it.
pub const BEHIND: &str = "-light-behind";

/// The id of the surface behind `door` that carries its light.
#[must_use]
pub fn behind_id(door: &str) -> String {
    format!("{door}{BEHIND}")
}

/// The door that the surface `id` carries the light of, when it is such a surface and its door
/// is still in the show.
#[must_use]
pub fn door_of<'a>(project: &Project, id: &'a str) -> Option<&'a str> {
    let door = id.strip_suffix(BEHIND)?;
    project.surface(door).is_some().then_some(door)
}

/// How far past its sides and past its top and bottom the light's surface reaches, in the
/// door's own 0 to 1 measure, for a door `wide` by `tall` pixels on its projector: the same
/// number of pixels on every side.
#[must_use]
pub fn reach(wide: f64, tall: f64) -> (f64, f64) {
    (REACH, REACH * wide / tall)
}

/// The door's corners (top left, top right, bottom right, bottom left) carried outwards by
/// `by` (across, down) in its own measure, in perspective as the door is. A door so slanted
/// that its perspective would pass the horizon that far out grows by a half, a quarter or an
/// eighth as much instead, and one that cannot grow at all keeps its own corners: the light's
/// surface never folds over.
#[must_use]
pub fn grown(corners: [Vec2; 4], by: (f64, f64)) -> [Vec2; 4] {
    let Ok(h) = Homography::unit_square_to(corners) else {
        return corners;
    };
    for k in [1.0, 0.5, 0.25, 0.125] {
        let (a, b) = (by.0 * k, by.1 * k);
        let at = [(-a, -b), (1.0 + a, -b), (1.0 + a, 1.0 + b), (-a, 1.0 + b)];
        let carried: Option<Vec<Vec2>> = at
            .iter()
            .map(|&(u, v)| h.map(Vec2::new(u, v)).filter(|p| p.is_finite()))
            .collect();
        if let Some(c) = carried {
            let c = [c[0], c[1], c[2], c[3]];
            if same_turn(&corners, &c) {
                return c;
            }
        }
    }
    corners
}

/// Whether `b` is a convex outline winding the same way round as `a`, with every corner of
/// `a` inside it.
fn same_turn(a: &[Vec2; 4], b: &[Vec2; 4]) -> bool {
    let cross = |o: Vec2, s: Vec2, t: Vec2| (s.x - o.x) * (t.y - o.y) - (s.y - o.y) * (t.x - o.x);
    let way: f64 = (0..4)
        .map(|i| {
            let (s, t) = (a[i], a[(i + 1) % 4]);
            s.x * t.y - t.x * s.y
        })
        .sum();
    way.abs() > 1e-12
        && (0..4).all(|i| {
            let (o, s) = (b[i], b[(i + 1) % 4]);
            cross(o, s, b[(i + 2) % 4]) * way > 0.0 && a.iter().all(|&p| cross(o, s, p) * way > 0.0)
        })
}

/// A black, opaque solid in the show: the one already there (named `off...`, as the Library
/// makes for a tile taken off) or a new one. Returns its id.
pub fn black_source(project: &mut Project) -> String {
    let existing = project
        .sources
        .iter()
        .find(|s| {
            s.id.starts_with("off")
                && matches!(
                    s.kind,
                    SourceKind::Solid { color }
                        if color[0].abs() + color[1].abs() + color[2].abs() < 1e-4
                            && (color[3] - 1.0).abs() < 1e-4
                )
        })
        .map(|s| s.id.clone());
    existing.unwrap_or_else(|| {
        let fresh = project.fresh_id("off");
        project.sources.push(Source {
            id: fresh.clone(),
            kind: SourceKind::Solid {
                color: [0.0, 0.0, 0.0, 1.0],
            },
        });
        fresh
    })
}

/// How big the door `surface` is on its projector, in pixels across and down.
fn door_size(project: &Project, door: &Surface, corners: &[Vec2; 4]) -> Option<(f64, f64)> {
    let (ow, oh) = project.output(&door.output).map_or((1.0, 1.0), |o| {
        (f64::from(o.width.max(1)), f64::from(o.height.max(1)))
    });
    let side = |a: usize, b: usize| {
        ((corners[a].x - corners[b].x) * ow).hypot((corners[a].y - corners[b].y) * oh)
    };
    let wide = 0.5 * (side(0, 1) + side(3, 2));
    let tall = 0.5 * (side(0, 3) + side(1, 2));
    (wide > 1e-9 && tall > 1e-9 && wide.is_finite() && tall.is_finite()).then_some((wide, tall))
}

/// The door `door_id`'s corners and how far its light's surface reaches past it ([`reach`]);
/// `None` when there is no such surface or it has no size.
pub(crate) fn shape(project: &Project, door_id: &str) -> Option<([Vec2; 4], (f64, f64))> {
    let door = project.surface(door_id)?;
    let corners = match &door.warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(mesh) => mesh.outer_quad().corners,
    };
    let (wide, tall) = door_size(project, door, &corners)?;
    Some((corners, reach(wide, tall)))
}

/// Whether a point (0 to 1 across and down a projector's picture) is in that picture at all:
/// what `place` knows of where a projector reaches when no scan says more.
#[must_use]
pub fn in_picture(_projector: &str, at: Vec2) -> bool {
    (0.0..=1.0).contains(&at.x) && (0.0..=1.0).contains(&at.y)
}

/// Puts `look` round the door `surface` with [`in_picture`] for where the projector reaches.
pub(crate) fn place(look: &Look, project: &mut Project, surface: &str) -> bool {
    place_with(look, project, surface, &in_picture)
}

/// Puts `look` round the door `surface` (or round the door of a light surface it is given):
/// the look's source on a surface grown from the door's corners, drawn just before the door,
/// and the door itself black. A side whose light `lit` says its projector cannot throw (told a
/// projector's id and a point of its picture) is turned off, as is a side turned off before
/// ([`sides`]). Putting it on again grows the light's surface again from where the door's
/// corners are now and changes nothing else. Returns false, changing nothing, when there is no
/// such surface, it has no size, or no side of it can be lit ([`sides::NOWHERE`] says so).
pub fn place_with(
    look: &Look,
    project: &mut Project,
    surface: &str,
    lit: &dyn Fn(&str, Vec2) -> bool,
) -> bool {
    let door_id = door_of(project, surface).unwrap_or(surface).to_string();
    let Some((corners, by)) = shape(project, &door_id) else {
        return false;
    };
    let Some(reached) = sides::reached(project, &door_id, lit) else {
        return false;
    };
    let was_off = sides::off(project, &door_id);
    let off: Vec<sides::Side> = sides::Side::ALL
        .into_iter()
        .filter(|s| !reached[s.index()] || was_off[s.index()])
        .collect();
    if off.len() == sides::Side::ALL.len() {
        return false;
    }
    let Some(door) = project.surface(&door_id) else {
        return false;
    };
    let light = Surface {
        id: behind_id(&door_id),
        source: look.source_id(),
        blend_mode: BlendMode::Screen,
        crop: Crop::default(),
        fit: Fit::default(),
        source_quad: None,
        warp: WarpKind::Quad(Quad {
            corners: grown(corners, by),
        }),
        masks: off.iter().map(|s| s.mask(sides::margins(by))).collect(),
        locked: false,
        pins: Vec::new(),
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        visible: true,
        opacity: 1.0,
        ..door.clone()
    };
    let id = look.source_id();
    let kind = look.source_kind();
    match project.sources.iter_mut().find(|s| s.id == id) {
        Some(existing) => existing.kind = kind,
        None => project.sources.push(Source { id, kind }),
    }
    let black = black_source(project);
    if let Some(i) = project.surfaces.iter().position(|s| s.id == light.id) {
        project.surfaces[i] = light;
    } else {
        // Just before the door at the door's height, so it draws right under it.
        let at = project
            .surfaces
            .iter()
            .position(|s| s.id == door_id)
            .unwrap_or(0);
        project.surfaces.insert(at, light);
    }
    if let Some(d) = project.surface_mut(&door_id) {
        d.source = black;
        d.fit = Fit::default();
        d.blend_mode = BlendMode::Normal;
    }
    true
}

/// Why `look` cannot go round the door `surface`, in words a person can act on: `None` when
/// it can, or when it is not a look that goes round a door.
#[must_use]
pub fn refusal(
    look: &Look,
    project: &Project,
    surface: &str,
    lit: &dyn Fn(&str, Vec2) -> bool,
) -> Option<&'static str> {
    if look.kind != crate::project::GeneratorKind::SomebodysInThere {
        return None;
    }
    let door_id = door_of(project, surface).unwrap_or(surface);
    match sides::reached(project, door_id, lit) {
        Some(r) if r.iter().any(|&on| on) => None,
        Some(_) => Some(sides::NOWHERE),
        None => Some(sides::NO_SIZE),
    }
}

/// The sides of the light round a door: which ones its projector reaches, and switching each
/// off and on.
#[path = "behind_door_sides.rs"]
pub mod sides;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "behind_door_tests.rs"]
mod tests;

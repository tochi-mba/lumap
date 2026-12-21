//! The four sides of the light round a door, and which of them are lit.
//!
//! A projector often does not reach every side of a door: the beam ends above the floor, or a
//! piece of furniture stands in front of the bottom. Light drawn there would land nowhere, or
//! on the furniture. So each side of the light can be off, and off is one thing whoever turned
//! it off: a cut-out on the light's surface covering that side's band ([`Side::mask`]), exactly
//! what a person would draw to mask it off. When the look is put on, [`reached`] turns off the
//! sides the projector cannot throw; a person can turn any side off or back on ([`set`]).

use super::{behind_id, shape, Vec2};
use crate::geom::Homography;
use crate::mask::Mask;
use crate::project::Project;

/// Said when the look is put on a door none of whose sides its projector can light.
pub const NOWHERE: &str = "The projector does not reach the wall round any side of this door, so \
     its light would fall nowhere. Move the door's surface, or the projector, so there is some \
     wall round the door in the picture.";

/// Said when the look is put on a surface with no size.
pub const NO_SIZE: &str =
    "This surface has no size, so there is no door to light round. Drag its corners apart first.";

/// Said beside a side that is off because its projector does not reach it.
pub const OUT_OF_REACH: &str = "Off: the projector does not reach the wall on this side.";

/// One side of a door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Over the top.
    Top,
    /// Down the right.
    Right,
    /// The gap along the floor.
    Bottom,
    /// Down the left.
    Left,
}

impl Side {
    /// Every side, clockwise from the top.
    pub const ALL: [Self; 4] = [Self::Top, Self::Right, Self::Bottom, Self::Left];

    /// Where it is in [`Side::ALL`].
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Top => 0,
            Self::Right => 1,
            Self::Bottom => 2,
            Self::Left => 3,
        }
    }

    /// What its switch says.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Top => "Light over the top",
            Self::Right => "Light down the right side",
            Self::Bottom => "Light the gap along the floor",
            Self::Left => "Light down the left side",
        }
    }

    /// The two corners of the light's surface (0 to 1) its band starts from, in order.
    fn ends(self) -> [Vec2; 2] {
        let c = |x: f64, y: f64| Vec2::new(x, y);
        match self {
            Self::Top => [c(0.0, 0.0), c(1.0, 0.0)],
            Self::Right => [c(1.0, 0.0), c(1.0, 1.0)],
            Self::Bottom => [c(1.0, 1.0), c(0.0, 1.0)],
            Self::Left => [c(0.0, 1.0), c(0.0, 0.0)],
        }
    }

    /// The cut-out that turns this side off on the light's surface: its band, from the surface's
    /// edge in to the door's, split from the next side's along the diagonal at each corner.
    /// `margins` is how far in the door is, across and down, as a share of the surface
    /// ([`margins`]).
    #[must_use]
    pub fn mask(self, margins: (f64, f64)) -> Mask {
        let (kx, ky) = margins;
        let inner = |p: Vec2| {
            Vec2::new(
                if p.x < 0.5 { kx } else { 1.0 - kx },
                if p.y < 0.5 { ky } else { 1.0 - ky },
            )
        };
        let [a, b] = self.ends();
        Mask::hole(vec![a, b, inner(b), inner(a)])
    }

    /// The side a cut-out turns off, when it is one [`Side::mask`] made.
    #[must_use]
    pub fn of(mask: &Mask) -> Option<Self> {
        if !mask.subtract || mask.points.len() != 4 {
            return None;
        }
        Self::ALL
            .into_iter()
            .find(|s| s.ends() == [mask.points[0], mask.points[1]])
    }
}

/// How far in the door sits on its light's surface, across and down, as a share of the surface,
/// for a surface that reaches `by` past it ([`super::reach`]).
#[must_use]
pub fn margins(by: (f64, f64)) -> (f64, f64) {
    (by.0 / (1.0 + 2.0 * by.0), by.1 / (1.0 + 2.0 * by.1))
}

/// Which sides of the door `door_id` its projector can light, in [`Side::ALL`]'s order: `lit`
/// is told the projector's id and a point of its picture (0 to 1). A side is lit when the
/// door's edge on that side is all in reach and most of the band just outside it is. `None`
/// when there is no such door or it has no size.
pub fn reached(
    project: &Project,
    door_id: &str,
    lit: &dyn Fn(&str, Vec2) -> bool,
) -> Option<[bool; 4]> {
    let (corners, (a, b)) = shape(project, door_id)?;
    let output = project.surface(door_id)?.output.clone();
    let h = Homography::unit_square_to(corners).ok()?;
    let at = |u: f64, v: f64| {
        h.map(Vec2::new(u, v))
            .filter(|p| p.is_finite())
            .is_some_and(|p| lit(&output, p))
    };
    Some(Side::ALL.map(|side| {
        // A point `out` past this side's edge, `t` of the way along it.
        let point = |t: f64, out: f64| match side {
            Side::Top => (t, -out * b),
            Side::Bottom => (t, 1.0 + out * b),
            Side::Left => (-out * a, t),
            Side::Right => (1.0 + out * a, t),
        };
        let along = [0.15, 0.5, 0.85];
        let edge = along.iter().all(|&t| {
            let (u, v) = point(t, 0.1);
            at(u, v)
        });
        let band = along
            .iter()
            .filter(|&&t| {
                let (u, v) = point(t, 0.4);
                at(u, v)
            })
            .count();
        edge && band >= 2
    }))
}

/// Which sides of the light round the door `door_id` are off, in [`Side::ALL`]'s order: all on
/// when it has no light.
#[must_use]
pub fn off(project: &Project, door_id: &str) -> [bool; 4] {
    let mut off = [false; 4];
    if let Some(light) = project.surface(&behind_id(door_id)) {
        for side in light.masks.iter().filter_map(Side::of) {
            off[side.index()] = true;
        }
    }
    off
}

/// Turns one side of the light round the door `door_id` on or off. Returns false when the door
/// has no light, or the side already was so.
pub fn set(project: &mut Project, door_id: &str, side: Side, on: bool) -> bool {
    let Some((_, by)) = shape(project, door_id) else {
        return false;
    };
    let Some(light) = project.surface_mut(&behind_id(door_id)) else {
        return false;
    };
    let was_on = !light.masks.iter().any(|m| Side::of(m) == Some(side));
    if was_on == on {
        return false;
    }
    if on {
        light.masks.retain(|m| Side::of(m) != Some(side));
    } else {
        light.masks.push(side.mask(margins(by)));
    }
    true
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{behind_id, in_picture};
    use super::*;
    use crate::looks::find;
    use crate::project::demo_project;
    use crate::warp::{Quad, WarpKind};

    /// The demo with `wall-left` made a door whose bottom edge is at `bottom` down the picture.
    fn door_to(bottom: f64) -> Project {
        let mut p = demo_project();
        p.surface_mut("wall-left").unwrap().warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.4, 0.3),
                Vec2::new(0.6, 0.3),
                Vec2::new(0.6, bottom),
                Vec2::new(0.4, bottom),
            ],
        });
        p
    }

    #[test]
    fn a_door_whose_bottom_is_out_of_the_picture_gets_no_light_along_the_floor() {
        let look = find("Somebody's in there").unwrap();
        let mut p = door_to(1.05);
        assert_eq!(
            reached(&p, "wall-left", &in_picture),
            Some([true, true, false, true])
        );
        assert!(look.apply(&mut p, "wall-left"));
        assert_eq!(off(&p, "wall-left"), [false, false, true, false]);
        let light = p.surface(&behind_id("wall-left")).unwrap();
        assert_eq!(light.masks.len(), 1);
        assert_eq!(Side::of(&light.masks[0]), Some(Side::Bottom));
        // A door wholly in the picture has every side lit, and no cut-out.
        let mut q = door_to(0.8);
        assert!(look.apply(&mut q, "wall-left"));
        assert_eq!(off(&q, "wall-left"), [false; 4]);
        assert!(q.surface(&behind_id("wall-left")).unwrap().masks.is_empty());
    }

    #[test]
    fn a_door_with_no_side_in_reach_is_refused_in_words_and_left_alone() {
        let look = find("Somebody's in there").unwrap();
        // The whole picture is the door: its light would all fall outside it.
        let mut p = demo_project();
        p.surface_mut("wall-left").unwrap().warp = WarpKind::Quad(Quad::full_frame());
        let before = p.clone();
        assert_eq!(
            super::super::refusal(look, &p, "wall-left", &in_picture),
            Some(NOWHERE)
        );
        assert!(!look.apply(&mut p, "wall-left"));
        assert_eq!(p, before, "nothing invisible is placed");
        assert!(NOWHERE.contains("Move the door's surface, or the projector"));
        let fine = door_to(0.8);
        assert_eq!(
            super::super::refusal(look, &fine, "wall-left", &in_picture),
            None
        );
        assert_eq!(
            super::super::refusal(find("Campfire").unwrap(), &p, "wall-left", &in_picture),
            None
        );
    }

    #[test]
    fn a_scan_shadow_turns_a_side_off_like_the_edge_of_the_picture() {
        // A sofa in front of the door's bottom fifth: the scan saw no light there.
        let sofa = |_: &str, at: Vec2| in_picture("", at) && at.y < 0.7;
        let p = door_to(0.8);
        assert_eq!(
            reached(&p, "wall-left", &sofa),
            Some([true, false, false, false]),
            "the sides' lower ends are behind the sofa too"
        );
    }

    #[test]
    fn a_person_turns_a_side_off_and_back_on_with_the_same_switch_the_rule_uses() {
        let look = find("Somebody's in there").unwrap();
        let mut p = door_to(1.05);
        assert!(look.apply(&mut p, "wall-left"));
        // The floor gap the rule turned off can be turned back on, and the top off.
        assert!(set(&mut p, "wall-left", Side::Bottom, true));
        assert!(!set(&mut p, "wall-left", Side::Bottom, true), "already on");
        assert!(set(&mut p, "wall-left", Side::Top, false));
        assert_eq!(off(&p, "wall-left"), [true, false, false, false]);
        // Put on again, a side someone turned off stays off.
        assert!(look.apply(&mut p, "wall-left"));
        assert!(off(&p, "wall-left")[Side::Top.index()]);
        assert!(
            !set(&mut p, "wall-right", Side::Top, false),
            "no light there"
        );
        // A cut-out a person drew by hand is never taken for a side.
        let hand = Mask::hole(vec![
            Vec2::new(0.1, 0.1),
            Vec2::new(0.2, 0.1),
            Vec2::new(0.2, 0.2),
            Vec2::new(0.1, 0.2),
        ]);
        assert_eq!(Side::of(&hand), None);
        for side in Side::ALL {
            assert_eq!(Side::of(&side.mask((0.2, 0.1))), Some(side));
            assert_eq!(Side::ALL[side.index()], side);
        }
    }
}

//! The light behind a door: the surface it grows, where the door sits in it, and what putting
//! the look on (again, and on the light's own surface) does to a show.

use super::*;
use crate::looks::find;
use crate::project::demo_project;

/// The demo with both walls made door-sized surfaces with wall all round them.
fn doors() -> Project {
    let mut p = demo_project();
    for id in ["wall-left", "wall-right"] {
        p.surface_mut(id).unwrap().warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.42, 0.25),
                Vec2::new(0.58, 0.26),
                Vec2::new(0.57, 0.82),
                Vec2::new(0.43, 0.8),
            ],
        });
    }
    p
}

const LOOK: &str = "Somebody's in there";

fn close(a: Vec2, b: Vec2) -> bool {
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9
}

fn corners(p: &Project, id: &str) -> [Vec2; 4] {
    match &p.surface(id).unwrap().warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(m) => m.outer_quad().corners,
    }
}

#[test]
fn a_square_door_grows_the_same_distance_on_every_side() {
    let door = [
        Vec2::new(0.4, 0.2),
        Vec2::new(0.6, 0.2),
        Vec2::new(0.6, 0.8),
        Vec2::new(0.4, 0.8),
    ];
    // 0.2 wide and 0.6 tall: the top and the bottom reach a third as far in the door's measure.
    let by = reach(0.2, 0.6);
    assert_eq!(by.0, REACH);
    assert!((by.1 - REACH / 3.0).abs() < 1e-12);
    let g = grown(door, by);
    let want = [
        Vec2::new(0.34, 0.14),
        Vec2::new(0.66, 0.14),
        Vec2::new(0.66, 0.86),
        Vec2::new(0.34, 0.86),
    ];
    assert!(g.iter().zip(&want).all(|(a, b)| close(*a, *b)), "{g:?}");
}

#[test]
fn a_door_in_perspective_sits_exactly_where_the_look_draws_it() {
    // A door seen from the side: the light's surface carries the same perspective on, so the
    // door's corners are its picture's corners moved in by the same share on each side.
    let door = [
        Vec2::new(0.30, 0.20),
        Vec2::new(0.55, 0.25),
        Vec2::new(0.56, 0.80),
        Vec2::new(0.28, 0.88),
    ];
    let by = (0.3, 0.12);
    let g = grown(door, by);
    let h = Homography::unit_square_to(g).unwrap();
    let (kx, ky) = (by.0 / (1.0 + 2.0 * by.0), by.1 / (1.0 + 2.0 * by.1));
    let inner = [
        (kx, ky),
        (1.0 - kx, ky),
        (1.0 - kx, 1.0 - ky),
        (kx, 1.0 - ky),
    ];
    for (corner, (u, v)) in door.iter().zip(inner) {
        let at = h.map(Vec2::new(u, v)).unwrap();
        assert!(
            (at.x - corner.x).abs() < 1e-6 && (at.y - corner.y).abs() < 1e-6,
            "{at:?} for {corner:?}"
        );
    }
}

#[test]
fn a_door_slanted_past_its_horizon_grows_less_and_never_folds() {
    // So steep a perspective that carrying it on a third of a door further would pass the
    // horizon (its top and bottom meet just past its right side): it grows less, still round
    // the door and never folded over.
    let door = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.45),
        Vec2::new(1.0, 0.55),
        Vec2::new(0.0, 1.0),
    ];
    let g = grown(door, (0.3, 0.3));
    assert!(g.iter().all(|p| p.is_finite()));
    assert!(same_turn(&door, &g), "{g:?}");
    assert!(g[1].x > 1.0 && g[1].x < 1.11, "short of the horizon: {g:?}");
    // A door with no shape keeps its corners.
    let flat = [Vec2::new(0.5, 0.5); 4];
    assert_eq!(grown(flat, (0.3, 0.3)), flat);
}

#[test]
fn putting_the_look_on_a_door_grows_a_lit_surface_behind_it_and_blacks_the_door() {
    let mut p = doors();
    let look = find(LOOK).unwrap();
    let before = p.surfaces.len();
    assert!(look.apply(&mut p, "wall-left"));
    assert_eq!(p.surfaces.len(), before + 1);
    let light_id = behind_id("wall-left");
    let at_light = p.surfaces.iter().position(|s| s.id == light_id).unwrap();
    let at_door = p.surfaces.iter().position(|s| s.id == "wall-left").unwrap();
    assert_eq!(at_light + 1, at_door, "drawn just before the door");
    let light = p.surface(&light_id).unwrap();
    let door = p.surface("wall-left").unwrap();
    assert_eq!(light.z, door.z);
    assert_eq!(light.output, door.output);
    assert_eq!(light.source, look.source_id());
    assert_eq!(light.blend_mode, BlendMode::Screen);
    assert!(light.pins.is_empty() && light.masks.is_empty() && light.made_from.is_none());
    // The door shows opaque black, drawn over the light.
    assert_eq!(door.blend_mode, BlendMode::Normal);
    assert!(matches!(
        p.source(&door.source).unwrap().kind,
        SourceKind::Solid {
            color: [0.0, 0.0, 0.0, 1.0]
        }
    ));
    // The light's surface is the door's outline grown outwards on every side.
    let (g, d) = (corners(&p, &light_id), corners(&p, "wall-left"));
    assert!(g[0].x < d[0].x && g[0].y < d[0].y);
    assert!(g[2].x > d[2].x && g[2].y > d[2].y);
    assert_eq!(door_of(&p, &light_id), Some("wall-left"));
    assert_eq!(door_of(&p, "wall-left"), None);
    assert!(p.validate().iter().all(|i| !i.error), "{:?}", p.validate());
}

#[test]
fn putting_it_on_again_or_on_the_light_itself_changes_nothing() {
    let mut p = doors();
    let look = find(LOOK).unwrap();
    assert!(look.apply(&mut p, "wall-left"));
    let once = p.clone();
    assert!(look.apply(&mut p, "wall-left"));
    assert_eq!(p, once, "again on the door");
    assert!(look.apply(&mut p, &behind_id("wall-left")));
    assert_eq!(p, once, "on the light's own surface: it is the door's");
    // A moved door gets its light grown again from where it is now, and nothing else changes.
    if let WarpKind::Quad(q) = &mut p.surface_mut("wall-left").unwrap().warp {
        for c in &mut q.corners {
            c.x += 0.01;
        }
    }
    let was = corners(&p, &behind_id("wall-left"));
    assert!(look.apply(&mut p, "wall-left"));
    let now = corners(&p, &behind_id("wall-left"));
    assert!(now
        .iter()
        .zip(&was)
        .all(|(a, b)| (a.x - b.x - 0.01).abs() < 1e-9));
    assert_eq!(p.surfaces.len(), once.surfaces.len());
    assert!(!look.apply(&mut p, "missing"));
}

#[test]
fn every_door_shares_one_black_and_one_light_source() {
    let mut p = doors();
    let look = find(LOOK).unwrap();
    let sources = p.sources.len();
    assert!(look.apply(&mut p, "wall-left"));
    assert!(look.apply(&mut p, "wall-right"));
    assert_eq!(p.sources.len(), sources + 2, "one look, one black");
    assert_eq!(
        p.surface("wall-left").unwrap().source,
        p.surface("wall-right").unwrap().source
    );
    let mut q = demo_project();
    let a = black_source(&mut q);
    assert_eq!(black_source(&mut q), a, "the black already there is used");
}

#[test]
fn putting_the_light_on_again_or_on_a_second_door_keeps_the_colour_somebody_gave_it() {
    let mut p = doors();
    let look = find(LOOK).unwrap();
    assert!(look.apply(&mut p, "wall-left"));
    let id = look.source_id();
    let blue = [0.2, 0.3, 1.0, 1.0];
    let source = p.sources.iter_mut().find(|s| s.id == id).unwrap();
    let SourceKind::Generator { color, dial, .. } = &mut source.kind else {
        panic!("a generator");
    };
    (*color, *dial) = (blue, Some(0.9));
    let mine = source.kind.clone();
    for door in ["wall-left", "wall-right"] {
        assert!(look.apply(&mut p, door), "{door}");
        assert_eq!(p.source(&id).unwrap().kind, mine, "{door}");
    }
}

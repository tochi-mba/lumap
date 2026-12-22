#![allow(clippy::unwrap_used)]
use super::*;
use lumap_core::geom::Homography;
use lumap_core::warp::{Quad, WarpKind};
use lumap_vision::find::{Suggestion, SuggestionKind};
use lumap_vision::{Gray, Rgba};

/// The projector's picture of the room these tests are drawn in.
const W: f64 = 640.0;
const H: f64 = 360.0;
/// Where the projector's first pixel lands in the camera's picture.
const LEFT: u32 = 40;
const TOP: u32 = 30;
const SHARP: [u8; 4] = [95, 95, 98, 100];

/// A flat, evenly lit wall seen one camera pixel to a projector pixel.
fn wall() -> ScanData {
    let folder = std::env::temp_dir().join("lumap-text-places");
    let mut scan = crate::scan::beam_wall(folder, 0, None);
    scan.found.clear();
    scan.stretch.clear();
    scan.features.clear();
    scan.sharp = Rgba::from_fn(720, 420, |_, _| SHARP);
    scan
}

fn points(p: &[(f64, f64)]) -> Vec<Vec2> {
    p.iter().map(|&(x, y)| Vec2::new(x, y)).collect()
}

/// The wall with these found on it and nowhere else to go.
fn only(faces: &[&[(f64, f64)]]) -> ScanData {
    let mut scan = wall();
    scan.wall = None;
    scan.found = faces
        .iter()
        .enumerate()
        .map(|(i, f)| Suggestion {
            kind: SuggestionKind::Quad,
            points: points(f),
            score: 0.9,
            label: format!("Panel, left {}", i + 2),
        })
        .collect();
    scan
}

/// The owner's surface `id` over a box in shares of the picture.
fn surface(id: &str, [x0, y0, x1, y1]: [f64; 4]) -> Surface {
    let mut s = lumap_core::project::demo_project().surfaces[0].clone();
    s.id = id.into();
    s.output = "left".into();
    s.visible = true;
    s.masks.clear();
    s.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ],
    });
    s
}

fn look(scan: &ScanData, surfaces: &[Surface]) -> TextPlaces {
    find(scan, surfaces, None, &|_| None, 36)
}

/// Points all over a place, its corners included, in projector pixels.
fn all_over(place: &TextPlace) -> Vec<Vec2> {
    let quad = Homography::unit_square_to(place.corners).unwrap();
    (0..=20u32)
        .flat_map(|j| (0..=20u32).map(move |i| Vec2::new(f64::from(i) / 20.0, f64::from(j) / 20.0)))
        .map(|uv| quad.map(uv).unwrap())
        .map(|p| Vec2::new(p.x * W, p.y * H))
        .collect()
}

/// How far `p` is from the nearest side of `outline`.
fn from_side(p: Vec2, outline: &[Vec2]) -> f64 {
    (0..outline.len())
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            let along = b - a;
            let t = ((p - a).dot(along) / along.dot(along)).clamp(0.0, 1.0);
            p.distance(a + along.scale(t))
        })
        .fold(f64::MAX, f64::min)
}

fn assert_on(found: &TextPlaces, outline: &[Vec2]) {
    assert!(!found.places.is_empty(), "{found:?}");
    assert_eq!(found.why_none, None);
    let face = Mask::window(outline.to_vec());
    for place in &found.places {
        for p in all_over(place) {
            assert!(face.contains(p), "{p:?} of {place:?} is off its face");
            assert!(
                from_side(p, outline) >= 2.0,
                "{p:?} of {place:?} at an edge"
            );
        }
    }
}

#[test]
fn a_place_lies_wholly_on_a_leaning_face() {
    let face = [(120.0, 60.0), (400.0, 90.0), (420.0, 300.0), (90.0, 280.0)];
    let found = look(&only(&[&face]), &[]);
    assert_on(&found, &points(&face));
    assert!(found.places[0].name.starts_with("On the panel (left 2)"));
}

#[test]
fn on_a_face_that_stands_askew_the_text_is_level() {
    // A 300 by 180 picture hung thirty degrees askew.
    let face = [
        (235.1, 27.1),
        (494.9, 177.1),
        (404.9, 332.9),
        (145.1, 182.9),
    ];
    let found = look(&only(&[&face]), &[]);
    assert_on(&found, &points(&face));
    for place in &found.places {
        let [tl, tr, br, bl] = place.corners;
        assert!((tl.y - tr.y).abs() * H < 1.0, "{place:?}");
        assert!((bl.y - br.y).abs() * H < 1.0, "{place:?}");
        assert!((tl.x - bl.x).abs() * W < 1.0, "{place:?}");
        assert!(tr.x > tl.x && bl.y > tl.y, "{place:?}");
    }
}

#[test]
fn a_place_keeps_off_what_the_scan_could_not_read() {
    let face = [(60.0, 30.0), (580.0, 30.0), (580.0, 330.0), (60.0, 330.0)];
    let mut scan = only(&[&face]);
    let hole = |x: f64, y: f64| (250.0..330.0).contains(&x) && (120.0..250.0).contains(&y);
    scan.map.filled = (0..360u32)
        .flat_map(|y| (0..640u32).map(move |x| (x, y)))
        .map(|(x, y)| hole(f64::from(x), f64::from(y)))
        .collect();
    let found = look(&scan, &[]);
    assert_on(&found, &points(&face));
    for place in &found.places {
        assert!(!all_over(place).iter().any(|p| hole(p.x, p.y)), "{place:?}");
    }
}

#[test]
fn a_tiny_face_is_not_offered_and_the_reason_is_said() {
    let found = look(
        &only(&[&[
            (300.0, 100.0),
            (360.0, 100.0),
            (360.0, 140.0),
            (300.0, 140.0),
        ]]),
        &[],
    );
    assert!(found.places.is_empty(), "{found:?}");
    let why = found.why_none.unwrap();
    assert!(why.contains("big enough"), "{why}");
    // With nothing found at all the scan is what is missing.
    let why = look(&only(&[]), &[]).why_none.unwrap();
    assert!(why.contains("read too little"), "{why}");
}

#[test]
fn a_face_half_outside_the_picture_is_used_as_far_as_the_light_goes() {
    let face = [(500.0, 60.0), (760.0, 60.0), (760.0, 300.0), (500.0, 300.0)];
    let found = look(&only(&[&face]), &[]);
    let seen = [(500.0, 60.0), (640.0, 60.0), (640.0, 300.0), (500.0, 300.0)];
    assert_on(&found, &points(&seen));
}

#[test]
fn the_owners_surface_wins_over_a_larger_bare_wall_as_well_lit() {
    let door = surface("door", [0.1, 0.2, 0.4, 0.8]);
    let found = look(&wall(), std::slice::from_ref(&door));
    assert_eq!(found.places[0].surface.as_deref(), Some("door"));
    assert_eq!(found.places[0].name, "On the door");
    assert_eq!(found.places[0].words, "sharp, bright, square");
    // The wall comes after it, and no text on it runs across the door.
    let bare: Vec<&TextPlace> = found
        .places
        .iter()
        .filter(|p| p.surface.is_none())
        .collect();
    assert!(!bare.is_empty(), "{found:?}");
    for place in bare {
        assert!(place.name.starts_with("On the wall"), "{place:?}");
        let on_door = |p: &Vec2| (64.0..256.0).contains(&p.x) && (72.0..288.0).contains(&p.y);
        assert!(!all_over(place).iter().any(on_door), "{place:?}");
    }
}

#[test]
fn a_dim_or_blurred_surface_loses_to_the_wall() {
    let door = surface("door", [0.1, 0.2, 0.4, 0.8]);
    let on_door =
        |x: u32, y: u32| (LEFT + 64..LEFT + 256).contains(&x) && (TOP + 72..TOP + 288).contains(&y);
    let mut dim = wall();
    dim.white = Gray::from_fn(720, 420, |x, y| if on_door(x, y) { 45 } else { 160 });
    let found = look(&dim, std::slice::from_ref(&door));
    assert_eq!(found.places[0].surface, None, "{found:?}");

    let mut blurred = wall();
    blurred.sharp = Rgba::from_fn(
        720,
        420,
        |x, y| {
            if on_door(x, y) {
                [3, 8, 24, 56]
            } else {
                SHARP
            }
        },
    );
    let found = look(&blurred, std::slice::from_ref(&door));
    assert!(!found.places.is_empty());
    assert!(
        found.places.iter().all(|p| p.surface.is_none()),
        "{found:?}"
    );
}

#[test]
fn the_sharp_half_of_a_wall_comes_before_the_whole_of_it() {
    let mut scan = wall();
    scan.sharp = Rgba::from_fn(720, 420, |_, y| {
        if y < TOP + 180 {
            SHARP
        } else {
            [20, 45, 80, 95]
        }
    });
    let found = look(&scan, &[]);
    let best = &found.places[0];
    assert!(best.corners[2].y < 0.53, "{best:?}");
    assert_eq!(best.name, "On the wall, upper half");
    assert_eq!(best.words, "sharp, bright, wide");
}

#[test]
fn the_same_room_gives_the_same_places_none_over_another() {
    let room = || {
        let mut scan = wall();
        scan.found = only(&[
            &[(330.0, 40.0), (600.0, 50.0), (600.0, 200.0), (330.0, 190.0)],
            &[(40.0, 220.0), (300.0, 220.0), (300.0, 340.0), (40.0, 340.0)],
        ])
        .found;
        look(&scan, &[surface("door", [0.05, 0.1, 0.3, 0.55])])
    };
    let found = room();
    assert_eq!(found, room());
    assert!((3..=MOST_PLACES).contains(&found.places.len()), "{found:?}");
    for (i, a) in found.places.iter().enumerate() {
        for b in &found.places[i + 1..] {
            let other = Mask::window(b.corners.map(|c| Vec2::new(c.x * W, c.y * H)).to_vec());
            assert!(!all_over(a).iter().any(|p| other.contains(*p)));
            assert_ne!(a.name, b.name);
            assert!(a.score >= b.score);
        }
    }
}

#[test]
fn text_keeps_out_of_a_surfaces_cut_out_and_off_the_surface_it_is_on_now() {
    let mut door = surface("door", [0.1, 0.1, 0.9, 0.9]);
    door.masks = vec![Mask::hole(points(&[
        (0.4, 0.0),
        (0.6, 0.0),
        (0.6, 1.0),
        (0.4, 1.0),
    ]))];
    let place = on_surface(&wall(), &door, 36).unwrap();
    // 0.4 to 0.6 of a surface from 64 to 576 px is 268.8 to 371.2 px.
    assert!(!all_over(&place)
        .iter()
        .any(|p| (268.8..371.2).contains(&p.x)));
    // The surface that shows the text now is what moves: it is no place, and in nobody's way.
    let found = find(&wall(), &[door], Some("door"), &|_| None, 36);
    assert!(found.places.iter().all(|p| p.surface.is_none()));
    assert!(on_surface(&wall(), &surface("tile", [0.1, 0.1, 0.2, 0.2]), 36).is_none());
}

#[test]
fn a_face_is_measured_and_what_was_not_is_left_unsaid() {
    let face = points(&[(100.0, 60.0), (400.0, 60.0), (400.0, 260.0), (100.0, 260.0)]);
    let scan = wall();
    let measured = measure_face(&scan, &face);
    assert!(measured.sharp.unwrap() > 0.99, "{measured:?}");
    assert!(measured.flat.unwrap() > 0.99, "{measured:?}");
    assert!(measured.rectangle.is_some());
    let mut old = wall();
    old.sharp = Rgba::new(0, 0);
    assert_eq!(measure_face(&old, &face).sharp, None);
    assert_eq!(
        find(&old, &[], None, &|_| None, 36).places[0].words,
        "focus not measured, bright, wide"
    );
}

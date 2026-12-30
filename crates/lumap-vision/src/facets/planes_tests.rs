//! Planes found in drawn rooms whose faces are known. The readings are worked out from the room
//! itself, with noise, so the tests stay quick; the bench (`planes --bench` in lumap-session's
//! examples) photographs and decodes whole rooms.
#![allow(clippy::expect_used)]

use super::{Borrowed, Planes};
use crate::correspondence::Correspondence;
use crate::scan_bench::room::{Oddity, Rng};
use crate::scan_bench::{Eye, Face, Room, Thing};
use lumap_core::geom::Vec2;

const CAMERA: (u32, u32) = (480, 270);
const PROJECTOR: (u32, u32) = (960, 540);

/// A bare wall, the camera to the right of the projector and a little higher.
fn wall() -> Room {
    let target = [0.0, 1.3, 0.0];
    let odd = Oddity {
        lean: 0.02,
        shift: [0.03, 0.0],
        ..Oddity::default()
    };
    let projector = Eye::new([-0.1, 1.35, 3.0], target, 2.4, PROJECTOR, odd);
    let camera = Eye::new([0.45, 1.55, 3.0], target, 3.1, CAMERA, Oddity::default());
    Room::new([0.8; 3], projector, camera)
}

/// The wall with a cabinet turned a little, so that the camera sees its front and one side.
fn cabinet() -> Room {
    let mut room = wall();
    room.put(Thing::Box {
        at: [-0.45, 0.9],
        size: [0.5, 0.6, 0.35],
        turn: 0.12,
        paint: [0.6; 3],
    });
    room
}

/// The map a good scan makes when `lit` says which projector pixel each camera pixel sees.
fn read(noise: f64, lit: impl Fn(Vec2) -> Option<Vec2>) -> Correspondence {
    let n = (CAMERA.0 * CAMERA.1) as usize;
    let mut rng = Rng::new(5);
    let mut map = Correspondence {
        cam_w: CAMERA.0,
        cam_h: CAMERA.1,
        proj_w: PROJECTOR.0,
        proj_h: PROJECTOR.1,
        proj: vec![[f32::NAN; 2]; n],
        confidence: vec![0; n],
        band: Vec::new(),
    };
    for i in 0..CAMERA.0 * CAMERA.1 {
        let c = Vec2::new(f64::from(i % CAMERA.0) + 0.5, f64::from(i / CAMERA.0) + 0.5);
        if let Some(p) = lit(c) {
            let p = p + Vec2::new(rng.bell(), rng.bell()) * noise;
            map.proj[i as usize] = [p.x as f32, p.y as f32];
            map.confidence[i as usize] = 255;
        }
    }
    map
}

fn scan(room: &Room) -> Correspondence {
    read(0.25, |c| room.seen(c).and_then(|hit| room.lit(&hit)))
}

/// Takes the readings inside `area` (camera pixels) away, but every `keep`th across and down.
fn unread(map: &mut Correspondence, area: &[Vec2], keep: Option<u32>) {
    for y in 0..map.cam_h {
        for x in 0..map.cam_w {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let kept = keep.is_some_and(|k| x % k == 0 && y % k == 0);
            if !kept && crate::features::point_in_polygon(p, area) {
                map.proj[(y * map.cam_w + x) as usize] = [f32::NAN; 2];
            }
        }
    }
}

fn on_photo(room: &Room, face: &Face) -> Vec<Vec2> {
    face.corners()
        .iter()
        .map(|c| room.camera.pixel(*c).expect("before the camera"))
        .collect()
}

fn on_projector(room: &Room, face: &Face) -> Vec<Vec2> {
    face.corners()
        .iter()
        .map(|c| room.projector.pixel(*c).expect("before the projector"))
        .collect()
}

fn worst(a: &[Vec2], b: &[Vec2]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(p, q)| p.distance(*q))
        .fold(0.0, f64::max)
}

/// The plane at the place of the photo that a face's middle is seen at.
fn plane_of(planes: &Planes, room: &Room, face: &Face) -> usize {
    let c = on_photo(room, face);
    let p = c.iter().fold(Vec2::ZERO, |a, &q| a + q) * 0.25;
    planes
        .at(p.x as u32, p.y as u32)
        .expect("the face's middle is on a plane")
}

#[test]
fn a_wall_a_cabinet_front_and_its_side_are_three_planes() {
    let room = cabinet();
    let planes = Planes::find(&scan(&room), None, None).expect("planes");
    assert_eq!(planes.flat.len(), 3, "{:?}", planes.flat);
    assert!(planes.bent.is_empty());
    assert!(planes.share > 0.97, "share {}", planes.share);
    // The front is face 1 and the right side face 2; each has its corners where they are lit.
    for face in &room.faces[1..3] {
        let n = plane_of(&planes, &room, face);
        assert_ne!(n, 0, "the wall is the largest plane");
        let lit: Vec<Vec2> = on_photo(&room, face)
            .iter()
            .map(|c| planes.to_projector(n, *c).expect("lit"))
            .collect();
        let off = worst(&lit, &on_projector(&room, face));
        assert!(off < 1.0, "a corner is {off:.2} px off");
        let plane = &planes.flat[n];
        // Each is judged by its own readings: not by the share of the room it fills.
        assert!(plane.share > 0.95, "{plane:?}");
        assert!(plane.error_px < 1.0, "{plane:?}");
        assert!(plane.sure > 0.5, "{plane:?}");
    }
}

#[test]
fn two_faces_share_the_line_they_cross_in() {
    let room = cabinet();
    let planes = Planes::find(&scan(&room), None, None).expect("planes");
    let (front, side) = (&room.faces[1], &room.faces[2]);
    let mut pair = [
        plane_of(&planes, &room, front),
        plane_of(&planes, &room, side),
    ];
    pair.sort_unstable();
    let crossing = planes
        .crossings
        .iter()
        .find(|c| c.planes == pair)
        .expect("the front meets the side");
    // The front's right side: from its second corner to its third.
    let corners = on_photo(&room, front);
    let [a, b] = crossing.ends;
    let run = (b - a) * (1.0 / a.distance(b));
    for c in [corners[1], corners[2]] {
        let off = (c - a).cross(run).abs();
        assert!(off < 0.75, "the crossing is {off:.2} px from the edge");
    }
    // Both outlines have it as a side: two corners of each lie on it.
    for n in pair {
        let face = planes.faces.iter().find(|f| f.plane == n).expect("a face");
        let on = face
            .outline
            .iter()
            .filter(|p| (**p - a).cross(run).abs() < 0.3)
            .count();
        assert!(on >= 2, "{:?}", face.outline);
    }
}

#[test]
fn a_dark_panel_borrows_the_plane_it_lies_in() {
    let room = cabinet();
    let front = &room.faces[1];
    let corners = on_photo(&room, front);
    // The middle of the front, three fifths each way, was not read.
    let panel: Vec<Vec2> = {
        let at = |u: f64, v: f64| {
            let p: [f64; 3] =
                std::array::from_fn(|i| front.corner[i] + front.across[i] * u + front.up[i] * v);
            p
        };
        [at(0.2, 0.2), at(0.8, 0.2), at(0.8, 0.8), at(0.2, 0.8)]
            .iter()
            .map(|p| room.camera.pixel(*p).expect("seen"))
            .collect()
    };
    let mut map = scan(&room);
    unread(&mut map, &panel, None);
    let planes = Planes::find(&map, None, None).expect("planes");
    let whole = planes.carries(&corners).expect("the front");
    let dark = planes.carries(&panel).expect("the panel");
    assert_eq!(whole.from, Borrowed::No);
    assert_eq!(dark.from, Borrowed::Around);
    assert_eq!(dark.plane, whole.plane, "the panel is not on the wall");
    assert_eq!(dark.readings, 0);
    assert!(dark.around > 0.7, "{}", dark.around);
    assert!(dark.sure < whole.sure);
    // It is put where the front really is there.
    for (p, lit) in panel.iter().zip(&dark.lit) {
        let hit = room.seen(*p).expect("the front");
        let true_place = room.lit(&hit).expect("lit");
        assert!(lit.distance(true_place) < 1.0, "{lit:?} {true_place:?}");
    }
    // Asked from the projector's side it is the same plane.
    let back = planes.carries_lit(&dark.lit).expect("the panel");
    assert_eq!((back.plane, back.from), (dark.plane, Borrowed::Around));
}

#[test]
fn a_few_readings_of_its_own_move_a_small_thing_off_the_wall() {
    let mut room = wall();
    room.put(Thing::Box {
        at: [0.3, 1.1],
        size: [0.2, 0.2, 0.08],
        turn: 0.0,
        paint: [0.05; 3],
    });
    let plate = &room.faces[1];
    let corners = on_photo(&room, plate);
    let mut map = scan(&room);
    // Only one reading in 64 came through.
    unread(&mut map, &corners, Some(8));
    let planes = Planes::find(&map, None, None).expect("planes");
    let found = planes.carries(&corners).expect("the plate");
    assert_eq!(found.from, Borrowed::Steadied, "{found:?}");
    let on_wall: Vec<Vec2> = corners
        .iter()
        .map(|c| planes.to_projector(0, *c).expect("lit"))
        .collect();
    let truth = on_projector(&room, plate);
    let (with, without) = (worst(&found.lit, &truth), worst(&on_wall, &truth));
    assert!(without > 3.0, "the plate stands off the wall: {without:.2}");
    assert!(with < 1.5, "a corner is {with:.2} px off");
}

#[test]
fn coarse_readings_count_by_how_coarse_they_are() {
    let room = cabinet();
    let mut map = scan(&room);
    // The cabinet read in bands of eight pixels: a reading is the middle of its band.
    for y in 0..map.cam_h {
        for x in 0..map.cam_w {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            if room.seen(p).is_some_and(|h| h.face > 0) {
                let i = (y * map.cam_w + x) as usize;
                map.proj[i] = map.proj[i].map(|v| ((v / 8.0).floor() + 0.5) * 8.0);
                map.set_band(i, 3);
            }
        }
    }
    let planes = Planes::find(&map, None, None).expect("planes");
    let front = &room.faces[1];
    let found = planes.carries(&on_photo(&room, front)).expect("the front");
    assert_eq!(found.from, Borrowed::No);
    assert_ne!(found.plane, 0, "the front is not the wall");
    let off = worst(&found.lit, &on_projector(&room, front));
    assert!(off < 2.0, "a corner is {off:.2} px off");
}

/// Where a ray from `from` first meets an upright column, and how far along it that is.
fn column(from: [f64; 3], dir: [f64; 3]) -> Option<(f64, [f64; 3])> {
    let (x, z, r) = (0.1, 0.45, 0.35);
    let (ox, oz) = (from[0] - x, from[2] - z);
    let a = dir[0] * dir[0] + dir[2] * dir[2];
    let h = ox * dir[0] + oz * dir[2];
    let rest = h * h - a * (ox * ox + oz * oz - r * r);
    let t = (rest > 0.0).then(|| (-h - rest.sqrt()) / a)?;
    (t > 0.0).then(|| (t, std::array::from_fn(|i| from[i] + dir[i] * t)))
}

#[test]
fn a_round_column_is_not_cut_into_flat_faces() {
    let room = wall();
    let on_column = |c: Vec2| column(room.camera.at, room.camera.ray(c));
    let map = read(0.25, |c| {
        let place = match on_column(c) {
            Some((_, p)) => p,
            None => room.seen(c)?.at,
        };
        let way: [f64; 3] = std::array::from_fn(|i| place[i] - room.projector.at[i]);
        // Anything the column hides from the projector is dark.
        if column(room.projector.at, way).is_some_and(|(t, _)| t < 1.0 - 1e-4) {
            return None;
        }
        let p = room.projector.pixel(place)?;
        room.projector.holds(p, 0.0).then_some(p)
    });
    let planes = Planes::find(&map, None, None).expect("planes");
    let mut on = vec![0_usize; planes.flat.len()];
    let mut all = 0;
    for y in 0..CAMERA.1 {
        for x in 0..CAMERA.0 {
            let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            if on_column(c).is_some() && map.get(x, y).is_some() {
                all += 1;
                if let Some(n) = planes.at(x, y) {
                    on[n] += 1;
                }
            }
        }
    }
    let flat: usize = on.iter().sum();
    assert!(all > 2000, "the column is in sight");
    assert!(
        flat * 5 < all,
        "{flat} of the column's {all} pixels are on planes"
    );
    assert_eq!(planes.bent.len(), 1);
}

#[test]
fn a_bare_wall_is_one_plane_and_the_same_scan_gives_the_same_planes() {
    let planes = Planes::find(&scan(&wall()), None, None).expect("planes");
    assert_eq!((planes.flat.len(), planes.faces.len()), (1, 1));
    assert!(planes.crossings.is_empty());
    let map = scan(&cabinet());
    let (a, b) = (
        Planes::find(&map, None, None),
        Planes::find(&map, None, None),
    );
    let (a, b) = (a.expect("planes"), b.expect("planes"));
    assert_eq!(a.read, b.read);
    for (p, q) in a.faces.iter().zip(&b.faces) {
        assert_eq!((p.plane, &p.outline), (q.plane, &q.outline));
    }
    for (p, q) in a.flat.iter().zip(&b.flat) {
        assert_eq!(p.map.matrix(), q.map.matrix());
    }
}

#[test]
fn an_empty_scan_has_no_planes_and_a_bad_outline_is_refused() {
    assert!(Planes::find(&read(0.0, |_| None), None, None).is_none());
    let planes = Planes::find(&scan(&wall()), None, None).expect("planes");
    assert!(planes.carries(&[Vec2::ZERO, Vec2::new(9.0, 9.0)]).is_none());
    let bad = [Vec2::ZERO, Vec2::new(f64::NAN, 9.0), Vec2::new(9.0, 9.0)];
    assert!(planes.carries(&bad).is_none());
}

#[test]
fn labels_and_unread_places_report_plane_curved_and_unread_regions() {
    use super::CellLabel;

    let bare = Planes::find(&scan(&wall()), None, None).expect("bare wall");
    assert_eq!(bare.unread_places(), 0);
    assert_eq!(
        bare.label_at(CAMERA.0 / 2, CAMERA.1 / 2),
        CellLabel::Plane(0)
    );
    assert_eq!(bare.label_at(CAMERA.0, CAMERA.1), CellLabel::Unread);
    let errs = bare.face_errors_px();
    assert_eq!(errs.len(), bare.flat.len());
    assert!(errs[0].1.is_finite() && errs[0].1 < 1.0);

    let room = cabinet();
    let mut map = scan(&room);
    let hole = [
        Vec2::new(340.0, 90.0),
        Vec2::new(410.0, 90.0),
        Vec2::new(410.0, 170.0),
        Vec2::new(340.0, 170.0),
    ];
    unread(&mut map, &hole, None);
    let with_hole = Planes::find(&map, None, None).expect("wall with unread patch");
    assert_eq!(with_hole.label_at(375, 130), CellLabel::Unread);
    assert!(with_hole.unread_places() >= 1);
}

#[test]
fn two_separate_doors_at_same_depth_share_one_plane() {
    let mut room = wall();
    // Two doors standing 3 cm in front of the wall with a gap of bare wall between them.
    room.put(Thing::Box {
        at: [-0.55, 0.7],
        size: [0.45, 0.9, 0.03],
        turn: 0.0,
        paint: [0.8; 3],
    });
    room.put(Thing::Box {
        at: [0.55, 0.7],
        size: [0.45, 0.9, 0.03],
        turn: 0.0,
        paint: [0.8; 3],
    });
    let planes = Planes::find(&scan(&room), None, None).expect("planes");
    let left_door = plane_of(&planes, &room, &room.faces[1]);
    let right_door = plane_of(&planes, &room, &room.faces[6]);
    assert_ne!(
        left_door, 0,
        "left door 3 cm off wall must be separate from wall"
    );
    assert_eq!(
        left_door, right_door,
        "two doors at the same depth share one plane"
    );
    let door_faces = planes.faces.iter().filter(|f| f.plane == left_door).count();
    assert!(
        door_faces >= 2,
        "expected two separate FlatFace entries on the shared door plane, got {door_faces}"
    );
}

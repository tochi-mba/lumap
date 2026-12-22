//! Outlines on slanted walls and a leaning door, in a drawn room where every true corner is known.

use super::drawn_room::{scan, Face, H, W};
use super::*;
use crate::scan::map_room::{map_room, places, Ask, ALL_IN_SHOW};
use lumap_core::project::{demo_project, ShapeGuess};
use lumap_vision::find::SuggestionKind;
use std::f64::consts::TAU;

/// A wall turned 40 degrees away, with a rail along the top, a skirting board and two posts.
fn slanted_wall() -> Face {
    bare_wall().marked(&[
        [-1.5, -0.62, 1.5, -0.55],
        [-1.5, 0.52, 1.5, 0.6],
        [-1.2, -0.45, -1.1, 0.45],
        [1.1, -0.45, 1.25, 0.45],
    ])
}

fn bare_wall() -> Face {
    Face::new([0.0, 0.2, 3.0], 40.0, 0.0, [4.0, 3.0], 200)
}

/// A show with a scan of `faces` on its first projector.
fn scanned(faces: &[Face]) -> (Editor, String) {
    let mut editor = Editor::new(demo_project(), None);
    let output = editor.project.outputs[0].id.clone();
    editor.project.surfaces.retain(|s| s.output != output);
    editor.scans.put(scan(&output, faces));
    (editor, output)
}

/// The surface an outline on `face` becomes, by the way a script or a tool asks for it.
fn made(faces: &[Face], face: &Face, outline: &[[f64; 2]]) -> Surface {
    let (mut editor, output) = scanned(faces);
    let points: Vec<[f64; 2]> = face.outline(outline).iter().map(|p| [p.x, p.y]).collect();
    let id = add_outline_surface(&mut editor, &output, "thing", &points).unwrap();
    editor.project.surface(&id).unwrap().clone()
}

/// Checks that `s` is the rectangle `want` (left, top, right, bottom, metres) on `face`: every
/// corner within 3 projector pixels, and its width over its height within 3 %.
fn is_rectangle(s: &Surface, face: &Face, want: [f64; 4]) {
    let [x0, y0, x1, y1] = want;
    let got = s.warp.outer_corners();
    let px = |p: Vec2| Vec2::new(p.x * f64::from(W), p.y * f64::from(H));
    for (corner, [x, y]) in got.iter().zip([[x0, y0], [x1, y0], [x1, y1], [x0, y1]]) {
        let off = px(*corner).distance(px(face.lit_at(x, y)));
        assert!(off < 3.0, "a corner is {off:.1} px off: {got:?}");
    }
    let on = got.map(|c| face.place(c));
    let wide = f64::midpoint(on[0].distance(on[1]), on[3].distance(on[2]));
    let high = f64::midpoint(on[0].distance(on[3]), on[1].distance(on[2]));
    let ratio = (wide / high) / ((x1 - x0) / (y1 - y0));
    assert!((ratio - 1.0).abs() < 0.03, "proportions {ratio:.3}: {on:?}");
}

fn clock(corners: u32) -> Vec<[f64; 2]> {
    (0..corners)
        .map(|i| {
            let a = TAU * (f64::from(i) + 0.3) / f64::from(corners);
            [0.2 + 0.3 * a.cos(), -0.05 + 0.3 * a.sin()]
        })
        .collect()
}

#[test]
fn a_round_clock_on_a_slanted_wall_gets_a_square_and_a_circle_on_it_is_round() {
    let wall = slanted_wall();
    for corners in [12, 24] {
        let s = made(&[slanted_wall()], &wall, &clock(corners));
        assert_eq!(s.shape_guess(), None);
        is_rectangle(&s, &wall, [-0.1, -0.35, 0.5, 0.25]);
        // A circle drawn in the middle of the picture, measured on the wall.
        let WarpKind::Quad(q) = &s.warp else {
            panic!("four corners");
        };
        let h = q.homography().unwrap();
        for i in 0..16 {
            let a = TAU * f64::from(i) / 16.0;
            let uv = Vec2::new(0.5 + 0.4 * a.cos(), 0.5 + 0.4 * a.sin());
            let r = wall
                .place(h.map(uv).unwrap())
                .distance(Vec2::new(0.2, -0.05));
            assert!((r / 0.24 - 1.0).abs() < 0.03, "{r}");
        }
        // The light still ends at the clock's rim.
        for p in shape::lit_outline(&s).unwrap() {
            let r = wall.place(p).distance(Vec2::new(0.2, -0.05));
            assert!((r / 0.3 - 1.0).abs() < 0.03, "{r}");
        }
    }
}

#[test]
fn an_l_on_a_slanted_wall_gets_the_level_rectangle_round_it_and_keeps_its_outline() {
    let wall = slanted_wall();
    let l = [
        [-0.5, -0.35],
        [-0.1, -0.35],
        [-0.1, 0.05],
        [0.4, 0.05],
        [0.4, 0.3],
        [-0.5, 0.3],
    ];
    let s = made(&[slanted_wall()], &wall, &l);
    assert_eq!(s.shape_guess(), None);
    is_rectangle(&s, &wall, [-0.5, -0.35, 0.4, 0.3]);
    let lit = shape::lit_outline(&s).unwrap();
    assert_eq!(lit.len(), l.len());
    for (got, want) in lit.iter().zip(wall.outline(&l)) {
        assert!(got.distance(want) < 1e-6, "{got:?} for {want:?}");
    }
}

/// A door leant on a wall that faces the camera: turned 20 degrees, its top 15 degrees back.
fn leaning_door() -> Face {
    Face::new([-0.2, 0.18, 2.6], 20.0, 15.0, [0.4, 0.6], 130)
        .marked(&[[-0.28, -0.5, 0.28, -0.07], [-0.28, 0.07, 0.28, 0.5]])
}

fn wall_behind() -> Face {
    Face::new([0.0, 0.2, 3.3], 0.0, 0.0, [4.0, 3.0], 210).marked(&[
        [-1.6, -0.95, -1.45, 0.9],
        [1.2, -0.95, 1.4, 0.9],
        [0.5, 0.6, 1.1, 0.7],
        [0.5, -0.7, 1.1, -0.6],
    ])
}

#[test]
fn a_leaning_door_is_square_to_itself_and_not_to_the_wall_behind_it() {
    let (room, door) = ([wall_behind(), leaning_door()], leaning_door());
    let whole = [[-0.4, -0.6], [0.4, -0.6], [0.4, 0.6], [-0.4, 0.6]];
    let s = made(&room, &door, &whole);
    assert_eq!(s.shape_guess(), None);
    is_rectangle(&s, &door, [-0.4, -0.6, 0.4, 0.6]);
    // With a corner broken off it is the same door, cut.
    let broken = [
        [-0.4, -0.4],
        [-0.2, -0.6],
        [0.4, -0.6],
        [0.4, 0.6],
        [-0.4, 0.6],
    ];
    let s = made(&room, &door, &broken);
    assert_eq!((s.shape_guess(), s.masks.len()), (None, 1));
    is_rectangle(&s, &door, [-0.4, -0.6, 0.4, 0.6]);
}

#[test]
fn a_black_screen_the_scan_could_not_read_lies_on_the_wall_round_it() {
    let dark = [-0.5, -0.35, 0.4, 0.3];
    let room = [slanted_wall().unread([-0.55, -0.4, 0.45, 0.35])];
    let wall = slanted_wall();
    let cut = [
        [-0.5, -0.35],
        [0.4, -0.35],
        [0.4, 0.2],
        [0.2, 0.3],
        [-0.5, 0.3],
    ];
    let s = made(&room, &wall, &cut);
    assert_eq!(s.shape_guess(), None);
    is_rectangle(&s, &wall, dark);
}

#[test]
fn a_bare_wall_or_no_scan_gives_a_guess_that_says_so() {
    let wall = bare_wall();
    let l = [[-0.4, -0.3], [0.3, -0.3], [0.1, 0.1], [-0.4, 0.2]];
    let s = made(&[bare_wall()], &wall, &l);
    assert_eq!(s.shape_guess(), Some(ShapeGuess::AsSeen));
    assert_eq!(s.masks.len(), 1);
    // The outline is on two walls at once, one two metres before the other: no one rectangle, so
    // the box as it always was. (Across the corner of a room this small, one plane fits both
    // walls within what a scan can tell.)
    let left = Face::new([-1.5, 0.2, 4.6], 0.0, 0.0, [2.5, 3.0], 200);
    let right = Face::new([1.7, 0.2, 2.4], 0.0, 0.0, [1.5, 3.0], 150);
    let across: Vec<Vec2> = [(0.3, 0.4), (0.59, 0.42), (0.57, 0.62), (0.32, 0.65)]
        .map(|(x, y)| Vec2::new(x, y))
        .to_vec();
    let (mut editor, output) = scanned(&[left, right]);
    let points: Vec<[f64; 2]> = across.iter().map(|p| [p.x, p.y]).collect();
    let id = add_outline_surface(&mut editor, &output, "corner", &points).unwrap();
    let s = editor.project.surface(&id).unwrap();
    assert_eq!(s.shape_guess(), Some(ShapeGuess::Upright));
    let (want, _) = bounding_quad(&across).unwrap();
    assert_eq!(s.warp, WarpKind::Quad(want));
}

#[test]
fn a_picked_thing_is_one_undo_step_and_says_what_was_made() {
    for (wall, said) in [
        (slanted_wall(), "square and level on the wall"),
        (bare_wall(), "Its shape is a guess"),
    ] {
        let points: Vec<Vec2> = wall
            .outline(&clock(16))
            .iter()
            .map(|p| Vec2::new(p.x * f64::from(W), p.y * f64::from(H)))
            .collect();
        let (mut editor, output) = scanned(&[wall]);
        let before = editor.project.clone();
        let picked = Outline {
            points,
            quad: None,
            area: 1000.0,
        };
        let scan = editor.scans.get(&output).unwrap();
        let guard = Guard {
            scan: &scan,
            on: true,
        };
        add_outline(&mut editor, &output, &picked, guard);
        assert_eq!(editor.project.surfaces.len(), before.surfaces.len() + 1);
        assert!(editor.status.contains(said), "{}", editor.status);
        assert!(editor.undo());
        assert_eq!(editor.project, before);
    }
}

#[test]
fn a_round_place_the_scan_found_is_true_when_mapped_and_known_again() {
    let wall = slanted_wall();
    let (mut editor, output) = scanned(&[slanted_wall()]);
    let mut found = scan(&output, &[slanted_wall()]);
    found.found = vec![Suggestion {
        kind: SuggestionKind::Circle,
        points: wall
            .outline(&clock(12))
            .iter()
            .map(|p| Vec2::new(p.x * f64::from(W), p.y * f64::from(H)))
            .collect(),
        score: 0.9,
        label: "Clock".into(),
    }];
    found.stretch = vec![Some(1.0)];
    let outline: Vec<Vec2> = wall.outline(&clock(12));
    editor.scans.put(found);
    let ask = Ask {
        projector: Some(&output),
        leave_out: &[],
        guard: false,
    };
    let added = map_room(&mut editor, ask).unwrap().added;
    let s = editor.project.surface(&added[0]).unwrap();
    assert_eq!(s.shape_guess(), None);
    is_rectangle(s, &wall, [-0.1, -0.35, 0.5, 0.25]);
    assert_eq!(map_room(&mut editor, ask).unwrap_err(), ALL_IN_SHOW);
    // A show from before, with the upright box, has it too, and its box stays as it is.
    let (quad, local) = bounding_quad(&outline).unwrap();
    editor.undo();
    let (warp, masks) = (WarpKind::Quad(quad), vec![Mask::window(local)]);
    let old = editor
        .add_surface_shaped(&output, "old", warp.clone(), masks)
        .unwrap();
    assert!(places(&editor, &output)[0].in_show());
    assert_eq!(map_room(&mut editor, ask).unwrap_err(), ALL_IN_SHOW);
    assert_eq!(editor.project.surface(&old).unwrap().warp, warp);
}

/// The surface *Combine into one surface* makes of `places`, each an outline on its face, and what
/// it says of it.
fn combined(faces: &[Face], places: &[(&Face, Vec<[f64; 2]>)]) -> (String, Surface) {
    let (mut editor, output) = scanned(faces);
    let size = (f64::from(W), f64::from(H));
    let found: Vec<Suggestion> = places
        .iter()
        .map(|(face, outline)| Suggestion {
            kind: SuggestionKind::Polygon,
            points: face
                .outline(outline)
                .iter()
                .map(|p| Vec2::new(p.x * size.0, p.y * size.1))
                .collect(),
            score: 0.9,
            label: "Place".into(),
        })
        .collect();
    let before = editor.project.clone();
    add_all_as_one(&mut editor, &output, &found, size);
    assert_eq!(editor.project.surfaces.len(), before.surfaces.len() + 1);
    let made = editor.project.surfaces.last().unwrap().clone();
    let said = editor.status.clone();
    assert!(editor.undo(), "one undo step");
    assert_eq!(editor.project, before);
    (said, made)
}

#[test]
fn places_on_one_slanted_wall_combine_into_a_true_rectangle_there() {
    let wall = slanted_wall();
    let places = [
        (
            &wall,
            vec![[-0.5, -0.3], [-0.1, -0.3], [-0.1, 0.1], [-0.5, 0.1]],
        ),
        (
            &wall,
            vec![[0.1, -0.1], [0.5, -0.1], [0.4, 0.3], [0.2, 0.3]],
        ),
    ];
    let (said, s) = combined(&[slanted_wall()], &places);
    assert!(s.masks.is_empty(), "one whole surface, nothing cut out");
    assert_eq!(s.shape_guess(), None);
    is_rectangle(&s, &wall, [-0.5, -0.3, 0.5, 0.3]);
    assert!(said.contains("square and level"), "{said}");
    // A checker of 10 by 6 on this metre by 60 cm has square fields all over, within 1 %.
    let WarpKind::Quad(q) = &s.warp else {
        panic!("four corners");
    };
    let h = q.homography().unwrap();
    let at = |i: u32, j: u32| {
        let uv = Vec2::new(f64::from(i) / 10.0, f64::from(j) / 6.0);
        wall.place(h.map(uv).unwrap())
    };
    for (i, j) in (0..10).flat_map(|i| (0..6).map(move |j| (i, j))) {
        let (across, down) = (at(i + 1, j) - at(i, j), at(i, j + 1) - at(i, j));
        let ratio = across.length() / down.length();
        assert!((ratio - 1.0).abs() < 0.01, "field {i} {j}: {ratio}");
        let lean = across.dot(down) / (across.length() * down.length());
        assert!(lean.abs() < 0.01, "field {i} {j} leans {lean}");
    }
}

#[test]
fn places_on_two_walls_combine_into_the_plain_box_and_it_says_so() {
    let left = || Face::new([-1.5, 0.2, 4.6], 0.0, 0.0, [2.5, 3.0], 200);
    let right = || Face::new([1.7, 0.2, 2.4], 0.0, 0.0, [1.5, 3.0], 150);
    let (far, near) = (left(), right());
    let places = [
        (&far, vec![[0.5, -0.5], [1.3, -0.5], [1.3, 0.3], [0.5, 0.3]]),
        (
            &near,
            vec![[-1.2, -0.3], [-0.8, -0.3], [-0.8, 0.1], [-1.2, 0.1]],
        ),
    ];
    let (said, s) = combined(&[left(), right()], &places);
    let all: Vec<Vec2> = places.iter().flat_map(|(f, o)| f.outline(o)).collect();
    let (want, _) = bounding_quad(&all).unwrap();
    for (a, b) in s.warp.outer_corners().iter().zip(want.corners) {
        assert!(a.distance(b) < 1e-9, "{a:?} for {b:?}");
    }
    assert!(said.contains("not on one flat wall"), "{said}");
}

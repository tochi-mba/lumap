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
        for p in lit_outline(&s).unwrap() {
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
    let lit = lit_outline(&s).unwrap();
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

#[test]
#[allow(clippy::too_many_lines)]
fn slanted_and_rolled_projector_renders_lumap_text_upright_and_square() {
    use super::drawn_room::{scan_with_projector, ProjectorPose};
    use lumap_core::blend::EdgeBlend;
    use lumap_core::project::{BlendMode, ColorAdjust, Crop};
    use lumap_core::warp::Warp;
    use lumap_render::scene::{MaskRaster, Post, Scene, SurfaceDraw};
    use lumap_sources::status::canvas::{Canvas, Ink};
    use std::sync::Arc;

    let wall = Face::new([0.0, 0.0, 3.0], 0.0, 0.0, [4.0, 3.0], 200).marked(&[
        [-1.5, -0.62, 1.5, -0.55],
        [-1.5, 0.52, 1.5, 0.6],
        [-1.2, -0.45, -1.1, 0.45],
        [1.1, -0.45, 1.25, 0.45],
    ]);
    let font = lumap_sources::banner::font().unwrap();
    let mut canvas = Canvas::new(512, 256);
    canvas.text(
        &font,
        "LUMAP",
        (256.0, 118.0),
        120.0,
        0.5,
        0.0,
        Ink::new([1.0, 1.0, 1.0], 1.0),
    );
    canvas.line(
        (48.0, 210.0),
        (464.0, 210.0),
        8.0,
        Ink::new([0.0, 1.0, 0.0], 1.0),
    );
    let text_frame = Arc::new(canvas.into_frame(1.0));

    let yaw = 35.0_f64.to_radians();
    let pitch = 18.0_f64.to_radians();
    let dist = 2.8;
    let at_room = [
        -dist * pitch.cos() * yaw.sin(),
        -dist * pitch.sin(),
        3.0 - dist * pitch.cos() * yaw.cos(),
    ];
    let target_room = [0.0, 0.0, 3.0];

    // Skewed 4-corner patch on the wall so `make_true` must rectify & clip with a window mask.
    let wall_patch = [[-0.55, -0.35], [0.55, -0.20], [0.48, 0.36], [-0.50, 0.30]];

    for roll_deg in [12.0, -12.0] {
        let pose = ProjectorPose::aimed_at(at_room, target_room, roll_deg, 1.05);
        let s_data = scan_with_projector("main", std::slice::from_ref(&wall), |f, x, y| {
            pose.lit_at(f, x, y)
        });
        let mut editor = Editor::new(demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        editor.project.surfaces.retain(|s| s.output != output);
        let mut s_data = s_data;
        s_data.projector.clone_from(&output);
        editor.scans.put(s_data);

        let raw_quad = Quad {
            corners: pose
                .outline(&wall, &wall_patch)
                .try_into()
                .unwrap_or_else(|_| panic!("expected four corners")),
        };
        let id = editor
            .add_surface_shaped(&output, "wall-text", WarpKind::Quad(raw_quad), Vec::new())
            .unwrap();
        remake_surface_true(&mut editor, &id).unwrap();
        let s = editor.project.surface(&id).unwrap().clone();
        assert_eq!(s.shape_guess(), None, "roll={roll_deg}");
        assert!(
            s.warp
                .outer_corners()
                .iter()
                .all(|c| (-2.0..=3.0).contains(&c.x) && (-2.0..=3.0).contains(&c.y)),
            "roll={roll_deg}: {:?}",
            s.warp.outer_corners()
        );
        let WarpKind::Quad(q) = &s.warp else {
            panic!("expected Quad");
        };
        let h = q.homography().unwrap();
        let p0 = pose.place(&wall, h.map(Vec2::new(0.5, 0.5)).unwrap());
        let pu = pose.place(&wall, h.map(Vec2::new(0.6, 0.5)).unwrap());
        let pv = pose.place(&wall, h.map(Vec2::new(0.5, 0.6)).unwrap());
        let du = pu - p0;
        let dv = pv - p0;
        let tilt_deg = du.y.atan2(du.x).to_degrees().abs();
        assert!(tilt_deg < 1.0, "roll={roll_deg}: tilt {tilt_deg:.2} deg");
        // `wall_patch` spans [-0.55..0.55] x [-0.35..0.36] (1.10 m x 0.71 m rectangle).
        let aspect_err = ((du.length() / dv.length()) / (1.10 / 0.71) - 1.0).abs();
        assert!(
            aspect_err < 0.03,
            "roll={roll_deg}: aspect err {aspect_err:.3}"
        );
        let ortho = du.dot(dv).abs() / (du.length() * dv.length());
        assert!(
            ortho < 0.02,
            "roll={roll_deg}: axes not square ({ortho:.3})"
        );

        let scene = Scene {
            output_id: output.clone(),
            width: W,
            height: H,
            draws: vec![SurfaceDraw {
                id: s.id.clone(),
                mesh: Arc::new(q.tessellate(1).unwrap()),
                frame: Arc::clone(&text_frame),
                look: None,
                source_id: "lumap-text".into(),
                opacity: 1.0,
                level: 1.0,
                tint: [1.0; 3],
                blend_mode: BlendMode::Normal,
                crop: Crop::default(),
                source_map: None,
                edge: None,
                mask: Arc::new(MaskRaster::from_masks_sized(&s.masks, 256, 256)),
            }],
            post: Post {
                blend: EdgeBlend::none(),
                color: ColorAdjust::default(),
                master: 1.0,
                blackout: false,
            },
            beam: None,
            tile: None,
        };
        let img = lumap_render::software::render_at(&scene, W, H);

        let mut base_pts = Vec::new();
        let mut ink_pts = Vec::new();
        for py in 0..H {
            for px in 0..W {
                let p = img.get_pixel(px, py).0;
                let norm = Vec2::new(
                    (f64::from(px) + 0.5) / f64::from(W),
                    (f64::from(py) + 0.5) / f64::from(H),
                );
                if p[1] > 180 && p[0] < 80 {
                    base_pts.push(pose.place(&wall, norm));
                } else if p[0] > 180 && p[1] > 180 && p[2] > 180 {
                    ink_pts.push(pose.place(&wall, norm));
                }
            }
        }
        assert!(base_pts.len() >= 20, "roll={roll_deg}: baseline missing");
        assert!(ink_pts.len() >= 20, "roll={roll_deg}: text ink missing");

        let bx_mean = base_pts.iter().map(|p| p.x).sum::<f64>() / base_pts.len() as f64;
        let by_mean = base_pts.iter().map(|p| p.y).sum::<f64>() / base_pts.len() as f64;
        let sxx: f64 = base_pts.iter().map(|p| (p.x - bx_mean).powi(2)).sum();
        let sxy: f64 = base_pts
            .iter()
            .map(|p| (p.x - bx_mean) * (p.y - by_mean))
            .sum();
        let rendered_tilt = (sxy / sxx).atan().to_degrees().abs();
        assert!(
            rendered_tilt < 1.0,
            "roll={roll_deg}: rendered baseline tilt {rendered_tilt:.2} deg"
        );

        // Verify left-to-right and upright using asymmetric L (bottom-left heavy) vs P (top-right heavy).
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &ink_pts {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        let mid_y = f64::midpoint(min_y, max_y);
        let left_edge = min_x + 0.18 * (max_x - min_x);
        let right_edge = max_x - 0.18 * (max_x - min_x);
        let l_low = ink_pts
            .iter()
            .filter(|p| p.x <= left_edge && p.y > mid_y)
            .count();
        let l_high = ink_pts
            .iter()
            .filter(|p| p.x <= left_edge && p.y <= mid_y)
            .count();
        let p_high = ink_pts
            .iter()
            .filter(|p| p.x >= right_edge && p.y <= mid_y)
            .count();
        let p_low = ink_pts
            .iter()
            .filter(|p| p.x >= right_edge && p.y > mid_y)
            .count();
        assert!(
            l_low > l_high && p_high > p_low,
            "roll={roll_deg}: text mirrored or inverted (L low={l_low} high={l_high}, P high={p_high} low={p_low})"
        );
    }
}

fn lumap_test_frame() -> std::sync::Arc<lumap_sources::Frame> {
    use lumap_sources::status::canvas::{Canvas, Ink};
    let font = lumap_sources::banner::font().unwrap();
    let mut canvas = Canvas::new(512, 256);
    canvas.text(
        &font,
        "LUMAP",
        (256.0, 118.0),
        120.0,
        0.5,
        0.0,
        Ink::new([1.0, 1.0, 1.0], 1.0),
    );
    canvas.line(
        (48.0, 210.0),
        (464.0, 210.0),
        8.0,
        Ink::new([0.0, 1.0, 0.0], 1.0),
    );
    std::sync::Arc::new(canvas.into_frame(1.0))
}

fn load_scan_with_plane_normal(
    mut saved: ScanData,
    wall_map: lumap_core::geom::Homography,
    normal: [f64; 3],
    distance: f64,
    tag: &str,
) -> ScanData {
    use lumap_vision::room_model::{PlanePose, RoomModel, RoomPlane};
    let dir = std::env::temp_dir().join(format!(
        "lumap-featureless-wall-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    saved.folder = dir.clone();
    let colour = lumap_vision::Rgba::from_gray(&saved.white);
    saved.save(&colour).unwrap();
    let scan_key = format!(
        "{}:{}:{}x{}",
        saved.projector,
        saved.stats.taken,
        saved.stats.projector_size.0,
        saved.stats.projector_size.1
    );
    let mut model = RoomModel::new(&scan_key);
    model.plane.push(RoomPlane {
        id: "p0".into(),
        map: wall_map.matrix().0,
        pose: Some(PlanePose { normal, distance }),
        ..RoomPlane::default()
    });
    crate::scan::save_room_model(&dir, &model).unwrap();
    let loaded = ScanData::load(&saved.projector, &dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    loaded
}

fn assert_lumap_upright_on_wall(
    output: &str,
    s: &Surface,
    text_frame: &std::sync::Arc<lumap_sources::Frame>,
    pose: &drawn_room::ProjectorPose,
    wall: &Face,
    label: &str,
) {
    use lumap_core::blend::EdgeBlend;
    use lumap_core::project::{BlendMode, ColorAdjust, Crop};
    use lumap_core::warp::Warp;
    use lumap_render::scene::{MaskRaster, Post, Scene, SurfaceDraw};
    use std::sync::Arc;
    let WarpKind::Quad(q) = &s.warp else {
        panic!("expected Quad");
    };
    let scene = Scene {
        output_id: output.to_string(),
        width: W,
        height: H,
        draws: vec![SurfaceDraw {
            id: s.id.clone(),
            mesh: Arc::new(q.tessellate(1).unwrap()),
            frame: Arc::clone(text_frame),
            look: None,
            source_id: "lumap-text".into(),
            opacity: 1.0,
            level: 1.0,
            tint: [1.0; 3],
            blend_mode: BlendMode::Normal,
            crop: Crop::default(),
            source_map: None,
            edge: None,
            mask: Arc::new(MaskRaster::from_masks_sized(&s.masks, 256, 256)),
        }],
        post: Post {
            blend: EdgeBlend::none(),
            color: ColorAdjust::default(),
            master: 1.0,
            blackout: false,
        },
        beam: None,
        tile: None,
    };
    let img = lumap_render::software::render_at(&scene, W, H);
    let mut base_pts = Vec::new();
    let mut ink_pts = Vec::new();
    for py in 0..H {
        for px in 0..W {
            let p = img.get_pixel(px, py).0;
            let norm = Vec2::new(
                (f64::from(px) + 0.5) / f64::from(W),
                (f64::from(py) + 0.5) / f64::from(H),
            );
            if p[1] > 180 && p[0] < 80 {
                base_pts.push(pose.place(wall, norm));
            } else if p[0] > 180 && p[1] > 180 && p[2] > 180 {
                ink_pts.push(pose.place(wall, norm));
            }
        }
    }
    assert!(base_pts.len() >= 20, "{label}: baseline missing");
    assert!(ink_pts.len() >= 20, "{label}: text ink missing");
    let bx = base_pts.iter().map(|p| p.x).sum::<f64>() / base_pts.len() as f64;
    let by = base_pts.iter().map(|p| p.y).sum::<f64>() / base_pts.len() as f64;
    let sxx: f64 = base_pts.iter().map(|p| (p.x - bx).powi(2)).sum();
    let sxy: f64 = base_pts.iter().map(|p| (p.x - bx) * (p.y - by)).sum();
    let tilt = (sxy / sxx).atan().to_degrees().abs();
    assert!(tilt < 1.0, "{label}: rendered baseline tilt {tilt:.2} deg");
    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in &ink_pts {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    let mid_y = f64::midpoint(min_y, max_y);
    let left_edge = min_x + 0.18 * (max_x - min_x);
    let right_edge = max_x - 0.18 * (max_x - min_x);
    let l_low = ink_pts
        .iter()
        .filter(|p| p.x <= left_edge && p.y > mid_y)
        .count();
    let l_high = ink_pts
        .iter()
        .filter(|p| p.x <= left_edge && p.y <= mid_y)
        .count();
    let p_high = ink_pts
        .iter()
        .filter(|p| p.x >= right_edge && p.y <= mid_y)
        .count();
    let p_low = ink_pts
        .iter()
        .filter(|p| p.x >= right_edge && p.y > mid_y)
        .count();
    assert!(
        l_low > l_high && p_high > p_low,
        "{label}: text mirrored or inverted (L low={l_low} high={l_high}, P high={p_high} low={p_low})"
    );
}

#[test]
fn featureless_slanted_projector_wall_with_plane_normal_renders_lumap_upright_and_level() {
    use super::drawn_room::{scan_with_projector, ProjectorPose};
    use lumap_vision::calib::directions::CameraIntrinsics;
    let wall = Face::new([0.0, 0.0, 3.0], 0.0, 0.0, [4.0, 3.0], 200);
    let text_frame = lumap_test_frame();
    let pitch_cam = 4.0_f64.to_radians();
    let normal = [0.0, -pitch_cam.sin(), pitch_cam.cos()];
    let yaw = 35.0_f64.to_radians();
    let pitch = 18.0_f64.to_radians();
    let dist = 2.8;
    let at_room = [
        -dist * pitch.cos() * yaw.sin(),
        -dist * pitch.sin(),
        3.0 - dist * pitch.cos() * yaw.cos(),
    ];
    let wall_patch = [[-0.55, -0.35], [0.55, -0.20], [0.48, 0.36], [-0.50, 0.30]];
    let cam = CameraIntrinsics::guess(W, H);
    let ref_pts = [[-1.0, -0.8], [1.0, -0.8], [1.0, 0.8], [-1.0, 0.8]];
    let cam_pts = ref_pts.map(|[x, y]| {
        let p = [
            x,
            pitch_cam.cos() * y - pitch_cam.sin() * 3.0,
            pitch_cam.sin() * y + pitch_cam.cos() * 3.0,
        ];
        cam.pixel(p).unwrap()
    });

    for roll_deg in [12.0_f64, -12.0_f64] {
        let pose = ProjectorPose::aimed_at(at_room, [0.0, 0.0, 3.0], roll_deg, 1.05);
        let base_scan = scan_with_projector("main", std::slice::from_ref(&wall), |f, x, y| {
            pose.lit_at(f, x, y)
        });
        let proj_pts = ref_pts.map(|[x, y]| {
            let p = pose.lit_at(&wall, x, y);
            Vec2::new(p.x * f64::from(W), p.y * f64::from(H))
        });
        let wall_map = lumap_core::geom::Homography::from_points(cam_pts, proj_pts).unwrap();
        let mut s_data =
            load_scan_with_plane_normal(base_scan, wall_map, normal, -3.0, &format!("{roll_deg}"));

        let mut editor = Editor::new(demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        editor.project.surfaces.retain(|s| s.output != output);
        s_data.projector.clone_from(&output);
        editor.scans.put(s_data);

        let raw_quad = Quad {
            corners: pose
                .outline(&wall, &wall_patch)
                .try_into()
                .unwrap_or_else(|_| panic!("expected four corners")),
        };
        let id = editor
            .add_surface_shaped(
                &output,
                "bare-wall-text",
                WarpKind::Quad(raw_quad),
                Vec::new(),
            )
            .unwrap();
        remake_surface_true(&mut editor, &id).unwrap();
        let s = editor.project.surface(&id).unwrap().clone();
        assert_eq!(s.shape_guess(), None, "roll={roll_deg}");
        let WarpKind::Quad(q) = &s.warp else {
            panic!("expected Quad");
        };
        let h = q.homography().unwrap();
        let p0 = pose.place(&wall, h.map(Vec2::new(0.5, 0.5)).unwrap());
        let du = pose.place(&wall, h.map(Vec2::new(0.6, 0.5)).unwrap()) - p0;
        let dv = pose.place(&wall, h.map(Vec2::new(0.5, 0.6)).unwrap()) - p0;
        let tilt_deg = du.y.atan2(du.x).to_degrees().abs();
        let aspect_err = ((du.length() / dv.length()) / (1.10 / 0.71) - 1.0).abs();
        let ortho = du.dot(dv).abs() / (du.length() * dv.length());
        assert!(tilt_deg < 1.0, "roll={roll_deg}: tilt {tilt_deg:.2} deg");
        assert!(
            aspect_err < 0.03,
            "roll={roll_deg}: aspect err {aspect_err:.3}"
        );
        assert!(
            ortho < 0.02,
            "roll={roll_deg}: axes not square ({ortho:.3})"
        );
        assert_lumap_upright_on_wall(
            &output,
            &s,
            &text_frame,
            &pose,
            &wall,
            &format!("roll={roll_deg}"),
        );
    }
}

#[test]
fn low_validity_and_unmeasured_diagonal_scans_never_tilt_plain_quads() {
    let raw_corners = [
        Vec2::new(0.25, 0.25),
        Vec2::new(0.75, 0.25),
        Vec2::new(0.75, 0.75),
        Vec2::new(0.25, 0.75),
    ];

    // 1. Collapsed/low-validity scan (`valid_fraction = 0.04 < MIN_VALID_DECODE = 0.08`).
    let (mut editor, output) = scanned(&[slanted_wall()]);
    let mut low = scan(&output, &[slanted_wall()]);
    low.stats.valid_fraction = 0.04;
    editor.scans.put(low);
    let id = editor
        .add_surface_shaped(
            &output,
            "low-valid-quad",
            WarpKind::Quad(Quad {
                corners: raw_corners,
            }),
            Vec::new(),
        )
        .unwrap();
    let _ = remake_surface_true(&mut editor, &id);
    let after = editor.project.surface(&id).unwrap();
    assert_eq!(after.warp.outer_corners(), raw_corners);

    // 2. Diagonal 45-degree stripes with no valid horizontal/vertical edge inside 25 deg / 3 deg.
    let (mut editor2, output2) = scanned(&[bare_wall()]);
    let mut diag = scan(&output2, &[bare_wall()]);
    diag.white = lumap_vision::Gray::from_fn(W, H, |x, y| {
        if ((x + y) / 40).is_multiple_of(2) {
            200
        } else {
            40
        }
    });
    editor2.scans.put(diag);
    let id2 = editor2
        .add_surface_shaped(
            &output2,
            "diag-bare-quad",
            WarpKind::Quad(Quad {
                corners: raw_corners,
            }),
            Vec::new(),
        )
        .unwrap();
    let _ = remake_surface_true(&mut editor2, &id2);
    let after2 = editor2.project.surface(&id2).unwrap();
    assert_eq!(after2.warp.outer_corners(), raw_corners);
    assert_eq!(after2.shape_guess(), None);
}

#[test]
fn sparse_carrier_under_thirty_readings_leaves_plain_quad_untouched() {
    let raw_corners = [
        Vec2::new(0.30, 0.30),
        Vec2::new(0.70, 0.30),
        Vec2::new(0.70, 0.70),
        Vec2::new(0.30, 0.70),
    ];
    let (mut editor, output) = scanned(&[slanted_wall()]);
    let mut sparse = scan(&output, &[slanted_wall()]);
    // Keep only 16 valid readings (< MIN_CARRIER_READINGS = 30), while recording valid_fraction
    // >= MIN_VALID_DECODE so we specifically prove the carrier reading floor guards the warp.
    let mut kept = 0usize;
    for p in &mut sparse.corr.proj {
        if p[0].is_finite() && p[1].is_finite() {
            kept += 1;
            if kept > 16 {
                *p = [f32::NAN, f32::NAN];
            }
        }
    }
    sparse.map = sparse.corr.invert();
    sparse.wall = None;
    sparse.stats.valid_fraction = 0.20;
    editor.scans.put(sparse);
    let id = editor
        .add_surface_shaped(
            &output,
            "sparse-quad",
            WarpKind::Quad(Quad {
                corners: raw_corners,
            }),
            Vec::new(),
        )
        .unwrap();
    let _ = remake_surface_true(&mut editor, &id);
    let after = editor.project.surface(&id).unwrap();
    assert_eq!(after.warp.outer_corners(), raw_corners);
}

#[test]
fn steep_roll_and_tall_narrow_door_preserve_physical_room_up() {
    use super::drawn_room::{scan_with_projector, ProjectorPose};
    let wall = Face::new([0.0, 0.0, 3.0], 0.0, 0.0, [4.0, 3.0], 200).marked(&[
        [-1.5, -0.82, 1.5, -0.75],
        [-1.5, 0.72, 1.5, 0.80],
        [-1.2, -0.70, -1.1, 0.70],
        [1.1, -0.70, 1.25, 0.70],
    ]);
    let text_frame = lumap_test_frame();
    // Cases: +/-35 deg steep roll on a wide patch, and +/-18 deg roll on a tall narrow door.
    let wide = [[-0.55, -0.35], [0.55, -0.22], [0.48, 0.36], [-0.50, 0.30]];
    let door = [[-0.22, -0.68], [0.22, -0.64], [0.20, 0.68], [-0.24, 0.64]];
    let cases = [
        (35.0_f64, &wide, "roll+35"),
        (-35.0_f64, &wide, "roll-35"),
        (18.0_f64, &door, "tall-door+18"),
        (-18.0_f64, &door, "tall-door-18"),
    ];
    for (roll_deg, patch, label) in cases {
        let pose = ProjectorPose::aimed_at([0.0, 0.0, 0.1], [0.0, 0.0, 3.0], roll_deg, 0.90);
        let mut s_data = scan_with_projector("main", std::slice::from_ref(&wall), |f, x, y| {
            pose.lit_at(f, x, y)
        });
        let mut editor = Editor::new(demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        editor.project.surfaces.retain(|s| s.output != output);
        s_data.projector.clone_from(&output);
        editor.scans.put(s_data);
        let raw_quad = Quad {
            corners: pose
                .outline(&wall, patch)
                .try_into()
                .unwrap_or_else(|_| panic!("expected four corners")),
        };
        let id = editor
            .add_surface_shaped(&output, label, WarpKind::Quad(raw_quad), Vec::new())
            .unwrap();
        remake_surface_true(&mut editor, &id).unwrap();
        let s = editor.project.surface(&id).unwrap().clone();
        assert_eq!(s.shape_guess(), None, "{label}");
        assert_lumap_upright_on_wall(&output, &s, &text_frame, &pose, &wall, label);
    }
}

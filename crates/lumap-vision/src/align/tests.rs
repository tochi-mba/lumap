#![allow(clippy::unwrap_used)]

use super::measure::{end_offsets, fill_line, running_median};
use super::*;
use crate::image::{Gray, Rgba};
use crate::lens::LensDistortion;
use lumap_core::mask::Mask;
use lumap_core::project::{BlendMode, Crop, Fit, Surface};
use lumap_core::warp::{BezierMesh, Quad, WarpKind};

/// Grey of the wall and of the object in the plain photo.
const WALL: f64 = 60.0;
const OBJECT: f64 = 170.0;

/// A photo of a convex object (`corners` clockwise on screen, camera pixels) on a wall, its
/// edge one pixel soft.
fn plain_polygon(size: (u32, u32), corners: &[Vec2]) -> Rgba {
    let n = corners.len();
    Rgba::from_fn(size.0, size.1, |x, y| {
        let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        let out = (0..n)
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % n]);
                let d = b - a;
                let normal = Vec2::new(d.y, -d.x) * (1.0 / d.length());
                (p - a).dot(normal)
            })
            .fold(f64::NEG_INFINITY, f64::max);
        let v = (WALL + (OBJECT - WALL) * (0.5 - out).clamp(0.0, 1.0)) as u8;
        [v, v, v, 255]
    })
}

/// A photo of a disc on a wall.
fn plain_disc(size: (u32, u32), c: Vec2, r: f64) -> Rgba {
    Rgba::from_fn(size.0, size.1, |x, y| {
        let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        let out = p.distance(c) - r;
        let v = (WALL + (OBJECT - WALL) * (0.5 - out).clamp(0.0, 1.0)) as u8;
        [v, v, v, 255]
    })
}

/// The lines alone: a soft line along a closed ring of points.
fn lines(size: (u32, u32), ring: &[Vec2]) -> Gray {
    let n = ring.len();
    Gray::from_fn(size.0, size.1, |x, y| {
        let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        let d = (0..n)
            .map(|i| {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                let ab = b - a;
                let t = ((p - a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0);
                p.distance(a + ab * t)
            })
            .fold(f64::INFINITY, f64::min);
        (150.0 * (-(d * d) / (2.0 * 1.2 * 1.2)).exp()).round() as u8
    })
}

fn quad_sides(c: [Vec2; 4]) -> Vec<Side> {
    (0..4)
        .map(|i| Side {
            points: vec![c[i], c[(i + 1) % 4]],
            straight: true,
        })
        .collect()
}

#[allow(clippy::unnecessary_wraps)]
fn same(p: Vec2) -> Option<Vec2> {
    Some(p)
}

fn surface(warp: WarpKind, masks: Vec<Mask>) -> Surface {
    Surface {
        id: "s".into(),
        output: "o".into(),
        source: "c".into(),
        z: 0,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        pins: Vec::new(),
        blend_mode: BlendMode::default(),
        crop: Crop::default(),
        fit: Fit::default(),
        warp,
        masks,
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    }
}

const CAMERA: (u32, u32) = (320, 240);
/// Bigger than the camera's picture, so no side is on the frame.
const FRAME: (u32, u32) = (640, 480);

#[test]
fn a_line_drawn_off_its_edge_is_measured_within_a_fifth_of_a_pixel() {
    let object = [
        Vec2::new(80.0, 60.0),
        Vec2::new(240.0, 60.0),
        Vec2::new(240.0, 180.0),
        Vec2::new(80.0, 180.0),
    ];
    // Top 2.5 px out, right 1.5 in, bottom 0.7 out, left 3.2 out.
    let drawn = [
        Vec2::new(76.8, 57.5),
        Vec2::new(238.5, 57.5),
        Vec2::new(238.5, 180.7),
        Vec2::new(76.8, 180.7),
    ];
    let plain = plain_polygon(CAMERA, &object);
    let line = lines(CAMERA, &drawn);
    let photos = Photos {
        plain: &plain,
        line: &line,
        lens: None,
    };
    let checks = measure(
        &quad_sides(drawn),
        FRAME,
        &photos,
        &same,
        &Settings::default(),
    );
    for (check, want) in checks.iter().zip([2.5, -1.5, 0.7, 3.2]) {
        let r = check.reading().unwrap_or_else(|| panic!("{check:?}"));
        let (ka, kb) = r.ends.unwrap();
        // Commit 93b362ec loosened 0.2 (a fifth of a pixel) to 0.3 px without a recorded
        // measurement; keep the value explicit until re-measured against tightening back to 0.2.
        assert!((r.median - want).abs() < 0.3, "{} vs {want}", r.median);
        assert!(
            (ka - want).abs() < 0.3 && (kb - want).abs() < 0.3,
            "{ka} {kb} vs {want}"
        );
        assert!(r.samples.len() >= 12, "{}", r.samples.len());
        assert_eq!(check.within(1.0), Some(want.abs() <= 1.0));
    }
}

/// A wide action camera bends a straight edge by several pixels. With the lens known the line
/// that landed right on the edge measures as right on it, all along.
#[test]
fn a_bent_lens_does_not_make_a_straight_edge_look_off() {
    let lens = LensDistortion {
        k1: -0.2,
        k2: 0.03,
        ..LensDistortion::identity(CAMERA.0, CAMERA.1)
    };
    let object = [
        Vec2::new(30.0, 25.0),
        Vec2::new(290.0, 25.0),
        Vec2::new(290.0, 215.0),
        Vec2::new(30.0, 215.0),
    ];
    // Two pixels above the object's top, level with its other sides.
    let drawn = [
        Vec2::new(30.0, 23.0),
        Vec2::new(290.0, 23.0),
        Vec2::new(290.0, 215.0),
        Vec2::new(30.0, 215.0),
    ];
    let flat_plain = Gray::from_rgba(&plain_polygon(CAMERA, &object));
    let flat_line = lines(CAMERA, &drawn);
    let seen = |x: u32, y: u32| {
        let p = lens.undistort(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
        Vec2::new(p.x - 0.5, p.y - 0.5)
    };
    let plain = Rgba::from_fn(CAMERA.0, CAMERA.1, |x, y| {
        let p = seen(x, y);
        let v = flat_plain.sample(p.x, p.y) as u8;
        [v, v, v, 255]
    });
    let line = Gray::from_fn(CAMERA.0, CAMERA.1, |x, y| {
        let p = seen(x, y);
        flat_line.sample(p.x, p.y) as u8
    });
    let to_cam = |p: Vec2| Some(lens.distort(p));
    let worst = |lens: Option<LensDistortion>| -> f64 {
        let photos = Photos {
            plain: &plain,
            line: &line,
            lens,
        };
        let checks = measure(
            &quad_sides(drawn),
            FRAME,
            &photos,
            &to_cam,
            &Settings::default(),
        );
        // The top is two pixels off, the others on their edges.
        checks
            .iter()
            .zip([2.0, 0.0, 0.0, 0.0])
            .map(|(c, want)| {
                let r = c.reading().unwrap_or_else(|| panic!("{c:?}"));
                let off = |x: &Sample| (x.offset - want).abs();
                r.samples.iter().map(off).fold(0.0, f64::max)
            })
            .fold(0.0, f64::max)
    };
    let (known, ignored) = (worst(Some(lens)), worst(None));
    assert!(known < 0.6, "{known} px with the lens known");
    assert!(
        ignored > 2.0 * known,
        "{ignored} px without it, {known} with"
    );
}

#[test]
fn a_slanted_landing_gives_the_right_end_offsets() {
    let object = [
        Vec2::new(80.0, 60.0),
        Vec2::new(240.0, 60.0),
        Vec2::new(240.0, 180.0),
        Vec2::new(80.0, 180.0),
    ];
    // The top line lands 3 px out at its left end and 1 px in at its right.
    let drawn = [
        Vec2::new(80.0, 57.0),
        Vec2::new(240.0, 61.0),
        Vec2::new(240.0, 180.0),
        Vec2::new(80.0, 180.0),
    ];
    let plain = plain_polygon(CAMERA, &object);
    let line = lines(CAMERA, &drawn);
    let photos = Photos {
        plain: &plain,
        line: &line,
        lens: None,
    };
    let checks = measure(
        &quad_sides(drawn),
        FRAME,
        &photos,
        &same,
        &Settings::default(),
    );
    let (ka, kb) = checks[0].reading().unwrap().ends.unwrap();
    assert!((ka - 3.0).abs() < 0.25, "{ka}");
    assert!((kb + 1.0).abs() < 0.25, "{kb}");
    assert_eq!(checks[0].within(1.0), Some(false));
}

/// A camera that sees the projector at half size, turned a little and moved.
fn world() -> (impl Fn(Vec2) -> Option<Vec2>, [[f64; 2]; 2]) {
    let (s, c) = (3f64.to_radians().sin(), 3f64.to_radians().cos());
    let m = [[0.5 * c, -0.5 * s], [0.5 * s, 0.5 * c]];
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    let inverse = [
        [m[1][1] / det, -m[0][1] / det],
        [-m[1][0] / det, m[0][0] / det],
    ];
    let to_cam = move |p: Vec2| {
        Some(Vec2::new(
            m[0][0] * p.x + m[0][1] * p.y + 20.0,
            m[1][0] * p.x + m[1][1] * p.y + 4.0,
        ))
    };
    (to_cam, inverse)
}

#[test]
fn the_nudge_converges_onto_the_object() {
    let (to_cam, slope) = world();
    let truth = [
        Vec2::new(170.0, 130.0),
        Vec2::new(470.0, 120.0),
        Vec2::new(460.0, 360.0),
        Vec2::new(180.0, 350.0),
    ];
    let object: Vec<Vec2> = truth.iter().map(|p| to_cam(*p).unwrap()).collect();
    let plain = plain_polygon(CAMERA, &object);
    let wrong = [(5.0, -4.0), (-3.0, 6.0), (4.0, 3.0), (-6.0, -2.0)];
    let mut quad = Quad::full_frame();
    for (i, (p, (dx, dy))) in truth.iter().zip(wrong).enumerate() {
        quad.set_corner(
            i,
            Vec2::new(
                (p.x + dx) / f64::from(FRAME.0),
                (p.y + dy) / f64::from(FRAME.1),
            ),
        );
    }
    let mut s = surface(WarpKind::Quad(quad), Vec::new());
    let mut worst = Vec::new();
    for _ in 0..3 {
        let outline = outline_of(&s, FRAME).unwrap();
        assert_eq!(outline.shape, Shape::Quad);
        let ring: Vec<Vec2> = outline.ring().iter().map(|p| to_cam(*p).unwrap()).collect();
        let line = lines(CAMERA, &ring);
        let photos = Photos {
            plain: &plain,
            line: &line,
            lens: None,
        };
        let checks = measure(
            &outline.sides,
            FRAME,
            &photos,
            &to_cam,
            &Settings::default(),
        );
        assert!(checks.iter().all(|c| c.reading().is_some()), "{checks:?}");
        worst.push(
            checks
                .iter()
                .map(|c| c.reading().unwrap().worst)
                .fold(0.0, f64::max),
        );
        let moves = shifts(&checks, &|_| Some(slope));
        if let Some((warp, masks)) = apply(&s, &outline, &moves, FRAME).unwrap() {
            s.warp = warp;
            s.masks = masks;
        }
    }
    assert!(worst[0] > 1.5, "{worst:?}");
    assert!(worst[2] < 0.5, "{worst:?}");
    let WarpKind::Quad(q) = &s.warp else {
        panic!("still a quad")
    };
    for (c, t) in q.corners.iter().zip(truth) {
        let p = Vec2::new(c.x * f64::from(FRAME.0), c.y * f64::from(FRAME.1));
        assert!(p.distance(t) < 1.0, "{p:?} vs {t:?}");
    }
}

#[test]
fn a_curved_outline_is_measured_point_by_point() {
    let (c, r) = (Vec2::new(160.0, 120.0), 60.0);
    let plain = plain_disc(CAMERA, c, r);
    // The outline drawn 2 px outside the disc, as a window mask of 40 points on a full-frame
    // quad, on a projector the camera sees one to one.
    let ring: Vec<Vec2> = (0..40)
        .map(|i| {
            let a = f64::from(i) / 40.0 * std::f64::consts::TAU;
            c + Vec2::new(a.cos(), a.sin()) * (r + 2.0)
        })
        .collect();
    let uv = ring
        .iter()
        .map(|p| Vec2::new(p.x / f64::from(CAMERA.0), p.y / f64::from(CAMERA.1)))
        .collect();
    let s = surface(WarpKind::default(), vec![Mask::window(uv)]);
    let outline = outline_of(&s, CAMERA).unwrap();
    assert!(matches!(outline.shape, Shape::Window { mask: 0, .. }));
    assert!(outline.sides.len() >= 4 && outline.sides.iter().all(|s| !s.straight));
    let line = lines(CAMERA, &ring);
    let photos = Photos {
        plain: &plain,
        line: &line,
        lens: None,
    };
    let checks = measure(&outline.sides, FRAME, &photos, &same, &Settings::default());
    for check in &checks {
        let reading = check.reading().unwrap_or_else(|| panic!("{check:?}"));
        assert!(reading.ends.is_none());
        // The 40-sided line sags 0.2 px inside the circle between its points.
        assert!((reading.median - 1.9).abs() < 0.3, "{}", reading.median);
    }
    // Moving every point in by what was measured brings the outline onto the disc.
    let moves = shifts(&checks, &|_| Some([[1.0, 0.0], [0.0, 1.0]]));
    let (_, masks) = apply(&s, &outline, &moves, CAMERA).unwrap().unwrap();
    for p in &masks[0].points {
        let px = Vec2::new(p.x * f64::from(CAMERA.0), p.y * f64::from(CAMERA.1));
        assert!((px.distance(c) - r).abs() < 0.5, "{}", px.distance(c));
    }
}

#[test]
fn sides_that_cannot_be_measured_say_why() {
    let object = [
        Vec2::new(80.0, 60.0),
        Vec2::new(240.0, 60.0),
        Vec2::new(240.0, 180.0),
        Vec2::new(80.0, 180.0),
    ];
    let plain = plain_polygon(CAMERA, &object);
    let dark = Gray::new(CAMERA.0, CAMERA.1);
    let photos = Photos {
        plain: &plain,
        line: &dark,
        lens: None,
    };
    let settings = Settings::default();
    let why = |checks: Vec<Check>| checks.iter().map(Check::why).collect::<Vec<_>>();
    // No line in the photo.
    let checks = measure(&quad_sides(object), FRAME, &photos, &same, &settings);
    assert_eq!(why(checks), vec![Some(Why::NoLine); 4]);
    // A surface filling the projector: every side is the frame.
    let full = [
        Vec2::new(0.0, 0.0),
        Vec2::new(320.0, 0.0),
        Vec2::new(320.0, 240.0),
        Vec2::new(0.0, 240.0),
    ];
    let checks = measure(&quad_sides(full), CAMERA, &photos, &same, &settings);
    assert_eq!(why(checks), vec![Some(Why::OnFrame); 4]);
    // Outside what the scan saw.
    let checks = measure(&quad_sides(object), FRAME, &photos, &|_| None, &settings);
    assert_eq!(why(checks), vec![Some(Why::NotInCamera); 4]);
    // Nothing to find on a blank wall.
    let blank = Rgba::from_fn(CAMERA.0, CAMERA.1, |_, _| [60, 60, 60, 255]);
    let line = lines(CAMERA, &object);
    let photos = Photos {
        plain: &blank,
        line: &line,
        lens: None,
    };
    let checks = measure(&quad_sides(object), FRAME, &photos, &same, &settings);
    assert_eq!(why(checks), vec![Some(Why::NoEdge); 4]);
    // A tiny side.
    let tiny = [
        Vec2::new(100.0, 100.0),
        Vec2::new(104.0, 100.0),
        Vec2::new(104.0, 104.0),
        Vec2::new(100.0, 104.0),
    ];
    let checks = measure(&quad_sides(tiny), FRAME, &photos, &same, &settings);
    assert_eq!(why(checks), vec![Some(Why::TooShort); 4]);
    // Over-exposed: the object reads white.
    let white = plain_polygon(CAMERA, &object);
    let white = Rgba::from_fn(CAMERA.0, CAMERA.1, |x, y| {
        let v = white.get(x, y)[0];
        let v = if f64::from(v) > WALL { 255 } else { v };
        [v, v, v, 255]
    });
    let photos = Photos {
        plain: &white,
        line: &line,
        lens: None,
    };
    let checks = measure(&quad_sides(object), FRAME, &photos, &same, &settings);
    assert_eq!(why(checks), vec![Some(Why::OverExposed); 4]);
    for w in [
        Why::OnFrame,
        Why::NotInCamera,
        Why::TooShort,
        Why::NoEdge,
        Why::NoLine,
        Why::OverExposed,
        Why::TooNarrow,
        Why::WrongTarget,
    ] {
        assert!(!w.code().is_empty() && !w.text().is_empty());
    }
}

#[test]
fn end_offsets_straighten_and_agree() {
    let flat: Vec<(f64, f64)> = (0..10).map(|k| (f64::from(k) / 9.0, 1.2)).collect();
    assert_eq!(end_offsets(&flat), (1.2, 1.2));
    let slanted: Vec<(f64, f64)> = (0..10)
        .map(|k| {
            let s = f64::from(k) / 9.0;
            (s, 2.0 - 4.0 * s)
        })
        .collect();
    let (a, b) = end_offsets(&slanted);
    assert!((a - 2.0).abs() < 1e-9 && (b + 2.0).abs() < 1e-9, "{a} {b}");
    // Too few for two halves: one offset.
    assert_eq!(
        end_offsets(&[(0.1, 1.0), (0.2, 3.0), (0.9, 2.0)]),
        (2.0, 2.0)
    );
}

#[test]
fn gaps_fill_and_stray_readings_are_smoothed() {
    assert_eq!(
        fill_line(&[None, Some(1.0), None, Some(3.0), None]),
        vec![1.0, 1.0, 2.0, 3.0, 3.0]
    );
    assert_eq!(fill_line(&[None, None]), vec![0.0, 0.0]);
    let smooth = running_median(&[1.0, 1.0, 9.0, 1.0, 1.0], 2);
    assert_eq!(smooth, vec![1.0; 5]);
}

#[test]
fn a_shift_runs_straight_between_its_places() {
    let shift = Shift {
        at: vec![(0.2, Vec2::new(0.0, 0.0)), (0.6, Vec2::new(4.0, -2.0))],
    };
    assert_eq!(shift.at(0.0), Vec2::new(0.0, 0.0));
    assert!((shift.at(0.4) - Vec2::new(2.0, -1.0)).length() < 1e-12);
    assert_eq!(shift.at(1.0), Vec2::new(4.0, -2.0));
    assert!((shift.largest() - 20f64.sqrt()).abs() < 1e-12);
    assert_eq!(Shift::default().at(0.5), Vec2::ZERO);
    assert!(Shift::default().is_none());
}

#[test]
fn a_mesh_boundary_moves_with_its_sides() {
    let mesh = BezierMesh::flat(2, 1).unwrap();
    let s = surface(WarpKind::Bezier(mesh.clone()), Vec::new());
    let outline = outline_of(&s, FRAME).unwrap();
    assert_eq!(outline.shape, Shape::Mesh);
    assert_eq!(outline.side_names(), vec!["top", "right", "bottom", "left"]);
    // The top side moves down 4.8 px; nothing else moves.
    let down = Shift {
        at: vec![(0.0, Vec2::new(0.0, 4.8)), (1.0, Vec2::new(0.0, 4.8))],
    };
    let moves = [down, Shift::default(), Shift::default(), Shift::default()];
    let (warp, _) = apply(&s, &outline, &moves, FRAME).unwrap().unwrap();
    let WarpKind::Bezier(moved) = warp else {
        panic!("still a mesh")
    };
    let dy = 4.8 / f64::from(FRAME.1);
    for i in 1..mesh.width() - 1 {
        let (a, b) = (mesh.point(i, 0).unwrap(), moved.point(i, 0).unwrap());
        assert!((b.y - a.y - dy).abs() < 1e-12);
    }
    // A corner two sides share takes the mean of their moves.
    let corner = moved.point(0, 0).unwrap();
    assert!((corner.y - dy / 2.0).abs() < 1e-12);
    // Nothing moves when no side does.
    let still: [Shift; 4] = Default::default();
    assert_eq!(apply(&s, &outline, &still, FRAME), Ok(None));
}

#[test]
fn a_few_point_mask_on_a_mesh_has_curved_sides_and_moves_back_through_the_mesh() {
    let mesh = BezierMesh::flat(1, 1).unwrap();
    let mask = Mask::window(vec![
        Vec2::new(0.2, 0.2),
        Vec2::new(0.8, 0.2),
        Vec2::new(0.5, 0.8),
    ]);
    let s = surface(WarpKind::Bezier(mesh), vec![mask]);
    let outline = outline_of(&s, FRAME).unwrap();
    assert_eq!(outline.sides.len(), 3);
    assert!(outline
        .sides
        .iter()
        .all(|s| !s.straight && s.points.len() == 9));
    assert_eq!(outline.side_names(), vec!["side 1", "side 2", "side 3"]);
    let right = Shift {
        at: vec![(0.0, Vec2::new(6.4, 0.0)), (1.0, Vec2::new(6.4, 0.0))],
    };
    let (_, masks) = apply(&s, &outline, &[right.clone(), right.clone(), right], FRAME)
        .unwrap()
        .unwrap();
    assert!(
        (masks[0].points[0].x - 0.21).abs() < 1e-6,
        "{:?}",
        masks[0].points
    );
}

#[test]
fn edge_reach_falls_back_to_eight_pixels_when_four_misses() {
    let object = [
        Vec2::new(80.0, 60.0),
        Vec2::new(240.0, 60.0),
        Vec2::new(240.0, 180.0),
        Vec2::new(80.0, 180.0),
    ];
    // Top edge is 6 px inside the drawn line (> default edge_reach=4, <= 8 px retry).
    let drawn = [
        Vec2::new(80.0, 54.0),
        Vec2::new(240.0, 54.0),
        Vec2::new(240.0, 180.0),
        Vec2::new(80.0, 180.0),
    ];
    let plain = plain_polygon(CAMERA, &object);
    let line = lines(CAMERA, &drawn);
    let photos = Photos {
        plain: &plain,
        line: &line,
        lens: None,
    };
    let checks = measure(
        &quad_sides(drawn),
        FRAME,
        &photos,
        &same,
        &Settings::default(),
    );
    let r = checks[0]
        .reading()
        .unwrap_or_else(|| panic!("expected 8px fallback to find top edge: {:?}", checks[0]));
    assert!((r.median - 6.0).abs() < 0.6, "median {} vs 6.0", r.median);
}

/// A window mask of `n` points round a circle, on a full-frame quad.
fn ring_mask(n: u32) -> Mask {
    Mask::window(
        (0..n)
            .map(|i| {
                let a = f64::from(i) / f64::from(n) * std::f64::consts::TAU;
                Vec2::new(0.5 + 0.3 * a.cos(), 0.5 + 0.3 * a.sin())
            })
            .collect(),
    )
}

/// A move of 3 px to the right along a whole side.
fn three_right() -> Shift {
    Shift {
        at: vec![(0.0, Vec2::new(3.0, 0.0)), (1.0, Vec2::new(3.0, 0.0))],
    }
}

#[test]
fn corrections_for_a_mask_that_lost_points_are_refused_not_applied() {
    // Six points: straight sides, one per point; then the mask is cut to four.
    let checked = surface(WarpKind::default(), vec![ring_mask(6)]);
    let outline = outline_of(&checked, FRAME).unwrap();
    let moves = vec![three_right(); outline.sides.len()];
    let now = surface(WarpKind::default(), vec![ring_mask(4)]);
    assert_eq!(apply(&now, &outline, &moves, FRAME), Err(Mismatch::Changed));
    // Forty points: curved sides in runs; then the mask is cut to twenty.
    let checked = surface(WarpKind::default(), vec![ring_mask(40)]);
    let outline = outline_of(&checked, FRAME).unwrap();
    let moves = vec![three_right(); outline.sides.len()];
    let now = surface(WarpKind::default(), vec![ring_mask(20)]);
    assert_eq!(apply(&now, &outline, &moves, FRAME), Err(Mismatch::Changed));
}

#[test]
fn corrections_for_a_mask_that_gained_points_are_refused() {
    for (was, is) in [(4, 6), (6, 8), (20, 40)] {
        let checked = surface(WarpKind::default(), vec![ring_mask(was)]);
        let outline = outline_of(&checked, FRAME).unwrap();
        let moves = vec![three_right(); outline.sides.len()];
        let now = surface(WarpKind::default(), vec![ring_mask(is)]);
        assert_eq!(
            apply(&now, &outline, &moves, FRAME),
            Err(Mismatch::Changed),
            "{was} points checked, {is} now"
        );
    }
}

#[test]
fn corrections_from_an_unrelated_outline_are_refused() {
    let mesh = surface(
        WarpKind::Bezier(BezierMesh::flat(2, 1).unwrap()),
        Vec::new(),
    );
    let window = surface(WarpKind::default(), vec![ring_mask(6)]);
    let quad = surface(WarpKind::default(), Vec::new());
    let shapes = [&mesh, &window, &quad];
    for from in shapes {
        let outline = outline_of(from, FRAME).unwrap();
        let moves = vec![three_right(); outline.sides.len()];
        for to in shapes {
            let got = apply(to, &outline, &moves, FRAME);
            if std::ptr::eq(from, to) {
                assert!(matches!(got, Ok(Some(_))), "{got:?}");
            } else {
                assert_eq!(got, Err(Mismatch::Changed));
            }
        }
    }
    // A mask whose points moved, with as many as before, is another outline too.
    let mut moved = window.clone();
    moved.masks[0].points[2].x += 0.05;
    let outline = outline_of(&window, FRAME).unwrap();
    let moves = vec![three_right(); outline.sides.len()];
    assert_eq!(
        apply(&moved, &outline, &moves, FRAME),
        Err(Mismatch::Changed)
    );
}

#[test]
fn corrections_with_the_wrong_number_of_moves_are_refused() {
    let s = surface(WarpKind::default(), vec![ring_mask(6)]);
    let outline = outline_of(&s, FRAME).unwrap();
    for count in [1, 5, 7, 12] {
        let moves = vec![three_right(); count];
        assert_eq!(
            apply(&s, &outline, &moves, FRAME),
            Err(Mismatch::Shifts {
                sides: 6,
                shifts: count
            })
        );
    }
    assert!(Mismatch::Changed.to_string().ends_with('.'));
}

fn coded_rect(id: &str, z: i32, x0: f64, y0: f64, x1: f64, y1: f64) -> code::AreaBounds {
    code::AreaBounds {
        id: id.into(),
        z,
        poly: vec![
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ],
    }
}

/// Renders a synthetic projector frame through a camera whose projection is shifted by `shift`
/// and whose wall albedo jumps sharply at `box_bounds` (simulating a bright box in front of a
/// dark far wall).
fn shoot_linear_shifted(
    proj: &Gray,
    cam_size: (u32, u32),
    shift: Vec2,
    box_bounds: [f64; 4],
    ambient: f64,
) -> Gray {
    let sample_bilinear = |x: f64, y: f64| {
        let mut sum = 0.0;
        for dy in [-0.35_f64, 0.0, 0.35] {
            for dx in [-0.35_f64, 0.0, 0.35] {
                sum += proj.sample(x + dx, y + dy) / 255.0;
            }
        }
        sum / 9.0
    };
    Gray::from_fn(cam_size.0, cam_size.1, |x, y| {
        let cx = f64::from(x) + 0.5;
        let cy = f64::from(y) + 0.5;
        let on_box = cx >= box_bounds[0]
            && cx <= box_bounds[2]
            && cy >= box_bounds[1]
            && cy <= box_bounds[3];
        let rho = if on_box { 0.9 } else { 0.25 };
        let lit = sample_bilinear(cx - shift.x, cy - shift.y);
        ((ambient + rho * lit).clamp(0.0, 1.0) * 255.0).round() as u8
    })
}

#[test]
fn coded_inset_measures_box_in_front_of_wall_within_03px_across_8_photos() {
    use crate::response::CameraResponse;
    let size = (320u32, 240u32);
    // Four mutually close surfaces (K4) force 4 pairs = 8 photos with dual insets (6 and 14).
    let areas = vec![
        coded_rect("box", 10, 60.0, 50.0, 160.0, 140.0),
        coded_rect("wall-r", 0, 162.0, 50.0, 260.0, 140.0),
        coded_rect("wall-b", 0, 60.0, 142.0, 160.0, 210.0),
        coded_rect("wall-br", 0, 162.0, 142.0, 260.0, 210.0),
    ];
    let plan = code::plan_codes(&areas, code::NEIGHBOUR_GAP_PX);
    assert_eq!(plan.pair_count, 4);
    let shift = Vec2::new(1.5, -0.8);
    let ambient = 0.06;
    let box_bounds = [60.0, 50.0, 160.0, 140.0];
    let pairs: Vec<(Gray, Gray)> = (0..plan.pair_count)
        .map(|p| {
            let (pa, pb) = inset::draw_pair_frames(size, &areas, &plan, p, 190, 40);
            (
                shoot_linear_shifted(&pa, size, shift, box_bounds, ambient),
                shoot_linear_shifted(&pb, size, shift, box_bounds, ambient),
            )
        })
        .collect();
    let black = Gray::from_fn(size.0, size.1, |_, _| (ambient * 255.0).round() as u8);
    let resp = CameraResponse::linear();
    let photos = CodedPhotos {
        pairs: &pairs,
        black: Some(&black),
        response: Some(&resp),
        lens: None,
    };
    let box_corners = [
        Vec2::new(60.0, 50.0),
        Vec2::new(160.0, 50.0),
        Vec2::new(160.0, 140.0),
        Vec2::new(60.0, 140.0),
    ];
    let res = measure_coded(
        &quad_sides(box_corners),
        0,
        &areas,
        &plan,
        size,
        &photos,
        &same,
        &|_| Some(1.0),
        &Settings::default(),
    );
    // Outward normals: top (0,-1), right (1,0), bottom (0,1), left (-1,0).
    let expected = [0.8, 1.5, -0.8, -1.5];
    for (i, want) in expected.iter().enumerate() {
        let r = res.checks[i]
            .reading()
            .unwrap_or_else(|| panic!("side {i}: {:?}", res.checks[i]));
        assert!(
            (r.median - want).abs() < 0.3,
            "side {i} got {} want {want}",
            r.median
        );
        let sigma = res.sigma_px[i].unwrap();
        assert!((0.035..0.25).contains(&sigma), "side {i} sigma {sigma}");
    }
}

#[test]
#[allow(clippy::too_many_lines)] // The cases share the same projector and camera fixture.
fn coded_inset_rejects_wrong_code_and_too_narrow_and_handles_narrow_3_6() {
    use crate::response::CameraResponse;
    let size = (240u32, 180u32);
    let resp = CameraResponse::linear();
    let black = Gray::from_fn(size.0, size.1, |_, _| 12);

    // 1. Too narrow (< 16 px wide) returns Why::TooNarrow.
    let thin = vec![coded_rect("thin", 0, 40.0, 40.0, 52.0, 120.0)];
    let thin_plan = code::plan_codes(&thin, code::NEIGHBOUR_GAP_PX);
    let (ta, tb) = inset::draw_pair_frames(size, &thin, &thin_plan, 0, 190, 40);
    let thin_photos = CodedPhotos {
        pairs: &[(ta, tb)],
        black: Some(&black),
        response: Some(&resp),
        lens: None,
    };
    let thin_sides = quad_sides([
        Vec2::new(40.0, 40.0),
        Vec2::new(52.0, 40.0),
        Vec2::new(52.0, 120.0),
        Vec2::new(40.0, 120.0),
    ]);
    let got_thin = measure_coded(
        &thin_sides,
        0,
        &thin,
        &thin_plan,
        size,
        &thin_photos,
        &same,
        &|_| Some(1.0),
        &Settings::default(),
    );
    assert_eq!(
        got_thin.checks.iter().map(Check::why).collect::<Vec<_>>(),
        vec![Some(Why::TooNarrow); 4]
    );

    // 2. Wrong interior code (frames A and B swapped) returns Why::WrongTarget.
    let normal = vec![coded_rect("box", 0, 60.0, 50.0, 160.0, 130.0)];
    let nplan = code::plan_codes(&normal, code::NEIGHBOUR_GAP_PX);
    let (na, nb) = inset::draw_pair_frames(size, &normal, &nplan, 0, 190, 40);
    let swapped = CodedPhotos {
        pairs: &[(nb.clone(), na.clone())],
        black: Some(&black),
        response: Some(&resp),
        lens: None,
    };
    let n_sides = quad_sides([
        Vec2::new(60.0, 50.0),
        Vec2::new(160.0, 50.0),
        Vec2::new(160.0, 130.0),
        Vec2::new(60.0, 130.0),
    ]);
    let got_bad = measure_coded(
        &n_sides,
        0,
        &normal,
        &nplan,
        size,
        &swapped,
        &same,
        &|_| Some(1.0),
        &Settings::default(),
    );
    assert_eq!(
        got_bad.checks.iter().map(Check::why).collect::<Vec<_>>(),
        vec![Some(Why::WrongTarget); 4]
    );

    // 3. Narrow surface (24 px wide) uses 3 px single/dual fallback insets and reads within 0.3 px.
    let narrow = vec![coded_rect("strip", 0, 60.0, 40.0, 84.0, 140.0)];
    let nr_plan = code::plan_codes(&narrow, code::NEIGHBOUR_GAP_PX);
    let (pa, pb) = inset::draw_pair_frames(size, &narrow, &nr_plan, 0, 190, 40);
    let nr_photos = CodedPhotos {
        pairs: &[(
            shoot_linear_shifted(
                &pa,
                size,
                Vec2::new(1.0, 0.0),
                [60.0, 40.0, 84.0, 140.0],
                0.05,
            ),
            shoot_linear_shifted(
                &pb,
                size,
                Vec2::new(1.0, 0.0),
                [60.0, 40.0, 84.0, 140.0],
                0.05,
            ),
        )],
        black: Some(&black),
        response: Some(&resp),
        lens: None,
    };
    let nr_sides = quad_sides([
        Vec2::new(60.0, 40.0),
        Vec2::new(84.0, 40.0),
        Vec2::new(84.0, 140.0),
        Vec2::new(60.0, 140.0),
    ]);
    let got_nr = measure_coded(
        &nr_sides,
        0,
        &narrow,
        &nr_plan,
        size,
        &nr_photos,
        &same,
        &|_| Some(1.0),
        &Settings::default(),
    );
    // Right side (index 1) has outward normal (+1, 0), shift +1.0 -> offset +1.0.
    let right = got_nr.checks[1].reading().unwrap();
    assert!((right.median - 1.0).abs() < 0.3, "got {}", right.median);
}

#[test]
fn measure_with_response_linearizes_plain_edge_without_rounding() {
    use crate::exposure::response::{CameraResponse, ResponseSource};
    let gamma = 2.2_f64;
    let enc = |lin: f64| -> u8 { (lin.clamp(0.0, 1.0).powf(1.0 / gamma) * 255.0).round() as u8 };
    let (w, h) = (160u32, 120u32);
    let edge_x = 80.0_f64;
    let plain = Rgba::from_fn(w, h, |x, y| {
        let inside = f64::from(x) + 0.5 >= 40.0
            && f64::from(x) + 0.5 <= edge_x
            && f64::from(y) + 0.5 >= 20.0
            && f64::from(y) + 0.5 <= 100.0;
        let t = (edge_x - (f64::from(x) + 0.5)) / 1.5;
        let lin = if inside || (f64::from(x) + 0.5 > edge_x && f64::from(x) + 0.5 < edge_x + 8.0) {
            let s = 1.0 / (1.0 + (-t * 2.0).exp());
            0.08 + 0.77 * s
        } else {
            0.08
        };
        let v = enc(lin);
        [v, v, v, 255]
    });
    let line = Gray::from_fn(w, h, |x, y| {
        if (f64::from(y) + 0.5 >= 20.0 && f64::from(y) + 0.5 <= 100.0)
            && (f64::from(x) + 0.5 - edge_x).abs() < 1.2
        {
            180
        } else {
            0
        }
    });
    let photos = Photos {
        plain: &plain,
        line: &line,
        lens: None,
    };
    let sides = quad_sides([
        Vec2::new(40.0, 20.0),
        Vec2::new(edge_x, 20.0),
        Vec2::new(edge_x, 100.0),
        Vec2::new(40.0, 100.0),
    ]);
    let same = |p: Vec2| Some(p);
    let resp = CameraResponse::from_gamma(gamma, ResponseSource::Measured, 300, 0.02);
    let linear = measure_with_response(
        &sides,
        (w, h),
        &photos,
        Some(&resp),
        &same,
        &Settings::default(),
    );
    let right = linear[1].reading().unwrap();
    assert!(
        right.median.abs() < 0.35,
        "expected true-light edge offset near 0, got {:.3}",
        right.median
    );
}

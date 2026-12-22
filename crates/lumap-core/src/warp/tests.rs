#![allow(clippy::float_cmp, clippy::unwrap_used)]
use super::*;
use proptest::prelude::*;

#[test]
fn full_frame_quad_is_identity_mesh() {
    let m = Quad::full_frame().tessellate(8).unwrap();
    assert_eq!(m.triangle_count(), 2);
    assert!(m.is_well_formed());
    for (p, t) in m.positions.iter().zip(m.texcoords.iter()) {
        assert!((t[0] / t[2] - p.x).abs() < 1e-9);
        assert!((t[1] / t[2] - p.y).abs() < 1e-9);
    }
    assert_eq!(Quad::default(), Quad::full_frame());
    assert_eq!(Quad::full_frame().centroid(), Vec2::new(0.5, 0.5));
}

#[test]
fn quad_texcoords_divide_back_to_unit_corners() {
    let mut q = Quad::full_frame();
    q.set_corner(2, Vec2::new(0.7, 0.9));
    q.set_corner(9, Vec2::new(9.0, 9.0)); // ignored
    let m = q.tessellate(1).unwrap();
    let expected = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    for (t, (u, v)) in m.texcoords.iter().zip(expected) {
        assert!((t[0] / t[2] - u).abs() < 1e-9, "{t:?}");
        assert!((t[1] / t[2] - v).abs() < 1e-9, "{t:?}");
        assert!(t[2] > 0.0, "weights must be positive for the GPU divide");
    }
}

#[test]
fn quad_degenerate_errors_propagate() {
    let mut q = Quad::full_frame();
    q.set_corner(1, Vec2::new(0.0, 0.0));
    let err = q.tessellate(1).unwrap_err();
    assert!(matches!(
        err,
        WarpError::Homography(HomographyError::Degenerate)
    ));
    assert!(err.to_string().contains("degenerate"));
}

#[test]
fn flat_bezier_is_identity() {
    let b = BezierMesh::flat(2, 3).unwrap();
    assert_eq!(b.width(), 7);
    assert_eq!(b.height(), 10);
    b.validate().unwrap();
    for (u, v) in [(0.0, 0.0), (1.0, 1.0), (0.37, 0.81), (0.5, 0.0)] {
        let p = b.evaluate(u, v);
        assert!(
            (p.x - u).abs() < 1e-9 && (p.y - v).abs() < 1e-9,
            "{u},{v} -> {p:?}"
        );
    }
    let m = b.tessellate(4).unwrap();
    assert_eq!(m.positions.len(), 9 * 13);
    assert_eq!(m.triangle_count(), 8 * 12 * 2);
    assert!(m.is_well_formed());
    for (p, t) in m.positions.iter().zip(&m.texcoords) {
        assert!((p.x - t[0]).abs() < 1e-9 && (p.y - t[1]).abs() < 1e-9);
        assert_eq!(t[2], 1.0);
    }
}

#[test]
fn bezier_point_access_bounds() {
    let mut b = BezierMesh::flat(1, 1).unwrap();
    assert_eq!(b.point(4, 0), None);
    assert_eq!(b.point(0, 4), None);
    b.set_point(4, 4, Vec2::new(5.0, 5.0));
    assert!(b.control_points.iter().all(|p| p.x <= 1.0));
    b.set_point(3, 3, Vec2::new(1.2, 1.3));
    assert_eq!(b.point(3, 3), Some(Vec2::new(1.2, 1.3)));
    assert_eq!(b.evaluate(1.0, 1.0), Vec2::new(1.2, 1.3));
    assert_eq!(
        b.evaluate(2.0, -1.0),
        b.evaluate(1.0, 0.0),
        "evaluate clamps"
    );
}

#[test]
fn bezier_validation_errors() {
    assert!(BezierMesh::flat(0, 1).is_err());
    assert!(BezierMesh::flat(1, BezierMesh::MAX_PATCHES + 1).is_err());
    let mut b = BezierMesh::flat(1, 1).unwrap();
    b.control_points.pop();
    let err = b.validate().unwrap_err();
    assert!(err.to_string().contains("expected 16 control points"));
    let mut b = BezierMesh::flat(1, 1).unwrap();
    b.control_points[0] = Vec2::new(f64::INFINITY, 0.0);
    assert!(b.validate().is_err());
    assert!(b.tessellate(2).is_err());
}

#[test]
fn tessellation_density_is_clamped() {
    let b = BezierMesh::flat(1, 1).unwrap();
    assert_eq!(b.tessellate(0).unwrap().triangle_count(), 2);
    assert_eq!(b.tessellate(1000).unwrap().triangle_count(), 64 * 64 * 2);
}

#[test]
fn warp_kind_dispatch_and_conversion() {
    assert!(matches!(WarpKind::default(), WarpKind::Quad(_)));
    let q = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.1, 0.1),
            Vec2::new(0.9, 0.2),
            Vec2::new(0.8, 0.9),
            Vec2::new(0.2, 0.8),
        ],
    });
    let qm = q.tessellate(1).unwrap();
    assert_eq!(qm.triangle_count(), 2);
    let b = q.to_bezier(2, 2).unwrap();
    let bk = WarpKind::Bezier(b.clone());
    assert_eq!(bk.to_bezier(1, 1).unwrap(), b);
    // The converted mesh must reproduce the quad's homography at interior points.
    let h = Quad {
        corners: qm.positions.clone().try_into().unwrap(),
    }
    .homography()
    .unwrap();
    let mesh = bk.tessellate(6).unwrap();
    assert!(mesh.is_well_formed());
    // Bezier interpolation of a projective map is not exact, but corners are.
    for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        let got = b.evaluate(u, v);
        let want = h.map(Vec2::new(u, v)).unwrap();
        assert!(got.distance(want) < 1e-9);
    }
    let mut bad = Quad::full_frame();
    bad.set_corner(0, Vec2::new(1.0, 0.0));
    assert!(WarpKind::Quad(bad).to_bezier(1, 1).is_err());
}

#[test]
fn transforms_keep_geometry_well_formed() {
    let q = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.1, 0.2),
            Vec2::new(0.6, 0.1),
            Vec2::new(0.7, 0.8),
            Vec2::new(0.2, 0.7),
        ],
    });
    let c = q.centre();
    assert!((c.x - 0.4).abs() < 1e-12 && (c.y - 0.45).abs() < 1e-12);
    for t in [
        q.flip_horizontal(),
        q.flip_vertical(),
        q.rotate_quarter(16.0 / 9.0),
        q.centred(),
    ] {
        assert!(t.tessellate(4).unwrap().is_well_formed(), "{t:?}");
        assert!(
            (t.centre()
                .distance(if matches!(t, WarpKind::Quad(_)) && t == q.centred() {
                    Vec2::new(0.5, 0.5)
                } else {
                    c
                }))
                < 1e-9
        );
    }
    // Flipping twice is the identity.
    let back = q.flip_horizontal().flip_horizontal();
    for (a, b) in back.points().iter().zip(q.points()) {
        assert!(a.distance(b) < 1e-12);
    }
    let back = q.flip_vertical().flip_vertical();
    for (a, b) in back.points().iter().zip(q.points()) {
        assert!(a.distance(b) < 1e-12);
    }
    // Four quarter turns are the identity.
    let mut r = q.clone();
    for _ in 0..4 {
        r = r.rotate_quarter(2.0);
    }
    for (a, b) in r.points().iter().zip(q.points()) {
        assert!(a.distance(b) < 1e-9);
    }
    assert_eq!(q.rotate_quarter(f64::NAN).points().len(), 4);
    assert_eq!(q.centred().centre(), Vec2::new(0.5, 0.5));

    let b = WarpKind::Bezier(BezierMesh::flat(2, 1).unwrap());
    let close = |a: &WarpKind, b: &WarpKind| {
        a.points()
            .iter()
            .zip(b.points())
            .all(|(x, y)| x.distance(y) < 1e-12)
    };
    let fb = b.flip_horizontal();
    assert!(fb.tessellate(4).unwrap().is_well_formed());
    assert!(
        close(&fb, &b),
        "a symmetric flat mesh is unchanged by a flip"
    );
    assert!(close(&b.flip_vertical(), &b));
    assert!(b
        .rotate_quarter(1.0)
        .tessellate(2)
        .unwrap()
        .is_well_formed());
    assert_eq!(
        WarpKind::Bezier(BezierMesh {
            cols: 1,
            rows: 1,
            control_points: vec![]
        })
        .centre(),
        Vec2::new(0.5, 0.5)
    );

    let fit = WarpKind::fit_aspect(16.0 / 9.0, 16.0 / 9.0);
    assert_eq!(fit, WarpKind::default());
    let WarpKind::Quad(wide) = WarpKind::fit_aspect(2.0, 1.0) else {
        panic!()
    };
    assert!((wide.corners[0].y - 0.25).abs() < 1e-12 && wide.corners[0].x.abs() < 1e-12);
    let WarpKind::Quad(tall) = WarpKind::fit_aspect(1.0, 2.0) else {
        panic!()
    };
    assert!((tall.corners[0].x - 0.25).abs() < 1e-12 && tall.corners[0].y.abs() < 1e-12);
    assert!(WarpKind::fit_aspect(0.0, 0.0).tessellate(1).is_ok());
}

#[test]
fn well_formed_detects_folds_and_mismatches() {
    let mut m = Quad::full_frame().tessellate(1).unwrap();
    assert!(m.is_well_formed());
    m.positions[1] = Vec2::new(-1.0, 1.5); // fold the first triangle
    assert!(!m.is_well_formed());
    let mut m = Quad::full_frame().tessellate(1).unwrap();
    m.texcoords.pop();
    assert!(!m.is_well_formed());
    let mut m = Quad::full_frame().tessellate(1).unwrap();
    m.texcoords[0][2] = f64::NAN;
    assert!(!m.is_well_formed());
    let mut m = Quad::full_frame().tessellate(1).unwrap();
    m.positions[0] = Vec2::new(f64::NAN, 0.0);
    assert!(!m.is_well_formed());
}

fn small_perturbation() -> impl Strategy<Value = Vec<Vec2>> {
    prop::collection::vec((-0.03f64..0.03, -0.03f64..0.03), 16)
        .prop_map(|v| v.into_iter().map(|(x, y)| Vec2::new(x, y)).collect())
}

proptest! {
    #[test]
    fn perturbed_bezier_never_folds(d in small_perturbation(), density in 1u32..8) {
        let mut b = BezierMesh::flat(1, 1).unwrap();
        for (p, delta) in b.control_points.iter_mut().zip(d) {
            *p = *p + delta;
        }
        let m = b.tessellate(density).unwrap();
        prop_assert!(m.is_well_formed());
        prop_assert_eq!(m.triangle_count() as u32, density * density * 2);
    }

    #[test]
    fn bezier_corners_are_interpolated(d in small_perturbation()) {
        let mut b = BezierMesh::flat(1, 1).unwrap();
        for (p, delta) in b.control_points.iter_mut().zip(d) {
            *p = *p + delta;
        }
        prop_assert_eq!(b.evaluate(0.0, 0.0), b.point(0, 0).unwrap());
        prop_assert_eq!(b.evaluate(1.0, 0.0), b.point(3, 0).unwrap());
        prop_assert_eq!(b.evaluate(1.0, 1.0), b.point(3, 3).unwrap());
        prop_assert_eq!(b.evaluate(0.0, 1.0), b.point(0, 3).unwrap());
    }
}

#[test]
fn uv_to_output_and_output_to_uv_roundtrip_for_quad_and_bezier() {
    let quad = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.2, 0.3),
            Vec2::new(0.7, 0.25),
            Vec2::new(0.8, 0.8),
            Vec2::new(0.25, 0.85),
        ],
    });
    let uv = Vec2::new(0.4, 0.6);
    let out = quad.uv_to_output(uv);
    let back = quad.output_to_uv(out).unwrap();
    assert!((back.x - uv.x).abs() < 1e-6 && (back.y - uv.y).abs() < 1e-6);

    let bez = WarpKind::Bezier(BezierMesh::flat(2, 2).unwrap());
    let out_b = bez.uv_to_output(uv);
    let back_b = bez.output_to_uv(out_b).unwrap();
    assert!((back_b.x - uv.x).abs() < 1e-3 && (back_b.y - uv.y).abs() < 1e-3);
}

#[test]
fn a_mesh_whose_points_do_not_fit_its_size_flips_to_itself() {
    let broken = WarpKind::Bezier(BezierMesh {
        cols: 1,
        rows: 1,
        control_points: vec![Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0)],
    });
    assert!(
        matches!(&broken.flip_horizontal(), WarpKind::Bezier(b) if b.control_points.len() == 2)
    );
    assert!(matches!(&broken.flip_vertical(), WarpKind::Bezier(b) if b.control_points.len() == 2));
}

/// A 2 x 2 curve with its middle, a bend handle and an edge pulled well out of place.
fn bent() -> BezierMesh {
    let mut b = BezierMesh::flat(2, 2).unwrap();
    for (i, j, by) in [
        (3, 3, Vec2::new(0.08, -0.06)),
        (4, 3, Vec2::new(0.1, 0.09)),
        (2, 1, Vec2::new(-0.05, 0.12)),
        (3, 0, Vec2::new(0.0, 0.15)),
    ] {
        b.set_point(i, j, b.point(i, j).unwrap() + by);
    }
    b
}

/// How far apart two surfaces are at worst over 200 places, in pixels of a 1920 x 1080 picture.
fn apart(a: &BezierMesh, b: &BezierMesh) -> f64 {
    let mut worst = 0.0f64;
    for k in 0..200 {
        let (u, v) = (f64::from(k % 20) / 19.0, f64::from(k / 20) / 9.0);
        let by = a.evaluate(u, v) - b.evaluate(u, v);
        worst = worst.max((by.x * 1920.0).hypot(by.y * 1080.0));
    }
    worst
}

#[test]
fn a_finer_net_keeps_a_bent_surface_where_it_is_and_back_again() {
    let before = bent();
    assert!(
        apart(&before, &BezierMesh::flat(2, 2).unwrap()) > 50.0,
        "it is bent"
    );
    let finer = before.resampled(4, 4).unwrap();
    assert_eq!((finer.cols, finer.rows), (4, 4));
    finer.validate().unwrap();
    assert!(apart(&before, &finer) < 1e-6, "{}", apart(&before, &finer));
    // Again and again it stays, a different size each way too, and the old size gives the old net.
    let again = finer.resampled(8, 12).unwrap();
    assert!(apart(&before, &again) < 1e-6);
    let back = again.resampled(2, 2).unwrap();
    for (was, is) in before.control_points.iter().zip(&back.control_points) {
        assert!(is.distance(*was) < 1e-9, "{was:?} came back as {is:?}");
    }
}

#[test]
fn a_net_that_does_not_divide_the_old_one_still_goes_through_it() {
    let before = bent();
    let other = before.resampled(3, 1).unwrap();
    for i in 0..=9 {
        for j in 0..=3 {
            let (u, v) = (f64::from(i) / 9.0, f64::from(j) / 3.0);
            let (was, is) = (before.evaluate(u, v), other.evaluate(u, v));
            assert!(is.distance(was) < 1e-9, "at {u}, {v}: {was:?}, {is:?}");
        }
    }
    assert_eq!(other.outer_quad(), before.outer_quad());
}

#[test]
fn a_net_of_no_size_or_a_damaged_one_is_refused() {
    let good = bent();
    assert!(good.resampled(0, 2).is_err());
    assert!(good.resampled(2, BezierMesh::MAX_PATCHES + 1).is_err());
    let damaged = BezierMesh {
        cols: 0,
        rows: 0,
        control_points: Vec::new(),
    };
    assert!(damaged.resampled(2, 2).is_err());
}

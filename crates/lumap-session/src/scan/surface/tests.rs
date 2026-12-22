#![allow(clippy::unwrap_used)]
use super::*;
use lumap_core::warp::Quad;
use lumap_vision::{Gray, Rgba};

/// Camera points carried through `plane` to the projector's picture, 0 to 1.
fn corners_to_norm(
    plane: &lumap_core::geom::Homography,
    cam: [Vec2; 4],
    pw: f64,
    ph: f64,
) -> [[f64; 2]; 4] {
    cam.map(|c| {
        let p = plane.map(c).unwrap();
        [p.x / pw, p.y / ph]
    })
}

fn surface(output: &str, x0: f64, x1: f64) -> Surface {
    let mut s = lumap_core::project::demo_project().surfaces[0].clone();
    s.output = output.into();
    s.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(x0, 0.2),
            Vec2::new(x1, 0.2),
            Vec2::new(x1, 0.8),
            Vec2::new(x0, 0.8),
        ],
    });
    s
}

#[test]
fn a_surface_out_of_focus_is_said_to_be_and_a_dark_one_is_known() {
    let mut scan = crate::scan::leaning_scan("wall");
    let (w, h) = (scan.white.width, scan.white.height);
    // The left of the camera's view is sharp and dark; the right soft and pale.
    let sharp = [95, 90, 98, 100];
    let soft = [3, 8, 24, 56];
    scan.sharp = Rgba::from_fn(w, h, |x, _| if x < w / 2 { sharp } else { soft });
    scan.black = Gray::from_fn(w, h, |x, _| if x < w / 2 { 22 } else { 90 });
    scan.white = Gray::from_fn(w, h, |x, _| if x < w / 2 { 200 } else { 120 });
    let left = seen(&scan, &surface("wall", 0.05, 0.3)).unwrap();
    assert_eq!(left.focus.sharpest_px, Some(4));
    assert!(left.dark() && left.say("the wall").is_none());
    assert_eq!(left.lift, Some(178));
    let right = seen(&scan, &surface("wall", 0.7, 0.95)).unwrap();
    assert_eq!(right.focus.sharpest_px, Some(32));
    assert!(!right.dark());
    let say = right.say("the box").unwrap();
    assert!(say.contains("about 32 px"), "{say}");
    assert!(right.soft() && !left.soft());
    assert_eq!(
        right.warning("box").as_deref(),
        Some("box is out of focus: no text or thin lines")
    );
    assert_eq!(left.warning("wall"), None);
    // A sharp surface the scan read badly over is told of that.
    scan.stats.troubles.push(super::super::Trouble {
        kind: "washed".into(),
        area: [0, 0, w / 2, h],
        clipped: 0.0,
        unread: 0,
        text: "washed".into(),
    });
    let washed = seen(&scan, &surface("wall", 0.05, 0.3)).unwrap();
    assert_eq!(washed.troubles.len(), 1);
    assert!(washed.warning("wall").unwrap().contains("washed out"));
    scan.stats.troubles.clear();
    // Another projector's surface, or a scan with no sharpness kept.
    assert_eq!(seen(&scan, &surface("other", 0.1, 0.3)), None);
    scan.sharp = Rgba::new(0, 0);
    let old = seen(&scan, &surface("wall", 0.7, 0.95)).unwrap();
    assert_eq!(old.focus.sharpest_px, None);
    assert!(old.say("x").is_none());
}

#[test]
fn the_show_is_where_the_surfaces_are_not_all_the_light_thrown() {
    let mut scan = crate::scan::leaning_scan("wall");
    scan.lit = Some([0, 0, scan.white.width - 1, scan.white.height - 1]);
    let one = shown(&scan, &[surface("wall", 0.3, 0.6)]).unwrap();
    assert!(one[2] - one[0] < 0.6 && one[3] - one[1] < 0.9, "{one:?}");
    // Two surfaces: the box around both.
    let two = shown(
        &scan,
        &[surface("wall", 0.3, 0.6), surface("wall", 0.7, 0.9)],
    )
    .unwrap();
    assert!(two[0] <= one[0] + 1e-9 && two[2] > one[2], "{two:?}");
    // Hidden ones, and another projector's, do not count: the light alone is left.
    let mut hidden = surface("wall", 0.3, 0.6);
    hidden.visible = false;
    assert_eq!(
        shown(&scan, &[hidden, surface("other", 0.1, 0.2)]),
        Some([0.0, 0.0, 1.0, 1.0])
    );
    scan.lit = None;
    assert_eq!(shown(&scan, &[]), None);
}

#[test]
fn usable_area_excludes_edge_blend_borders_and_carries_scan_metrics() {
    let mut scan = crate::scan::leaning_scan("wall");
    let (w, h) = (scan.white.width, scan.white.height);
    scan.sharp = Rgba::from_fn(w, h, |_, _| [95, 90, 98, 100]);
    scan.black = Gray::from_fn(w, h, |_, _| 18);
    scan.white = Gray::from_fn(w, h, |_, _| 210);

    let mut output = lumap_core::project::demo_project().outputs[0].clone();
    output.id = "wall".into();
    output.width = 1000;
    output.height = 1000;
    output.blend.left.width = 0.2;
    output.blend.bottom.width = 0.3;

    let s = surface("wall", 0.0, 0.8);
    let u = usable_area(&output, &s, Some(&scan));
    assert!(
        u.clear_fraction > 0.5 && u.clear_fraction < 0.75,
        "fraction={}",
        u.clear_fraction
    );
    assert!(u.clear_px[0] >= 200, "clear_px={:?}", u.clear_px);
    assert!(
        u.clear_px[1] + u.clear_px[3] <= 705,
        "clear_px={:?}",
        u.clear_px
    );
    assert!(u.sharp);
    assert!(u.dark);
    assert_eq!(u.black, Some(18));
    assert_eq!(u.lift, Some(192));
}

#[test]
fn occlusion_note_reports_external_shadow_beside_surface() {
    let mut scan = crate::scan::leaning_scan("wall");
    let (w, h) = (scan.white.width, scan.white.height);
    scan.black = Gray::from_fn(w, h, |_, _| 10);
    scan.white = Gray::from_fn(w, h, |x, _| if x < w / 3 { 12 } else { 220 });
    scan.unreached =
        lumap_vision::unreached::compute(&scan.white, &scan.black, Some([0, 0, w - 1, h - 1]));

    let clear = surface("wall", 0.72, 0.92);
    assert_eq!(occlusion_note(&scan, &clear), None);

    // Find the camera pixel at the left edge of a surface and ensure unreached lies right beside it.
    let near = surface("wall", 0.35, 0.55);
    let left_cam = camera_point(&scan, &near).and_then(|to_cam| to_cam(Vec2::new(0.0, 0.5)));
    if let Some(left_cam) = left_cam {
        let cx = left_cam.x.round().max(10.0) as u32;
        let cy = left_cam.y.round().clamp(10.0, f64::from(h - 10)) as u32;
        scan.white = Gray::from_fn(w, h, |x, y| {
            if x < cx && (i64::from(y) - i64::from(cy)).abs() <= 15 {
                11
            } else {
                220
            }
        });
        scan.unreached =
            lumap_vision::unreached::compute(&scan.white, &scan.black, Some([0, 0, w - 1, h - 1]));
        let note = occlusion_note(&scan, &near).unwrap();
        assert!(note.contains("left edge"), "note={note}");
    }
}

#[test]
fn snap_surface_to_edges_pulls_outline_3px_off_back_to_edge() {
    let mut scan = crate::scan::leaning_scan("wall");
    let (w, h) = (scan.white.width, scan.white.height);
    // Draw a sharp bright rectangle in camera space cleanly separated from a dark surround.
    let (rx0, ry0, rx1, ry1) = (w / 4, h / 4, (w * 3) / 4, (h * 3) / 4);
    scan.white = Gray::from_fn(w, h, |x, y| {
        if (rx0..rx1).contains(&x) && (ry0..ry1).contains(&y) {
            230
        } else {
            20
        }
    });
    let s0 = surface("wall", 0.3, 0.7);
    let (px, pw, ph) = quad_corners_px(&scan, &s0).unwrap();
    let (plane, _, _) = lumap_vision::square::seen(&scan.map, px).unwrap();
    // Put the rough quad 3 px inside every true rectangle edge in camera space.
    let rough_cam = [
        Vec2::new(f64::from(rx0) + 3.0, f64::from(ry0) + 3.0),
        Vec2::new(f64::from(rx1) - 3.0, f64::from(ry0) + 3.0),
        Vec2::new(f64::from(rx1) - 3.0, f64::from(ry1) - 3.0),
        Vec2::new(f64::from(rx0) + 3.0, f64::from(ry1) - 3.0),
    ];
    let mut s = s0;
    s.warp = WarpKind::Quad(Quad {
        corners: corners_to_norm(&plane, rough_cam, pw, ph).map(|[x, y]| Vec2::new(x, y)),
    });

    let snapped_norm = snap_surface_to_edges(&scan, &s, Some(8.0)).unwrap().corners;
    let snapped_cam: [Vec2; 4] =
        snapped_norm.map(|[x, y]| plane.unmap(Vec2::new(x * pw, y * ph)).unwrap());
    let truth = [
        Vec2::new(f64::from(rx0), f64::from(ry0)),
        Vec2::new(f64::from(rx1), f64::from(ry0)),
        Vec2::new(f64::from(rx1), f64::from(ry1)),
        Vec2::new(f64::from(rx0), f64::from(ry1)),
    ];
    for (got, want) in snapped_cam.iter().zip(&truth) {
        assert!(
            got.distance(*want) <= 1.5,
            "expected snapped corner near {want:?}, got {got:?} (dist={})",
            got.distance(*want)
        );
    }
}

#[test]
fn level_surface_on_wall_squares_tilted_projector_quad_to_real_axes() {
    let scan = crate::scan::leaning_scan("wall");
    let s = surface("wall", 0.25, 0.75);
    let leveled = level_surface_on_wall(&scan, &s).unwrap();
    let (pw, ph) = (f64::from(scan.map.proj_w), f64::from(scan.map.proj_h));
    let (px, _, _) = quad_corners_px(&scan, &s).unwrap();
    let (plane, _, _) = lumap_vision::square::seen(&scan.map, px).unwrap();
    let cam = leveled.map(|[x, y]| plane.unmap(Vec2::new(x * pw, y * ph)).unwrap());
    // Top & bottom edges horizontal; left & right edges vertical in camera space.
    assert!((cam[0].y - cam[1].y).abs() < 1.0, "{cam:?}");
    assert!((cam[3].y - cam[2].y).abs() < 1.0, "{cam:?}");
    assert!((cam[0].x - cam[3].x).abs() < 1.0, "{cam:?}");
    assert!((cam[1].x - cam[2].x).abs() < 1.0, "{cam:?}");
}

#[test]
fn text_readability_prefers_sharp_dark_high_lift_over_washed_or_soft() {
    let mut scan = crate::scan::leaning_scan("wall");
    let (w, h) = (scan.white.width, scan.white.height);
    let sharp = [95, 90, 98, 100];
    let soft = [3, 8, 24, 56];
    // Left third: sharp & dark; middle third: sharp & pale/washed; right third: soft & dark.
    scan.sharp = Rgba::from_fn(w, h, |x, _| if x < (w * 2) / 3 { sharp } else { soft });
    scan.black = Gray::from_fn(w, h, |x, _| {
        if x >= w / 3 && x < (w * 2) / 3 {
            150
        } else {
            18
        }
    });
    scan.white = Gray::from_fn(w, h, |x, _| {
        if x >= w / 3 && x < (w * 2) / 3 {
            180
        } else {
            210
        }
    });
    scan.stats.troubles.push(super::super::Trouble {
        kind: "washed".into(),
        area: [w / 3, 0, w / 3, h],
        clipped: 0.0,
        unread: 0,
        text: "washed".into(),
    });

    let mut s_good = surface("wall", 0.05, 0.25);
    s_good.id = "dark-alcove".into();
    let mut s_wash = surface("wall", 0.40, 0.60);
    s_wash.id = "sunlit-wall".into();
    let mut s_soft = surface("wall", 0.72, 0.92);
    s_soft.id = "blurry-corner".into();

    let mut store = super::super::ScanStore::default();
    store.put(scan);
    let ranked = rank_surfaces_for_text(&store, &[s_soft, s_wash, s_good]);
    assert_eq!(ranked.len(), 3);
    assert_eq!(ranked[0].surface_id, "dark-alcove", "{ranked:?}");
    assert!(ranked[0].score > ranked[1].score, "{ranked:?}");
    assert!(ranked[0].dark && !ranked[0].washed);
    assert!(
        ranked
            .iter()
            .find(|r| r.surface_id == "sunlit-wall")
            .unwrap()
            .washed
    );
    // Each of the three is 64 px across, too narrow for a 48 px clock.
    assert!(ranked.iter().all(|r| !r.fits), "{ranked:?}");
    assert_eq!(
        ranked[0].reason,
        "sharp, bright, but no flat and clear part is big enough for text you can read from \
         across the room"
    );
}

#[test]
fn a_big_surface_and_a_small_one_are_ranked_by_whether_text_fits() {
    let mut scan = crate::scan::leaning_scan("wall");
    let (w, h) = (scan.white.width, scan.white.height);
    scan.sharp = Rgba::from_fn(w, h, |_, _| [95, 90, 98, 100]);
    let mut big = surface("wall", 0.4, 0.95);
    big.id = "big".into();
    let mut small = surface("wall", 0.05, 0.15);
    small.id = "small".into();
    let mut store = super::super::ScanStore::default();
    store.put(scan);
    let ranked = rank_surfaces_for_text(&store, &[small, big]);
    assert_eq!(ranked[0].surface_id, "big", "{ranked:?}");
    assert!(ranked[0].fits && !ranked[1].fits, "{ranked:?}");
    assert_eq!(
        ranked[0].reason,
        "sharp, bright, with room for text you can read from across the room"
    );
    assert!(!ranked.iter().any(|r| r.reason.contains('%')));
}

#[test]
fn square_and_level_surface_on_wall_use_photo_edges_and_reject_insufficient_lines() {
    let mut scan = crate::scan::leaning_scan("wall");
    let (cw, ch) = (640_u32, 360_u32);
    let (pw, ph) = (640_u32, 360_u32);
    let k = lumap_vision::calib::directions::CameraIntrinsics::guess(cw, ch);
    let yaw = 38.0_f64.to_radians();
    let (s_y, c_y) = yaw.sin_cos();
    let u_axis = [c_y, 0.0, s_y];
    let cam_at =
        |u: f64, v: f64| -> Vec2 { k.pixel([u * u_axis[0], -v, 3.0 + u * u_axis[2]]).unwrap() };
    let wall_in_cam = [
        cam_at(-1.2, 0.8),
        cam_at(1.2, 0.8),
        cam_at(1.2, -0.8),
        cam_at(-1.2, -0.8),
    ];
    let frame = [
        Vec2::ZERO,
        Vec2::new(f64::from(pw), 0.0),
        Vec2::new(f64::from(pw), f64::from(ph)),
        Vec2::new(0.0, f64::from(ph)),
    ];
    let to_proj = lumap_core::geom::Homography::from_points(wall_in_cam, frame).unwrap();
    let proj: Vec<[f32; 2]> = (0..ch)
        .flat_map(|y| (0..cw).map(move |x| Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)))
        .map(|cam| match to_proj.map(cam) {
            Some(p)
                if (0.0..f64::from(pw)).contains(&p.x) && (0.0..f64::from(ph)).contains(&p.y) =>
            {
                [p.x as f32, p.y as f32]
            }
            _ => [f32::NAN, f32::NAN],
        })
        .collect();
    let corr = lumap_vision::correspondence::Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    };
    // With blank white photo: insufficient lines -> square_surface_on_wall returns None.
    scan.corr = corr.clone();
    scan.map = corr.invert();
    scan.white = Gray::from_fn(cw, ch, |_, _| 180);
    let s_panel = surface("wall", 0.25, 0.75);
    assert_eq!(square_surface_on_wall(&scan, &s_panel), None);

    // Draw real vertical posts & horizontal shelves on the turned wall into `scan.white`.
    let rects = [
        [-1.0, -0.6, -0.8, 0.6],
        [0.8, -0.6, 1.0, 0.6],
        [-0.65, 0.45, 0.65, 0.62],
        [-0.65, -0.62, 0.65, -0.45],
        [-0.4, -0.35, 0.4, 0.35],
    ];
    let normal = [s_y, 0.0, -c_y];
    scan.white = Gray::from_fn(cw, ch, |x, y| {
        let r = k.ray(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
        let denom = normal[0] * r[0] + normal[1] * r[1] + normal[2] * r[2];
        if denom.abs() < 1e-6 {
            return 210;
        }
        let t = (normal[2] * 3.0) / denom;
        let p = [r[0] * t, r[1] * t, r[2] * t - 3.0];
        let u = p[0] * u_axis[0] + p[2] * u_axis[2];
        let v = -p[1];
        if rects
            .iter()
            .any(|[u0, v0, u1, v1]| u >= *u0 && u <= *u1 && v >= *v0 && v <= *v1)
        {
            45
        } else {
            210
        }
    });

    let squared =
        square_surface_on_wall(&scan, &s_panel).unwrap_or_else(|| panic!("wall directions found"));
    let face = lumap_vision::calib::directions::FacePlane::from_directions(
        &k,
        u_axis,
        [0.0, -1.0, 0.0],
        Vec2::new(320.0, 180.0),
    )
    .unwrap();
    let shape = face.measure_quad(&k, squared.in_camera).unwrap();
    assert!(shape.max_angle_err_deg < 1.0, "{shape:?}");

    let leveled =
        level_surface_on_wall(&scan, &s_panel).unwrap_or_else(|| panic!("level succeeds"));
    let (px, _, _) = quad_corners_px(&scan, &s_panel).unwrap();
    let (plane, _, _) = lumap_vision::square::seen(&scan.map, px).unwrap();
    let cam_lvl = leveled.map(|[x, y]| {
        plane
            .unmap(Vec2::new(x * f64::from(pw), y * f64::from(ph)))
            .unwrap()
    });
    let lvl_shape = face.measure_quad(&k, cam_lvl).unwrap();
    assert!(lvl_shape.max_angle_err_deg < 1.0, "{lvl_shape:?}");
}

/// A scan of a wall whose point `(u, v)` the camera sees at `cam_at(u, v)`, with the projector's
/// picture covering it from (-1.2, 0.8) to (1.2, -0.8).
fn turned_wall_scan(w: u32, h: u32, cam_at: impl Fn(f64, f64) -> Vec2) -> ScanData {
    let size = (f64::from(w), f64::from(h));
    let to_proj = lumap_core::geom::Homography::from_points(
        [
            cam_at(-1.2, 0.8),
            cam_at(1.2, 0.8),
            cam_at(1.2, -0.8),
            cam_at(-1.2, -0.8),
        ],
        [
            Vec2::ZERO,
            Vec2::new(size.0, 0.0),
            Vec2::new(size.0, size.1),
            Vec2::new(0.0, size.1),
        ],
    )
    .unwrap();
    let middle_of = |x: u32, y: u32| Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
    let proj: Vec<[f32; 2]> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| match to_proj.map(middle_of(x, y)) {
            Some(p) if (0.0..size.0).contains(&p.x) && (0.0..size.1).contains(&p.y) => {
                [p.x as f32, p.y as f32]
            }
            _ => [f32::NAN, f32::NAN],
        })
        .collect();
    let mut scan = crate::scan::leaning_scan("wall");
    scan.corr = lumap_vision::correspondence::Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    };
    scan.map = scan.corr.invert();
    // Dark posts and shelves on the pale wall, as left, bottom, right, top in wall units.
    let dark = [
        [-1.0, -0.6, -0.8, 0.6],
        [0.8, -0.6, 1.0, 0.6],
        [-0.65, 0.45, 0.65, 0.62],
        [-0.65, -0.62, 0.65, -0.45],
        [-0.36, 0.06, 0.36, 0.17],
        [-0.36, -0.17, 0.36, -0.06],
    ];
    scan.white = Gray::from_fn(w, h, |x, y| {
        // The projector's picture covers the wall from (-1.2, 0.8) to (1.2, -0.8).
        let Some(p) = to_proj.map(middle_of(x, y)) else {
            return 210;
        };
        let (u, v) = (p.x / size.0 * 2.4 - 1.2, 0.8 - p.y / size.1 * 1.6);
        let hit = |r: &[f64; 4]| (r[0]..=r[2]).contains(&u) && (r[1]..=r[3]).contains(&v);
        if dark.iter().any(hit) {
            45
        } else {
            210
        }
    });
    scan
}

#[test]
fn a_square_on_its_point_is_squarer_on_a_turned_wall_when_the_focal_guess_is_out() {
    use lumap_vision::calib::directions::{
        extract_straight_lines, find_face_level, find_room_up, CameraIntrinsics, FacePlane,
    };
    let (w, h) = (640_u32, 360_u32);
    let guess = CameraIntrinsics::guess(w, h);
    // The camera's real focal length is 5 % under the guess, and it looks 8 degrees down at a
    // wall turned 50 degrees.
    let real = CameraIntrinsics {
        focal: guess.focal * 0.95,
        ..guess
    };
    let (sin_turn, cos_turn) = 50.0_f64.to_radians().sin_cos();
    let (sin_down, cos_down) = 8.0_f64.to_radians().sin_cos();
    let level = [cos_turn, -sin_down * sin_turn, cos_down * sin_turn];
    let up = [0.0, -cos_down, -sin_down];
    let on_wall = |u: f64, v: f64| {
        let far = 3.0 / cos_down;
        [
            u * level[0] + v * up[0],
            u * level[1] + v * up[1],
            far + u * level[2] + v * up[2],
        ]
    };
    let cam_at = |u: f64, v: f64| real.pixel(on_wall(u, v)).unwrap();
    let scan = turned_wall_scan(w, h, cam_at);

    let points = [(0.0, 0.55), (0.55, 0.0), (0.0, -0.55), (-0.55, 0.0)];
    let mut diamond = surface("wall", 0.25, 0.75);
    diamond.warp = WarpKind::Quad(Quad {
        corners: points.map(|(u, v)| Vec2::new((u + 1.2) / 2.4, (0.8 - v) / 1.6)),
    });
    let middle = cam_at(0.0, 0.0);
    let face = FacePlane::from_directions(&real, level, up, middle).unwrap();
    let shape_of = |s: &lumap_vision::square::Squared| {
        let shape = face.measure_quad(&real, s.in_camera).unwrap();
        (shape.diagonals[0] / shape.diagonals[1], shape)
    };
    let squared = square_surface_on_wall(&scan, &diamond).unwrap();
    let (diagonals, shape) = shape_of(&squared);
    assert!((diagonals - 1.0).abs() < 0.03, "{shape:?}");
    assert!((shape.aspect - 1.0).abs() < 0.03, "{shape:?}");
    assert!(shape.max_angle_err_deg < 2.0, "{shape:?}");

    // The same squaring with the guess taken as it is leaves the diagonals further apart.
    let seen = points.map(|(u, v)| cam_at(u, v));
    let width = 0.5 * (seen[0].distance(seen[1]) + seen[3].distance(seen[2]));
    let lines = extract_straight_lines(&scan.white, None);
    let up_kept = find_room_up(&lines, &guess).unwrap();
    let level_kept = find_face_level(&lines, &seen, width, &up_kept, &guess).unwrap();
    let plane = FacePlane::from_directions(&guess, level_kept.ray, up_kept.ray, middle).unwrap();
    let (corners, _, _) = quad_corners_px(&scan, &diamond).unwrap();
    let kept =
        lumap_vision::square::square_on_wall(&scan.map, corners, None, &guess, &plane).unwrap();
    let (diagonals_kept, _) = shape_of(&kept);
    assert!(
        (diagonals - 1.0).abs() + 0.005 < (diagonals_kept - 1.0).abs(),
        "{diagonals} against {diagonals_kept} with the guess kept"
    );
}

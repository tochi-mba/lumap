#![allow(clippy::unwrap_used)]
use super::*;
use lumap_core::warp::Quad;
use lumap_vision::{Gray, Rgba};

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
        corners: corners_to_norm(&plane, rough_cam, pw, ph)
            .unwrap()
            .map(|[x, y]| Vec2::new(x, y)),
    });

    let snapped_norm = snap_surface_to_edges(&scan, &s, 8.0).unwrap();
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
}

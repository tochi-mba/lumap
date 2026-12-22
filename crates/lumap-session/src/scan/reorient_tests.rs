//! A scan turned, mirrored and cut as the camera's picture is: every part of it lands where the
//! camera's pixels land, and comes back.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::scan::{leaning_scan, Trouble};
use lumap_core::project::CameraRole;
use lumap_vision::homography::TwoViewRule;

fn turn(degrees: u16) -> CameraView {
    CameraView::default().turned(i32::from(degrees))
}

fn mirrored(view: CameraView) -> CameraView {
    CameraView {
        mirror: true,
        ..view
    }
}

fn cut(crop: [u32; 4]) -> CameraView {
    CameraView {
        crop: Some(crop),
        ..CameraView::default()
    }
}

fn trouble(area: [u32; 4]) -> Trouble {
    Trouble {
        kind: "clipped".into(),
        area,
        clipped: 0.5,
        unread: 0,
        text: "glare".into(),
    }
}

/// A drawn scan no two parts of which are alike, with a lens off the middle, the rule between
/// the camera and the projector, and a trouble.
fn drawn() -> ScanData {
    let mut scan = leaning_scan("wall");
    let (w, h) = (scan.corr.cam_w, scan.corr.cam_h);
    scan.white = Gray::from_fn(w, h, |x, y| (x * 7 + y * 13) as u8);
    scan.black = Gray::from_fn(w, h, |x, y| (x * 3 + y * 5) as u8 / 4);
    scan.sharp = Rgba::from_fn(w, h, |x, y| [x as u8, y as u8, 9, 100]);
    scan.stats.troubles = vec![trouble([40, 20, 10, 6])];
    scan.stats.lens = Some(LensInfo {
        k1: -0.1,
        k2: 0.02,
        cx: 70.5,
        cy: 40.25,
        scale: 90.0,
        rms_before: 1.0,
        rms_after: 0.2,
        error: 0.01,
        from: lumap_vision::lens::LensSource::default(),
        rule: Some(TwoViewRule {
            f: [0.0, 0.002, -0.3, -0.001, 0.0, 0.7, 0.2, -0.9, 3.0],
            e: [0.6, 0.0, 0.8],
            s: [0.5, 0.1, 2.0, 0.2, 0.7, -1.0, 0.001, 0.002, 1.0],
            median_err_px: 0.3,
            median_sigma: 0.8,
            off_plane_fraction: 0.2,
            misread_fraction: 0.01,
            samples: 400,
        }),
    });
    scan
}

fn side_of(scan: &ScanData) -> AuxScanView {
    AuxScanView {
        camera_id: "side".into(),
        camera_name: "Side".into(),
        role: CameraRole::SecondView,
        corr: scan.corr.clone(),
        map: scan.map.clone(),
        white: scan.white.clone(),
        black: scan.black.clone(),
        stats: scan.stats.clone(),
        lag_ms: 0,
    }
}

fn bits(corr: &Correspondence) -> Vec<[u32; 2]> {
    corr.proj.iter().map(|p| p.map(f32::to_bits)).collect()
}

/// Whether two maps back from the projector point at the same places of the picture.
fn same_map(a: &ProjectorMap, b: &ProjectorMap) -> bool {
    a.cam.len() == b.cam.len()
        && a.cam.iter().zip(&b.cam).all(|(p, q)| {
            (p[0].is_nan() && q[0].is_nan())
                || ((p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3)
        })
}

#[test]
fn turned_four_times_a_scan_is_the_same_to_the_last_pixel() {
    let scan = drawn();
    for start in [scan.stats.view, mirrored(CameraView::default())] {
        let first = reorient_scan(&scan, start).unwrap();
        let mut now = reorient_scan(&first, start.turned(90)).unwrap();
        for quarter in 2..=4 {
            now = reorient_scan(&now, start.turned(90 * quarter)).unwrap();
        }
        assert_eq!(now.stats.view, start);
        assert_eq!(bits(&now.corr), bits(&first.corr));
        assert_eq!(now.corr.confidence, first.corr.confidence);
        assert_eq!(now.white, first.white);
        assert_eq!(now.black, first.black);
        assert_eq!(now.sharp, first.sharp);
        assert!(same_map(&now.map, &first.map));
        assert_eq!(now.stats.troubles[0].area, first.stats.troubles[0].area);
        let (a, b) = (now.stats.lens.unwrap(), first.stats.lens.unwrap());
        assert!((a.cx - b.cx).abs() < 1e-9 && (a.cy - b.cy).abs() < 1e-9);
    }
}

#[test]
fn everything_said_of_a_camera_pixel_goes_where_the_pixel_goes() {
    let scan = drawn();
    let raw = (scan.corr.cam_w, scan.corr.cam_h);
    let views = [
        turn(90),
        turn(180),
        turn(270),
        mirrored(turn(0)),
        mirrored(turn(90)),
        cut([10, 0, 150, 90]),
    ];
    for view in views {
        let new = reorient_scan(&scan, view).unwrap();
        assert_eq!((new.corr.cam_w, new.corr.cam_h), view.size(raw));
        for y in 0..new.corr.cam_h {
            for x in 0..new.corr.cam_w {
                let (ox, oy) = view.to_raw(raw, x, y);
                assert_eq!(new.white.get(x, y), scan.white.get(ox, oy), "{view:?}");
                assert_eq!(new.corr.get(x, y), scan.corr.get(ox, oy), "{view:?}");
            }
        }
        // The way back: the same reading, at the turned point, half pixels and all.
        for (was, is) in scan.map.cam.iter().zip(&new.map.cam) {
            if was[0].is_finite() {
                let p = Vec2::new(f64::from(was[0]), f64::from(was[1]));
                let q = view.point_from_raw(raw, p);
                let (w, h) = view.size(raw);
                let shown =
                    (0.0..=f64::from(w)).contains(&q.x) && (0.0..=f64::from(h)).contains(&q.y);
                assert_eq!(is[0].is_finite(), shown, "{view:?} {p:?}");
                if shown {
                    let off = q.distance(Vec2::new(f64::from(is[0]), f64::from(is[1])));
                    assert!(off < 1e-3, "{view:?} {off}");
                }
            }
        }
        // The middle of the lens is the same spot of the glass.
        let (was, is) = (scan.stats.lens.unwrap(), new.stats.lens.unwrap());
        let middle = view.point_from_raw(raw, Vec2::new(was.cx, was.cy));
        assert!(middle.distance(Vec2::new(is.cx, is.cy)) < 1e-9, "{view:?}");
        assert!((is.k1 - was.k1).abs() < 1e-12 && (is.scale - was.scale).abs() < 1e-12);
        // The rule gives the same line on the projector for the same camera pixel.
        let line = |rule: &TwoViewRule, p: Vec2| {
            [0, 3, 6].map(|r| rule.f[r] * p.x + rule.f[r + 1] * p.y + rule.f[r + 2])
        };
        let p = Vec2::new(55.5, 31.5);
        let (a, b) = (
            line(&was.rule.unwrap(), p),
            line(&is.rule.unwrap(), view.point_from_raw(raw, p)),
        );
        assert!(
            a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-9),
            "{view:?}"
        );
        // The projector's side of the scan is as it was.
        assert_eq!(new.photo, scan.photo);
        assert_eq!(new.found.len(), scan.found.len());
        for (a, b) in new.found.iter().zip(&scan.found) {
            assert_eq!(a.points, b.points);
        }
    }
}

#[test]
fn a_trouble_and_a_guard_spot_turn_with_the_picture() {
    let scan = drawn();
    let (w, h) = (scan.corr.cam_w, scan.corr.cam_h);
    let turned = reorient_scan(&scan, turn(90)).unwrap();
    // A quarter clockwise: down becomes left, right becomes down.
    assert_eq!(turned.stats.troubles[0].area, [h - 26, 40, 6, 10]);
    assert_eq!(turned.stats.camera_size, (h, w));
    assert_eq!(turned.stats.guards.len(), scan.stats.guards.len());
    for (was, is) in scan.stats.guards.iter().zip(&turned.stats.guards) {
        assert!((is.cam[0] - (f64::from(h) - was.cam[1])).abs() < 1e-9);
        assert!((is.cam[1] - was.cam[0]).abs() < 1e-9);
    }
}

#[test]
fn trimming_the_bars_and_bringing_them_back_loses_nothing_that_was_read() {
    let mut scan = drawn();
    let (w, h) = (scan.corr.cam_w, scan.corr.cam_h);
    // One trouble in what stays, one in the bar that is cut off.
    scan.stats.troubles = vec![trouble([40, 20, 10, 10]), trouble([0, 0, 5, 5])];
    scan.views.insert("side".into(), side_of(&scan));
    let less = reorient_scan(&scan, cut([10, 0, w - 10, h])).unwrap();
    assert_eq!((less.corr.cam_w, less.corr.cam_h), (w - 20, h));
    assert_eq!(less.corr.get(20, 40), scan.corr.get(30, 40));
    assert_eq!(less.stats.troubles.len(), 1, "{:?}", less.stats.troubles);
    assert_eq!(less.stats.troubles[0].area, [30, 20, 10, 10]);
    assert_eq!(less.stats.raw_size, Some((w, h)), "noted for the way back");
    let side = &less.views["side"];
    assert_eq!(
        bits(&side.corr),
        bits(&scan.corr),
        "the side camera did not move"
    );

    // The whole picture again: what was cut off is unread, the rest is where it was.
    let whole = reorient_scan(&less, CameraView::default()).unwrap();
    assert_eq!((whole.corr.cam_w, whole.corr.cam_h), (w, h));
    assert_eq!(whole.corr.get(30, 40), scan.corr.get(30, 40));
    assert_eq!(whole.corr.get(3, 40), None);

    // Cut and turned at once, as the Rotate buttons do for a phone held upright.
    let phone = CameraView {
        crop: Some([10, 0, w - 10, h]),
        ..turn(90)
    };
    let up = reorient_scan(&scan, phone).unwrap();
    assert_eq!((up.corr.cam_w, up.corr.cam_h), (h, w - 20));
    assert_eq!(up.corr.get(h - 1 - 40, 20), scan.corr.get(30, 40));
}

#[test]
fn a_cut_scan_that_never_noted_the_whole_picture_says_what_brings_it_back() {
    let mut scan = drawn();
    let (w, h) = (scan.corr.cam_w + 40, scan.corr.cam_h);
    scan.stats.view = cut([20, 0, 180, h]);
    scan.stats.raw_size = None;
    let wanted = |main, raw| Wanted {
        main,
        raw,
        ..Wanted::default()
    };
    // Turned with its bars still cut it follows; with the bars back nobody knows how wide.
    assert!(follow(&scan, &wanted(scan.stats.view.turned(90), None)).is_ok());
    let why = follow(&scan, &wanted(CameraView::default(), None)).err();
    assert_eq!(why, Some(Misfit::BarsBack));
    assert!(Misfit::BarsBack.told().contains("Cut the bars again"));
    // The camera's picture is that much wider on both sides: it is the one.
    let whole = follow(&scan, &wanted(CameraView::default(), Some((w, h)))).unwrap();
    assert_eq!(whole.corr.get(20 + 30, 40), scan.corr.get(30, 40));
    // One wider on one side only is some other picture.
    let why = follow(&scan, &wanted(CameraView::default(), Some((w + 90, h)))).err();
    assert_eq!(why, Some(Misfit::BarsBack));
}

#[test]
fn a_second_cameras_view_turns_by_itself_and_the_main_one_stays() {
    let mut scan = drawn();
    let (w, h) = (scan.corr.cam_w, scan.corr.cam_h);
    scan.views.insert("side".into(), side_of(&scan));
    let view = mirrored(turn(90));
    let wanted = Wanted {
        sides: HashMap::from([("side".to_string(), view)]),
        ..Wanted::default()
    };
    assert!(!wanted.met_by(&scan));
    let new = follow(&scan, &wanted).unwrap();
    assert!(wanted.met_by(&new));
    assert_eq!(new.stats.view, scan.stats.view);
    assert_eq!(bits(&new.corr), bits(&scan.corr));
    let side = &new.views["side"];
    assert_eq!(side.stats.view, view);
    assert_eq!((side.corr.cam_w, side.corr.cam_h), (h, w));
    let (ox, oy) = view.to_raw((w, h), 30, 50);
    assert_eq!(side.corr.get(30, 50), scan.corr.get(ox, oy));
}

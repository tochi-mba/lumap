//! What the detector finds in drawn rooms, against what is really in them.

use super::{extract, FeatureKind, RoomFeature, Scanned};
use crate::reach::Reach;
use crate::testroom::{Block, DrawnRoom, DrawnScan, Judged, Pinhole, Worth};
use crate::{screen, Gray};
use std::fmt::Write as _;

/// The projector level, hung a little off, and hung badly off.
const TURNS: [f64; 3] = [0.0, 4.0, 12.0];

fn found_with_lens(
    scan: &DrawnScan,
    lens: Option<&crate::lens::LensDistortion>,
) -> Vec<RoomFeature> {
    let wall = screen::wall(&scan.corr);
    let reach = Reach::of_scan(&scan.corr, &scan.corr.invert());
    extract(&Scanned {
        white: &scan.white,
        black: &scan.black,
        corr: &scan.corr,
        wall: wall.as_ref(),
        sharp: Some(&scan.sharp),
        reach: Some(&reach),
        lens,
        metric_depth: None,
    })
}

fn found(scan: &DrawnScan) -> Vec<RoomFeature> {
    found_with_lens(scan, None)
}

/// Every drawn room at every turn: its name, the ones vouched for judged, and all of them.
fn measured() -> Vec<(String, Judged, Judged, Vec<RoomFeature>)> {
    type Make = fn(f64) -> DrawnRoom;
    let rooms: [(&str, Make); 3] = [
        ("shelves", DrawnRoom::shelves),
        ("doorway", DrawnRoom::doorway),
        ("bare", DrawnRoom::bare),
    ];
    rooms
        .into_iter()
        .flat_map(|(name, make)| TURNS.map(|deg| (format!("{name} at {deg}"), make(deg))))
        .map(|(name, room)| {
            let all = found(&room.scan());
            let sure: Vec<RoomFeature> = all.iter().filter(|f| f.sure).cloned().collect();
            (name, room.judge(&sure), room.judge(&all), all)
        })
        .collect()
}

#[test]
fn real_edges_are_found_with_both_ends_and_nothing_is_invented() {
    let mut table = String::new();
    let mut wrong = Vec::new();
    for (name, sure, all, list) in measured() {
        let _ = writeln!(table, "{name}\n  sure {sure:?}\n  all  {all:?}");
        for f in &list {
            let _ = writeln!(
                table,
                "    {} | {} {} sure {} {:?} {:.2} {:.0},{:.0} {:.0},{:.0}",
                f.id,
                f.name,
                f.kind.name(),
                f.sure,
                f.why,
                f.score,
                f.ends[0].x * 1920.0,
                f.ends[0].y * 1080.0,
                f.ends[1].x * 1920.0,
                f.ends[1].y * 1080.0
            );
        }
        if sure.invented + sure.twice > 0 || sure.worst_end() > 45.0 {
            wrong.push(format!("{name}: vouches for what is not there"));
        }
        if !all.missed.is_empty() {
            wrong.push(format!("{name}: misses {:?}", all.missed));
        }
        let mut names: Vec<&str> = list.iter().map(|f| f.name.as_str()).collect();
        names.sort_unstable();
        let many = names.len();
        names.dedup();
        if names.len() != many {
            wrong.push(format!("{name}: two edges share a name"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}\n{table}");
}

#[test]
fn a_dark_scan_has_no_edges_and_no_names_to_give() {
    let mut scan = DrawnRoom::shelves(0.0).scan();
    scan.white = Gray::new(scan.white.width, scan.white.height);
    assert!(found(&scan).iter().all(|f| !f.kind.is_edge()));
    assert!(FeatureKind::Upright.is_edge() && !FeatureKind::Clutter.is_edge());
}

/// A box 20 cm deep that the bottom of the picture cuts, with the camera half a metre to the
/// projector's right: it hides a strip of the wall left of the box, all the way to the frame.
#[test]
fn a_deep_box_cut_by_the_frame_keeps_both_its_sides() {
    let mut room = DrawnRoom::bare(0.0);
    room.paint.clear();
    room.blocks = vec![Block {
        lo: [-0.2, 0.0, 0.0],
        hi: [0.4, 1.5, 0.2],
        tone: 0.5,
    }];
    let side = |name, x| Worth {
        name,
        ends: [[x, 1.5, 0.2], [x, 0.0, 0.2]],
    };
    room.worth = vec![side("left side", -0.2), side("right side", 0.4)];
    let wall = [0.0, 1.3, 0.0];
    room.projector = Pinhole::new([-0.12, 1.25, 2.8], wall, 2.0, (1920, 1080), 0.0);
    room.camera = Pinhole::new([0.38, 1.45, 3.1], wall, 3.6, (960, 540), 0.0);
    let judged = room.judge(&found(&room.scan()));
    assert!(judged.missed.is_empty(), "{judged:?}");
}

fn sample_gray_bilinear(img: &Gray, x: f64, y: f64) -> u8 {
    if x < 0.0 || y < 0.0 || x >= f64::from(img.width) || y >= f64::from(img.height) {
        return 0;
    }
    let (fx, fy) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
    let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(img.width - 1), (y0 + 1).min(img.height - 1));
    let (tx, ty) = (fx - f64::from(x0), fy - f64::from(y0));
    let g = |xx, yy| f64::from(img.get(xx, yy));
    let top = g(x0, y0) * (1.0 - tx) + g(x1, y0) * tx;
    let bot = g(x0, y1) * (1.0 - tx) + g(x1, y1) * tx;
    (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8
}

/// Applies `lens` to a pinhole drawn scan so raw pixel `(x, y)` reads the ideal ray at
/// `lens.undistort(x + 0.5, y + 0.5)`.
fn warp_scan_with_lens(src: &DrawnScan, lens: &crate::lens::LensDistortion) -> DrawnScan {
    let (w, h) = (src.white.width, src.white.height);
    let map_xy = |x: u32, y: u32| {
        lens.undistort(lumap_core::geom::Vec2::new(
            f64::from(x) + 0.5,
            f64::from(y) + 0.5,
        ))
    };
    let white = Gray::from_fn(w, h, |x, y| {
        let p = map_xy(x, y);
        sample_gray_bilinear(&src.white, p.x, p.y)
    });
    let black = Gray::from_fn(w, h, |x, y| {
        let p = map_xy(x, y);
        sample_gray_bilinear(&src.black, p.x, p.y)
    });
    let mut proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
    let mut confidence = vec![0u8; (w * h) as usize];
    let has_band = !src.corr.band.is_empty();
    let mut band = if has_band {
        vec![0u8; (w * h) as usize]
    } else {
        Vec::new()
    };
    for y in 0..h {
        for x in 0..w {
            let p = map_xy(x, y);
            let (sx, sy) = (p.x.floor() as i64, p.y.floor() as i64);
            if sx >= 0 && sy >= 0 && sx < i64::from(w) && sy < i64::from(h) {
                let dst = (y * w + x) as usize;
                let idx = (sy as u32 * w + sx as u32) as usize;
                proj[dst] = src.corr.proj[idx];
                confidence[dst] = src.corr.confidence[idx];
                if has_band {
                    band[dst] = src.corr.band[idx];
                }
            }
        }
    }
    DrawnScan {
        white,
        black,
        color: src.color.clone(),
        sharp: src.sharp.clone(),
        corr: crate::correspondence::Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: src.corr.proj_w,
            proj_h: src.corr.proj_h,
            proj,
            confidence,
            band,
        },
    }
}

#[test]
fn bent_lens_k1_003_finds_same_edges_and_none_matches_legacy() {
    let room = DrawnRoom::shelves(0.0);
    let clean = room.scan();
    let base = found(&clean);
    let ident = crate::lens::LensDistortion::identity(clean.white.width, clean.white.height);
    assert_eq!(found_with_lens(&clean, Some(&ident)), base);

    let (w, h) = (f64::from(clean.white.width), f64::from(clean.white.height));
    let lens = crate::lens::LensDistortion {
        k1: 0.03,
        k2: 0.0,
        cx: w * 0.5,
        cy: h * 0.5,
        scale: w.max(h) * 0.5,
    };
    let bent = warp_scan_with_lens(&clean, &lens);
    let found_bent = found_with_lens(&bent, Some(&lens));
    let sure_bent: Vec<RoomFeature> = found_bent.iter().filter(|f| f.sure).cloned().collect();
    let judged_sure = room.judge(&sure_bent);
    let judged_all = room.judge(&found_bent);
    assert_eq!(
        judged_sure.invented + judged_sure.twice,
        0,
        "{judged_sure:?}"
    );
    assert!(
        judged_all.missed.is_empty(),
        "missed under k1=0.03: {judged_all:?}"
    );
    assert!(
        judged_sure.worst_end() <= 45.0,
        "worst end error under k1=0.03: {:.1}",
        judged_sure.worst_end()
    );
}

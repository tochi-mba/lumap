//! A plane fitted by every reading's own error lies nearer the truth than one fitted by bands:
//! on made readings where the bad ones are known, and on the drawn rooms through the decoder.
#![allow(clippy::unwrap_used)]

use super::tests::{room, ROOMS};
use super::*;
use crate::homography::{ransac_trusted, RansacSettings};
use crate::screen::{wall_with_errors, wall_with_lens};
use lumap_core::geom::{Homography, Vec2};

const CAM: (u32, u32) = (320, 180);
const PROJ: (u32, u32) = (640, 360);

/// A projector aimed at the wall from the side.
fn leaning() -> Homography {
    let (w, h) = (f64::from(PROJ.0), f64::from(PROJ.1));
    Homography::from_points(
        [
            Vec2::new(40.0, 30.0),
            Vec2::new(290.0, 12.0),
            Vec2::new(300.0, 170.0),
            Vec2::new(30.0, 140.0),
        ],
        [
            Vec2::new(0.0, 0.0),
            Vec2::new(w, 0.0),
            Vec2::new(w, h),
            Vec2::new(0.0, h),
        ],
    )
    .unwrap()
}

/// A scan of that wall with an error picture. Camera pixels left of 110 (about a quarter of the
/// wall) are off by `off` and say `sigma`; the rest are off by at most 0.1 px and say 0.1. No
/// reading has a band, so by bands all count alike.
fn made(off: [f64; 2], sigma: [f64; 2]) -> (Correspondence, Rgba) {
    let truth = leaning();
    let (mut proj, mut layer) = (Vec::new(), Vec::new());
    for y in 0..CAM.1 {
        for x in 0..CAM.0 {
            let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let p = truth.map(c).unwrap();
            let lit =
                (0.0..f64::from(PROJ.0)).contains(&p.x) && (0.0..f64::from(PROJ.1)).contains(&p.y);
            if !lit {
                proj.push([f32::NAN; 2]);
                layer.extend([0u8; 4]);
                continue;
            }
            let jitter = f64::from((x * 7 + y * 13) % 5) * 0.05 - 0.1;
            let (miss, says) = if x < 110 {
                (off, sigma)
            } else {
                ([jitter, -jitter], [0.1; 2])
            };
            proj.push([(p.x + miss[0]) as f32, (p.y + miss[1]) as f32]);
            layer.extend(
                ReadingError {
                    sigma: says,
                    wrong: 0.0,
                    reason: KIND_FIT,
                }
                .encode(),
            );
        }
    }
    let corr = Correspondence {
        cam_w: CAM.0,
        cam_h: CAM.1,
        proj_w: PROJ.0,
        proj_h: PROJ.1,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    };
    let layer = Rgba {
        width: CAM.0,
        height: CAM.1,
        data: layer,
    };
    (corr, layer)
}

/// How far `map` lies from the truth over the wall, root mean square, projector pixels.
fn miss(map: &Homography, at: impl Iterator<Item = (Vec2, Vec2)>) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for (c, want) in at {
        sum += map.map(c).unwrap().distance(want).powi(2);
        n += 1.0;
    }
    f64::sqrt(sum / n)
}

fn over_the_wall(truth: &Homography) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    (0..15).flat_map(move |j| {
        (0..20).filter_map(move |i| {
            let c = Vec2::new(45.0 + f64::from(i) * 12.5, 32.0 + f64::from(j) * 7.5);
            truth.map(c).map(|p| (c, p))
        })
    })
}

#[test]
fn a_bad_quarter_that_says_so_no_longer_bends_the_wall() {
    // 2 px is inside what any reading may miss the wall by (0.6 % of 640 is 3.8), so the search
    // cannot throw the bad quarter out: only the weights can keep it from pulling.
    let (corr, layer) = made([2.0, -2.0], [2.5; 2]);
    let truth = leaning();
    let by_band = miss(
        &wall_with_lens(&corr, None).unwrap().map,
        over_the_wall(&truth),
    );
    let by_error = miss(
        &wall_with_errors(&corr, None, Some(&layer)).unwrap().map,
        over_the_wall(&truth),
    );
    println!("wall off by {by_band:.3} px by bands, {by_error:.3} px by errors");
    assert!(by_band > 0.5, "the bad quarter must pull: {by_band:.3}");
    assert!(
        by_error < by_band / 2.0,
        "{by_error:.3} px by errors, {by_band:.3} by bands"
    );
}

#[test]
fn a_reading_unsure_across_still_counts_down() {
    // Every reading of the top half is lost across (20 px off) and right down. With one weight
    // for both axes the top half has to be thrown away whole or believed whole.
    let truth = leaning();
    let (mut pairs, mut each, mut worse) = (Vec::new(), Vec::new(), Vec::new());
    for (k, (c, p)) in over_the_wall(&truth).enumerate() {
        let top = c.y < 85.0;
        // Right down to 0.3 px, all of them, by a fixed pattern.
        let down = f64::from((k * 7 % 11) as u32) * 0.06 - 0.3;
        let across = if top { [20.0, -20.0, 12.0][k % 3] } else { 0.0 };
        pairs.push((c, p + Vec2::new(across, if top { 0.0 } else { down })));
        let s = if top { [20.0, 0.1] } else { [0.3, 0.3] };
        let w = s.map(|s: f64| 1.0 / (s * s));
        each.push(PairTrust {
            weight: w,
            limit: Limit::Axes([60.0, 3.0]),
        });
        worse.push(PairTrust {
            weight: [w[0].min(w[1]); 2],
            limit: Limit::Axes([60.0, 3.0]),
        });
    }
    let settings = RansacSettings::default();
    let down = |trust: &[PairTrust]| {
        let (h, _) = ransac_trusted(&pairs, trust, &settings).unwrap();
        let (mut sum, mut n) = (0.0, 0.0);
        for (c, p) in over_the_wall(&truth).filter(|(c, _)| c.y < 85.0) {
            sum += (h.map(c).unwrap().y - p.y).powi(2);
            n += 1.0;
        }
        f64::sqrt(sum / n)
    };
    let (own, one) = (down(&each), down(&worse));
    println!("top half off by {own:.4} px down with a weight an axis, {one:.4} px with one");
    assert!(own < one / 2.0, "{own:.4} px, {one:.4} px");
}

#[test]
fn a_scan_without_errors_gives_the_very_same_wall() {
    let (mut corr, layer) = made([1.0, 0.0], [1.0; 2]);
    // Bands of every width, so the weights and limits they give are compared too.
    corr.band = (0..corr.proj.len()).map(|i| (i % 6) as u8).collect();
    let plain = wall_with_lens(&corr, None).unwrap();
    let empty = Rgba {
        width: 0,
        height: 0,
        data: Vec::new(),
    };
    let without = wall_with_errors(&corr, None, Some(&empty)).unwrap();
    assert_eq!(plain.map, without.map);
    assert_eq!(plain.cells, without.cells);
    // And the error picture does change it, or this test would compare nothing.
    let with = wall_with_errors(&corr, None, Some(&layer)).unwrap();
    assert_ne!(plain.map, with.map);
}

#[test]
fn what_a_reading_may_miss_by_follows_its_kind() {
    let (mut corr, _) = made([0.0; 2], [1.0; 2]);
    let i = 90 * CAM.0 as usize + 160;
    corr.set_band(i, 5);
    let trust = |sigma: [f64; 2], reason: u8, wrong: f64| {
        let mut layer = Rgba {
            width: CAM.0,
            height: CAM.1,
            data: vec![0; corr.proj.len() * 4],
        };
        let e = ReadingError {
            sigma,
            wrong,
            reason,
        };
        layer.data[i * 4..i * 4 + 4].copy_from_slice(&e.encode());
        trust_at(Some(&layer), &corr, i, 4.0).unwrap()
    };
    // From the band alone: half of 32 px and 2.
    let band = trust_at(None, &corr, i, 4.0).unwrap();
    assert_eq!(band.limit, Limit::Round(18.0));
    assert_eq!(band, trust([1.0; 2], KIND_OLD, 0.0));
    // On a stripe's edge across, in the middle of the band down: only down may miss by 18 px.
    let edge = trust([0.6, 32.0 / 12f64.sqrt()], KIND_BAND | FLAG_MIXED, 0.0);
    let Limit::Axes([x, y]) = edge.limit else {
        panic!("{edge:?}");
    };
    assert!((x - 4.0).abs() < 1e-9, "{x}");
    assert!((y - 18.0).abs() < 0.6, "{y}");
    assert!(edge.weight[0] > 50.0 * edge.weight[1], "{edge:?}");
    // One that is probably wrong counts for as much as it is right.
    let (sure, doubtful) = (
        trust([0.1; 2], KIND_FIT, 0.0),
        trust([0.1; 2], KIND_FIT, 0.5),
    );
    let share = doubtful.both() / sure.both();
    assert!((share - 0.5).abs() < 0.02, "{share}");
    // No reading, no trust.
    assert!(trust_at(None, &corr, 0, 4.0).is_none());
}

/// The drawn rooms read well enough that the half pixel every plane is given outweighs almost
/// every reading's own error, so there is little to win in them: this is that nothing is lost.
/// What is won where readings are bad is measured on the made scans above.
#[test]
fn a_well_read_drawn_room_keeps_as_good_a_wall_by_its_errors() {
    let (mut report, mut judged, mut worse) = (Vec::new(), 0usize, 0usize);
    for k in 0..ROOMS {
        let r = room(k);
        let corr = &r.scan.correspondence;
        let at = || {
            r.truth.iter().enumerate().map(|(i, t)| {
                let (x, y) = (i as u32 % corr.cam_w, i as u32 / corr.cam_w);
                (
                    Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5),
                    Vec2::new(t[0], t[1]),
                )
            })
        };
        // A room the decoder does not read has no wall, or one tens of pixels off: that is the
        // coverage bench's to fail for (`reading_error_tests.rs`), and it would drown the rest.
        let bands = wall_with_lens(corr, None).map(|w| miss(&w.map, at()));
        let Some(bands) = bands.filter(|b| *b < 1.0) else {
            report.push(format!("room {k}: not read"));
            continue;
        };
        let errors = miss(
            &wall_with_errors(corr, None, Some(&r.scan.error))
                .unwrap()
                .map,
            at(),
        );
        judged += 1;
        // A tenth: these walls lie within 0.04 px, where a few readings more or less show.
        worse += usize::from(errors > 1.1 * bands);
        report.push(format!(
            "room {k}: {bands:.4} px by bands, {errors:.4} px by errors"
        ));
    }
    println!("{}", report.join("\n"));
    assert!(judged >= 8, "{}", report.join("\n"));
    assert_eq!(worse, 0, "{}", report.join("\n"));
}

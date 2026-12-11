#![allow(clippy::expect_used)]
use super::*;
use lumap_core::geom::Homography;

const CAM: (u32, u32) = (160, 100);

/// A wall the camera sees at an angle: camera 160x100 onto projector 320x200, a perspective
/// plane.
fn wall() -> Homography {
    Homography::from_points(
        [
            Vec2::new(0.0, 0.0),
            Vec2::new(160.0, 0.0),
            Vec2::new(160.0, 100.0),
            Vec2::new(0.0, 100.0),
        ],
        [
            Vec2::new(-10.0, 4.0),
            Vec2::new(330.0, -6.0),
            Vec2::new(316.0, 210.0),
            Vec2::new(6.0, 196.0),
        ],
    )
    .expect("a quad")
}

/// The map of camera pixels to projector pixels given by `truth`, with `hole` unread.
fn scan(truth: impl Fn(u32, u32) -> Vec2, hole: impl Fn(u32, u32) -> bool) -> Correspondence {
    let (w, h) = CAM;
    let proj: Vec<[f32; 2]> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            if hole(x, y) {
                [f32::NAN; 2]
            } else {
                let p = truth(x, y);
                [p.x as f32, p.y as f32]
            }
        })
        .collect();
    Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: 320,
        proj_h: 200,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    }
}

fn on_wall(x: u32, y: u32) -> Vec2 {
    wall()
        .map(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5))
        .expect("on the wall")
}

#[test]
fn holes_in_a_flat_wall_are_filled_close_to_the_wall() {
    // A glossy blob, a blurred strip and a single dead pixel.
    let hole = |x: u32, y: u32| {
        let blob = (f64::from(x) - 50.0).hypot(f64::from(y) - 40.0) < 14.0;
        let strip = (100..130).contains(&x) && (60..66).contains(&y);
        blob || strip || (x, y) == (140, 20)
    };
    let corr = scan(on_wall, hole);
    let filled = fill(&corr);
    let mut holes = 0;
    let mut worst: f64 = 0.0;
    for y in 0..CAM.1 {
        for x in 0..CAM.0 {
            let i = (y * CAM.0 + x) as usize;
            if !hole(x, y) {
                assert!(
                    !filled.is_filled(i),
                    "a reading is never filled: ({x}, {y})"
                );
                assert!(filled.get(x, y).is_none());
                continue;
            }
            holes += 1;
            let v = filled.get(x, y).expect("every hole is inside the wall");
            worst = worst.max(v.distance(on_wall(x, y)));
        }
    }
    assert_eq!(filled.count, holes);
    // Two projector pixels per camera pixel: within half a camera pixel.
    assert!(worst < 1.0, "worst {worst}");
}

#[test]
fn a_hole_across_a_depth_step_is_not_smeared() {
    // A box stands in front of the wall over camera x 80.., lit 40 projector pixels right of
    // where the wall behind it would be. A gloss patch straddles its left edge.
    let box_at = |x: u32| x >= 80;
    let truth = |x: u32, y: u32| {
        let p = on_wall(x, y);
        if box_at(x) {
            p + Vec2::new(40.0, 0.0)
        } else {
            p
        }
    };
    let hole = |x: u32, y: u32| (68..92).contains(&x) && (30..60).contains(&y);
    let corr = scan(truth, hole);
    let filled = fill(&corr);
    let (mut holes, mut smeared) = (0, 0);
    for y in 30..60 {
        for x in 68..92 {
            holes += 1;
            let Some(v) = filled.get(x, y) else { continue };
            let (wall, front) = (on_wall(x, y), on_wall(x, y) + Vec2::new(40.0, 0.0));
            // Every filled value is on one surface or the other, never between them.
            let off = v.distance(wall).min(v.distance(front));
            assert!(off < 2.0, "({x}, {y}) smeared to {v:?}, {off} off");
            // Away from the edge, on its own surface.
            if x + 3 < 80 || x >= 83 {
                let own = if box_at(x) { front } else { wall };
                if v.distance(own) >= 2.0 {
                    smeared += 1;
                }
            }
        }
    }
    assert_eq!(
        smeared, 0,
        "pixels away from the edge took the other surface"
    );
    assert!(
        filled.count * 10 >= holes * 9,
        "filled {} of {holes}",
        filled.count
    );
}

#[test]
fn what_lies_outside_the_read_region_stays_empty() {
    // The projection covers camera x 40..120, y 20..80; the dark round it is unread.
    let outside = |x: u32, y: u32| !((40..120).contains(&x) && (20..80).contains(&y));
    let filled = fill(&scan(on_wall, outside));
    assert_eq!(filled.count, 0, "nothing round the projection is filled");

    // A hole far wider than the reach keeps its middle empty; what is filled near its rim is
    // still on the wall.
    let (w, h) = (300u32, 200u32);
    let corr = {
        let mut c = scan(on_wall, |_, _| false);
        c.cam_w = w;
        c.cam_h = h;
        c.proj_w = 600;
        c.proj_h = 400;
        c.proj = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| {
                if (100..200).contains(&x) && (50..150).contains(&y) {
                    [f32::NAN; 2]
                } else {
                    [(2 * x + 1) as f32, (2 * y + 1) as f32]
                }
            })
            .collect();
        c.confidence = vec![255; c.proj.len()];
        c
    };
    let filled = fill(&corr);
    assert!(filled.get(150, 100).is_none(), "the middle of a wide hole");
    assert!(
        filled.count > 0,
        "its rim near the corners is between readings"
    );
    for y in 50..150 {
        for x in 100..200 {
            if let Some(v) = filled.get(x, y) {
                let want = Vec2::new(f64::from(2 * x + 1), f64::from(2 * y + 1));
                assert!(v.distance(want) < 1.0, "({x}, {y}) at {v:?}");
            }
        }
    }
    // Nothing read, nothing filled; a map of the wrong size fills nothing.
    let none = fill(&scan(on_wall, |_, _| true));
    assert_eq!(none.count, 0);
    let mut odd = scan(on_wall, |_, _| false);
    odd.proj.pop();
    assert_eq!(fill(&odd).count, 0);
}

#[test]
fn steps_to_counts_moves_in_eight_directions() {
    let mut set = vec![false; 25];
    set[12] = true;
    let d = steps_to(&set, 5, 5);
    assert_eq!(d[12], 0);
    assert_eq!(d[0], 2);
    assert_eq!(d[4], 2);
    assert_eq!(d[7], 1);
    assert!(steps_to(&[false; 4], 2, 2).iter().all(|&v| v == u32::MAX));
}

#[test]
fn a_line_of_readings_fills_along_it_and_a_lone_one_fills_nothing() {
    // Only straight left and right of the gap pixel: a line through it, read linearly.
    let sample = |x: f64, p: f64| Sample {
        at: Vec2::new(x, 0.0),
        p: Vec2::new(p, 7.0),
        w: 1.0 / (x * x),
        tol: 6.0,
    };
    let mut rays = [RaySamples::default(); 8];
    rays[0].push(sample(4.0, 18.0));
    rays[0].push(sample(5.0, 20.0));
    rays[4].push(sample(-6.0, -2.0));
    rays[4].push(sample(-7.0, -4.0));
    let v = fill_one(&rays).expect("between two readings");
    assert!(v.distance(Vec2::new(10.0, 7.0)) < 1e-6, "{v:?}");
    // One side only is not between readings.
    rays[4].clear();
    assert!(fill_one(&rays).is_none());
}

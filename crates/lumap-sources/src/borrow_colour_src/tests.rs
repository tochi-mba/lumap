//! The pictures of Borrow a Colour, through the source a show opens.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::solid_soft::SoftSolidSource;
use crate::SourceSet;
use lumap_core::borrow_colour::colour::{linear_to_oklab, to_linear};
use lumap_core::borrow_colour::{write_borrow_colour_state, BorrowOrigin};
use lumap_core::project::{demo_project, Source};
use std::collections::HashMap;

const YELLOW: [f32; 3] = [0.95, 0.85, 0.10];
const BLUE: [f32; 3] = [0.16, 0.40, 0.88];
const RED: [f32; 3] = [0.82, 0.14, 0.20];
const WIDE: Option<f64> = Some(16.0 / 9.0);

/// A show with a Borrow a Colour called `wall` that has borrowed `colours`, in that order.
fn show(colours: &[[f32; 3]]) -> Project {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "wall".into(),
        kind: SourceKind::Solid {
            color: [0.0, 0.0, 0.0, 1.0],
        },
    });
    mark_borrow_colour_source(&mut p, "wall");
    let mut state = read_borrow_colour_state(&p);
    state.set_keeps(5);
    for c in colours {
        state.record_borrow(*c, BorrowOrigin::CameraRing);
    }
    write_borrow_colour_state(&mut p, &state);
    p
}

fn room(told: BorrowTold) -> Arc<LastLightRoom> {
    Arc::new(LastLightRoom {
        borrow: HashMap::from([("wall".to_string(), told)]),
        ..LastLightRoom::default()
    })
}

/// The source as a show has it: told the room, given the show, shown at `aspect`.
fn source(p: &Project, told: BorrowTold, aspect: Option<f64>) -> SoftSolidSource {
    let mut s = SoftSolidSource::new("wall".into(), [0.0, 0.0, 0.0, 1.0]);
    s.set_last_light_room(&room(told));
    s.set_shown_aspect(aspect);
    s.configure_project(p);
    s
}

fn spill(at: f64, was: TwoLights) -> BorrowTold {
    BorrowTold {
        spill: Some(Spill { at, was }),
        ..BorrowTold::default()
    }
}

/// The pixel `u` of the way across and `v` down.
fn at(f: &Frame, u: f64, v: f64) -> [u8; 4] {
    f.pixel(
        (u * f64::from(f.width)) as i64,
        (v * f64::from(f.height)) as i64,
    )
}

fn hue(px: [u8; 4]) -> f32 {
    let [_, a, b] = linear_to_oklab([px[0], px[1], px[2]].map(|v| to_linear(f32::from(v) / 255.0)));
    b.atan2(a).to_degrees().rem_euclid(360.0)
}

fn sum(px: [u8; 4]) -> u32 {
    px[..3].iter().map(|v| u32::from(*v)).sum()
}

fn border_is_black(f: &Frame, when: &str) {
    let (w, h) = (i64::from(f.width), i64::from(f.height));
    for x in 0..w {
        for y in [0, h - 1] {
            assert_eq!(f.pixel(x, y), [0, 0, 0, 255], "{when} at {x},{y}");
        }
    }
    for y in 0..h {
        for x in [0, w - 1] {
            assert_eq!(f.pixel(x, y), [0, 0, 0, 255], "{when} at {x},{y}");
        }
    }
}

#[test]
fn a_borrowed_colour_outlives_a_change_of_shape() {
    let p = show(&[BLUE]);
    let mut s = source(&p, BorrowTold::default(), Some(1.0));
    let square = s.frame(0.0).unwrap();
    assert_eq!(square.width, square.height);
    let was = hue(at(&square, 0.55, 0.5));
    assert!(s.set_shown_aspect(WIDE));
    let wide = s.frame(0.1).unwrap();
    assert!(wide.width > wide.height);
    let px = at(&wide, 0.6, 0.5);
    assert!(px[2] > 150 && px[2] > px[0], "still blue: {px:?}");
    assert!((hue(px) - was).abs() < 12.0);
}

#[test]
fn a_colour_floods_out_of_the_ring_with_a_bright_lip_and_settles_into_a_pool() {
    let p = show(&[BLUE]);
    let mut s = source(&p, spill(10.0, [None, None]), WIDE);
    let first = s.frame(10.0).unwrap();
    assert_eq!(at(&first, 0.2, 0.5), [0, 0, 0, 255], "not there yet");

    // The wall is reached from the ring outwards, and stays reached.
    let mut reached = [None; 4];
    let spots = [0.75, 0.55, 0.35, 0.15];
    let mut brightest = 0;
    for tick in 0..=110 {
        let t = 10.0 + f64::from(tick) / 30.0;
        let f = s.frame(t).unwrap();
        border_is_black(&f, "spilling");
        for (i, u) in spots.iter().enumerate() {
            let px = at(&f, *u, 0.5);
            if reached[i].is_none() && sum(px) > 60 {
                reached[i] = Some(tick);
            }
        }
        brightest = brightest.max(sum(at(&f, 0.55, 0.5)));
    }
    let ticks: Vec<i32> = reached.iter().map(|r| r.unwrap()).collect();
    assert!(ticks.is_sorted() && ticks[0] < ticks[3], "{ticks:?}");

    let rest = s.frame(25.0).unwrap();
    border_is_black(&rest, "at rest");
    // The lip was brighter than the pool, and whiter.
    assert!(brightest > sum(at(&rest, 0.55, 0.5)) + 80);
    // A pool: brightest inside, ever darker towards the border, and dark in the corners.
    let along: Vec<u32> = [0.55, 0.40, 0.25, 0.12, 0.03]
        .iter()
        .map(|u| sum(at(&rest, *u, 0.5)))
        .collect();
    assert!(along.windows(2).all(|w| w[0] > w[1]), "{along:?}");
    assert!(sum(at(&rest, 0.04, 0.06)) < 12);
    // Nothing moves any more.
    assert!(Arc::ptr_eq(&rest, &s.frame(500.0).unwrap()));
}

#[test]
fn the_front_goes_round_a_real_edge() {
    let (w, h) = (128_u32, 72_u32);
    // The side of a wardrobe across the wall's middle, open above and below it.
    let edge_dt = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let past = (14.0 - y).max(y - 58.0).max(0.0);
            (x - 64.0).hypot(past)
        })
        .collect();
    let map = EdgeDistanceMap {
        width: w,
        height: h,
        edge_dt,
    };
    let ring = [0.86, 0.5];
    let open = Wall::new((256, 144), ring, 0.5, None);
    let barred = Wall::new((256, 144), ring, 0.5, Some(&map));
    // Just behind it, against the same place in the open, set against a spot in the clear.
    let late = |wall: &Wall| wall.arrival_at(0.47, 0.5) - wall.arrival_at(0.47, 0.04);
    assert!(
        late(&barred) > late(&open) + 0.02,
        "{} {}",
        late(&barred),
        late(&open)
    );
    // It is round on a plain wall: the same time to the left, up and down within its roughness.
    let mid = Wall::new((256, 256), [0.5, 0.5], 0.5, None);
    let around = [(0.2, 0.5), (0.5, 0.2), (0.5, 0.8), (0.288, 0.288)];
    let times = around.map(|(u, v)| mid.arrival_at(u, v));
    let (lo, hi) = (
        times.iter().copied().fold(f32::MAX, f32::min),
        times.iter().copied().fold(0.0, f32::max),
    );
    assert!(hi / lo < 1.5, "{times:?}");
}

#[test]
fn two_colours_meet_through_hue_and_the_seam_moves_them() {
    let p = show(&[YELLOW, BLUE]);
    let mut s = source(&p, BorrowTold::default(), WIDE);
    let f = s.frame(0.0).unwrap();
    // The newest is at the ring, on the right.
    let (left, mid, right) = (
        hue(at(&f, 0.2, 0.5)),
        hue(at(&f, 0.5, 0.5)),
        hue(at(&f, 0.8, 0.5)),
    );
    assert!((60.0..125.0).contains(&left), "yellow: {left}");
    assert!((130.0..245.0).contains(&mid), "between: {mid}");
    assert!((235.0..290.0).contains(&right), "blue: {right}");
    let mut moved = p.clone();
    let mut state = read_borrow_colour_state(&moved);
    state.set_seam(1.0);
    write_borrow_colour_state(&mut moved, &state);
    s.configure_project(&moved);
    let f = s.frame(0.1).unwrap();
    assert!(hue(at(&f, 0.4, 0.5)) > 200.0, "the ring's colour has more");
}

#[test]
fn left_alone_the_colours_drift_one_side_at_a_time() {
    for colours in [&[YELLOW, BLUE][..], &[YELLOW, BLUE, RED][..]] {
        let kept = colours.len();
        let p = show(colours);
        let set = Settings::of(&p, "wall");
        assert_eq!(set.after(DRIFT_AFTER - 0.1), (set.lights, false));
        let mut before = set.after(DRIFT_AFTER).0;
        let mut seen = [0_u32, 0];
        for i in 1..(DRIFT_STEP * 12.0) as u32 * 4 {
            let now = set.after(DRIFT_AFTER + f64::from(i) * 0.25).0;
            let moved = [0, 1].map(|s| now[s] != before[s]);
            assert!(!(moved[0] && moved[1]), "both at once, {i}");
            for (s, count) in seen.iter_mut().enumerate() {
                *count += u32::from(moved[s]);
                let (a, b) = (before[s].unwrap(), now[s].unwrap());
                let step: f32 = (0..3).map(|c| (a[c] - b[c]).abs()).sum();
                assert!(step < 0.25, "a jump of {step}");
            }
            before = now;
        }
        assert!(seen[0] > 100 && seen[1] > 100, "both sides change in turn");
        // With three kept, the two sides never rest on the same colour.
        for step in 0..12_u32 {
            let ([a, b], _) = drifted(kept, true, f64::from(step) * DRIFT_STEP + 0.001);
            assert!(a < kept && b < kept && (kept == 2 || a != b), "{step}");
        }
    }
}

#[test]
fn the_ring_is_plain_white_while_the_wall_steps_back_and_its_rim_fills() {
    let p = show(&[YELLOW]);
    let ring = |filled| BorrowTold {
        ring: Some(RingShown {
            open: 1.0,
            lamp: 0.7,
            filled,
            colour: Some(BLUE),
        }),
        ..BorrowTold::default()
    };
    let mut plain = source(&p, BorrowTold::default(), WIDE);
    let mut s = source(&p, ring(0.5), WIDE);
    let (without, with) = (plain.frame(0.0).unwrap(), s.frame(0.0).unwrap());
    let [r, g, b, _] = at(&with, 0.86, 0.5);
    assert!(r > 200 && r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1, "white");
    let far = (at(&without, 0.45, 0.5), at(&with, 0.45, 0.5));
    assert!(sum(far.1) * 2 < sum(far.0), "the rest steps back: {far:?}");
    // The rim, a ring radius from the middle: the right half has filled, the left has not.
    let out = 0.965 * 0.15 / (16.0 / 9.0);
    let (on, off) = (at(&with, 0.86 + out, 0.5), at(&with, 0.86 - out, 0.5));
    assert!(on[2] > 180 && on[2] > on[0] + 60, "{on:?}");
    assert!(off[2].abs_diff(off[0]) < 20, "{off:?}");
    border_is_black(&with, "ring");
}

#[test]
fn nothing_borrowed_is_dark_and_an_old_show_keeps_the_colour_it_had() {
    let mut p = show(&[]);
    let f = source(&p, BorrowTold::default(), WIDE).frame(0.0).unwrap();
    assert!(f.rgba.chunks_exact(4).all(|px| px == [0, 0, 0, 255]));
    p.sources.last_mut().unwrap().kind = SourceKind::Solid {
        color: [0.95, 0.88, 0.12, 1.0],
    };
    let f = source(&p, BorrowTold::default(), WIDE).frame(0.0).unwrap();
    let px = at(&f, 0.6, 0.5);
    assert!(px[0] > 150 && px[1] > 120 && px[2] < 90, "yellow: {px:?}");
}

#[test]
fn a_taken_back_colour_leaves_softly() {
    let p = show(&[]);
    let was = lights_at(&show(&[RED]), "wall", None, 0.0);
    let mut s = source(&p, spill(5.0, was), WIDE);
    let levels: Vec<u32> = (0..=20)
        .map(|i| sum(at(&s.frame(5.0 + f64::from(i) * 0.1).unwrap(), 0.6, 0.5)))
        .collect();
    assert!(levels[0] > 100 && levels[20] == 0, "{levels:?}");
    assert!(levels.windows(2).all(|w| w[0] >= w[1] && w[0] - w[1] < 80));
}

#[test]
fn a_slow_fall_of_light_has_no_steps_and_the_same_moment_the_same_picture() {
    let p = show(&[BLUE]);
    let told = spill(0.0, [None, None]);
    let a = source(&p, told.clone(), WIDE).frame(1.3).unwrap();
    let mut other = source(&p, told, WIDE);
    let _ = other.frame(0.4);
    assert_eq!(a.rgba, other.frame(1.3).unwrap().rgba);
    // Across a dim part of the pool, neighbours mix two levels: no wide flat bands.
    let f = source(&p, BorrowTold::default(), WIDE).frame(0.0).unwrap();
    let y = i64::from(f.height / 2);
    let mut longest = 0;
    let mut run = 0;
    for x in 1..i64::from(f.width) / 3 {
        let same = f.pixel(x, y)[2] == f.pixel(x - 1, y)[2] && f.pixel(x, y)[2] > 0;
        run = if same { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    assert!(longest < 12, "{longest} pixels of one level");
}

#[test]
fn a_show_on_its_own_thread_takes_a_new_colour() {
    // Only `extra` changes with a borrow: the thread that draws must be told all the same.
    let mut p = show(&[YELLOW]);
    p.surfaces[0].source = "wall".into();
    let (a, b) = (stamp(&p), {
        let mut state = read_borrow_colour_state(&p);
        state.record_borrow(BLUE, BorrowOrigin::CameraRing);
        write_borrow_colour_state(&mut p, &state);
        stamp(&p)
    });
    assert!(a != b && a[0] == b[0]);
    assert!(
        crate::content_thread::SyncStamp::of(&show(&[YELLOW]))
            != crate::content_thread::SyncStamp::of(&show(&[YELLOW, BLUE]))
    );
    let (mut set, _) = SourceSet::open(&p, std::path::Path::new("."));
    set.sync(&p);
    set.poll();
    let f = set.frame("wall").unwrap();
    assert!(sum(at(&f, 0.7, 0.5)) > 100);
}

/// Writes a sheet of the moments of a borrow to `target/borrow-colour-sheet.png`, to look at.
#[test]
#[ignore = "writes a picture to look at"]
fn write_the_sheet() {
    let (w, h) = (128_u32, 72_u32);
    let side = |v: f32, a: f32, b: f32| (a - v).max(v - b);
    let boxed = |x: f32, y: f32, [x0, y0, x1, y1]: [f32; 4]| {
        let (dx, dy) = (side(x, x0, x1), side(y, y0, y1));
        if dx.max(dy) > 0.0 {
            dx.max(0.0).hypot(dy.max(0.0))
        } else {
            dx.max(dy).abs()
        }
    };
    let door = [34.0, 24.0, 54.0, 90.0];
    let shelf = [74.0, 14.0, 100.0, 17.0];
    let edges = Arc::new(EdgeDistanceMap {
        width: w,
        height: h,
        edge_dt: (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
                boxed(x, y, door).min(boxed(x, y, shelf))
            })
            .collect(),
    });
    let was = lights_at(&show(&[YELLOW]), "wall", None, 0.0);
    let mut pictures = Vec::new();
    for filled in [0.0, 0.6] {
        let told = BorrowTold {
            edges: Some(Arc::clone(&edges)),
            ring: Some(RingShown {
                open: 1.0,
                lamp: 0.8,
                filled,
                colour: Some(BLUE),
            }),
            ..BorrowTold::default()
        };
        pictures.push(source(&show(&[YELLOW]), told, WIDE).frame(0.0).unwrap());
    }
    for t in [0.15, 0.4, 0.8, 1.3, 2.0, 3.0, 4.5, 6.0, 9.0, 60.0] {
        let told = BorrowTold {
            edges: Some(Arc::clone(&edges)),
            spill: Some(Spill { at: 0.0, was }),
            ..BorrowTold::default()
        };
        pictures.push(source(&show(&[YELLOW, BLUE]), told, WIDE).frame(t).unwrap());
    }
    let (fw, fh) = (pictures[0].width, pictures[0].height);
    let sheet = image::RgbaImage::from_fn(3 * (fw + 8), 4 * (fh + 8), |x, y| {
        let (cx, cy) = (x / (fw + 8), y / (fh + 8));
        let (px, py) = (x % (fw + 8), y % (fh + 8));
        if px < fw && py < fh {
            image::Rgba(pictures[(cy * 3 + cx) as usize].pixel(i64::from(px), i64::from(py)))
        } else {
            image::Rgba([60, 60, 60, 255])
        }
    });
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/borrow-colour-sheet.png");
    sheet.save(&path).unwrap();
}

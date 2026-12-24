//! The room is dressed along its own edges, whatever room it is, and stays within its pools.

#![allow(clippy::unwrap_used)]

use super::super::Lamp;
use super::plan::{Plan, MOST_BULBS};
use super::*;
use crate::room_features::{FeatureKind, RoomFeature};
use crate::room_fields::{Field, Layers, Rail, RoomAnchors};
use lumap_core::geom::Vec2;
use lumap_core::project::ChristmasMood;

const DT: f64 = 1.0 / 30.0;

/// A line of a drawn room, across and down it from 0 to 1.
type Edge = (FeatureKind, [f64; 4]);

/// A room of `w` by `h` with these edges, and clutter to keep dark in the boxes `keep`.
fn room(w: u32, h: u32, edges: &[Edge], keep: &[[f32; 4]]) -> RoomFields {
    let mut drawn = Gray::new(w, h);
    let mut features = Vec::new();
    for (i, (kind, [x0, y0, x1, y1])) in edges.iter().enumerate() {
        let steps = 2 * (w + h);
        for k in 0..=steps {
            let t = f64::from(k) / f64::from(steps);
            let x = (x0 + (x1 - x0) * t) * f64::from(w);
            let y = (y0 + (y1 - y0) * t) * f64::from(h);
            drawn.set((x as u32).min(w - 1), (y as u32).min(h - 1), 255);
        }
        let (dx, dy) = if x1 - x0 > y1 - y0 {
            (0.0, 0.004)
        } else {
            (0.004, 0.0)
        };
        let outline = [
            (*x0, *y0),
            (*x1, *y1),
            (x1 + dx, y1 + dy),
            (x0 + dx, y0 + dy),
        ];
        features.push(RoomFeature {
            normal: [0.0, -1.0],
            score: 1.0,
            ..RoomFeature::from_outline(
                &format!("edge-{i}"),
                *kind,
                outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
            )
        });
    }
    let mut fields = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &drawn,
        off_wall: &Field::new(w, h),
        steps: &Gray::new(w, h),
        unreached: &Gray::new(w, h),
        features: &features,
        photo: &Rgba::default(),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    fields.anchors = RoomAnchors::from_features(&features, (w, h));
    fields.clutter_keep = Field::from_fn(w, h, |x, y| {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let within = |b: &[f32; 4]| u >= b[0] && u < b[2] && v >= b[1] && v < b[3];
        if keep.iter().any(within) {
            0.0
        } else {
            1.0
        }
    });
    fields
}

const LEDGE: FeatureKind = FeatureKind::Ledge;
const UPRIGHT: FeatureKind = FeatureKind::Upright;

/// Two shelves and a picture on the left, a door on the right: bare in the middle.
const EDGES: [Edge; 9] = [
    (LEDGE, [0.05, 0.42, 0.37, 0.42]),
    (LEDGE, [0.11, 0.69, 0.32, 0.69]),
    (LEDGE, [0.12, 0.10, 0.27, 0.10]),
    (LEDGE, [0.12, 0.29, 0.27, 0.29]),
    (UPRIGHT, [0.12, 0.10, 0.12, 0.29]),
    (UPRIGHT, [0.27, 0.10, 0.27, 0.29]),
    (LEDGE, [0.835, 0.23, 0.955, 0.23]),
    (UPRIGHT, [0.835, 0.23, 0.835, 1.0]),
    (UPRIGHT, [0.955, 0.23, 0.955, 1.0]),
];

fn usual() -> RoomFields {
    room(640, 360, &EDGES, &[])
}

/// Runs `fx` for `frames` frames and gives the last.
fn run(fx: &mut ChristmasRoom, fields: &RoomFields, eve: &Evening, frames: u32) -> Rgba {
    let mut out = Rgba::default();
    for i in 0..frames {
        let drive = Drive {
            t: f64::from(i) * DT,
            dt: DT,
            ..Drive::default()
        };
        fx.render(&mut out, fields, &drive, eve);
    }
    out
}

/// The light in the box from `(x0, y0)` to `(x1, y1)` of a frame: red, green and blue.
fn light_in(out: &Rgba, [x0, y0, x1, y1]: [u32; 4]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y as usize * out.width as usize + x as usize) * 4;
            let p = &out.data[i..i + 4];
            for (s, v) in sum.iter_mut().zip(p) {
                *s += f64::from(*v) * f64::from(p[3]) / 65_025.0;
            }
        }
    }
    sum
}

fn all_light(out: &Rgba) -> f64 {
    light_in(out, [0, 0, out.width, out.height]).iter().sum()
}

#[test]
fn the_picture_and_the_door_are_found_and_no_light_hangs_inside_them() {
    let plan = Plan::new(&usual(), true, true);
    assert_eq!(plan.frames.len(), 2, "{:?}", plan.frames);
    assert_eq!(plan.frames.iter().filter(|f| f.door).count(), 1);
    assert!(plan.bulbs.len() > 100);
    for b in &plan.bulbs {
        let inside = plan.frames.iter().any(|f| f.holds(b.at, 3.0));
        assert!(!inside, "{:?} is inside a frame", b.at);
    }
    // Round each, on all its sides but a door's threshold.
    for f in &plan.frames {
        let beside = |x: f32| {
            plan.bulbs
                .iter()
                .filter(|b| (b.at[0] - x).abs() < 6.0)
                .count()
        };
        assert!(beside(f.x0) > 4 && beside(f.x1) > 4);
    }
}

#[test]
fn lights_run_along_the_real_ledges_and_ice_hangs_under_them() {
    let fields = usual();
    let plan = Plan::new(&fields, true, true);
    // The longest is a garland's, the other has a string of its own.
    assert_eq!(plan.greens.len(), 2, "a garland and the door's wreath");
    let low = |b: &&Bulb| b.edge && (b.at[1] - 0.69 * 360.0).abs() < 5.0;
    let run: Vec<&Bulb> = plan.bulbs.iter().filter(low).collect();
    assert!(run.len() > 8);
    let on_it = |b: &&Bulb| b.at[0] > 0.10 * 640.0 && b.at[0] < 0.33 * 640.0;
    assert!(run.iter().filter(|b| on_it(b)).count() > 8);
    assert!(plan.ice.len() > 20);
    for i in &plan.ice {
        let rail = |r: &Rail| {
            r.is_level()
                && i.at[0] >= r.a[0]
                && i.at[0] <= r.b[0]
                && i.at[1] > r.a[1]
                && i.at[1] < r.a[1] + 26.0
        };
        assert!(fields.anchors.rails().any(rail), "{:?}", i.at);
    }
}

#[test]
fn the_tree_stands_on_the_barest_part_and_leaves_things_free() {
    let fields = usual();
    let s = Plan::new(&fields, true, true).spot.unwrap();
    assert!(s.x > 0.37 * 640.0 && s.x < 0.835 * 640.0, "{s:?}");
    assert!(s.tall > 0.6 * 360.0, "as tall as there is room for: {s:?}");
    // Clutter in the middle sends it elsewhere, or makes it smaller.
    let keep = [[0.40, 0.3, 0.62, 1.0]];
    let there = room(640, 360, &EDGES, &keep);
    if let Some(t) = Plan::new(&there, true, true).spot {
        let clear = t.x - 0.5 * t.half > 0.62 * 640.0
            || t.x + 0.5 * t.half < 0.40 * 640.0
            || t.top + t.tall < 0.36 * 360.0;
        assert!(clear, "{t:?}");
    }
    assert_eq!(
        Plan::new(&there, true, false).spot,
        Some(s),
        "unless told not to mind it"
    );
    assert!(Plan::new(&fields, false, true).spot.is_none());
}

#[test]
fn a_very_full_room_has_no_tree_and_no_more_lights_than_the_pool() {
    let mut edges: Vec<Edge> = Vec::new();
    for i in 0..14 {
        let y = 0.05 + 0.065 * f64::from(i);
        edges.push((LEDGE, [0.02, y, 0.98, y]));
        let x = 0.03 + 0.07 * f64::from(i);
        edges.push((UPRIGHT, [x, 0.02, x, 0.98]));
    }
    let fields = room(640, 360, &edges, &[[0.0, 0.0, 1.0, 1.0]]);
    let plan = Plan::new(&fields, true, true);
    assert!(plan.spot.is_none());
    assert!(plan.bulbs.len() <= MOST_BULBS && !plan.bulbs.is_empty());
    assert!(plan.ice.len() <= 150);
    // All of it is to be kept dark: so it is.
    let mut fx = ChristmasRoom::new(&fields, &ChristmasLook::default(), true, 3);
    let out = run(&mut fx, &fields, &Evening::default(), 90);
    assert!(out.data.iter().all(|v| *v == 0));
}

#[test]
fn a_room_with_no_scan_has_strings_from_the_ceiling_and_a_tree() {
    let fields = room(640, 360, &[], &[]);
    let plan = Plan::new(&fields, true, true);
    assert!(plan.frames.is_empty() && plan.ledges.is_empty());
    assert!(plan.spot.is_some() && plan.bulbs.len() > 40);
    assert!(plan.bulbs.iter().all(|b| b.at[1] < 0.5 * 360.0));
    let mut fx = ChristmasRoom::new(&fields, &ChristmasLook::default(), true, 3);
    assert!(all_light(&run(&mut fx, &fields, &Evening::default(), 200)) > 1_000.0);
    // With nothing at all to draw on, nothing goes wrong.
    let none = RoomFields::default();
    let mut fx = ChristmasRoom::new(&none, &ChristmasLook::default(), true, 3);
    assert!(run(&mut fx, &none, &Evening::default(), 2).data.is_empty());
}

#[test]
fn each_mood_has_its_own_light_and_black_stays_black() {
    let fields = usual();
    let shot = |mood| {
        let look = ChristmasLook {
            mood,
            ..ChristmasLook::default()
        };
        let mut fx = ChristmasRoom::new(&fields, &look, true, 3);
        let eve = Evening {
            look,
            ..Evening::default()
        };
        run(&mut fx, &fields, &eve, 260)
    };
    let [golden, coloured, icy] = ChristmasMood::ALL.map(shot);
    // A strip of the string on the wall beside the door.
    let strip = [440, 0, 520, 90];
    let [r, _, b] = light_in(&golden, strip);
    assert!(r > 2.0 * b, "golden is warm: {r} {b}");
    let [r, _, b] = light_in(&icy, strip);
    assert!(b > r, "icy is cool: {r} {b}");
    let [r, g, b] = light_in(&coloured, strip);
    assert!(
        b > 0.25 * r && g > 0.25 * r,
        "every colour is there: {r} {g} {b}"
    );
    for out in [golden, coloured, icy] {
        let clear = |p: &[u8]| p[3] > 0 || p == [0, 0, 0, 0];
        assert!(out.data.chunks_exact(4).all(clear));
        let dark = out.data.chunks_exact(4).filter(|p| p[3] < 26).count();
        assert!(
            dark * 100 > 640 * 360 * 35,
            "the room keeps its dark: {dark}"
        );
    }
}

#[test]
fn a_press_goes_dark_and_comes_back_and_quiet_is_only_a_glow() {
    let fields = usual();
    let mut fx = ChristmasRoom::new(&fields, &ChristmasLook::default(), true, 3);
    let mut out = Rgba::default();
    let mut light = Vec::new();
    for i in 0..720 {
        let drive = Drive {
            raw_beat: if i == 300 { 1.001 } else { 0.0 },
            t: f64::from(i) * DT,
            dt: DT,
            ..Drive::default()
        };
        fx.render(&mut out, &fields, &drive, &Evening::default());
        light.push(all_light(&out));
    }
    let (before, dark, after) = (light[299], light[300 + 62], light[300 + 400]);
    assert!(dark < 0.2 * before, "a breath of dark: {before} {dark}");
    assert!(after > 0.9 * before, "and all of it again: {after}");
    let mut fx = ChristmasRoom::new(&fields, &ChristmasLook::default(), true, 3);
    let late = Evening {
        quiet: true,
        ..Evening::default()
    };
    let glow = all_light(&run(&mut fx, &fields, &late, 300));
    assert!(glow > 0.0 && glow < 0.6 * before, "{glow} of {before}");
}

#[test]
fn a_trigger_hangs_a_bauble_that_stays_and_shakes_the_snow() {
    let fields = usual();
    let mut fx = ChristmasRoom::new(&fields, &ChristmasLook::default(), true, 3);
    let mut out = Rgba::default();
    let mut frame = |fx: &mut ChristmasRoom, i: u32, lamps: Lamps| {
        let drive = Drive {
            lamps,
            t: f64::from(i) * DT,
            dt: DT,
            ..Drive::default()
        };
        fx.render(&mut out, &fields, &drive, &Evening::default());
        light_in(&out, [180, 200, 212, 222])
    };
    // Under the long shelf, in blue.
    let blue = |trigger| {
        Lamps::from_iter([Lamp {
            pos: [196.0, 185.0],
            rgb: [0.1, 0.2, 1.0],
            trigger,
            ..Lamp::default()
        }])
    };
    let before = frame(&mut fx, 0, Lamps::default());
    assert_eq!(fx.snow.most().1, 0);
    for i in 1..20 {
        frame(&mut fx, i, blue(1.0));
    }
    assert_eq!(fx.hands.hung(), 1, "held down, it hangs one");
    assert!(fx.snow.most().1 > 10, "the snow above it comes down");
    let mut after = before;
    for i in 20..120 {
        after = frame(&mut fx, i, Lamps::default());
    }
    assert!(after[2] > before[2] + 5.0, "it stays: {before:?} {after:?}");
}

#[test]
fn a_door_has_a_wreath_with_a_bow_and_a_tree_stands_clear_of_the_border() {
    let plan = Plan::new(&usual(), true, true);
    let door = plan.frames.iter().find(|f| f.door).unwrap();
    assert_eq!(plan.bows.len(), 1);
    let ([x, y], size) = plan.bows[0];
    assert!(door.holds([x, y], size * 0.5), "{x} {y} {size}");
    // Bare but for a line down the middle: beside it, not half out of the picture.
    let split = room(640, 360, &[(UPRIGHT, [0.5, 0.0, 0.5, 1.0])], &[]);
    let s = Plan::new(&split, true, true).spot.unwrap();
    assert!(
        s.x - s.half > 0.02 * 640.0 && s.x + s.half < 0.98 * 640.0,
        "{s:?}"
    );
}

#[test]
fn a_whole_night_stays_within_its_pools() {
    let fields = room(160, 90, &EDGES, &[]);
    let mut fx = ChristmasRoom::new(&fields, &ChristmasLook::default(), true, 3);
    assert_eq!(fx.snow.ledges(), 4);
    let mut out = Rgba::default();
    let (mut holds, mut came, mut highest) = (0, 0, 0.0f32);
    for i in 0..9_000u32 {
        let at = [(i * 7 % 160) as f32, (i * 13 % 90) as f32];
        let pulls = i % 20 < 3;
        let drive = Drive {
            // Four seconds to a frame: a frame may be late, ten hours pass.
            t: f64::from(i) * 4.0,
            dt: if i % 50 == 0 { 4.0 } else { 0.5 },
            raw_beat: if i % 700 == 0 { 1.001 } else { 0.0 },
            lamps: Lamps::from_iter([Lamp {
                pos: at,
                rgb: [1.0, 0.3, 0.2],
                trigger: if pulls { 1.0 } else { 0.0 },
                ..Lamp::default()
            }]),
            ..Drive::default()
        };
        fx.render(&mut out, &fields, &drive, &Evening::default());
        came += u32::from(fx.guests.any());
        highest = highest.max(fx.snow.most().0);
        if i == 20 {
            holds = fx.capacity();
        }
    }
    assert_eq!(fx.capacity(), holds, "nothing grew");
    assert!(fx.hands.hung() <= hands::MOST_HUNG);
    assert!(fx.snow.most().1 <= snow::POWDER);
    assert!(
        highest > 0.5 && highest < 0.06 * 90.0,
        "a drift has a top: {highest}"
    );
    assert!(came > 0, "somebody came by");
}

#[test]
fn without_a_tree_or_snow_there_is_neither() {
    let fields = usual();
    let look = ChristmasLook {
        tree: false,
        snow: 0.0,
        ..ChristmasLook::default()
    };
    let eve = Evening {
        look,
        ..Evening::default()
    };
    let mut fx = ChristmasRoom::new(&fields, &ChristmasLook::default(), true, 3);
    assert!(fx.dressing.tree.as_ref().unwrap().needles.len() > 5_000);
    let middle = [280, 200, 400, 330];
    let with = light_in(&run(&mut fx, &fields, &Evening::default(), 200), middle)[1];
    // Turned off while it runs, the tree is gone and the strings are not.
    let out = run(&mut fx, &fields, &eve, 2);
    assert!(fx.dressing.tree.is_none());
    assert!(light_in(&out, middle)[1] < 0.2 * with);
    assert!(all_light(&out) > 500.0);
}

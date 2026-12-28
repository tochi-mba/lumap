//! Tests of Trace the room, and of the chains it runs along.

use super::chains::{chains, paths};
use super::*;
use crate::room_fx::nature::fixture::{clear_is_black, fields, lit};
use crate::room_fx::{Lamp, Lamps};

fn hline(g: &mut Gray, y: u32, x0: u32, x1: u32) {
    for x in x0..x1 {
        g.set(x, y, 255);
    }
}

fn vline(g: &mut Gray, x: u32, y0: u32, y1: u32) {
    for y in y0..y1 {
        g.set(x, y, 255);
    }
}

/// A circle of edge pixels, one pixel wide.
fn ring(g: &mut Gray, cx: f64, cy: f64, r: f64) {
    for k in 0..2000 {
        let a = f64::from(k) / 2000.0 * std::f64::consts::TAU;
        g.set(
            (cx + r * a.cos()).round() as u32,
            (cy + r * a.sin()).round() as u32,
            255,
        );
    }
}

#[test]
fn chains_step_from_pixel_to_pixel_and_never_share_one() {
    // Lines that cross and meet, a loop, and stairs: everything a room's edges do.
    let mut edges = Gray::new(160, 120);
    hline(&mut edges, 30, 10, 110);
    vline(&mut edges, 60, 31, 80);
    vline(&mut edges, 90, 10, 100);
    ring(&mut edges, 120.0, 80.0, 22.0);
    for k in 0..30u32 {
        edges.set(10 + k, 90 + k / 2, 255);
    }
    let found = paths(&edges);
    let mut used = vec![0u32; edges.data.len()];
    for path in &found {
        for pair in path.windows(2) {
            let (a, b) = (pair[0] as i64, pair[1] as i64);
            let (dx, dy) = ((a % 160 - b % 160).abs(), (a / 160 - b / 160).abs());
            assert!(dx <= 1 && dy <= 1, "a jump from {a} to {b}");
        }
        for &i in path {
            used[i] += 1;
        }
    }
    for (i, &v) in edges.data.iter().enumerate() {
        assert_eq!(used[i], u32::from(v > 0), "pixel {i}");
    }
    // The post is one chain from end to end: straight on over the crossing.
    let post = found.iter().find(|p| p.contains(&(10 * 160 + 90))).unwrap();
    assert_eq!(post.len(), 90);
    assert!(post.iter().all(|&i| i % 160 == 90));
    // The bar runs straight past the line that meets it from below, from its end to the
    // post that crossed it first, and never turns down either.
    let bar = found.iter().find(|p| p.contains(&(30 * 160 + 10))).unwrap();
    assert_eq!((bar[0], bar.len()), (30 * 160 + 10, 80));
    assert!(bar.iter().all(|&i| i / 160 == 30));
    // The post, the bar's two halves, the line from below, the stairs and the ring.
    assert_eq!(chains(&edges).len(), 6);
}

/// Fields 240 by 120 with a shelf along row 40 and a post down from its end.
fn room() -> RoomFields {
    let mut edges = Gray::new(240, 120);
    hline(&mut edges, 40, 20, 200);
    vline(&mut edges, 200, 41, 110);
    fields((240, 120), Some(&edges), None, None, &[])
}

fn frame<'a>() -> Drive<'a> {
    Drive {
        color: [0.3, 0.8, 1.0, 1.0],
        dt: 1.0 / 30.0,
        ..Drive::default()
    }
}

fn total(out: &Rgba) -> u64 {
    out.data
        .chunks_exact(4)
        .map(|p| u64::from(p[3]) * (u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2])))
        .sum()
}

#[test]
fn comets_run_on_the_edges_and_light_nothing_far_from_them() {
    let fields = room();
    let mut trace = Trace::new(&fields, 3);
    assert!(!trace.on_its_own() && trace.chains() >= 1);
    let mut out = Rgba::default();
    let mut moved = 0.0f32;
    let mut last: Option<[f32; 2]> = None;
    for _ in 0..90 {
        trace.render(&mut out, &fields, &frame());
        for (p, _) in trace.heads() {
            let d = fields.edge_dt.sample(p[0], p[1]);
            assert!(d < 2.0, "{p:?} is {d} px off every edge");
        }
        let now = trace.heads().next().map(|h| h.0);
        if let (Some(a), Some(b)) = (last, now) {
            moved += dist(a, b).min(20.0);
        }
        last = now;
        assert!(clear_is_black(&out));
    }
    assert!(moved > 100.0, "fast: {moved} px in three seconds");
    // The whole line rests lit, and the far corner of the wall is black.
    assert!((30..190).all(|x| out.get(x, 40)[3] > 0));
    assert_eq!(out.get(40, 110), [0; 4]);
}

#[test]
fn a_front_lights_the_whole_room_within_twenty_seconds() {
    let fields = room();
    let mut trace = Trace::new(&fields, 3);
    let mut out = Rgba::default();
    let (mut most, mut usual) = (0u64, Vec::new());
    for _ in 0..22 * 30 {
        trace.render(&mut out, &fields, &frame());
        most = most.max(total(&out));
        usual.push(total(&out));
    }
    usual.sort_unstable();
    let middle = usual[usual.len() / 2];
    assert!(most * 2 > middle * 3, "{most} against {middle}");
}

#[test]
fn each_lamp_sends_comets_of_its_own_colour_and_a_pull_is_felt() {
    let fields = room();
    let mut trace = Trace::new(&fields, 3);
    let mut out = Rgba::default();
    let lamp = |number: u8, x: f32, rgb: [f32; 3], trigger: f32| Lamp {
        number,
        pos: [x, 30.0],
        rgb,
        trigger,
        ..Lamp::default()
    };
    let lamps = |trigger: f32| -> Lamps {
        [
            lamp(0, 50.0, [1.0, 0.0, 0.0], 0.0),
            lamp(4, 180.0, [0.0, 1.0, 0.0], trigger),
        ]
        .into_iter()
        .collect()
    };
    let calm = Drive {
        lamps: lamps(0.0),
        ..frame()
    };
    for _ in 0..30 {
        trace.render(&mut out, &fields, &calm);
    }
    let red = trace.heads().filter(|(_, c)| c[0] > 0.9 && c[1] < 0.2);
    let green = trace.heads().filter(|(_, c)| c[1] > 0.9 && c[0] < 0.2);
    assert!(red.count() >= 2 && green.count() >= 2);
    assert_eq!(trace.take_strikes(), 0, "nobody pulled");
    let pulled = Drive {
        lamps: lamps(1.0),
        trigger: 1.0,
        ..frame()
    };
    trace.render(&mut out, &fields, &pulled);
    assert_eq!(trace.take_strikes(), 1 << 4);
    assert_eq!(trace.take_strikes(), 0, "taken");
    // Held down it is one pull, not one a frame.
    trace.render(&mut out, &fields, &pulled);
    assert_eq!(trace.take_strikes(), 0);
}

#[test]
fn a_beat_lights_the_room_and_clutter_stays_dark() {
    let mut fields = room();
    let mut out = Rgba::default();
    let mut quiet = Trace::new(&fields, 3);
    let mut loud = quiet.clone();
    for _ in 0..10 {
        quiet.render(&mut out, &fields, &frame());
        loud.render(&mut out, &fields, &frame());
    }
    let beat = Drive {
        raw_beat: 1.0,
        audio: 0.5,
        ..frame()
    };
    quiet.render(&mut out, &fields, &frame());
    let before = total(&out);
    loud.render(&mut out, &fields, &beat);
    assert!(total(&out) > before, "{} against {before}", total(&out));
    fields.clutter_keep.data.fill(0.0);
    loud.render(&mut out, &fields, &beat);
    assert_eq!(lit(&out), 0);
    let careless = Drive {
        respect_clutter: false,
        ..beat
    };
    loud.render(&mut out, &fields, &careless);
    assert!(lit(&out) > 0);
}

#[test]
fn a_bare_wall_gets_tracks_of_its_own_and_an_empty_frame_nothing() {
    let mut scraps = Gray::new(320, 180);
    hline(&mut scraps, 50, 20, 28);
    for fields in [
        fields((320, 180), None, None, None, &[]),
        fields((320, 180), Some(&scraps), None, None, &[]),
    ] {
        let mut trace = Trace::new(&fields, 9);
        assert!(trace.on_its_own() && trace.chains() > 3);
        let mut out = Rgba::default();
        for _ in 0..10 {
            trace.render(&mut out, &fields, &frame());
        }
        assert!(lit(&out) > 500);
        // A clear tint draws nothing.
        let clear = Drive {
            color: [1.0, 1.0, 1.0, 0.0],
            ..frame()
        };
        let mut fresh = Trace::new(&fields, 9);
        fresh.render(&mut out, &fields, &clear);
        assert_eq!(lit(&out), 0);
    }
    let mut none = Trace::new(&RoomFields::default(), 1);
    let mut out = Rgba::default();
    none.render(&mut out, &RoomFields::default(), &frame());
    assert!(out.data.is_empty() && none.chains() == 0);
}

#[test]
#[allow(clippy::too_many_lines)]
fn trace_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    use lumap_core::project::PHOTOSAFE_FLASHES_PER_SECOND;
    const RATE: usize = 30;
    const PLACES: usize = 8;
    const POINTS: usize = 4;
    let pixel_lum = |p: [u8; 4]| {
        let a = f64::from(p[3]) / 255.0;
        if a <= 0.0 {
            return 0.0;
        }
        let ch = |c: u8| {
            let v = f64::from(c) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        a * (0.2126 * ch(p[0]) + 0.7152 * ch(p[1]) + 0.0722 * ch(p[2]))
    };
    let mean_lum = |f: &Rgba| {
        if f.data.is_empty() {
            return 0.0;
        }
        f.data
            .chunks_exact(4)
            .map(|px| pixel_lum([px[0], px[1], px[2], px[3]]))
            .sum::<f64>()
            / (f.data.len() / 4) as f64
    };
    let fields = room();
    let mut trace = Trace::new(&fields, 7);
    trace.cut_black();
    let total = RATE * 6;
    let mut lums = Vec::with_capacity(total);
    let mut per_place = (0..PLACES * PLACES)
        .map(|_| Vec::with_capacity(total))
        .collect::<Vec<_>>();
    let mut peak = 0.0f64;
    let mut bright_frame = Rgba::default();
    for i in 0..total {
        let pulse = if (i / 3).is_multiple_of(2) { 1.0 } else { 0.0 };
        let drive = Drive {
            color: [1.0, 1.0, 1.0, 1.0],
            intensity: 1.0,
            audio: pulse,
            raw_beat: pulse,
            respect_clutter: false,
            dt: 1.0 / RATE as f64,
            ..Drive::default()
        };
        trace.set_active(i < RATE * 4);
        let mut out = Rgba::default();
        trace.render(&mut out, &fields, &drive);
        assert!(
            !out.data
                .chunks_exact(4)
                .any(|px| px[3] > 0 && px[0] == 255 && px[1] == 255 && px[2] == 255),
            "frame {i} contains pure white"
        );
        let m = mean_lum(&out);
        if i == RATE * 3 {
            bright_frame = out.clone();
        }
        peak = peak.max(m);
        lums.push(m);
        let across = PLACES * POINTS;
        for y in 0..across {
            for x in 0..across {
                let p = out.get(
                    (x * out.width as usize / across) as u32,
                    (y * out.height as usize / across) as u32,
                );
                let cell = y / POINTS * PLACES + x / POINTS;
                if per_place[cell].len() <= i {
                    per_place[cell].push(0.0);
                }
                per_place[cell][i] += pixel_lum(p) / (POINTS * POINTS) as f64;
            }
        }
    }
    let mut worst: Vec<usize> = per_place
        .iter()
        .map(|lit| {
            let (mut lo, mut hi) = (lit[0], lit[0]);
            let (mut rising, mut turns) = (None, Vec::new());
            for (idx, &v) in lit.iter().enumerate() {
                (lo, hi) = (lo.min(v), hi.max(v));
                if rising != Some(true) && v - lo >= 0.1 && lo < 0.8 {
                    (rising, hi) = (Some(true), v);
                    turns.push(idx);
                } else if rising != Some(false) && hi - v >= 0.1 && v < 0.8 {
                    (rising, lo) = (Some(false), v);
                    turns.push(idx);
                }
                match rising {
                    Some(true) => lo = v,
                    Some(false) => hi = v,
                    None => {}
                }
            }
            turns
                .iter()
                .map(|t| turns.iter().filter(|u| (*t..t + RATE).contains(u)).count())
                .max()
                .unwrap_or(0)
                / 2
        })
        .collect();
    worst.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
    assert!(worst[worst.len() / 4] <= PHOTOSAFE_FLASHES_PER_SECOND as usize);
    assert!(peak > 0.001, "expected visible light");
    assert_eq!(lums[0], 0.0, "starts dark");
    assert_eq!(lums[total - 1], 0.0, "ends dark");
    let jump = lums
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f64::max);
    assert!(jump <= 0.08, "jump {jump}");
    trace.cut_black();
    trace.render(&mut bright_frame, &fields, &frame());
    assert!(bright_frame.data.iter().all(|&b| b == 0), "cut_black");
}

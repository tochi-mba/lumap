#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Rgba;
use crate::reach::Reach;
use crate::room_features::{FeatureKind, RoomFeature};
use crate::room_fields::Layers;

const SIZE: (u32, u32) = (320, 180);

/// A room with a box standing off the wall in the middle of the right half, whose light
/// reaches everything but the outer `border` pixels.
fn fields(with_box: bool, border: u32, features: &[RoomFeature]) -> Arc<RoomFields> {
    let (w, h) = SIZE;
    let on_box = |x: u32, y: u32| with_box && (200..250).contains(&x) && (60..120).contains(&y);
    let edges = Gray::from_fn(w, h, |x, y| {
        let rim = on_box(x, y)
            && !(on_box(x - 1, y) && on_box(x + 1, y) && on_box(x, y - 1) && on_box(x, y + 1));
        if rim {
            255
        } else {
            0
        }
    });
    let off = Field::from_fn(w, h, |x, y| f32::from(u8::from(on_box(x, y))));
    let read = Gray::from_fn(w, h, |x, y| {
        let lit = (border..w - border).contains(&x) && (border..h - border).contains(&y);
        if lit {
            255
        } else {
            0
        }
    });
    let reach = Reach::from_decoded(&read, SIZE);
    let empty = Gray::new(w, h);
    Arc::new(RoomFields::compute(&Layers {
        size: SIZE,
        edges: &edges,
        off_wall: &off,
        steps: &empty,
        unreached: &empty,
        features,
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: Some(&reach),
    }))
}

fn view(fields: Arc<RoomFields>, found: Vec<Found>, right: f64) -> View {
    let k = 1.0 / f64::from(SIZE.1);
    let (w, h) = (f64::from(SIZE.0), f64::from(SIZE.1));
    let from = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| Vec2::new(x, y));
    let to = from.map(|p| p * k + Vec2::new(right, 0.0));
    View {
        fields,
        to_room: Homography::from_points(from, to).unwrap(),
        found,
    }
}

fn square(x: f64, y: f64, side: f64) -> Found {
    Found {
        outline: [(x, y), (x + side, y), (x + side, y + side), (x, y + side)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec(),
        name: Some("Box".to_string()),
    }
}

/// Letters as solid blocks, wider the longer the text.
fn blocks(text: &str, _size: f32) -> Gray {
    Gray::from_fn(3 * text.len() as u32, 8, |_, _| 255)
}

/// Three lamps, one of them where the pulse starts, and one nobody has located.
fn cast() -> Cast {
    Cast {
        views: vec![view(
            fields(true, 0, &[]),
            vec![
                square(240.0, 20.0, 30.0),
                square(60.0, 60.0, 40.0),
                square(130.0, 90.0, 30.0),
            ],
            0.0,
        )],
        lamps: vec![
            Stand::In(0, Vec2::new(290.0, 40.0)),
            Stand::In(0, Vec2::new(30.0, 90.0)),
            Stand::Unknown,
            Stand::In(0, Vec2::new(150.0, 20.0)),
            Stand::Beyond(Vec2::new(1.9, 0.5)),
        ],
        from: Some(1),
        words: Some(blocks),
        ..Cast::default()
    }
}

fn frame(score: &Score, t: f32) -> Rgba {
    let mut out = Rgba::default();
    Brush::default().paint(score, 0, t, &mut out);
    out
}

fn light(frame: &Rgba) -> f64 {
    let sum: u64 = frame
        .data
        .chunks_exact(4)
        .map(|p| p[..3].iter().map(|v| u64::from(*v)).sum::<u64>())
        .sum();
    sum as f64 / (f64::from(frame.width * frame.height) * 765.0)
}

#[test]
fn the_pulse_is_a_circle_on_a_wall_and_meets_what_stands_off_it_first() {
    let start = Vec2::new(0.4, 0.5);
    let at = |v: &View, x: f32, y: f32| wave::spread(&v.fields, &v.to_room, start).sample(x, y);
    let bare = view(fields(false, 0, &[]), Vec::new(), 0.0);
    let (right, down) = (at(&bare, 72.0 + 60.0, 90.0), at(&bare, 72.0, 90.0 + 60.0));
    assert!((right - down).abs() < 1e-3 && (right - 60.0 / 180.0).abs() < 1e-3);
    let boxed = view(fields(true, 0, &[]), Vec::new(), 0.0);
    // On the box sooner than on the wall there, behind it later, and beside it as before.
    assert!(at(&boxed, 225.0, 90.0) < at(&bare, 225.0, 90.0) - 0.03);
    assert!(at(&boxed, 275.0, 90.0) > at(&bare, 275.0, 90.0) + 0.03);
    assert!((at(&boxed, 72.0, 30.0) - at(&bare, 72.0, 30.0)).abs() < 0.01);
}

#[test]
fn lamps_and_surfaces_fire_in_the_order_the_pulse_meets_them() {
    let score = Score::new(&cast());
    let met = score.lamps_met();
    assert_eq!(met[2], None);
    let [far, hand, near, beyond] = [0, 1, 3, 4].map(|i| met[i].unwrap());
    assert!(
        (hand - PULSE).abs() < 0.05,
        "the pulse starts at the one in the hand: {hand}"
    );
    assert!(hand < near && near < far && far < beyond, "{met:?}");
    assert!(beyond < BREATH - 0.7);
    let locks = score.locks();
    let across: Vec<i64> = locks.iter().map(|l| l.2.x.round() as i64).collect();
    assert_eq!(across, [80, 145, 255], "nearest the start first");
    assert!(locks[0].1 > PULSE + LOCK_AFTER, "behind the pulse");
    assert!(locks
        .windows(2)
        .all(|p| p[1].1 - p[0].1 > LOCK_APART - 0.01));
    assert!(locks[2].1 <= BREATH - LOCKED_BEFORE + 0.01);
    // Each is told of once, whatever the steps.
    let mut struck = Vec::new();
    let mut locked = 0;
    let mut flashes = 0;
    for i in 0..270 {
        let (a, b) = (i as f32 / 30.0, (i + 1) as f32 / 30.0);
        struck.extend(score.struck(a, b));
        locked += score.locked(a, b).len();
        flashes += usize::from(score.flashes(a, b));
    }
    assert_eq!((struck, locked, flashes), (vec![1, 3, 0, 4], 3, 1));
}

#[test]
fn a_lamp_is_dark_until_the_pulse_meets_it_and_goes_off_with_the_wall() {
    let score = Score::new(&cast());
    let bright = |lamp: usize, t: f32| score.lamp(lamp, t).iter().copied().fold(0.0, f32::max);
    let met = score.lamps_met()[0].unwrap();
    assert_eq!(score.lamp(0, met - 0.02), [0.0; 3]);
    assert!(
        score.lamp(0, met + 0.001).iter().all(|v| *v > 0.95),
        "white-hot"
    );
    let settled = score.lamp(0, met + 1.0);
    assert!(
        settled[0] > settled[1] + 0.1,
        "the far end is violet: {settled:?}"
    );
    // The one the pulse starts from wakes in the dark before it.
    assert_eq!(bright(1, 0.05), 0.0);
    assert!(bright(1, 0.55) > 0.2 && bright(1, 0.55) < 0.7);
    // One nobody located has nothing to do until the finish; then all are white together.
    assert_eq!(bright(2, FLASH - 0.05), 0.0);
    for lamp in 0..5 {
        let lit = score.lamp(lamp, FLASH + 0.03);
        assert!(lit.iter().all(|v| *v > 0.9), "lamp {lamp}: {lit:?}");
        assert!(bright(lamp, LENGTH - 0.05) < 0.02);
    }
    assert_eq!(score.lamp(0, LENGTH), [0.0; 3]);
    assert_eq!(score.lamp(9, 1.0), [0.0; 3]);
}

/// How many times what `at` says goes up by a tenth or more and down again in any one second.
fn flashes(at: impl Fn(f32) -> f64) -> usize {
    let (mut low, mut high, mut up) = (at(0.0), at(0.0), false);
    let mut peaks: Vec<f32> = Vec::new();
    for i in 0..(LENGTH * 60.0) as u32 {
        let t = i as f32 / 60.0;
        let v = at(t);
        if up {
            high = high.max(v);
            if v < high - 0.1 {
                peaks.push(t);
                (up, low) = (false, v);
            }
        } else {
            low = low.min(v);
            if v > low + 0.1 {
                (up, high) = (true, v);
            }
        }
    }
    peaks
        .iter()
        .map(|a| peaks.iter().filter(|b| **b >= *a && **b < a + 1.0).count())
        .max()
        .unwrap_or(0)
}

#[test]
fn neither_the_wall_nor_a_lamp_flashes_more_than_three_times_a_second() {
    for calm in [false, true] {
        let score = Score::new(&Cast { calm, ..cast() });
        let brush = std::cell::RefCell::new(Brush::default());
        let wall = |t: f32| {
            let mut out = Rgba::default();
            brush.borrow_mut().paint(&score, 0, t, &mut out);
            light(&out)
        };
        assert!(flashes(wall) <= if calm { 1 } else { 2 }, "calm {calm}");
        for lamp in 0..5 {
            let lit = |t: f32| f64::from(score.lamp(lamp, t).iter().sum::<f32>() / 3.0);
            let most = if calm { 1 } else { 3 };
            assert!(flashes(lit) <= most, "lamp {lamp}, calm {calm}");
        }
    }
}

#[test]
fn calm_mode_has_no_strikes_flashes_flicker_or_lamp_jumps() {
    let score = Score::new(&Cast {
        calm: true,
        ..cast()
    });
    assert!(score.struck(0.0, LENGTH).is_empty());
    assert!(!score.flashes(0.0, LENGTH));
    // Starting lamp stays dark until met instead of waking then snapping back to 0.
    assert_eq!(score.lamp(1, PULSE - 0.05), [0.0; 3]);
    for lamp in 0..5 {
        let mut prev = score.lamp(lamp, 0.0);
        for i in 1..(LENGTH * 60.0) as u32 {
            let cur = score.lamp(lamp, i as f32 / 60.0);
            let step = (0..3).map(|c| (cur[c] - prev[c]).abs()).fold(0.0, f32::max);
            assert!(
                step < 0.05,
                "lamp {lamp} jumped by {step} at frame {i}: {prev:?} -> {cur:?}"
            );
            prev = cur;
        }
    }
}

#[test]
fn nothing_is_drawn_within_the_border_of_the_light() {
    let border = 24;
    let found = vec![square(30.0, 30.0, 60.0)];
    let fields = fields(true, border, &[]);
    let score = Score::new(&Cast {
        views: vec![view(Arc::clone(&fields), found, 0.0)],
        ..Cast::default()
    });
    let mut most = 0;
    for i in 0..45 {
        let out = frame(&score, i as f32 * 0.2);
        for (px, fade) in out.data.chunks_exact(4).zip(&fields.reach.fade.data) {
            if *fade == 0.0 {
                assert_eq!(px[..3], [0; 3]);
            } else {
                most = most.max(px[1]);
            }
        }
    }
    assert!(fields.reach.fade.get(10, 90) == 0.0 && most > 200);
}

#[test]
fn an_empty_scan_still_plays_and_nothing_is_left_at_the_end() {
    let score = Score::new(&Cast {
        views: vec![view(fields(false, 0, &[]), Vec::new(), 0.0)],
        ..Cast::default()
    });
    // Nothing locks on, and the net, the points and the planes carry it.
    assert!(score.locks().is_empty() && score.parts[0].count.is_empty());
    for t in [1.0, 2.0, 3.0, 4.5, 5.5, 6.75, 7.5] {
        assert!(light(&frame(&score, t)) > 0.002, "dark at {t}");
    }
    for t in [-1.0, 0.0, LENGTH - 0.001, LENGTH, 40.0, f32::NAN] {
        assert!(frame(&score, t).data.iter().all(|v| *v == 0), "at {t}");
    }
    // No projector at all is nothing to draw, never a panic.
    let none = Score::new(&Cast::default());
    assert_eq!((none.size(0), none.locks().len()), ((0, 0), 0));
    assert!(frame(&none, 1.0).data.is_empty());
}

#[test]
fn a_room_with_nothing_found_locks_its_longest_edges() {
    let ledge = |id: &str, y: f64, to: f64| {
        let line = [(0.1, y), (to, y), (to, y + 0.02), (0.1, y + 0.02)];
        RoomFeature::from_outline(
            id,
            FeatureKind::Ledge,
            line.map(|(x, y)| Vec2::new(x, y)).to_vec(),
        )
    };
    let features = [ledge("ledge-1", 0.3, 0.8), ledge("ledge-2", 0.6, 0.12)];
    let score = Score::new(&Cast {
        views: vec![view(fields(true, 0, &features), Vec::new(), 0.0)],
        ..Cast::default()
    });
    // The long one; the short one is not worth it.
    assert_eq!(score.locks().len(), 1);
}

#[test]
fn brackets_come_to_rest_on_the_real_corners() {
    let score = Score::new(&cast());
    let out = frame(&score, score.locks()[0].1 + 0.5);
    for (x, y) in [(60, 60), (99, 60), (99, 99), (60, 99)] {
        let px = out.get(x, y);
        assert!(px[1] > 150 && px[1] >= px[2], "{px:?} at {x}, {y}");
    }
}

#[test]
fn the_same_moment_is_the_same_frame_and_the_show_comes_back_through() {
    let score = Score::new(&cast());
    let mut brush = Brush::default();
    let mut out = Rgba::default();
    for t in [5.0, 1.0, 6.8, 2.0] {
        brush.paint(&score, 0, t, &mut out);
        assert_eq!(out, frame(&score, t), "whatever was drawn before");
        assert!(out
            .data
            .chunks_exact(4)
            .all(|p| p[..3].iter().all(|c| *c <= p[3])));
    }
    // All of the show is covered until the hand-over, and it only ever comes further through.
    assert!(frame(&score, 4.0).data.chunks_exact(4).all(|p| p[3] == 255));
    let covered = |t: f32| -> u64 {
        frame(&score, t)
            .data
            .chunks_exact(4)
            .map(|p| u64::from(p[3]))
            .sum()
    };
    let over: Vec<u64> = (0..=10).map(|i| covered(MELT + i as f32 * 0.099)).collect();
    assert!(
        over.windows(2).all(|p| p[1] <= p[0] + p[0] / 50),
        "{over:?}"
    );
}

#[test]
fn two_projectors_share_one_pulse() {
    let fields = fields(false, 0, &[]);
    let wide = f64::from(SIZE.0) / f64::from(SIZE.1);
    let score = Score::new(&Cast {
        views: vec![
            view(Arc::clone(&fields), Vec::new(), 0.0),
            view(fields, Vec::new(), wide),
        ],
        ..Cast::default()
    });
    // It leaves the first over its right side as it comes into the second over its left.
    let met = |v: usize, x: f64| score.parts[v].met_near(Vec2::new(x, 90.0));
    assert!((met(0, 319.0) - met(1, 0.0)).abs() < 0.03);
    assert!(met(1, 300.0) > met(1, 100.0) && met(1, 100.0) > met(0, 319.0));
    assert!(
        (met(1, 319.0) - SPREAD).abs() < 0.1,
        "the far end is the end of both"
    );
}

#[test]
fn a_part_of_an_outline_goes_round_its_corners() {
    let square = square(0.0, 0.0, 10.0).outline;
    let round = lock::part(&square, true, 35.0, 45.0);
    let want = [(0.0, 5.0), (0.0, 0.0), (5.0, 0.0)].map(|(x, y)| Vec2::new(x, y));
    assert_eq!(round, want);
    assert_eq!(lock::part(&square, true, 0.0, 400.0).len(), 5);
    assert_eq!(lock::part(&square[..2], false, 4.0, 40.0).len(), 2);
    assert!(lock::part(&square, true, 5.0, 5.0).is_empty());
    assert!(lock::part(&[Vec2::ZERO; 2], false, 0.0, 5.0).is_empty());
}

#[test]
fn the_light_runs_from_one_surface_to_the_next_and_arrives_as_it_locks() {
    let score = Score::new(&cast());
    let locks = &score.parts[0].locks;
    // The first comes from the lamp the pulse started at.
    assert_eq!(locks[0].path[0], Vec2::new(30.0, 90.0));
    for lock in locks {
        let end = *lock.path.last().unwrap();
        let far = (0..lock.line.len())
            .map(|i| trace::off_line(end, lock.line[i], lock.line[(i + 1) % lock.line.len()]))
            .fold(f64::MAX, f64::min);
        assert!(far < 0.01, "it ends on the outline: {far}");
        assert!(lock.sets_off < lock.at);
    }
}

#[test]
fn words_are_in_the_light_apart_from_each_other_and_count_up() {
    let score = Score::new(&cast());
    let part = &score.parts[0];
    // One picture for each surface, and all in one place.
    assert_eq!(part.count.len(), 3);
    assert!(part.count.iter().all(|(_, at)| *at == part.count[0].1));
    let mut boxes: Vec<[i64; 4]> = Vec::new();
    let names = part.locks.iter().filter_map(|l| l.label.as_ref());
    for (text, (x, y)) in names.chain(part.count.last()) {
        let own = [
            *x,
            *y,
            x + i64::from(text.width),
            y + i64::from(text.height),
        ];
        assert!(own[0] >= 0 && own[1] >= 0 && own[2] <= 320 && own[3] <= 180);
        for b in &boxes {
            let apart = own[0] >= b[2] || b[0] >= own[2] || own[1] >= b[3] || b[1] >= own[3];
            assert!(apart, "{own:?} on {b:?}");
        }
        boxes.push(own);
    }
    assert!(boxes.len() > 1, "at least one name and the count");
    // With no name given there is none on the wall.
    let mut plain = cast();
    for found in &mut plain.views[0].found {
        found.name = None;
    }
    let score = Score::new(&plain);
    assert!(score.parts[0].locks.iter().all(|l| l.label.is_none()));
}

#[test]
fn the_finish_goes_outward_from_the_lamps() {
    let score = Score::new(&cast());
    let away = |x: usize, y: usize| score.parts[0].space.away[y * SIZE.0 as usize + x];
    assert!(away(30, 90) < 20, "at a lamp: {}", away(30, 90));
    assert!(away(30, 90) < away(60, 120) && away(60, 120) < away(100, 170));
}

#[test]
fn a_ledge_gives_one_clean_line_and_its_shadow_none() {
    let line = |id: &str, y: f64| {
        let ends = [(0.62, y), (0.79, y), (0.79, y + 0.01), (0.62, y + 0.01)];
        RoomFeature::from_outline(
            id,
            FeatureKind::Ledge,
            ends.map(|(x, y)| Vec2::new(x, y)).to_vec(),
        )
    };
    // The top of the box, the same again, and a line a little under it on its flat front.
    let features = [line("a", 0.333), line("b", 0.338), line("c", 0.42)];
    let traced = trace::edges(&view(fields(true, 0, &features), Vec::new(), 0.0));
    let level = traced.lines.iter().filter(|[a, b]| (a.y - b.y).abs() < 2.0);
    assert_eq!(level.count(), 1, "{:?}", traced.lines);
}

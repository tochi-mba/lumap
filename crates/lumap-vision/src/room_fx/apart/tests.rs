#![allow(clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::reach::Reach;
use crate::room_features::{FeatureKind, RoomFeature};
use crate::room_fields::{Field, Layers};
use crate::room_fx::nature::fixture::{clear_is_black, feature, lit};
use crate::room_fx::{Lamp, Lamps};

const SIZE: (u32, u32) = (192, 108);

/// A pale wall with a dark picture and a shelf that stands out from it.
fn room() -> (RoomFields, Rgba) {
    let tone = |x: u32, y: u32| match (x, y) {
        (30..=70, 20..=60) => [60, 70, 110],
        (100..=170, 50..=56) => [120, 80, 50],
        _ => [205, 198, 185],
    };
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |x, y| {
        let [r, g, b] = tone(x, y);
        [r, g, b, 255]
    });
    let edges = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        let line = tone(x, y) != tone(x + 1, y) || tone(x, y) != tone(x, y + 1);
        if line {
            255
        } else {
            0
        }
    });
    let shelf = feature(FeatureKind::Ledge, 0.52, 0.46, 0.89, 0.5);
    (made(&edges, &photo, &[shelf]), photo)
}

fn made(edges: &Gray, photo: &Rgba, features: &[RoomFeature]) -> RoomFields {
    let out = Field::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (100..=170).contains(&x) && (50..=56).contains(&y) {
            0.6
        } else {
            0.0
        }
    });
    RoomFields::compute(&Layers {
        size: SIZE,
        edges,
        off_wall: &out,
        steps: &Gray::new(SIZE.0, SIZE.1),
        unreached: &Gray::new(SIZE.0, SIZE.1),
        features,
        photo,
        blur: None,
        projector_per_px: 1.0,
        reach: Some(&Reach::whole(SIZE.0, SIZE.1)),
    })
}

/// The effect in that room, whose picture frame can swallow it.
fn effect(seed: u64) -> (RoomApart, RoomFields) {
    let (fields, photo) = room();
    let fx = RoomApart::new(&fields, &photo, &[[30.0, 20.0, 70.0, 60.0]], seed);
    (fx, fields)
}

const LOOK: ApartLook = ApartLook {
    wild: 0.5,
    amount: 1.0,
    own_colours: true,
    second: [1.0, 0.0, 0.0],
    apart: 5.0,
};

fn drive(dt: f64) -> Drive<'static> {
    Drive {
        dt,
        ..Drive::default()
    }
}

/// Runs `fx` until `until` says so. How many frames of a thirtieth of a second that took.
fn run_until(
    fx: &mut RoomApart,
    fields: &RoomFields,
    drive: &Drive<'_>,
    until: impl Fn(&RoomApart) -> bool,
) -> u32 {
    let mut out = Rgba::default();
    for i in 0..3000 {
        fx.render(&mut out, fields, drive, &LOOK);
        assert!(clear_is_black(&out));
        if until(fx) {
            return i;
        }
    }
    panic!("it never came to that: {:?}", fx.story);
}

#[test]
fn every_point_leaves_and_lands_on_its_own_place_exactly_whichever_way_it_goes() {
    let (mut fx, fields) = effect(5);
    assert!(fx.points.len() > 200, "{} points", fx.points.len());
    let step = drive(1.0 / 30.0);
    let mut ways = Vec::new();
    for _ in 0..4 {
        run_until(&mut fx, &fields, &step, |fx| fx.story.act == Act::Drift);
        ways.push(fx.story.way);
        let (out, far) = fx.astray();
        assert!(
            out > fx.points.len() * 9 / 10 && far > 10.0,
            "{out} by {far}"
        );
        run_until(&mut fx, &fields, &step, |fx| fx.story.act == Act::Lock);
        // Not near: on it, bit for bit.
        assert_eq!(fx.astray(), (0, 0.0), "{:?}", fx.story.way);
        assert!(fx.points.iter().all(|p| p.p == [p.home[0], p.home[1], 0.0]));
        run_until(&mut fx, &fields, &step, |fx| fx.story.act == Act::Trace);
    }
    assert_eq!(ways, [Way::Lift, Way::Swallow, Way::Pour, Way::Blow]);
}

#[test]
fn the_same_time_gives_the_same_frame_whatever_the_pace_of_the_frames() {
    let play = |fps: u32, seed: u64| {
        let (mut fx, fields) = effect(seed);
        let mut out = Rgba::default();
        for _ in 0..fps * 11 {
            fx.render(&mut out, &fields, &drive(1.0 / f64::from(fps)), &LOOK);
        }
        (out, fx.astray().0)
    };
    let (once, out) = play(30, 3);
    assert!(out > 0, "it is apart by then");
    assert_eq!(once, play(30, 3).0);
    assert_ne!(once, play(30, 4).0, "another seed, another room");
    // At 15 frames a second it has been through the same ticks. Rounding may leave it a hair
    // short of one, so the points are compared, not the pixels.
    let ends = |fps: u32| {
        let (mut fx, fields) = effect(3);
        let mut out = Rgba::default();
        for _ in 0..fps * 11 {
            fx.render(&mut out, &fields, &drive(1.0 / f64::from(fps)), &LOOK);
        }
        fx.now
    };
    assert!((ends(30) - ends(15)).abs() < TICK * 1.5);
}

#[test]
fn no_point_lives_on_the_border_of_the_light() {
    let (fx, _) = effect(1);
    let reach = Reach::whole(SIZE.0, SIZE.1);
    for p in &fx.points {
        assert!(reach.fade_at(p.home) > 0.2, "{:?}", p.home);
    }
}

#[test]
fn points_stand_close_on_edges_and_thin_on_the_plain_wall() {
    let (fx, fields) = effect(1);
    let on = |p: &&Point| fields.edge_dt.sample(p.home[0], p.home[1]) < 2.0;
    let edgy = fx.points.iter().filter(on).count();
    let near_edges = fields.edge_dt.data.iter().filter(|d| **d < 2.0).count();
    let plain = fx.points.len() - edgy;
    let bare = fields.edge_dt.data.len() - near_edges;
    let (thick, thin) = (edgy as f32 / near_edges as f32, plain as f32 / bare as f32);
    assert!(thick > thin * 3.0, "{thick} on edges, {thin} between");
    assert!(plain > 0, "but the wall is not empty");
}

fn lamps(all: &[(u8, [f32; 2], [f32; 3], f32)]) -> Lamps {
    let made = all.iter().map(|(number, pos, rgb, held)| Lamp {
        number: *number,
        pos: *pos,
        rgb: *rgb,
        held: *held,
        ..Lamp::default()
    });
    made.collect()
}

#[test]
fn several_controllers_each_gather_their_own_share_in_their_own_colour() {
    let (mut fx, fields) = effect(2);
    let (red, blue) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
    let (left, right) = ([50.0, 40.0], [140.0, 55.0]);
    let both = Drive {
        lamps: lamps(&[(0, left, red, 1.0), (1, right, blue, 1.0)]),
        ..drive(1.0 / 30.0)
    };
    run_until(&mut fx, &fields, &both, |fx| fx.story.act == Act::Drift);
    let round = |at: [f32; 2], colour: usize| {
        let near = |p: &&Point| (p.p[0] - at[0]).hypot(p.p[1] - at[1]) < 22.0 && p.lent_by > 0.5;
        let held: Vec<&Point> = fx.points.iter().filter(near).collect();
        let own = held.iter().filter(|p| p.lent[colour] > 0.6).count();
        (held.len(), own)
    };
    for (at, colour) in [(left, 0), (right, 2)] {
        let (held, own) = round(at, colour);
        assert!(held > 20, "{held} round {at:?}");
        assert!(own * 10 > held * 8, "{own} of {held} in its colour");
    }
}

#[test]
fn a_controller_tears_the_resting_room_and_it_heals_when_it_goes() {
    let (mut fx, fields) = effect(2);
    let there = Drive {
        lamps: lamps(&[(0, [50.0, 40.0], [1.0, 0.5, 0.0], 1.0)]),
        ..drive(1.0 / 30.0)
    };
    let mut out = Rgba::default();
    for _ in 0..45 {
        fx.render(&mut out, &fields, &there, &LOOK);
    }
    assert_eq!(fx.story.act, Act::Trace);
    let (torn, _) = fx.astray();
    assert!(torn > 20 && torn < fx.points.len(), "{torn}");
    // The far side of the room never stirs.
    let far = fx.points.iter().filter(|p| p.home[0] > 150.0);
    assert!(far.clone().count() > 0 && far.into_iter().all(|p| p.state == State::Home));
    let mut waited = 0;
    while fx.astray().0 > 0 && waited < 75 {
        fx.render(&mut out, &fields, &drive(1.0 / 30.0), &LOOK);
        waited += 1;
    }
    // The shiver begins at 4 s; the room is whole before anything lets go at 6 s.
    assert_eq!(fx.astray().0, 0, "healed in {waited} frames");
}

#[test]
fn a_shake_throws_and_a_crowd_that_lands_is_felt_by_the_controller_it_lands_round() {
    let (mut fx, fields) = effect(9);
    let still = Drive {
        lamps: lamps(&[(3, [50.0, 40.0], [1.0; 3], 0.0)]),
        ..drive(1.0 / 30.0)
    };
    run_until(&mut fx, &fields, &still, |fx| fx.story.act == Act::Drift);
    let speed = |fx: &RoomApart| {
        let near = fx
            .points
            .iter()
            .filter(|p| (p.p[0] - 50.0).hypot(p.p[1] - 40.0) < 30.0);
        near.map(|p| p.v[0].hypot(p.v[1])).fold(0.0, f32::max)
    };
    let before = speed(&fx);
    let shaken = Drive {
        lamps: still
            .lamps
            .iter()
            .map(|l| Lamp { shake: 1.0, ..*l })
            .collect(),
        ..still
    };
    let mut out = Rgba::default();
    fx.render(&mut out, &fields, &shaken, &LOOK);
    fx.render(&mut out, &fields, &shaken, &LOOK);
    assert!(speed(&fx) > before * 1.3, "{} after {before}", speed(&fx));
    assert_eq!(fx.take_landings(), 0, "nothing has landed yet");
    let mut felt = 0;
    for _ in 0..900 {
        fx.render(&mut out, &fields, &still, &LOOK);
        felt |= fx.take_landings();
    }
    assert_eq!(felt, 1 << 3, "the fourth lamp, and only that one");
}

#[test]
fn with_no_scan_a_drawn_room_comes_apart_and_a_bare_wall_is_never_empty() {
    let blank = Gray::new(SIZE.0, SIZE.1);
    let nothing = made(&blank, &Rgba::new(0, 0), &[]);
    let mut drawn = RoomApart::new(&nothing, &Rgba::new(0, 0), &[], 1);
    let wall = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [200, 200, 195, 255]);
    let bare_fields = made(&blank, &wall, &[]);
    let mut bare = RoomApart::new(&bare_fields, &wall, &[], 1);
    for (fx, fields) in [(&mut drawn, &nothing), (&mut bare, &bare_fields)] {
        assert!(fx.points.len() > 200, "{}", fx.points.len());
        let step = drive(1.0 / 30.0);
        run_until(fx, fields, &step, |fx| fx.story.act == Act::Shiver);
        let mut out = Rgba::default();
        fx.render(&mut out, fields, &step, &LOOK);
        assert!(lit(&out) > 200, "{} pixels", lit(&out));
        run_until(fx, fields, &step, |fx| fx.story.act == Act::Lock);
        assert_eq!(fx.astray().0, 0);
    }
    // And a frame of no size at all is no crash.
    let none = RoomFields::default();
    let mut fx = RoomApart::new(&none, &Rgba::new(0, 0), &[], 1);
    fx.render(&mut Rgba::default(), &none, &drive(0.1), &LOOK);
}

#[test]
fn it_never_grows_and_a_frame_s_work_has_a_ceiling() {
    let (mut fx, fields) = effect(4);
    let loud = Drive {
        audio: 1.0,
        lamps: lamps(&[
            (0, [50.0, 40.0], [1.0; 3], 1.0),
            (1, [120.0, 60.0], [1.0; 3], 0.2),
        ]),
        ..drive(1.0 / 30.0)
    };
    let wild = ApartLook { wild: 1.0, ..LOOK };
    let mut out = Rgba::default();
    fx.render(&mut out, &fields, &loud, &wild);
    let (_, bytes) = fx.cost();
    let ceiling = fx.light.most;
    let (mut most, mut rounds) = (0, 0);
    for i in 0..4000u32 {
        let beat = Drive {
            raw_beat: if i % 15 == 0 { 1.0 } else { 0.0 },
            ..loud
        };
        fx.render(&mut out, &fields, &beat, &wild);
        let (work, held) = fx.cost();
        most = most.max(work);
        rounds = rounds.max(fx.story.round);
        assert_eq!(held, bytes, "frame {i}");
        assert!(fx.now < 120.0, "the clock starts again each round");
    }
    assert!(rounds >= 2, "{rounds} rounds");
    // One last dot may go over the line it stops at.
    assert!(most <= ceiling + 40 * 40, "{most} of {ceiling}");
    assert!(fx.points.iter().all(|p| p.p.iter().all(|v| v.is_finite())));
}

#[test]
fn the_beat_turns_the_page_and_silence_does_not_wait_for_one() {
    let (mut quiet, fields) = effect(6);
    let silent = run_until(&mut quiet, &fields, &drive(1.0 / 30.0), |fx| {
        fx.story.act == Act::Leave
    });
    let (mut fx, fields) = effect(6);
    let mut out = Rgba::default();
    let mut left = None;
    for i in 0..400u32 {
        // Every 0.7 s, so none falls on the end of the shiver by itself.
        let beat = i % 21 == 0;
        let music = Drive {
            raw_beat: if beat { 1.0 } else { 0.0 },
            audio: 0.3,
            ..drive(1.0 / 30.0)
        };
        fx.render(&mut out, &fields, &music, &LOOK);
        if fx.story.act == Act::Leave && left.is_none() {
            left = Some((i, beat));
        }
    }
    let Some((at, on_beat)) = left else {
        panic!("it never left");
    };
    assert!(
        on_beat && at >= silent && at <= silent + 40,
        "{at} after {silent}"
    );
}

#[test]
fn the_short_version_starts_and_ends_whole_and_may_be_skipped_through() {
    let (mut fx, fields) = effect(8);
    let none = Lamps::default();
    let mut out = Rgba::default();
    let mut most = 0;
    for i in 0..=180u32 {
        fx.short(&mut out, &fields, i as f32 / 180.0, &none);
        most = most.max(fx.astray().0);
        assert!(clear_is_black(&out));
    }
    assert!(
        most > fx.points.len() * 9 / 10,
        "all of it came off: {most}"
    );
    assert_eq!(fx.astray().0, 0, "and all of it is home");
    assert!(lit(&out) > 200, "still lit at the end");
    // Back to the start, then straight to the end, with a controller standing in it.
    fx.short(&mut out, &fields, 0.0, &none);
    assert_eq!(fx.astray().0, 0);
    let one = lamps(&[(0, [60.0, 50.0], [1.0, 0.0, 0.0], 0.5)]);
    fx.short(&mut out, &fields, 1.0, &one);
    assert_eq!(fx.astray().0, 0);
    fx.short(&mut out, &fields, f32::NAN, &one);
}

#[test]
fn two_chosen_colours_are_the_only_ones() {
    let (mut fx, fields) = effect(8);
    let two = ApartLook {
        own_colours: false,
        second: [1.0, 0.0, 0.0],
        ..LOOK
    };
    let mut out = Rgba::default();
    let red = Drive {
        color: [1.0, 0.0, 0.0, 1.0],
        ..drive(1.0 / 30.0)
    };
    for _ in 0..100 {
        fx.render(&mut out, &fields, &red, &two);
    }
    let seen = out.data.chunks_exact(4).filter(|p| p[3] > 40);
    assert!(seen.clone().count() > 0);
    // Red, but where so many meet that they burn white.
    let reddish = seen.clone().filter(|p| p[0] > p[1] && p[0] > p[2]).count();
    assert!(reddish * 10 > seen.count() * 9);
}

#[test]
#[allow(clippy::too_many_lines)]
fn apart_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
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
    let (mut fx, fields) = effect(7);
    fx.cut_black();
    let total = RATE * 6;
    let mut lums = Vec::with_capacity(total);
    let mut per_place = (0..PLACES * PLACES)
        .map(|_| Vec::with_capacity(total))
        .collect::<Vec<_>>();
    let mut peak = 0.0f64;
    for i in 0..total {
        let pulse = if (i / 3).is_multiple_of(2) { 1.0 } else { 0.0 };
        let d = Drive {
            color: [1.0, 1.0, 1.0, 1.0],
            intensity: 1.0,
            audio: pulse,
            raw_beat: pulse,
            respect_clutter: false,
            lamps: lamps(&[(0, [50.0, 40.0], [1.0, 1.0, 1.0], pulse)]),
            dt: 1.0 / RATE as f64,
            ..Drive::default()
        };
        fx.set_active(i < RATE * 4);
        let mut out = Rgba::default();
        fx.render(&mut out, &fields, &d, &LOOK);
        assert!(
            !out.data
                .chunks_exact(4)
                .any(|px| px[3] > 0 && px[0] == 255 && px[1] == 255 && px[2] == 255),
            "frame {i} contains pure white"
        );
        let m = mean_lum(&out);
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
    let mut out = Rgba::default();
    fx.cut_black();
    fx.render(&mut out, &fields, &drive(1.0 / RATE as f64), &LOOK);
    assert!(out.data.iter().all(|&b| b == 0), "cut_black");
}

#[test]
fn big_moment_latches_even_under_short_frame_step_and_verifies_pixel_exact_home() {
    use crate::room_fx::comes_apart::{
        enforce_frame_safety, point_budget_for_8ms, release_delay_secs, verify_pixel_exact_home,
        LandingGuard,
    };
    use crate::room_fx::fx_kit::CALLED;

    let (mut fx, fields) = effect(5);
    let mut out = Rgba::default();
    // Run 60 frames (~2.0 s), staying in Act::Trace.
    for _ in 0..60 {
        fx.render(&mut out, &fields, &drive(0.033_333), &LOOK);
    }
    assert_eq!(fx.story.act, Act::Trace);

    // One-frame press with dt slightly under TICK (mirrors moments_tests::FRAME = 33_333 us).
    let pressed = Drive {
        raw_beat: CALLED,
        dt: 0.033_333,
        ..Drive::default()
    };
    fx.render(&mut out, &fields, &pressed, &LOOK);
    // Step forward a few normal frames: must have jumped into leaving/drifting.
    for _ in 0..10 {
        fx.render(&mut out, &fields, &drive(0.033_333), &LOOK);
    }
    assert!(
        matches!(fx.story.act, Act::Leave | Act::Drift),
        "expected leave/drift after big moment, got {:?}",
        fx.story.act
    );

    // Run until points land back home, verify with comes_apart::verify_pixel_exact_home.
    run_until(&mut fx, &fields, &drive(1.0 / 30.0), |fx| {
        fx.story.act == Act::Lock
    });
    let pairs: Vec<([f32; 2], [f32; 2])> = fx
        .points
        .iter()
        .map(|p| ([p.p[0], p.p[1]], p.home))
        .collect();
    let check = verify_pixel_exact_home(&pairs);
    assert!(check.pixel_exact, "{check:?}");
    assert_eq!(check.stray_count, 0);

    // Safety guard clears border and preserves valid frame output.
    let mut guard = LandingGuard::new();
    let rep = enforce_frame_safety(&mut guard, 1.0, &mut out);
    assert!(rep.mean_luma <= 0.86);
    assert_eq!(out.get(0, 0), [0, 0, 0, 0]);

    // Depth release order and 8 ms budget helper stay sane.
    assert!(release_delay_secs(0.9, 4.5, 0.5) < release_delay_secs(0.1, 4.5, 0.5));
    assert_eq!(point_budget_for_8ms(40_000, 8.0), Some(40_000));
}

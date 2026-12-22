#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::print_stdout)]

use super::super::Lamp;
use super::*;
use crate::image::Gray;
use crate::room_fields::{Anchor, Field, Peak, RoomAnchors, VecField};
use crate::room_fx::fx_kit::CALLED;

fn fields(w: u32, h: u32, anchors: RoomAnchors) -> RoomFields {
    let far = (w + h) as f32;
    RoomFields {
        width: w,
        height: h,
        edge_dt: Field::filled(w, h, far),
        edge_grad: VecField::new(w, h),
        relief: Field::new(w, h),
        relief_grad: VecField::new(w, h),
        steps_proj: Field::new(w, h),
        unreached_mask: Field::new(w, h),
        unreached_edges: Field::new(w, h),
        unreached_dt: Field::filled(w, h, far),
        unreached_grad: VecField::new(w, h),
        clutter_keep: Field::filled(w, h, 1.0),
        albedo_luma: Field::filled(w, h, 0.5),
        darkness_pref: Field::filled(w, h, 0.5),
        blur_px: Field::new(w, h),
        anchors,
        reach: crate::reach::Reach::whole(w, h),
    }
}

fn corner(x: f32, y: f32) -> Anchor {
    Anchor {
        at: [x, y],
        normal: [0.0, -1.0],
        score: 1.0,
    }
}

/// Two far-apart clusters of corners and a peak: nearest-neighbour links alone would leave
/// them apart.
fn room() -> RoomFields {
    let anchors = RoomAnchors {
        corners: vec![
            corner(10.0, 10.0),
            corner(20.0, 12.0),
            corner(14.0, 22.0),
            corner(150.0, 70.0),
            corner(140.0, 78.0),
        ],
        peaks: vec![Peak {
            at: [146.0, 60.0],
            height: 0.5,
        }],
        ..RoomAnchors::default()
    };
    fields(160, 90, anchors)
}

/// Distance from `p` to the segment `a`-`b`.
fn off_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (abx, aby) = (b[0] - a[0], b[1] - a[1]);
    let len2 = abx * abx + aby * aby;
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2).clamp(0.0, 1.0);
    (p[0] - a[0] - abx * t).hypot(p[1] - a[1] - aby * t)
}

fn connected(n: usize, links: &[(usize, usize)]) -> bool {
    let mut seen = vec![false; n];
    let mut todo = vec![0];
    seen[0] = true;
    while let Some(i) = todo.pop() {
        for &(a, b) in links {
            let next = if a == i {
                b
            } else if b == i {
                a
            } else {
                continue;
            };
            if !seen[next] {
                seen[next] = true;
                todo.push(next);
            }
        }
    }
    seen.iter().all(|s| *s)
}

/// How much light a pixel gives over black, 0 to 1 (WCAG's relative luminance).
fn luminance(p: [u8; 4]) -> f64 {
    let part = |c: u8| {
        let c = f64::from(c) * f64::from(p[3]) / (255.0 * 255.0);
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])
}

/// Places across and down the picture whose light is followed by itself.
const PLACES: u32 = 4;

/// The light of the whole picture, then of each of its places.
fn lights(out: &Rgba) -> Vec<f64> {
    let mut lit = vec![0.0; 1 + (PLACES * PLACES) as usize];
    for y in 0..out.height {
        for x in 0..out.width {
            let v = luminance(out.get(x, y));
            let place = y * PLACES / out.height * PLACES + x * PLACES / out.width;
            lit[0] += v;
            lit[1 + place as usize] += v;
        }
    }
    lit
}

/// The most flashes in any one second of `lit`, a light given picture by picture, `rate`
/// pictures a second. A flash is the light going up and down again, each by a tenth or more
/// of the most it ever is: the count `lumap-sources`' `generator/flash_tests.rs` makes, with
/// the swing measured against this light's own brightest and not against a full white
/// picture, which a bolt never comes near.
fn flashes(lit: &[f64], rate: usize) -> usize {
    let most = lit.iter().copied().fold(0.0, f64::max);
    if most <= 0.0 {
        return 0;
    }
    let swing = 0.1 * most;
    let (mut low, mut high) = (lit[0], lit[0]);
    let mut rising = None;
    let mut turns = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        (low, high) = (low.min(v), high.max(v));
        if rising != Some(true) && v - low >= swing {
            (rising, high) = (Some(true), v);
            turns.push(i);
        } else if rising != Some(false) && high - v >= swing {
            (rising, low) = (Some(false), v);
            turns.push(i);
        }
        match rising {
            Some(true) => low = v,
            Some(false) => high = v,
            None => {}
        }
    }
    let in_a_second = |i: &usize| turns.iter().filter(|t| (*i..i + rate).contains(t)).count();
    turns.iter().map(in_a_second).max().unwrap_or(0) / 2
}

/// The pictures on which `glow`, given picture by picture, turns up after it fell or was dark.
fn turns_up(glow: &[f32]) -> Vec<usize> {
    let up = |i: usize| glow[i] > if i == 0 { 0.0 } else { glow[i - 1] };
    (0..glow.len())
        .filter(|&i| up(i) && (i == 0 || !up(i - 1)))
        .collect()
}

/// `arcs` over `seconds` at `rate` pictures a second, driven by `drive(frame)` at `speed`: the
/// most flashes a second of the whole picture or any place of it, the most times in a second
/// that a bolt strikes or strikes again (however faint), and how often it did in all.
fn worst_flashing(
    rate: usize,
    seconds: usize,
    speed: f64,
    drive: impl Fn(usize) -> Drive<'static>,
) -> (usize, usize, usize) {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 11);
    let mut out = Rgba::default();
    let mut lit = vec![Vec::new(); 1 + (PLACES * PLACES) as usize];
    let mut glow = Vec::new();
    for i in 0..rate * seconds {
        let d = Drive {
            dt: speed / rate as f64,
            real_dt: Some(1.0 / rate as f64),
            ..drive(i)
        };
        arcs.render(&mut out, &fields, &d);
        glow.push(arcs.glow());
        for (series, v) in lit.iter_mut().zip(lights(&out)) {
            series.push(v);
        }
    }
    let worst = lit.iter().map(|l| flashes(l, rate)).max().unwrap_or(0);
    let ups = turns_up(&glow);
    let in_a_second = |i: &usize| ups.iter().filter(|u| (*i..i + rate).contains(u)).count();
    let most = ups.iter().map(in_a_second).max().unwrap_or(0);
    (worst, most, ups.len())
}

#[test]
fn it_never_flashes_more_than_three_times_a_second_however_hard_it_is_driven() {
    // The count sees a flash: a light that blinks five times a second.
    let blink: Vec<f64> = (0..90).map(|i| f64::from(u8::from(i % 6 < 3))).collect();
    assert_eq!(flashes(&blink, 30), 5);
    // Everything held at full: intensity, sound, the beat and a trigger.
    let full = Drive {
        intensity: 1.0,
        audio: 1.0,
        raw_beat: 1.0,
        trigger: 1.0,
        ..Drive::default()
    };
    // The same, hammered: a trigger pulled and a big moment asked for on every other frame,
    // the sound jumping about.
    let hammered = |i: usize| Drive {
        audio: if i.is_multiple_of(3) { 1.0 } else { 0.2 },
        raw_beat: if i.is_multiple_of(2) { CALLED } else { 0.9 },
        trigger: if i.is_multiple_of(2) { 1.0 } else { 0.0 },
        ..full
    };
    // And the sliders with it: the intensity and the colour jump, as a message can make them.
    let jumpy = |i: usize| Drive {
        intensity: if i % 4 < 2 { 1.0 } else { 0.1 },
        color: if i % 6 < 3 {
            [1.0; 4]
        } else {
            [0.2, 0.2, 0.2, 1.0]
        },
        ..hammered(i)
    };
    for rate in [30, 60, 24] {
        let held = |_: usize| full;
        let runs = [
            ("held at full", worst_flashing(rate, 8, 1.0, held)),
            ("hammered", worst_flashing(rate, 8, 1.0, hammered)),
            ("the sliders too", worst_flashing(rate, 8, 1.0, jumpy)),
            // A source played faster brings no more flashes to the eye.
            ("twice as fast", worst_flashing(rate, 8, 2.0, hammered)),
            ("sixteen times", worst_flashing(rate, 8, 16.0, hammered)),
        ];
        for (how, (worst, most, all)) in runs {
            assert!(worst <= 3, "{how}, {rate} a second: {worst} flashes");
            assert!(most <= 3, "{how}, {rate} a second: {most} strikes");
            assert!(all >= 12, "it does strike: {how}, {all} in 8 s");
        }
    }
}

#[test]
fn a_clock_that_stops_or_runs_back_brings_no_strike_and_a_sleep_brings_one() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 11);
    let mut out = Rgba::default();
    let mut frame = |dt: f64, real_dt: f64| {
        let drive = Drive {
            intensity: 1.0,
            trigger: 1.0,
            raw_beat: CALLED,
            dt,
            real_dt: Some(real_dt),
            ..Drive::default()
        };
        arcs.render(&mut out, &fields, &drive);
        arcs.glow()
    };
    for _ in 0..30 {
        for (dt, real_dt) in [(0.0, 0.1), (0.1, 0.0), (0.1, -5.0), (f64::NAN, 0.1)] {
            assert_eq!(frame(dt, real_dt), 0.0, "{dt} and {real_dt}");
        }
    }
    // An hour asleep, then a second of frames.
    let mut glow = vec![frame(3600.0, 3600.0)];
    glow.extend((0..30).map(|_| frame(1.0 / 30.0, 1.0 / 30.0)));
    assert!(turns_up(&glow).len() <= 3, "{glow:?}");
}

#[test]
fn a_strike_swells_strikes_again_fainter_along_its_path_and_dies_away() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 3);
    let mut out = Rgba::default();
    // Hardly any intensity, so nothing strikes by itself for a long while, and one pull.
    let quiet = Drive {
        intensity: 0.02,
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    let pull = Drive {
        trigger: 1.0,
        ..quiet
    };
    arcs.render(&mut out, &fields, &pull);
    let first = arcs.glow();
    assert!(
        first > 0.3 && first < 0.9,
        "it swells, it does not snap on: {first}"
    );
    let path = |arcs: &RoomArcs| {
        let lit = arcs.bolts.iter().find(|b| b.energy > 0.0).unwrap();
        lit.path
    };
    let struck = path(&arcs);
    let mut glow = vec![first];
    for _ in 0..120 {
        arcs.render(&mut out, &fields, &quiet);
        if arcs.glow() > 0.0 {
            assert_eq!(path(&arcs), struck, "it strikes again along the same path");
        }
        glow.push(arcs.glow());
    }
    // Where the light turns up again, and how bright each strike got.
    let ups = turns_up(&glow).split_off(1);
    let peak = |from: usize| {
        glow[from..(from + 6).min(glow.len())]
            .iter()
            .copied()
            .fold(0.0, f32::max)
    };
    assert!(peak(0) > 0.95, "the pull's strike is a full one");
    assert!(
        (1..=2).contains(&ups.len()),
        "one or two more strikes: {ups:?}"
    );
    let mut last = (0, peak(0));
    for up in ups {
        assert!(
            up - last.0 >= 12,
            "never sooner than {GAP} s: {up} after {}",
            last.0
        );
        assert!(peak(up) < 0.7 * last.1, "each fainter than the last");
        last = (up, peak(up));
    }
    assert_eq!(*glow.last().unwrap(), 0.0, "gone in four seconds");
    assert!(out.data.chunks_exact(4).all(|p| p == [0, 0, 0, 0]));
}

#[test]
fn pulled_again_at_once_the_bolt_gets_brighter_and_no_flash_is_added() {
    let fields = room();
    let run = |pulls: &[usize]| {
        let mut arcs = RoomArcs::new(&fields, 3);
        let mut out = Rgba::default();
        let mut lit = Vec::new();
        let mut most = 0.0f32;
        for i in 0..11 {
            let drive = Drive {
                intensity: 0.02,
                trigger: if pulls.contains(&i) { 1.0 } else { 0.0 },
                dt: 1.0 / 30.0,
                ..Drive::default()
            };
            arcs.render(&mut out, &fields, &drive);
            lit.push(lights(&out)[0]);
            most = most.max(arcs.glow());
        }
        let bolts = arcs.bolts.iter().filter(|b| b.energy > 0.0).count();
        (flashes(&lit, 30), bolts, most)
    };
    // One pull, and a second a fifteenth of a second later: still one bolt, one flash.
    assert_eq!(run(&[0]).0, 1);
    let (flashed, bolts, _) = run(&[0, 2]);
    assert_eq!((flashed, bolts), (1, 1));
    // A weak strike that is pulled while it swells swells to the full.
    let weak = |pull: bool| {
        let mut arcs = RoomArcs::new(&fields, 3);
        let mut out = Rgba::default();
        let mut most = 0.0f32;
        for i in 0..8 {
            let drive = Drive {
                intensity: 1.0,
                trigger: if pull && i == 1 { 1.0 } else { 0.0 },
                dt: 1.0 / 30.0,
                ..Drive::default()
            };
            arcs.render(&mut out, &fields, &drive);
            most = most.max(arcs.glow());
        }
        most
    };
    assert!(weak(false) < 0.85, "{}", weak(false));
    assert!(weak(true) > 0.95, "{}", weak(true));
}

#[test]
fn the_web_joins_every_anchor_and_bolts_run_only_along_it() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 3);
    assert_eq!(arcs.nodes().len(), 6, "five corners and a peak");
    assert!(connected(arcs.nodes().len(), arcs.links()), "one web");
    for &(a, b) in arcs.links() {
        assert!(a < b && b < arcs.nodes().len());
    }
    let mut out = Rgba::default();
    let drive = Drive {
        intensity: 1.0,
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    let mut lit_frames = 0;
    for _ in 0..150 {
        arcs.render(&mut out, &fields, &drive);
        let mut any = false;
        for y in 0..out.height {
            for x in 0..out.width {
                // The core of a bolt: its halo and its bloom are fainter than this.
                if out.get(x, y)[3] < 110 {
                    continue;
                }
                any = true;
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                // A bolt strays at most ROUGH * (1 + 1/2 + ...) < 2 ROUGH of its length
                // from its link, a fork FORK of it more, and its core is a pixel or two
                // wide.
                let near = arcs.links().iter().any(|&(a, b)| {
                    let (na, nb) = (arcs.nodes()[a], arcs.nodes()[b]);
                    off_segment(p, na, nb) <= (2.0 * ROUGH + 1.4 * FORK) * dist(na, nb) + 3.5
                });
                assert!(near, "({x}, {y}) is off every link");
            }
        }
        if any {
            lit_frames += 1;
        }
        assert!(arcs.glow() <= 1.0);
    }
    assert!(lit_frames > 30, "it keeps striking ({lit_frames} of 150)");
    // True black where no bolt and no glow can reach: far below the left cluster.
    assert_eq!(out.get(12, 85), [0, 0, 0, 0]);
}

#[test]
fn the_afterglow_fades_away_and_never_brightens_on_its_own() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 9);
    let mut out = Rgba::default();
    // This test used to say "Seventeen bolts a second" here, and that was the fault: the
    // wall flickered far faster than the three flashes a second that are safe to look at.
    // Driven as hard as it goes there are now at most two and a half strikes a second.
    let busy = Drive {
        intensity: 1.0,
        trigger: 1.0,
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    let mut glow = Vec::new();
    for _ in 0..60 {
        arcs.render(&mut out, &fields, &busy);
        glow.push(arcs.glow());
    }
    // New strikes and fainter ones both: with one every 0.4 s, five is the most there can be.
    let rises = turns_up(&glow).len();
    assert!((3..=5).contains(&rises), "{rises} strikes in two seconds");
    assert!(arcs.glow() > 0.0);
    // At intensity 0 in a silent room nothing more strikes, and no bolt strikes again: the
    // light only fades, in the bolts and on the edges they lit.
    let calm = Drive {
        intensity: 0.0,
        trigger: 0.0,
        ..busy
    };
    arcs.render(&mut out, &fields, &calm);
    let mut last = (arcs.glow(), lights(&out)[0]);
    for _ in 0..60 {
        arcs.render(&mut out, &fields, &calm);
        let now = (arcs.glow(), lights(&out)[0]);
        assert!(now.0 <= last.0, "{} > {}", now.0, last.0);
        assert!(now.1 <= last.1, "the picture: {} > {}", now.1, last.1);
        last = now;
    }
    assert_eq!(last.0, 0.0, "gone after two seconds");
    assert!(out.data.chunks_exact(4).all(|p| p == [0, 0, 0, 0]));
}

#[test]
fn a_bolt_is_soft_bloomed_and_never_full_white() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 4);
    let mut out = Rgba::default();
    // As bright as it gets: full intensity, full sound, a white tint, a big moment.
    let drive = Drive {
        intensity: 1.0,
        audio: 1.0,
        raw_beat: CALLED,
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    let (mut core, mut soft, mut lit, mut whitest) = (0, 0, 0, 0u32);
    let mut shades = std::collections::BTreeSet::new();
    for _ in 0..90 {
        arcs.render(&mut out, &fields, &drive);
        for p in out.data.chunks_exact(4) {
            let over_black = |c: u8| u32::from(c) * u32::from(p[3]) / 255;
            whitest = whitest.max(over_black(p[0]).min(over_black(p[1])).min(over_black(p[2])));
            // The core stops at 235 (`CAP`); the bloom adds at most 0.85 of what is left.
            assert!(p[3] <= 252, "a pixel is all but opaque: {p:?}");
            lit += usize::from(p[3] > 0);
            core += usize::from(p[3] >= 160);
            soft += usize::from((8..160).contains(&p[3]));
            shades.insert(p[3]);
        }
    }
    assert!(core > 0, "it struck");
    assert!(
        whitest <= 225,
        "the core is a pale tint, not white: {whitest} of 255"
    );
    assert!(whitest >= 150, "and still bright: {whitest}");
    // Anti-aliased with a halo: far more part-lit pixels than core, in many shades; and a
    // bloom, fainter still, round that.
    assert!(soft > 2 * core, "{soft} soft pixels round {core} of core");
    assert!(shades.len() > 100, "{} shades", shades.len());
    assert!(
        lit > 2 * (soft + core),
        "{lit} lit round {soft} soft and {core} of core"
    );
}

#[test]
fn the_rooms_own_edges_catch_the_light_of_a_strike() {
    // The same room twice, once with a real edge along row 3, above the left cluster and
    // off every bolt's path.
    let plain = room();
    let mut edged = room();
    edged.edge_dt = Field::from_fn(160, 90, |_, y| (y as f32 + 0.5 - 3.5).abs());
    let on_the_edge = |fields: &RoomFields| {
        let mut arcs = RoomArcs::new(fields, 3);
        let mut out = Rgba::default();
        let drive = Drive {
            intensity: 1.0,
            dt: 1.0 / 30.0,
            ..Drive::default()
        };
        let mut most = [0u8; 40];
        let mut lit = Vec::new();
        for _ in 0..300 {
            arcs.render(&mut out, fields, &drive);
            for (x, m) in (0u32..).zip(&mut most) {
                *m = (*m).max(out.get(x, 3)[3]);
            }
            lit.push(u32::from(out.get(10, 3)[3]));
        }
        let all: u32 = most.iter().map(|m| u32::from(*m)).sum();
        (all, lit)
    };
    let (without, _) = on_the_edge(&plain);
    let (with, lit) = on_the_edge(&edged);
    assert!(
        with > 3 * without + 400,
        "{with} on the edge, {without} without one"
    );
    // It cools down after the strike: lit, then fainter picture by picture, then dark.
    let peak = lit
        .iter()
        .position(|v| *v == *lit.iter().max().unwrap())
        .unwrap();
    assert!(lit[peak] > 40, "{}", lit[peak]);
    assert!(
        lit[peak + 6] < lit[peak] && lit[peak + 6] > 0,
        "{:?}",
        &lit[peak..peak + 8]
    );
    assert!(lit.contains(&0));
}

#[test]
fn every_lamp_is_struck_in_its_turn() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 5);
    let mut out = Rgba::default();
    let at = |number: u8, x: f32| Lamp {
        number,
        pos: [x, 45.0],
        ..Lamp::default()
    };
    let mut drive = Drive {
        intensity: 1.0,
        dt: 1.0 / 30.0,
        // Lamp 2 stands on another wall: out of this picture, never struck.
        lamps: [at(0, 20.0), at(2, 900.0), at(5, 140.0)]
            .into_iter()
            .collect(),
        ..Drive::default()
    };
    // A strike every second or so: a minute of them.
    for _ in 0..1800 {
        arcs.render(&mut out, &fields, &drive);
    }
    assert_eq!(arcs.take_strikes(), 0b10_0001);
    assert_eq!(arcs.take_strikes(), 0, "taken");
    // While one's trigger is pulled, the bolts go to it.
    let pulled = Lamp {
        trigger: 1.0,
        ..at(5, 140.0)
    };
    drive.lamps = [at(0, 20.0), pulled].into_iter().collect();
    for _ in 0..1800 {
        arcs.render(&mut out, &fields, &drive);
    }
    assert_eq!(arcs.take_strikes(), 0b10_0000);
}

/// A shadow in the middle of the frame, its top at row 40.
fn somebody() -> Gray {
    let mut people = Gray::new(160, 90);
    for y in 40..90 {
        for x in 70..90 {
            people.set(x, y, 255);
        }
    }
    people
}

#[test]
fn the_controller_draws_bolts_and_a_hand_joins_in() {
    let fields = room();
    let mut arcs = RoomArcs::new(&fields, 5);
    let mut out = Rgba::default();
    let drive = Drive {
        intensity: 1.0,
        dt: 1.0 / 30.0,
        lamps: Lamps::one([80.0, 45.0], [0.0; 3]),
        ..Drive::default()
    };
    for _ in 0..300 {
        arcs.render(&mut out, &fields, &drive);
    }
    assert!(arcs.take_strikes() == 1, "bolts reached for the controller");
    assert_eq!(arcs.take_strikes(), 0, "taken");
    // A raised hand at the top of a shadow in the middle of the frame: the middle of its
    // top edge, once it has been there a moment.
    let people = somebody();
    assert_eq!(top_of(&people), Some([81.0, 40.5]));
    let hand = Drive {
        people: Some(&people),
        lamps: Lamps::default(),
        ..drive
    };
    arcs.render(&mut out, &fields, &hand);
    assert_eq!(arcs.hand(), None, "not at first sight");
    let mut reached = false;
    for _ in 0..450 {
        arcs.render(&mut out, &fields, &hand);
        reached |= (79..84).any(|x| (38..43).any(|y| out.get(x, y)[3] > 100));
    }
    assert_eq!(arcs.hand(), Some([81.0, 40.5]));
    assert!(reached, "a bolt struck the hand");
    // A trigger alone strikes, even at intensity 0.
    let pulled = Drive {
        intensity: 0.0,
        trigger: 1.0,
        people: None,
        ..drive
    };
    let mut quiet = RoomArcs::new(&fields, 5);
    for _ in 0..10 {
        quiet.render(&mut out, &fields, &pulled);
    }
    assert!(quiet.glow() > 0.0);
}

#[test]
fn camera_noise_is_no_hand_and_a_hand_in_noise_holds_still() {
    let fields = room();
    let mut rng = Rng::new(77);
    // A fifth of the mask marked at random, new every frame, as a camera in the dark gives.
    let mut noisy = |under: Option<&Gray>| {
        let mut people = under.cloned().unwrap_or_else(|| Gray::new(160, 90));
        for v in &mut people.data {
            if rng.unit() < 0.2 {
                *v = 255 - *v;
            }
        }
        people
    };
    let drive = Drive {
        intensity: 1.0,
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    // The first marked pixel, which the hand used to be, is in the top rows of noise.
    let first = noisy(None).data.iter().position(|v| *v > 0).unwrap();
    assert!(first < 160, "the noise does mark the top row");
    let mut arcs = RoomArcs::new(&fields, 5);
    let mut out = Rgba::default();
    for _ in 0..300 {
        let people = noisy(None);
        assert_eq!(top_of(&people), None);
        arcs.render(
            &mut out,
            &fields,
            &Drive {
                people: Some(&people),
                ..drive
            },
        );
        assert_eq!(arcs.hand(), None, "no bolt is drawn to noise");
        // Every bolt runs along the web: none ends anywhere else.
        for bolt in arcs.bolts.iter().filter(|b| b.energy > 0.0) {
            let ends = [bolt.path[0], bolt.path[POINTS - 1]];
            assert!(ends.iter().all(|p| arcs.nodes().contains(p)));
        }
    }
    // Somebody standing in the same noise: the hand is at the top of them, within a pixel
    // or two, and stays there.
    let under = somebody();
    for i in 0..120 {
        let people = noisy(Some(&under));
        arcs.render(
            &mut out,
            &fields,
            &Drive {
                people: Some(&people),
                ..drive
            },
        );
        if i > 10 {
            let hand = arcs.hand().unwrap();
            assert!(
                (hand[0] - 81.0).abs() < 2.5 && (hand[1] - 40.5).abs() < 2.0,
                "{hand:?}"
            );
        }
    }
    // A mask of another size is not read.
    let other = Gray::new(80, 45);
    arcs.render(
        &mut out,
        &fields,
        &Drive {
            people: Some(&other),
            ..drive
        },
    );
    assert_eq!(arcs.hand(), None);
}

#[test]
fn a_frame_allocates_nothing_and_clutter_stays_dark() {
    let mut fields = room();
    // The left third is clutter to keep dark.
    fields.clutter_keep = Field::from_fn(160, 90, |x, _| if x < 50 { 0.0 } else { 1.0 });
    let mut arcs = RoomArcs::new(&fields, 3);
    let mut out = Rgba::default();
    let drive = Drive {
        intensity: 1.0,
        audio: 1.0,
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    for _ in 0..30 {
        arcs.render(&mut out, &fields, &drive);
    }
    let held = (
        out.data.capacity(),
        arcs.edges.capacity(),
        arcs.bloom.capacity(),
    );
    let mut lit = 0;
    for _ in 0..300 {
        arcs.render(&mut out, &fields, &drive);
        for y in 0..90 {
            for x in 0..50 {
                assert_eq!(out.get(x, y), [0, 0, 0, 0], "({x}, {y}) is clutter");
            }
        }
        lit += out.data.chunks_exact(4).filter(|p| p[3] > 0).count();
    }
    assert!(lit > 0, "the rest of the room is struck");
    assert_eq!(
        held,
        (
            out.data.capacity(),
            arcs.edges.capacity(),
            arcs.bloom.capacity()
        )
    );
    // With the clutter let go the bolts of the left cluster show.
    let free = Drive {
        respect_clutter: false,
        ..drive
    };
    let mut shown = false;
    for _ in 0..300 {
        arcs.render(&mut out, &fields, &free);
        shown |= (0..50).any(|x| (0..40).any(|y| out.get(x, y)[3] > 0));
    }
    assert!(shown);
}

/// Not a test of anything: prints how long a frame takes at 640 by 360, driven hard. Run it
/// with `cargo test --release -p lumap-vision arcs_frame_time -- --ignored --nocapture`.
#[test]
#[ignore = "a timing to read, not a check"]
fn arcs_frame_time() {
    let scale = 4.0;
    let mut big = fields(640, 360, RoomAnchors::default());
    let small = room();
    big.anchors = RoomAnchors {
        corners: small
            .anchors
            .corners
            .iter()
            .map(|c| corner(c.at[0] * scale, c.at[1] * scale))
            .collect(),
        ..RoomAnchors::default()
    };
    big.edge_dt = Field::from_fn(640, 360, |x, y| ((x % 97) as f32).min((y % 83) as f32));
    let mut arcs = RoomArcs::new(&big, 17);
    let mut out = Rgba::default();
    let drive = Drive {
        intensity: 1.0,
        audio: 1.0,
        trigger: 1.0,
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    let (mut total, mut worst) = (0.0f64, 0.0f64);
    let frames = 600;
    for _ in 0..frames {
        let from = std::time::Instant::now();
        arcs.render(&mut out, &big, &drive);
        let took = from.elapsed().as_secs_f64() * 1000.0;
        total += took;
        worst = worst.max(took);
    }
    println!(
        "Tesla arcs at 640x360: {:.2} ms a frame, {:.2} ms at worst",
        total / f64::from(frames),
        worst
    );
}

#[test]
fn a_room_with_nothing_named_falls_back_on_its_edges_then_a_ring() {
    let mut bare = fields(120, 60, RoomAnchors::default());
    let ring = RoomArcs::new(&bare, 1);
    assert_eq!(ring.nodes().len(), 6);
    assert!(connected(6, ring.links()));
    // An edge along row 30: points on it.
    bare.edge_dt = Field::from_fn(120, 60, |_, y| (y as f32 + 0.5 - 30.5).abs());
    bare.edge_grad = VecField {
        width: 120,
        height: 60,
        data: (0..60)
            .flat_map(|y| {
                let g = match y.cmp(&30) {
                    std::cmp::Ordering::Less => [0.0, -1.0],
                    std::cmp::Ordering::Greater => [0.0, 1.0],
                    std::cmp::Ordering::Equal => [0.0, 0.0],
                };
                std::iter::repeat_n(g, 120)
            })
            .collect(),
    };
    let edged = RoomArcs::new(&bare, 1);
    assert!(edged.nodes().len() >= 2);
    for p in edged.nodes() {
        assert!((p[1] - 30.5).abs() < 1.0, "{p:?} is on the edge");
    }
    assert!(connected(edged.nodes().len(), edged.links()));
    // An empty frame draws nothing and never panics.
    let mut none = RoomArcs::new(&RoomFields::default(), 1);
    let mut out = Rgba::default();
    none.render(&mut out, &RoomFields::default(), &Drive::default());
    assert!(out.data.is_empty());
    assert_eq!(none.glow(), 0.0);
}

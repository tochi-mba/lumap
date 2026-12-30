#![allow(clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_fx::nature::fixture::{clear_is_black, fields, lit};
use crate::room_fx::{AcousticRipples, Drive, Kintsugi, LightDrive, ShadowVines};

/// An 80 by 40 wall with one edge along row 20.
fn wall() -> RoomFields {
    let edges = Gray::from_fn(80, 40, |_, y| if y == 20 { 255 } else { 0 });
    fields((80, 40), Some(&edges), None, None, &[])
}

#[test]
fn edges_light_near_the_point_and_nowhere_else() {
    let f = RoomEdges::new(&wall());
    let mut out = Rgba::default();
    light::begin(&mut out, 80, 40);
    let gold = [1.0, 0.7, 0.2, 1.0];
    light_edges_near(&mut out, &f, [40.0, 16.0], gold, 20.0, 8.0);
    assert!(lit(&out) > 0 && clear_is_black(&out));
    assert!(out.get(40, 20)[3] > 100, "{:?}", out.get(40, 20));
    assert!(out.get(40, 20)[3] > out.get(50, 20)[3]);
    for y in 0..40u32 {
        for x in 0..80 {
            let far = (x as f32 + 0.5 - 40.0).hypot(y as f32 + 0.5 - 16.0) >= 20.0;
            if far || y.abs_diff(20) > 1 {
                assert_eq!(out.get(x, y), [0; 4], "{x}, {y}");
            }
        }
    }
    // Nothing for a point or a reach that is no number, or with no edge near.
    light::begin(&mut out, 80, 40);
    light_edges_near(&mut out, &f, [f32::NAN, 16.0], gold, 20.0, 8.0);
    light_edges_near(&mut out, &f, [40.0, 16.0], gold, f32::INFINITY, 8.0);
    light_edges_near(&mut out, &f, [40.0, 2.0], gold, 10.0, 8.0);
    light_edges_near(&mut out, &RoomEdges::default(), [1.0; 2], gold, 9.0, 8.0);
    assert_eq!(lit(&out), 0);
}

#[test]
fn an_afterglow_lasts_the_same_at_30_and_60_frames_a_second() {
    let run = |fps: u32| {
        let mut glow = Afterglow::new(4, 2);
        for frame in 0..fps * 2 {
            glow.fade(1.0 / fps as f32, 0.4);
            // Something shines on one pixel for the first second, and flashed on another.
            if frame < fps {
                glow.shine(1, 1, [0.8, 0.4, 0.0, 0.8]);
            }
            if frame == 0 {
                glow.shine(2, 0, [0.0, 1.0, 0.0, 1.0]);
            }
        }
        (glow.at(1, 1)[3], glow.at(2, 0)[1])
    };
    let (slow, fast) = (run(30), run(60));
    // The flash fades from its own frame on, so the two differ by 17 ms of a 0.4 s glow.
    assert!((slow.0 / fast.0 - 1.0).abs() < 0.06, "{slow:?} {fast:?}");
    assert!((slow.1 / fast.1 - 1.0).abs() < 0.06, "{slow:?} {fast:?}");
    assert!(slow.0 > 0.05 && slow.0 < 0.1, "a second on: {slow:?}");

    let mut glow = Afterglow::new(4, 2);
    glow.shine(9, 0, [1.0; 4]);
    glow.shine(0, 0, [f32::NAN; 4]);
    assert!(glow.warm.is_empty());
    glow.shine(0, 0, [1.0; 4]);
    glow.shine(0, 0, [0.5; 4]);
    assert_eq!(glow.warm, [0], "a pixel is kept once");
    glow.fade(f32::NAN, 0.4);
    assert_eq!(glow.at(0, 0), [1.0; 4]);
    let mut out = Rgba::default();
    light::begin(&mut out, 4, 2);
    glow.draw(&mut out);
    assert_eq!((out.get(0, 0), lit(&out)), ([255; 4], 1));
    glow.fade(10.0, 0.4);
    assert!(glow.warm.is_empty() && glow.at(0, 0) == [0.0; 4], "cold");
}

#[test]
fn the_curves_start_at_nothing_end_at_one_and_rise() {
    for curve in [ease_in, ease_out, ease_in_out, overshoot] {
        assert!(curve(0.0).abs() < 1e-5 && (curve(1.0) - 1.0).abs() < 1e-5);
        assert!(curve(-3.0).abs() < 1e-5 && curve(f32::NAN).abs() < 1e-5);
    }
    assert!(ease_in(0.5) < 0.5 && ease_out(0.5) > 0.5);
    assert!((ease_in_out(0.5) - 0.5).abs() < 1e-6);
    let most = (0..100)
        .map(|i| overshoot(i as f32 / 100.0))
        .fold(0.0, f32::max);
    assert!(most > 1.05 && most < 1.15, "{most}");
    assert_eq!(swell(-1.0, 0.1, 1.0), 0.0);
    assert_eq!(swell(f32::INFINITY, 0.1, 1.0), 0.0);
    assert!((swell(0.1, 0.1, 1.0) - 1.0).abs() < 1e-6);
    assert!((swell(1.1, 0.1, 1.0) - 0.368).abs() < 0.001);
}

/// When the moments of a minute come, with a beat every half second from `music` on.
fn minute(seed: u64, music: Option<f32>) -> Vec<f32> {
    let mut clock = BigMoments::new(seed, 8.0, 12.0);
    let mut out = Vec::new();
    for i in 0..60 * 30 {
        let t = i as f32 / 30.0;
        let beat = music.is_some_and(|m| t >= m && i % 15 == 0);
        if clock.step(1.0 / 30.0, if beat { 1.0 } else { 0.0 }) {
            assert_eq!(clock.since(), 0.0);
            out.push(t);
        }
    }
    out
}

#[test]
fn big_moments_keep_apart_and_land_on_the_bar() {
    let silent = minute(5, None);
    assert!((4..=7).contains(&silent.len()), "{silent:?}");
    assert!(silent
        .windows(2)
        .all(|p| (7.9..12.1).contains(&(p[1] - p[0]))));
    assert_eq!(silent, minute(5, None), "the same seed, the same moments");
    assert_ne!(silent, minute(6, None));
    let bars = minute(5, Some(0.0));
    assert!(bars.len() >= 4, "{bars:?}");
    for (i, t) in bars.iter().enumerate() {
        assert!((t % 2.0).abs() < 1e-3, "on a bar of two seconds: {t}");
        assert!(i == 0 || t - bars[i - 1] > 7.9, "{bars:?}");
    }
    // A clock that is no number stands still.
    let mut clock = BigMoments::new(1, f32::NAN, f32::NAN);
    assert!((0..100).all(|_| !clock.step(f32::NAN, 0.0)));
}

/// When the moments of `secs` seconds come, thirty frames a second, with the hit `hit` says.
fn moments(clock: &mut BigMoments, secs: usize, hit: impl Fn(usize) -> f32) -> Vec<usize> {
    (0..secs * 30)
        .filter(|&i| clock.step(1.0 / 30.0, hit(i)))
        .collect()
}

#[test]
fn a_called_moment_comes_on_its_frame_and_a_second_waits_for_the_first() {
    let call_at = |at: &'static [usize]| move |i| if at.contains(&i) { CALLED } else { 0.0 };
    // Long before the clock would bring one by itself, and the next is counted from it.
    let mut clock = BigMoments::new(5, 20.0, 20.0);
    assert_eq!(moments(&mut clock, 15, call_at(&[45])), [45]);
    let mut clock = BigMoments::new(5, 20.0, 20.0);
    let two = moments(&mut clock, 25, call_at(&[45]));
    assert!(two.len() == 2 && two[1].abs_diff(645) <= 1, "{two:?}");
    // Called again while it runs: one more, as soon as it is over, however often.
    let mut clock = BigMoments::new(5, 20.0, 20.0);
    let two = moments(&mut clock, 15, call_at(&[45, 60, 61, 90]));
    assert!(two.len() == 2 && two[1].abs_diff(135) <= 1, "{two:?}");
    // Held down for ten seconds it never comes faster than that.
    let mut clock = BigMoments::new(5, 20.0, 20.0);
    let held = moments(&mut clock, 10, |_| CALLED);
    assert_eq!(held.len(), 4, "{held:?}");
}

#[test]
fn a_call_is_no_beat_of_the_music_and_a_beat_is_no_call() {
    // The bars go on where they were: a call between two beats moves none of them.
    let music = |i: usize| if i.is_multiple_of(15) { 1.0 } else { 0.0 };
    let mut clock = BigMoments::new(5, 8.0, 8.0);
    let called = moments(&mut clock, 20, |i| if i == 100 { CALLED } else { music(i) });
    assert_eq!(called[0], 100);
    assert!(called[1..].iter().all(|i| i % 60 == 0), "{called:?}");
    let mut clock = BigMoments::new(5, 8.0, 8.0);
    let alone = moments(&mut clock, 7, music);
    assert!(alone.is_empty(), "a beat waits for the clock: {alone:?}");

    let calm = LightDrive::default();
    let loud = LightDrive {
        raw_beat: 1.0,
        audio: f32::INFINITY,
        ..calm
    };
    assert!(calm.hit() == 0.0 && loud.hit() <= 1.0);
    let pressed = LightDrive {
        raw_beat: CALLED,
        ..calm
    };
    assert!(pressed.hit() > 1.0);
    let (fields, people) = (wall(), Gray::new(8, 8));
    let quiet = Drive::quiet(&fields, &people, 1.0);
    let pressed = Drive {
        raw_beat: CALLED,
        ..quiet
    };
    assert_eq!((quiet.hit(), pressed.hit()), (0.0, CALLED));
}

/// What the app hands an effect on a beat at the default `audio_react` of 0.5: the raw beat,
/// and half of it as the size.
const HALF: f32 = 0.5;

#[test]
fn a_beat_blooms_the_vines_and_drops_on_the_tank_at_the_default_reactivity() {
    let people = Gray::new(80, 40);
    let f = wall();
    let quiet = Drive::quiet(&f, &people, 0.0);
    let beat = Drive {
        beat: HALF,
        raw_beat: 1.0,
        ..quiet
    };
    // The tank: the same water with and without the beat.
    let energy = |drive: &Drive<'_>| {
        let mut tank = AcousticRipples::new(&f, 3);
        tank.step(drive, 1.0 / 30.0);
        tank.energy_in([0.0, 0.0, 80.0, 40.0])
    };
    assert_eq!(energy(&quiet), 0.0);
    assert!(energy(&beat) > 0.0, "the beat's drop falls");
    // The vines: grown alike for three seconds, then one of them hears a beat.
    let grown = |raw_beat: f32| {
        let calm = Drive::quiet(&f, &people, 1.0);
        let mut vines = ShadowVines::new(&f, 11);
        for _ in 0..90 {
            vines.step(&calm, 1.0 / 30.0);
        }
        vines.step(&Drive { raw_beat, ..calm }, 1.0 / 30.0);
        let mut out = Rgba::default();
        vines.render(&mut out, [1.0; 4], &calm);
        out.data.iter().map(|v| u64::from(*v)).sum::<u64>()
    };
    assert!(grown(1.0) > grown(0.0), "a beat opens flowers");
}

#[test]
fn a_beat_starts_a_wave_of_gold_at_the_default_reactivity() {
    let f = wall();
    let run = |raw_beat: f32| {
        let mut gold = Kintsugi::new(&f, 4);
        let mut out = Rgba::default();
        let quiet = LightDrive {
            dt: 0.1,
            ..LightDrive::default()
        };
        for _ in 0..25 {
            gold.render(&mut out, &f, &quiet);
        }
        let before = gold.pours();
        let beat = LightDrive {
            audio: HALF * raw_beat,
            raw_beat,
            ..quiet
        };
        gold.render(&mut out, &f, &beat);
        (before, gold.pours())
    };
    let (before, after) = run(1.0);
    assert!(after >= before && after > 0, "{before} then {after}");
    let (before, after) = run(0.0);
    assert!(after <= before, "with no beat no new pour starts");
    // Not a number is no beat.
    let odd = LightDrive {
        raw_beat: f32::NAN,
        ..LightDrive::default()
    };
    assert_eq!(odd.hit(), 0.0);
}

#[test]
fn a_wave_lights_the_edges_at_its_front_and_no_others() {
    let edges = RoomEdges::new(&wall());
    let gold = [1.0, 0.7, 0.2, 1.0];
    let wave = |reach: f32, width: f32| {
        let mut out = Rgba::default();
        light::begin(&mut out, 80, 40);
        light_edges_passed(&mut out, &edges, [10.0, 20.5], gold, reach, width);
        out
    };
    let out = wave(40.0, 10.0);
    assert!(clear_is_black(&out));
    let front = out.get(48, 20)[3];
    assert!(front > 200 && front > out.get(42, 20)[3], "{front}");
    assert_eq!(out.get(52, 20), [0; 4], "not there yet");
    assert_eq!(out.get(25, 20), [0; 4], "gone by");
    assert_eq!(out.get(48, 10), [0; 4], "no edge there");
    for (reach, width) in [
        (0.0, 5.0),
        (9.0, 0.0),
        (f32::INFINITY, 5.0),
        (f32::NAN, 5.0),
    ] {
        assert_eq!(lit(&wave(reach, width)), 0, "{reach}, {width}");
    }
}

fn tv_occluder_fields() -> RoomFields {
    let edges = Gray::from_fn(80, 40, |x, y| {
        if y == 20 || ((25..=55).contains(&x) && (10..=30).contains(&y)) {
            255
        } else {
            0
        }
    });
    let unreached = Gray::from_fn(80, 40, |x, y| {
        if (25..=55).contains(&x) && (10..=30).contains(&y) {
            255
        } else {
            0
        }
    });
    let relief = crate::room_fields::Field::from_fn(80, 40, |x, y| {
        ((x as f32 / 80.0) * 0.7 + (y as f32 / 40.0) * 0.3).clamp(0.0, 1.0)
    });
    let mut tv = RoomFields::compute(&crate::room_fields::Layers {
        size: (80, 40),
        edges: &edges,
        off_wall: &relief,
        steps: &Gray::new(80, 40),
        unreached: &unreached,
        features: &[],
        photo: &Rgba::new(80, 40),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    tv.reach.fade = crate::room_fields::Field::from_fn(80, 40, |x, y| {
        if x == 0 || y == 0 || x == 79 || y == 39 {
            0.1
        } else {
            1.0
        }
    });
    tv
}

#[test]
fn room_edges_excludes_unreached_interior_and_border_while_keeping_rim() {
    let tv = tv_occluder_fields();
    let re = RoomEdges::new(&tv);
    let mut out = Rgba::default();
    light::begin(&mut out, 80, 40);
    // Wide wave passing over the whole frame so every retained edge pixel lights up.
    light_edges_passed(
        &mut out,
        &re,
        [40.0, 20.0],
        [1.0, 0.8, 0.4, 1.0],
        100.0,
        100.0,
    );
    // Strictly interior TV pixels are excluded.
    for y in 11..=29u32 {
        for x in 26..=54u32 {
            assert_eq!(out.get(x, y), [0; 4], "interior TV ({x}, {y}) was lit");
        }
    }
    // TV rim pixels stay lit.
    assert!(out.get(25, 20)[3] > 0, "left TV rim must remain");
    assert!(out.get(55, 20)[3] > 0, "right TV rim must remain");
    assert!(out.get(40, 10)[3] > 0, "top TV rim must remain");
    assert!(out.get(40, 30)[3] > 0, "bottom TV rim must remain");
    // Out-of-reach border pixels are excluded.
    assert_eq!(out.get(0, 20), [0; 4], "left border must be excluded");
    assert_eq!(out.get(79, 20), [0; 4], "right border must be excluded");
    assert_eq!(out.get(40, 0), [0; 4], "top border must be excluded");
    assert_eq!(out.get(40, 39), [0; 4], "bottom border must be excluded");
}

#[test]
fn kintsugi_fireflies_and_topography_do_not_bleed_into_unreached_tv() {
    let tv = tv_occluder_fields();
    let empty = Gray::new(80, 40);
    let assert_tv_dark = |name: &str, out: &Rgba| {
        for y in 11..=29u32 {
            for x in 26..=54u32 {
                assert_eq!(
                    out.get(x, y),
                    [0; 4],
                    "{name} bled into unreached TV at ({x}, {y}): {:?}",
                    out.get(x, y)
                );
            }
        }
    };

    let mut kin = Kintsugi::new(&tv, 7);
    let mut topo = crate::room_fx::Topography::new(&tv, 7);
    let mut flies = crate::room_fx::Fireflies::new(&tv, 7);
    let mut out = Rgba::new(80, 40);
    for i in 0..25u32 {
        let t = f64::from(i) / 30.0;
        let ld = LightDrive {
            color: [1.0, 0.85, 0.4, 1.0],
            intensity: 1.0,
            respect_clutter: true,
            dt: 1.0 / 30.0,
            t,
            ..LightDrive::default()
        };
        let nd = Drive::quiet(&tv, &empty, 1.0);
        kin.render(&mut out, &tv, &ld);
        assert_tv_dark("kintsugi", &out);
        topo.render(&mut out, &tv, &ld);
        assert_tv_dark("topography", &out);
        flies.step(&nd, 1.0 / 30.0);
        flies.render(&mut out, [1.0, 0.9, 0.4, 1.0], &nd);
        assert_tv_dark("fireflies", &out);
    }
}

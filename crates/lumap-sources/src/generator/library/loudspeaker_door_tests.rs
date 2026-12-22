//! Tests of the loudspeaker door ([`super`]).

use super::super::super::{render_live, render_sized};
use super::super::render_dialled;
use super::*;

const WHITE: [f32; 4] = [1.0; 4];
/// A door, a wide front and a square, as a show draws them.
const SHAPES: [(u32, u32); 3] = [(181, 362), (341, 192), (256, 256)];

fn pulse(level: f32, bass: f32, beat_hit: f32) -> AudioPulse {
    AudioPulse {
        env: level,
        bass,
        beat_phase: 0.0,
        beat_hit,
    }
}

/// What is left of a beat when its thump is furthest out.
fn thump() -> f32 {
    (-OUT / BEAT_TAU).exp() as f32
}

/// How much light a pixel gives, 0 to 1 (WCAG's relative luminance).
fn light(p: [u8; 4]) -> f64 {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])
}

/// The pixels of `f` nearer the middle of `s` than `share` of its size.
fn inside(f: &Frame, s: Speaker, share: f64) -> Vec<[u8; 4]> {
    let c = Canvas::new(f.width, f.height);
    let mut found = Vec::new();
    for y in 0..f.height {
        for x in 0..f.width {
            let (u, v) = c.uv(x, y);
            let (px, py) = c.sq(u, v);
            if (px - s.at.0).hypot(py - s.at.1) < share * s.r {
                found.push(f.pixel(i64::from(x), i64::from(y)));
            }
        }
    }
    found
}

#[test]
fn the_shape_of_the_place_picks_the_cabinet() {
    for ((w, h), count) in [
        ((181, 362), 3),
        ((128, 512), 3),
        ((341, 192), 2),
        ((512, 128), 2),
        ((256, 256), 1),
        ((240, 200), 1),
    ] {
        let c = Canvas::new(w, h);
        let all = speakers(&c);
        assert_eq!(all.len(), count, "{w}x{h}");
        assert!(all.iter().any(|s| s.big));
        let tied = ribbons(&all);
        assert_eq!(tied.len(), 2, "{w}x{h}");
        assert!(tied[0].side < 0.0 && tied[1].side > 0.0);
        assert!(tied[0].at.0 < tied[1].at.0);
        for (i, s) in all.iter().enumerate() {
            let room = ROOM * s.r - 1e-9;
            assert!(s.at.0.abs() + room <= 0.5 * c.ax, "{w}x{h}: {s:?}");
            assert!(s.at.1.abs() + room <= 0.5 * c.ay, "{w}x{h}: {s:?}");
            for other in &all[i + 1..] {
                let apart = (s.at.0 - other.at.0).hypot(s.at.1 - other.at.1);
                assert!(apart >= RING * (s.r + other.r), "{w}x{h}: they overlap");
            }
        }
    }
}

#[test]
fn a_thump_moves_the_light_of_a_cone_and_does_not_change_how_much_there_is() {
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        let rest = cabinet(1.0, c, WHITE, pulse(0.0, 0.0, 0.0), 1.0);
        let out = cabinet(1.0, c, WHITE, pulse(1.0, 1.0, thump()), 1.0);
        for s in speakers(&c) {
            let (a, b) = (inside(&rest, s, PAPER), inside(&out, s, PAPER));
            let mean = |of: &dyn Fn([u8; 4]) -> f64, all: &[[u8; 4]]| {
                all.iter().map(|p| of(*p)).sum::<f64>() / all.len() as f64
            };
            let bytes = |p: [u8; 4]| p[..3].iter().map(|v| f64::from(*v)).sum::<f64>();
            for (what, of) in [
                ("bytes", &bytes as &dyn Fn([u8; 4]) -> f64),
                ("light", &light as &dyn Fn([u8; 4]) -> f64),
            ] {
                let (before, after) = (mean(of, &a), mean(of, &b));
                assert!(
                    (after / before - 1.0).abs() < 0.05,
                    "{w}x{h}, {what}: {before:.4} at rest, {after:.4} pushed"
                );
            }
            let moved = a.iter().zip(&b).filter(|(p, q)| p[0].abs_diff(q[0]) > 5);
            assert!(moved.count() * 4 > a.len(), "{w}x{h}: the shading moves");
        }
    }
}

/// How far from the middle the crease round the dome is, as a share of the cone's size: the
/// darkest place on the line across the light, where the lit side and the dark one meet.
fn crease(bass: f32, travel: f64) -> f64 {
    let c = Canvas::new(512, 512);
    let hit = if bass > 0.0 { thump() } else { 0.0 };
    let f = cabinet(1.0, c, WHITE, pulse(0.0, bass, hit), travel);
    let steps = |share: f64| (share * BIGGEST * 512.0 / std::f64::consts::SQRT_2) as i64;
    let darkest = (steps(0.2)..steps(0.5))
        .min_by_key(|k| {
            let p = f.pixel(256 + k, 255 - k);
            p[..3].iter().map(|v| u32::from(*v)).sum::<u32>()
        })
        .unwrap();
    (darkest as f64 + 0.5) * std::f64::consts::SQRT_2 / 512.0 / BIGGEST
}

#[test]
fn the_dome_comes_out_with_the_bass_as_far_as_the_cones_are_let() {
    let rest = crease(0.0, 1.0);
    assert!((rest - DOME).abs() < 0.02, "{rest}");
    let out = crease(1.0, 1.0);
    assert!((out - DOME - DOME_GROWS).abs() < 0.02, "{out}");
    let some = crease(1.0, travel(None));
    assert!(some > rest + 0.03 && some < out - 0.02, "{some}");
    assert_eq!(crease(1.0, 0.0), rest, "let nowhere, they stay");
}

#[test]
fn no_place_changes_by_a_tenth_of_full_light_whatever_the_music_does() {
    // A tenth is the least that counts as a flash (`flash_tests.rs`), so with every place kept
    // under it no tempo can make one.
    for (w, h) in SHAPES {
        let mut low = vec![1.0_f64; (w * h) as usize];
        let mut high = vec![0.0_f64; (w * h) as usize];
        for step in 0..=10_u8 {
            let push = f32::from(step) / 10.0;
            // The bass from none to all, without a beat and with one furthest out, and a beat
            // from its start to its end: between them every push there is.
            for (bass, hit) in [(push, 0.0), (push, thump()), (0.0, push), (1.0, push)] {
                let c = Canvas::new(w, h);
                let f = cabinet(2.0, c, WHITE, pulse(push, bass, hit), 1.0);
                for (i, p) in f.rgba.chunks_exact(4).enumerate() {
                    let l = light([p[0], p[1], p[2], p[3]]);
                    low[i] = low[i].min(l);
                    high[i] = high[i].max(l);
                }
            }
        }
        let most = low.iter().zip(&high).map(|(a, b)| b - a);
        let most = most.fold(0.0, f64::max);
        assert!(most < 0.1, "{w}x{h}: a place changes by {most:.3}");
        assert!(most > 0.05, "{w}x{h}: and it does move, {most:.3}");
    }
}

#[test]
fn a_beat_is_an_eased_swell_and_never_a_step() {
    // Three beats a second at 60 frames a second: what is left of a beat jumps to 1 on each,
    // and the swell goes on from rest.
    let mut before = 0.0;
    let mut furthest = 0.0_f64;
    for i in 0..120_u32 {
        let hit = (-f64::from(i % 20) / 60.0 / BEAT_TAU).exp();
        let now = swell(hit);
        assert!((0.0..=1.0).contains(&now));
        assert!((now - before).abs() < 0.3, "frame {i}: {before} to {now}");
        furthest = furthest.max(now);
        before = now;
    }
    assert!(furthest > 0.99, "it does come out: {furthest}");
    assert_eq!(swell(0.0), 0.0, "no beat, no push");
    // The outside music's ear, hurrying 180 beats a minute by its most (18 %), beats a little
    // sooner than that: next to nothing is cut off.
    let hurried = swell((-1.0_f64 / 3.0 / 1.18 / BEAT_TAU).exp());
    assert!(hurried < 0.05, "cut off at {hurried}");
    // So the picture is the same just before a beat and on it, and the bare level, which
    // jumps with every sound, moves nothing.
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        let at = |level, hit| cabinet(2.0, c, WHITE, pulse(level, 0.5, hit), 1.0);
        let rest = at(0.5, 0.0);
        let old = (-1.0_f64 / 3.0 / BEAT_TAU).exp() as f32;
        assert_eq!(at(0.5, old), rest, "{w}x{h}: a third of a second on");
        assert_eq!(at(0.5, 1.0), rest, "{w}x{h}: on the beat");
        assert_eq!(at(1.0, 0.0), rest, "{w}x{h}: a loud moment");
        assert_ne!(at(0.5, thump()), rest, "{w}x{h}: and it does thump");
    }
}

#[test]
fn the_dial_sets_how_far_the_cones_move_and_starts_where_the_look_does() {
    let kind = GeneratorKind::LoudspeakerDoor;
    let dial = kind.dial().unwrap();
    assert_eq!(dial.label, "How far the cones move");
    let song = pulse(0.7, 0.8, thump());
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        let set = |at: f32| render_dialled(kind, 2.5, c, WHITE, song, Some(at)).unwrap();
        let usual = render_live(kind, 2.5, WHITE, w, h, song);
        assert_eq!(set(dial.default), usual, "{w}x{h}");
        assert_ne!(set(0.0), usual, "{w}x{h}: held still");
        assert_ne!(set(1.0), usual, "{w}x{h}: as far as they go");
    }
    let c = Canvas::new(64, 64);
    let other = render_dialled(GeneratorKind::Plasma, 2.5, c, WHITE, song, Some(0.5));
    assert!(other.is_none(), "another look's dial is not drawn here");
}

#[test]
fn it_is_never_white_and_black_round_the_speakers() {
    for (w, h) in SHAPES {
        for p in [
            AudioPulse::QUIET,
            pulse(0.6, 0.5, 0.0),
            pulse(1.0, 1.0, thump()),
        ] {
            let f = render_live(GeneratorKind::LoudspeakerDoor, 3.0, WHITE, w, h, p);
            let brightest = f.rgba.chunks_exact(4).map(|p| p[0].max(p[1]).max(p[2]));
            let brightest = brightest.max().unwrap();
            assert!((120..=200).contains(&brightest), "{w}x{h}: {brightest}");
            let black = |p: &[u8]| p[..3] == [0, 0, 0];
            let dark = f.rgba.chunks_exact(4).filter(|p| black(p)).count();
            let share = dark as f64 / f64::from(w * h);
            assert!(share > 0.3, "{w}x{h}: {share:.2} of it is black");
            let (w, h) = (i64::from(w), i64::from(h));
            let edge = (0..w)
                .flat_map(|x| [(x, 0), (x, h - 1)])
                .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
            for (x, y) in edge {
                assert!(black(&f.pixel(x, y)), "{w}x{h}: {x},{y} at the edge");
            }
        }
    }
}

#[test]
fn it_draws_at_any_size_and_the_same_picture_for_the_same_music() {
    let beat = pulse(0.7, 0.5, thump());
    for (w, h) in [(960, 540), (270, 480), (300, 300), (32, 32), (7, 3), (2, 2)] {
        let draw = || render_live(GeneratorKind::LoudspeakerDoor, 4.2, WHITE, w, h, beat);
        let f = draw();
        assert_eq!((f.width, f.height), (w, h));
        assert!(f.is_consistent());
        assert!(
            f.rgba.chunks_exact(4).any(|p| p[0] > 40),
            "{w}x{h} is unlit"
        );
        assert_eq!(f, draw(), "{w}x{h}");
    }
}

#[test]
fn the_ribbons_hang_in_silence_and_blow_outwards_on_a_beat() {
    let c = Canvas::new(256, 256);
    let tied = ribbons(&speakers(&c));
    for r in tied {
        // How far out the loose end is: the middle of what the ribbon covers near its end.
        let end = |blow: f64| {
            let long = RIBBON_LONG * r.r;
            let (mut sum, mut weight) = (0.0, 0.0);
            for i in -100..=100 {
                let angle = f64::from(i) * 0.015;
                let (out, down) = (0.9 * long * angle.sin(), 0.9 * long * angle.cos());
                let k = ribbon_at(r, r.side * out, down, blow, 3.0, c.px);
                sum += k * out;
                weight += k;
            }
            assert!(weight > 0.0);
            sum / weight / long
        };
        assert!(end(0.0).abs() < 0.2, "it hangs: {}", end(0.0));
        assert!(end(1.0) > end(0.0) + 0.5, "it blows out: {}", end(1.0));
    }
}

#[test]
fn in_silence_one_cone_gives_one_small_eased_jump_every_few_minutes() {
    let count = 3;
    let mut jumps = 0;
    let mut before = 0.0;
    for i in 0..60_000 {
        let (which, push) = jolt(f64::from(i) * 0.01, count);
        assert!(which < count);
        assert!((0.0..=0.5).contains(&push));
        assert!((push - before).abs() < 0.06, "eased, at {i}");
        if before == 0.0 && push > 0.0 {
            jumps += 1;
        }
        before = push;
    }
    assert_eq!(jumps, 4, "one in each stretch of ten minutes");
    // It is seen, and only while nothing plays.
    let c = Canvas::new(128, 128);
    let at = (0..15_000)
        .map(|i| f64::from(i) * 0.01)
        .max_by(|a, b| jolt(*a, 1).1.total_cmp(&jolt(*b, 1).1))
        .unwrap();
    let s = speakers(&c)[0];
    let cone = |t: f64, p: AudioPulse| inside(&cabinet(t, c, WHITE, p, 1.0), s, PAPER);
    assert_ne!(
        cone(at, AudioPulse::QUIET),
        cone(at - 5.0, AudioPulse::QUIET)
    );
    let song = pulse(0.5, 0.5, 0.0);
    assert_eq!(cone(at, song), cone(at - 5.0, song));
}

#[test]
fn silence_is_a_lamp_and_cones_at_rest_never_black() {
    let c = Canvas::new(256, 256);
    let f = render_sized(GeneratorKind::LoudspeakerDoor, 0.0, WHITE, 256, 256);
    let s = speakers(&c)[0];
    let x = ((s.at.0 + 1.08 * s.r + 0.5) * 256.0) as i64;
    let y = ((s.at.1 - 1.08 * s.r + 0.5) * 256.0) as i64;
    let lamp = f.pixel(x, y);
    assert!(lamp[0] > 110 && lamp[0] > lamp[2], "{lamp:?}");
    assert!(inside(&f, s, 0.8).iter().all(|p| p[0] > 40));
}

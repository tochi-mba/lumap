//! The door that goes soft: even before and after a press, fingertips before the palm, never
//! bright and never flickering, on the beat of a song that holds it.

use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::{FrameSource, SongPlace};
use lumap_core::project::GeneratorKind;

const KIND: GeneratorKind = GeneratorKind::HandInTheDoor;
const WHITE: [f32; 4] = [1.0; 4];
/// When the palm is fullest in a round.
const FULLEST: f64 = START + 0.5 * TAKES;

/// Where point `(x, y)` of the hand, in centimetres, is on the square of cloth, `0..1`.
fn on_cloth(x: f64, y: f64) -> (f64, f64) {
    (0.5 + x / WIDE, 0.5 - (y - LOW) / WIDE)
}

fn at(t: f64, w: u32, h: u32) -> Frame {
    render_sized(KIND, t, WHITE, w, h)
}

fn reds(f: &Frame) -> Vec<u8> {
    f.rgba.chunks_exact(4).map(|p| p[0]).collect()
}

/// How many pixels are plainly not the flat door's.
fn touched(f: &Frame) -> usize {
    let flat = DOOR * 255.0;
    reds(f)
        .iter()
        .filter(|v| (f64::from(**v) - flat).abs() > 6.0)
        .count()
}

/// The darkest and the brightest pixel.
fn ends(f: &Frame) -> (u8, u8) {
    let reds = reds(f);
    (
        reds.iter().copied().min().unwrap(),
        reds.iter().copied().max().unwrap(),
    )
}

#[test]
fn the_door_is_perfectly_even_before_and_after_a_press() {
    let door = at(0.0, 181, 362);
    // One brightness all over: the dither is a single step between two bytes.
    let (dark, bright) = ends(&door);
    assert!(bright - dark <= 1, "{dark} to {bright}");
    assert!((127..=128).contains(&dark));
    for t in [
        START,
        START + TAKES,
        12.0,
        20.0,
        29.99,
        ROUND,
        ROUND + START,
    ] {
        assert_eq!(at(t, 181, 362), door, "{t} s");
    }
    assert_ne!(at(FULLEST, 181, 362), door);
}

#[test]
fn the_fingertips_show_first_then_the_palm_and_then_it_is_gone() {
    let cloth = |gone: f64| Cloth::get().pushed(out(gone));
    // How far the cloth stands out over a point of the hand, in centimetres.
    let stands = |map: &[f32], (x, y): (f64, f64)| {
        let (u, v) = on_cloth(x, y);
        sample(map, u, v) * WIDE
    };
    let palm = (0.0, 0.0);
    let early = cloth(0.2);
    for finger in &HAND[..5] {
        let tip = stands(&early, finger.b);
        assert!(tip > 0.3, "{:?} stands {tip} cm out", finger.b);
        // A dent, not a finger: half way down it the cloth still lies flat.
        let half = (
            f64::midpoint(finger.a.0, finger.b.0),
            f64::midpoint(finger.a.1, finger.b.1),
        );
        let half = stands(&early, half);
        assert!(half < 0.15, "{half} cm half way down");
    }
    assert!(stands(&early, palm) < 0.05, "no palm yet");
    let full = cloth(0.5);
    assert!(
        stands(&full, palm) > 1.2,
        "the palm: {}",
        stands(&full, palm)
    );
    // A few centimetres at the most, the tips still furthest out.
    let most = full.iter().copied().fold(0.0_f32, f32::max);
    assert!((2.5..4.0).contains(&(f64::from(most) * WIDE)), "{most}");
    assert!(stands(&full, HAND[1].b) > stands(&full, palm));
    assert!(cloth(1.0).iter().all(|h| *h == 0.0));

    // And on the door: a little of it, then a good part of it, then the little again, then none.
    let strip: Vec<usize> = [0.0, 0.2, 0.5, 0.9, 1.0]
        .iter()
        .map(|gone| touched(&at(START + gone * TAKES, 181, 362)))
        .collect();
    assert_eq!((strip[0], strip[4]), (0, 0), "{strip:?}");
    assert!(strip[1] > 200 && strip[3] > 100, "{strip:?}");
    assert!(
        strip[2] > 4 * strip[1] && strip[2] > 4 * strip[3],
        "{strip:?}"
    );
}

#[test]
fn a_press_is_eased_and_the_palm_is_fullest_half_way() {
    assert_eq!((out(0.0), out(1.0)), (0.0, 0.0));
    assert_eq!((out(-3.0), out(7.0)), (0.0, 0.0));
    assert!((out(0.5) - 1.0).abs() < 1e-12);
    let mut before = out(0.0);
    for i in 1..=360 {
        // A sixtieth of a second at a time: never far, so nothing appears or is cut away.
        let now = out(f64::from(i) / 360.0);
        assert!((now - before).abs() < 0.015, "{before} to {now} at {i}");
        before = now;
    }
    let mut last = at(START, 64, 64);
    for i in 1..=360 {
        let next = at(START + f64::from(i) / 60.0, 64, 64);
        let step = reds(&last)
            .iter()
            .zip(reds(&next))
            .map(|(a, b)| a.abs_diff(b))
            .max()
            .unwrap();
        assert!(step <= 8, "a pixel moves {step} of 255 in one frame, {i}");
        last = next;
    }
}

#[test]
fn it_is_never_white_and_a_press_hardly_changes_the_light() {
    let loud = AudioPulse {
        env: 1.0,
        bass: 1.0,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };
    for pulse in [AudioPulse::QUIET, loud] {
        for i in 0..28 {
            let f = render_live(KIND, f64::from(i) * 0.25, WHITE, 181, 362, pulse);
            let (dark, bright) = ends(&f);
            assert!(bright <= 164, "{bright} of 255 at {i}");
            assert!(dark > 20, "no hole in the door: {dark} at {i}");
            let sum: u64 = reds(&f).iter().map(|v| u64::from(*v)).sum();
            let mean = sum as f64 / f64::from(f.width * f.height);
            assert!((120.0..=130.0).contains(&mean), "{mean} at {i}");
        }
    }
}

/// How much light a red byte of a white picture gives, 0 to 1.
fn light(byte: u8) -> f64 {
    let v = f64::from(byte) / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// The most times any one pixel gets brighter in any one second of `seconds`, drawn sixty
/// times a second: a rise is a twentieth of full light up from its last dip, half of what
/// counts as a flash.
fn worst_rises(seconds: usize, mut draw: impl FnMut(f64) -> Frame) -> usize {
    const RATE: usize = 60;
    const STEP: f64 = 0.05;
    let shots: Vec<Vec<f64>> = (0..seconds * RATE)
        .map(|i| {
            let f = draw(i as f64 / RATE as f64);
            reds(&f).into_iter().map(light).collect()
        })
        .collect();
    let mut worst = 0;
    for pixel in 0..shots[0].len() {
        let (mut turn, mut rising) = (shots[0][pixel], false);
        let mut rises: Vec<usize> = Vec::new();
        for (i, shot) in shots.iter().enumerate() {
            let v = shot[pixel];
            if rising {
                turn = turn.max(v);
                if turn - v >= STEP {
                    (rising, turn) = (false, v);
                }
            } else {
                turn = turn.min(v);
                if v - turn >= STEP {
                    (rising, turn) = (true, v);
                    rises.push(i);
                }
            }
        }
        for from in &rises {
            let n = rises.iter().filter(|i| (*from..from + RATE).contains(i));
            worst = worst.max(n.count());
        }
    }
    worst
}

#[test]
fn no_place_brightens_more_than_three_times_a_second_at_any_speed_or_song() {
    for speed in [1.0, 4.0, 10.0, -10.0] {
        let n = worst_rises(7, |t| at(t * speed, 40, 40));
        assert!((1..=3).contains(&n), "{n} rises a second at speed {speed}");
    }
    // Music that jumps from nothing to all of it and back at every frame.
    let mut bass = 0.0;
    let n = worst_rises(7, |t| {
        bass = 1.0 - bass;
        let pulse = AudioPulse {
            env: 1.0,
            bass,
            beat_phase: 0.0,
            beat_hit: bass,
        };
        render_live(KIND, t * 10.0, WHITE, 40, 40, pulse)
    });
    assert!((1..=3).contains(&n), "{n} rises a second with wild music");
    // Held to a fast song by the shortest round anybody can ask for.
    assert!(KIND.cycle().unwrap().1 >= KIND.fewest_beats_per_cycle());
    assert!(KIND.fewest_beats_per_cycle() >= 8.0);
    let mut held = GeneratorSource::new(KIND, 1.0, WHITE).with_beats_per_cycle(Some(0.25));
    held.size = (40, 40);
    let n = worst_rises(6, |t| {
        held.set_song_place(Some(SongPlace {
            beats: t * 4.0,
            bpm: 240.0,
        }));
        (*held.frame(t).unwrap()).clone()
    });
    assert!((1..=3).contains(&n), "{n} rises a second, held to a song");
}

#[test]
fn the_palm_lands_on_the_beat_of_a_song_that_holds_it() {
    let (seconds, beats) = KIND.cycle().unwrap();
    assert_eq!(seconds, ROUND);
    let mut held = GeneratorSource::new(KIND, 1.0, WHITE).with_beats_per_cycle(Some(beats));
    // The start of the song's third bar, whatever its tempo and wherever lumap's clock is.
    held.set_song_place(Some(SongPlace {
        beats: 8.0,
        bpm: 97.0,
    }));
    assert_eq!(*held.frame(500.0).unwrap(), at(FULLEST, 256, 256));
}

#[test]
fn a_beat_moves_nothing_and_full_music_presses_a_little_deeper() {
    let heard = |bass: f32, beat_hit: f32| {
        let pulse = AudioPulse {
            env: 0.8,
            bass,
            beat_phase: 0.2,
            beat_hit,
        };
        render_live(KIND, FULLEST, WHITE, 128, 128, pulse)
    };
    assert_eq!(heard(0.6, 1.0), heard(0.6, 0.0), "a beat is no flash");
    assert_eq!(heard(0.0, 1.0), at(FULLEST, 128, 128));
    let (soft, full) = (heard(0.0, 0.0), heard(1.0, 0.0));
    assert_ne!(soft, full);
    let most = reds(&soft)
        .iter()
        .zip(reds(&full))
        .map(|(a, b)| (light(*a) - light(b)).abs())
        .fold(0.0, f64::max);
    assert!(most < 0.1, "all of the music at once is no flash: {most}");
}

#[test]
fn every_press_is_in_another_place_and_the_whole_hand_stays_on_the_door() {
    let door = Canvas::new(181, 362);
    let place = |nth: i64| Press { nth, out: 1.0 }.place(&door);
    assert_eq!(place(0), (0.0, 0.0), "the first in the middle");
    for nth in -20..200 {
        let (x, y) = place(nth);
        assert!(x.abs() <= 0.5 * door.ax - KEEP_IN + 1e-9);
        assert!(y.abs() <= 0.5 * door.ay - KEEP_IN + 1e-9);
        let (nx, ny) = place(nth + 1);
        assert!((nx - x).hypot(ny - y) > 0.3, "{nth} and the next");
    }
    // At its fullest the picture's top and bottom rows are still as good as the flat door.
    for (w, h) in [(181, 362), (256, 256), (362, 181)] {
        for nth in 0..6 {
            let f = at(f64::from(nth) * ROUND + FULLEST, w, h);
            for x in 0..w {
                for y in [0, h - 1] {
                    let v = f.pixel(i64::from(x), i64::from(y))[0];
                    assert!((117..=139).contains(&v), "{v} at {x},{y}, press {nth}");
                }
            }
        }
    }
}

#[test]
fn it_draws_the_same_twice_at_any_shape_in_its_tint() {
    for (w, h) in [(2, 2), (40, 160), (160, 40), (96, 96), (341, 192)] {
        let f = at(FULLEST, w, h);
        assert_eq!((f.width, f.height), (w, h));
        assert_eq!(f, at(FULLEST, w, h));
        if w.min(h) >= 40 {
            assert!(touched(&f) > 100, "a hand at {w}x{h}");
        }
    }
    let tinted = render_sized(KIND, FULLEST, [0.0, 1.0, 0.0, 0.5], 48, 48);
    assert!(tinted
        .rgba
        .chunks_exact(4)
        .all(|p| p[0] == 0 && p[1] > 0 && p[2] == 0 && p[3] == 128));
}

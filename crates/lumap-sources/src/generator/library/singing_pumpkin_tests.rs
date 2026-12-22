//! Tests of the singing pumpkin ([`super`]).

use super::super::super::{render_live, render_sized};
use super::*;
use lumap_core::project::GeneratorKind;

const WHITE: [f32; 4] = [1.0; 4];
const KIND: GeneratorKind = GeneratorKind::SingingPumpkin;

/// Music whose last bar was `bass` loud, `hit` of a beat still sounding.
fn music(bass: f32, hit: f32) -> AudioPulse {
    AudioPulse {
        env: bass,
        bass,
        beat_phase: 0.0,
        beat_hit: hit,
    }
}

/// How many pixels below the nose of a lone pumpkin are lit by the candle: its mouth.
fn mouth_pixels(f: &Frame) -> usize {
    let from = (f.width * (f.height * 6 / 10) * 4) as usize;
    f.rgba[from..]
        .chunks_exact(4)
        .filter(|p| p[1] > 120)
        .count()
}

fn black_share(f: &Frame) -> f64 {
    let black = f
        .rgba
        .chunks_exact(4)
        .filter(|p| p[..3] == [0, 0, 0])
        .count();
    black as f64 / f64::from(f.width * f.height)
}

/// How much light the picture gives in each of eight by eight places, 0 to 1 (WCAG's relative
/// luminance), as `flash_tests.rs` measures it.
fn places(f: &Frame) -> Vec<f64> {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let mut lit = vec![0.0; 64];
    for y in 0..32 {
        for x in 0..32 {
            let at = |i: u32, size: u32| i64::from(i * size / 32);
            let p = f.pixel(at(x, f.width), at(y, f.height));
            let light = 0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2]);
            lit[(y / 4 * 8 + x / 4) as usize] += light / 16.0;
        }
    }
    lit
}

/// The most times `lit` rises by `least` or more in any stretch of `window` readings.
fn most_rises(lit: &[f64], least: f64, window: usize) -> usize {
    let (mut low, mut high, mut rising) = (lit[0], lit[0], false);
    let mut rises: Vec<usize> = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        if rising {
            high = high.max(v);
            if high - v >= least {
                (rising, low) = (false, v);
            }
        } else {
            low = low.min(v);
            if v - low >= least {
                (rising, high) = (true, v);
                rises.push(i);
            }
        }
    }
    let within = |from: &usize| {
        rises
            .iter()
            .filter(|&&i| (*from..from + window).contains(&i))
            .count()
    };
    rises.iter().map(within).max().unwrap_or(0)
}

#[test]
fn the_mouth_is_shut_in_silence_and_wide_at_full_level() {
    let shut = mouth_pixels(&render_sized(KIND, 1.0, WHITE, 256, 256));
    let hum = mouth_pixels(&render_live(KIND, 1.0, WHITE, 256, 256, music(0.05, 1.0)));
    let between = mouth_pixels(&render_live(KIND, 1.0, WHITE, 256, 256, music(0.8, 0.0)));
    let wide = mouth_pixels(&render_live(KIND, 1.0, WHITE, 256, 256, music(1.0, 1.0)));
    assert!(shut > 100, "it grins in silence: {shut}");
    assert!(shut <= hum && hum < between && between < wide);
    assert!(wide * 2 > shut * 5, "{wide} wide, {shut} shut");

    let c = Canvas::new(256, 256);
    let alone = patch(&c);
    assert_eq!(face(1.0, 0, &alone, AudioPulse::QUIET).open, 0.0);
    assert_eq!(face(1.0, 0, &alone, music(1.0, 1.0)).open, 1.0);
    // Louder at this moment alone, as a drum is, moves nothing: the light would flicker.
    let drum = AudioPulse {
        env: 1.0,
        ..music(0.5, 0.2)
    };
    assert_eq!(
        face(1.0, 0, &alone, drum),
        face(1.0, 0, &alone, music(0.5, 0.2))
    );
}

#[test]
fn the_eyebrows_jump_on_the_beat_and_a_loud_passage_shuts_the_eyes() {
    let alone = patch(&Canvas::new(256, 256));
    let at = |pulse| face(1.0, 0, &alone, pulse);
    assert_eq!(at(AudioPulse::QUIET).lift, 0.0);
    assert_eq!(at(music(0.6, 0.0)).lift, 0.0);
    assert!(at(music(0.6, 1.0)).lift > 0.99);
    assert_eq!(at(music(0.6, 0.0)).lids, [1.0; 2]);
    assert_eq!(at(music(1.0, 0.0)).lids, [0.0; 2]);
}

#[test]
fn it_pulls_a_face_every_half_minute_and_forgets_the_words_when_it_sings() {
    let alone = patch(&Canvas::new(256, 256));
    let quiet = |t: f64| face(t, 0, &alone, AudioPulse::QUIET);
    let grin = quiet(1.0);
    for t in [0.0, 14.0, 18.0, 29.99, 30.0, 44.0, 59.99, 60.0] {
        assert_eq!(quiet(t), grin, "a grin at {t} s");
    }
    assert_eq!(quiet(16.0).lids, [1.0, 0.0], "a wink");
    assert_eq!(quiet(46.0).round, 1.0, "then an oh");
    assert!(quiet(46.0).open > 0.4);
    assert_eq!(quiet(76.0).lids, [1.0, 0.0], "and a wink again");
    // Singing, it looks left, then right, and hums.
    let song = music(0.7, 1.0);
    assert!(face(15.0, 0, &alone, song).look < -0.9);
    assert!(face(17.0, 0, &alone, song).look > 0.9);
    assert!(face(15.0, 0, &alone, song).open < 0.2);
    assert!(face(13.0, 0, &alone, song).open > 0.9);
}

#[test]
fn three_on_a_shelf_take_turns_of_four_beats_and_are_stacked_on_a_door() {
    // One turn is one cycle, which lasts four beats of a song the look keeps the beat of.
    assert_eq!(KIND.cycle(), Some((TURN, 4.0)));
    let shelf = patch(&Canvas::new(440, 130));
    let door = patch(&Canvas::new(160, 400));
    let song = music(0.7, 1.0);
    for three in [&shelf, &door] {
        assert_eq!(three.len(), 3);
        for (t, singer) in [(1.0, 0), (3.0, 1), (5.0, 2), (7.0, 0), (-1.0, 2)] {
            for i in 0..3 {
                let open = face(t, i, three, song).open;
                assert_eq!(open > 0.9, i == singer, "{i} at {t} s: {open}");
                assert!(open > 0.0 && (i == singer || open < 0.2), "the rest hum");
            }
        }
        // No mouth is open where one turn ends and the next begins.
        for i in 0..3 {
            assert!(face(2.0, i, three, song).open < 0.2);
            assert!(face(2.0 - 1e-6, i, three, song).open < 0.2);
        }
    }
    // Along a shelf they watch whoever sings; in a stack nobody is to one side.
    assert!(face(3.0, 0, &shelf, song).look > 0.9);
    assert!(face(3.0, 2, &shelf, song).look < -0.9);
    assert_eq!(face(3.0, 0, &door, song).look, 0.0);
    // Three sizes, side by side with a gap, or one above the other.
    for (a, b) in [(0, 1), (1, 2)] {
        assert!(shelf[b].x - shelf[a].x > shelf[a].r + shelf[b].r);
        assert!(door[a].y > door[b].y && door[a].r > door[b].r);
    }
    assert_eq!(patch(&Canvas::new(96, 54)).len(), 1, "one on a tile");
}

#[test]
fn it_stands_whole_in_true_black_at_any_shape_and_draws_the_same_twice() {
    for (w, h) in [(256, 256), (341, 192), (440, 130), (160, 400), (96, 54)] {
        for pulse in [AudioPulse::QUIET, music(0.8, 0.8)] {
            for t in [0.0, 5.3, 16.0] {
                let f = render_live(KIND, t, WHITE, w, h, pulse);
                assert_eq!((f.width, f.height), (w, h));
                assert_eq!(f, render_live(KIND, t, WHITE, w, h, pulse));
                let black = |x, y| f.pixel(x, y)[..3] == [0, 0, 0];
                let (right, foot) = (i64::from(w) - 1, i64::from(h) - 1);
                assert!((0..=right).all(|x| black(x, 0) && black(x, foot)));
                assert!((0..=foot).all(|y| black(0, y) && black(right, y)));
                let share = black_share(&f);
                assert!((0.4..0.85).contains(&share), "{share} at {w}x{h}, {t} s");
            }
        }
    }
    // The smallest there is does not trouble it.
    assert_eq!(render_sized(KIND, 1.0, WHITE, 2, 2).rgba.len(), 16);
}

#[test]
fn it_is_orange_and_never_white_however_it_is_cut() {
    for (w, h) in [(256, 256), (440, 130), (160, 400)] {
        for (spooky, t) in [(0.0, 1.0), (SPOOKY, 16.0), (1.0, 46.0)] {
            for pulse in [AudioPulse::QUIET, music(1.0, 1.0)] {
                let f = carved(t, Canvas::new(w, h), WHITE, pulse, spooky);
                let most = |i: usize| f.rgba.chunks_exact(4).map(|p| p[i]).max().unwrap();
                assert!(most(0) > 150, "it is lit");
                assert!(most(0) < 225 && most(1) < 175 && most(2) < 80);
                assert!(f.rgba.chunks_exact(4).all(|p| p[0] >= p[1] && p[1] >= p[2]));
            }
        }
    }
    let c = Canvas::new(128, 128);
    let cut = |spooky| carved(1.0, c, WHITE, AudioPulse::QUIET, spooky);
    assert_ne!(cut(0.0), cut(1.0));
    assert_eq!(cut(SPOOKY), render_sized(KIND, 1.0, WHITE, 128, 128));
}

#[test]
fn the_candle_burns_slowly_however_fast_it_runs() {
    // A minute at the fastest speed, 240 readings a second: every rise counts, however small.
    let speed = f64::from(KIND.fastest_safe_speed());
    let burn: Vec<f64> = (0..60 * 240)
        .map(|i| candle(f64::from(i) / 240.0 * speed).0)
        .collect();
    assert!(most_rises(&burn, 1e-9, 240) <= 3);
    assert!(burn.iter().all(|b| (0.93..=1.0).contains(b)));
}

#[test]
fn no_place_brightens_more_than_three_times_a_second_at_any_speed_with_or_without_music() {
    for (w, h) in [(64, 64), (120, 48), (48, 120)] {
        for speed in [1.0, 10.0] {
            // Silence, then beats as fast as the looks are ever told of them: three a second.
            for loud in [0.0, 0.8] {
                let mut lit = vec![Vec::new(); 64];
                for i in 0..90 {
                    let s = f64::from(i) / 30.0;
                    let since = f64::from(i % 10) / 30.0;
                    let hit = if loud > 0.0 {
                        (-since / 0.15).exp()
                    } else {
                        0.0
                    };
                    let f = render_live(KIND, s * speed, WHITE, w, h, music(loud, hit as f32));
                    for (place, v) in lit.iter_mut().zip(places(&f)) {
                        place.push(v);
                    }
                }
                let most = lit.iter().map(|l| most_rises(l, 0.05, 30)).max().unwrap();
                assert!(most <= 3, "{most} at {w}x{h}, speed {speed}, {loud} loud");
            }
        }
    }
}

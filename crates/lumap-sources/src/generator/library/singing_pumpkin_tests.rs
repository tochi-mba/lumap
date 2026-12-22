//! Tests of the singing pumpkin ([`super`]).

use super::super::super::{render_live, render_sized};
use super::*;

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

/// How many pixels of a lone pumpkin 256 across the music lights at 1 s, in the middle of a
/// turn: its open mouth.
fn sung_pixels(pulse: AudioPulse) -> usize {
    let still = render_sized(KIND, 1.0, WHITE, 256, 256);
    let sung = render_live(KIND, 1.0, WHITE, 256, 256, pulse);
    let pairs = still.rgba.chunks_exact(4).zip(sung.rgba.chunks_exact(4));
    pairs.filter(|(a, b)| b[1] > a[1].saturating_add(8)).count()
}

fn black_share(f: &Frame) -> f64 {
    let black = f
        .rgba
        .chunks_exact(4)
        .filter(|p| p[..3] == [0, 0, 0])
        .count();
    black as f64 / f64::from(f.width * f.height)
}

/// How much light each pixel gives, 0 to 1 (WCAG's relative luminance), as `flash_tests.rs`
/// measures it.
fn lights(f: &Frame) -> Vec<f64> {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    f.rgba
        .chunks_exact(4)
        .map(|p| 0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2]))
        .collect()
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
    let (soft, half, wide) = (
        sung_pixels(music(0.1, 1.0)),
        sung_pixels(music(0.2, 0.0)),
        sung_pixels(music(1.0, 0.0)),
    );
    assert!(soft < half && half < wide, "{soft}, {half}, {wide}");
    assert!(wide > 1200, "{wide} wide");
    assert_eq!(face(1.0, 0, 1, AudioPulse::QUIET).note, 0.0);
    assert_eq!(face(1.0, 0, 1, music(1.0, 0.0)).note, 1.0);
    // Neither a drum nor the beat itself moves anything: both jump within one frame.
    let drum = AudioPulse {
        env: 1.0,
        beat_phase: 0.7,
        ..music(0.3, 1.0)
    };
    assert_eq!(face(1.0, 0, 1, drum), face(1.0, 0, 1, music(0.3, 0.0)));
}

#[test]
fn it_pulls_a_face_every_half_minute_with_or_without_music() {
    let quiet = |t: f64| face(t, 0, 1, AudioPulse::QUIET);
    let grin = quiet(1.0);
    for t in [0.0, 14.0, 18.0, 29.99, 30.0, 44.0, 59.99, 60.0, 90.0] {
        assert_eq!(quiet(t), grin, "a grin at {t} s");
    }
    assert_eq!((quiet(16.0).wink, quiet(16.0).oh), (1.0, 0.0), "a wink");
    assert!(quiet(45.0).look < -0.9 && quiet(47.0).look > 0.9);
    assert_eq!((quiet(76.0).wink, quiet(76.0).oh), (0.0, 1.0), "an oh");
    assert_eq!(quiet(106.0).wink, 1.0, "and a wink again");
    // Singing, it has forgotten the words: it hums. The rest of the face is as in silence.
    for t in [1.0, 16.0, 45.0, 76.0] {
        let sung = face(t, 0, 1, music(1.0, 1.0));
        assert_eq!(Face { note: 0.0, ..sung }, quiet(t), "{t} s");
        assert_eq!(sung.note < 0.35, t > 1.0, "{t} s: {}", sung.note);
    }
}

#[test]
fn three_on_a_shelf_take_turns_of_four_beats_and_are_stacked_on_a_door() {
    // One turn is one cycle, which lasts four beats of a song the look keeps the beat of.
    assert_eq!(KIND.cycle(), Some((TURN, 4.0)));
    let shelf = patch(&Canvas::new(440, 130));
    let door = patch(&Canvas::new(160, 400));
    assert_eq!((shelf.len(), door.len()), (3, 3));
    let song = music(0.7, 1.0);
    for (t, singer) in [(1.0, 0), (3.0, 1), (5.0, 2), (7.0, 0), (-1.0, 2)] {
        for i in 0..3 {
            let note = face(t, i, 3, song).note;
            assert_eq!(note > 0.9, i == singer, "{i} at {t} s: {note}");
            assert!(note > 0.0 && (i == singer || note < 0.35), "the rest hum");
        }
    }
    // Nobody is loud where one turn ends and the next begins.
    for i in 0..3 {
        assert!(face(2.0, i, 3, song).note < 0.35);
        assert!(face(2.0 - 1e-6, i, 3, song).note < 0.35);
    }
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
        for (spooky, t) in [(0.0, 1.0), (SPOOKY, 16.0), (1.0, 76.0)] {
            for pulse in [AudioPulse::QUIET, music(1.0, 1.0)] {
                let f = carved(t, Canvas::new(w, h), WHITE, pulse, spooky);
                let most = |i: usize| f.rgba.chunks_exact(4).map(|p| p[i]).max().unwrap();
                assert!(most(0) > 150, "it is lit");
                assert!(most(0) < 225 && most(1) < 175 && most(2) < 80);
                assert!(f.rgba.chunks_exact(4).all(|p| p[0] >= p[1] && p[1] >= p[2]));
            }
        }
    }
    // The dial cuts them: friendly at one end, spooky at the other, and as they come between.
    let c = Canvas::new(128, 128);
    let cut = |dial| draw(1.0, c, WHITE, AudioPulse::QUIET, dial);
    assert_ne!(cut(Some(0.0)), cut(None));
    assert_ne!(cut(Some(1.0)), cut(None));
    assert_eq!(cut(Some(0.3)), cut(None));
}

#[test]
fn the_candle_burns_slowly_however_fast_it_runs() {
    // A minute at the fastest speed, 240 readings a second: every rise counts, however small.
    let speed = f64::from(KIND.fastest_safe_speed());
    let burn: Vec<f64> = (0..60 * 240)
        .map(|i| candle(f64::from(i) / 240.0 * speed).0)
        .collect();
    assert!(most_rises(&burn, 1e-9, 240) <= 2);
    assert!(burn.iter().all(|b| (0.93..=1.0).contains(b)));
}

#[test]
fn the_music_changes_no_pixel_by_as_much_as_a_flash_does() {
    // Whatever the music does from one frame to the next, both frames are this near the
    // silent one, and never darker.
    for (w, h) in [(96, 96), (192, 72), (72, 180)] {
        for t in [1.0, 2.6, 5.0, 16.0, 45.0, 76.0] {
            for color in [WHITE, [1.0, 0.5, 0.2, 1.0], [0.3, 1.0, 1.0, 1.0]] {
                let still = lights(&render_sized(KIND, t, color, w, h));
                for bass in [0.1, 0.4, 1.0] {
                    let sung = render_live(KIND, t, color, w, h, music(bass, 1.0));
                    for (a, b) in still.iter().zip(lights(&sung)) {
                        let more = b - a;
                        assert!((-0.01..0.095).contains(&more), "{more} at {w}x{h}, {t} s");
                    }
                }
            }
        }
    }
}

#[test]
fn no_pixel_brightens_more_than_three_times_a_second_whatever_the_music_does() {
    // What the music is doing on reading `i`, thirty readings a second.
    let quiet = |_: u32| AudioPulse::QUIET;
    // A song that cuts in and out on every frame.
    let stutter = |i: u32| {
        if i.is_multiple_of(2) {
            music(1.0, 1.0)
        } else {
            AudioPulse::QUIET
        }
    };
    // 195 beats a minute, the fastest the ear tells of, the whole pulse beating with it.
    let fast = |i: u32| {
        let phase = (f64::from(i) / 30.0 * 195.0 / 60.0).fract();
        let hit = (-phase * 60.0 / 195.0 / 0.15).exp() as f32;
        AudioPulse {
            beat_phase: phase as f32,
            ..music(hit, hit)
        }
    };
    let songs: [&dyn Fn(u32) -> AudioPulse; 3] = [&quiet, &stutter, &fast];
    // At speed 10 these stretches hold a wink, a look round and an "oh".
    let stretches = [(1.0, 13.5), (10.0, 10.0), (10.0, 40.0), (10.0, 70.0)];
    assert_eq!(KIND.fastest_safe_speed(), 10.0);
    for (w, h) in [(48, 48), (100, 40), (40, 100)] {
        for (speed, from) in stretches {
            for (n, song) in songs.iter().enumerate() {
                let mut lit = vec![Vec::new(); (w * h) as usize];
                for i in 0..75 {
                    let t = from + f64::from(i) / 30.0 * speed;
                    let f = render_live(KIND, t, WHITE, w, h, song(i));
                    for (pixel, v) in lit.iter_mut().zip(lights(&f)) {
                        pixel.push(v);
                    }
                }
                let most = lit.iter().map(|l| most_rises(l, 0.1, 30)).max().unwrap();
                assert!(most <= 3, "{most} at {w}x{h}, speed {speed}, {from} s, {n}");
            }
        }
    }
}

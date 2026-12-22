//! Tests of the lit fuse ([`super`]).

use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::FrameSource;
use lumap_core::project::SourceKind;

const WHITE: [f32; 4] = [1.0; 4];
const KIND: GeneratorKind = GeneratorKind::LitFuse;
/// A whole round: a fuse burnt and its ending.
const ROUND: f64 = SECONDS + ENDING;

/// The look at `t` in white on a square, as every picture without music is drawn.
fn at(t: f64) -> Frame {
    render_sized(KIND, t, WHITE, 256, 256)
}

/// The biggest change of any part of any pixel between two pictures.
fn most_apart(a: &Frame, b: &Frame) -> u8 {
    a.rgba
        .iter()
        .zip(&b.rgba)
        .map(|(p, q)| p.abs_diff(*q))
        .max()
        .unwrap()
}

/// How much of a picture is true black.
fn black_share(f: &Frame) -> f64 {
    let black = f
        .rgba
        .chunks_exact(4)
        .filter(|p| p[..3] == [0, 0, 0])
        .count();
    black as f64 / f64::from(f.width * f.height)
}

/// The row of the picture's bluest pixel: only the spark's middle is hot enough for much blue.
fn spark_row(f: &Frame) -> usize {
    let (i, _) = f
        .rgba
        .chunks_exact(4)
        .enumerate()
        .max_by_key(|(_, p)| p[2])
        .unwrap();
    i / f.width as usize
}

/// How much light each of eight by eight places of a picture gives, 0 to 1 (WCAG's relative
/// luminance, as `flash_tests` measures it).
fn places(f: &Frame) -> Vec<f64> {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (w, h) = (f.width as usize, f.height as usize);
    let mut lit = vec![0.0; 64];
    for (i, p) in f.rgba.chunks_exact(4).enumerate() {
        let (x, y) = (i % w, i / w);
        lit[y * 8 / h * 8 + x * 8 / w] +=
            0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2]);
    }
    let each = (w * h) as f64 / 64.0;
    lit.iter().map(|v| v / each).collect()
}

#[test]
fn after_start_again_the_spark_reaches_the_end_exactly_when_the_time_is_up() {
    let fuse = |restart_token| SourceKind::Generator {
        pattern: KIND,
        speed: 1.0,
        color: WHITE,
        audio_reactive: false,
        beats_per_cycle: None,
        dial: None,
        restart_token,
    };
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE);
    // It joined the show half way: without Start again it is well along.
    assert_eq!(*g.frame(100.0).unwrap(), at(100.0));
    FrameSource::configure(&mut g, &fuse(1));
    assert_eq!(*g.frame(100.0).unwrap(), at(0.0), "a new fuse");
    let near = g.frame(140.0).unwrap();
    let there = g.frame(145.0).unwrap();
    assert_eq!(*there, at(SECONDS));
    // It comes up the left side to the corner the cord began at.
    let corner = (INSET * 256.0) as usize;
    assert!(
        spark_row(&near) > corner + 10,
        "row {} five seconds early",
        spark_row(&near)
    );
    assert!(
        spark_row(&there).abs_diff(corner) <= 1,
        "row {} on time",
        spark_row(&there)
    );
}

#[test]
fn the_spark_runs_steadily_then_slows_to_a_stop_at_the_end_of_the_last_side() {
    for (w, h) in [(256, 256), (341, 192), (120, 213)] {
        let track = Track::on(&Canvas::new(w, h));
        assert_eq!(track.reached(0.0), 0.0);
        assert!((track.reached(1.0) - track.len).abs() < 1e-12);
        let step = |i: i32| {
            track.reached(f64::from(i + 1) / 1000.0) - track.reached(f64::from(i) / 1000.0)
        };
        for i in 0..999 {
            assert!(step(i) > 0.0, "it never stops early or turns back: {i}");
            assert!(step(i + 1) <= step(i) + 1e-9, "it never speeds up: {i}");
        }
        assert!(step(999) < 0.01 * step(0), "all but stopped at the end");
        for i in 0..=100 {
            let share = f64::from(i) / 100.0;
            let along = track.reached(share);
            assert!((track.burnt_at(along) - share).abs() < 1e-6, "{share}");
            // The place on the track is on the track, that far along.
            let ((x, y), into) = track.place(along);
            let (off, back) = track.nearest(x + 1e-9 * into.0, y + 1e-9 * into.1);
            assert!(off < 1e-6, "{off} off at {share}");
            let round = (back - along).abs();
            assert!(round.min(track.len - round) < 1e-6, "{back} for {along}");
        }
    }
}

#[test]
fn the_endings_take_turns_and_each_is_what_it_says() {
    let ending = |t: f64| Moment::at(t, SECONDS).ending();
    assert_eq!(ending(0.0), Ending::Burst);
    assert_eq!(ending(ROUND + 1.0), Ending::Flag);
    assert_eq!(ending(2.0 * ROUND + 1.0), Ending::Candle);
    assert_eq!(ending(3.0 * ROUND + 1.0), Ending::Burst);
    assert_eq!(ending(-1.0), Ending::Candle, "run backwards");

    // The burst: sparks in every quarter of the picture.
    let burst = at(SECONDS + GOES + 1.2);
    for (left, top) in [(0, 0), (128, 0), (0, 128), (128, 128)] {
        let sparks = (top..top + 128)
            .flat_map(|y| (left..left + 128).map(move |x| (x, y)))
            .filter(|&(x, y)| burst.pixel(x, y)[0] > 150)
            .count();
        assert!(sparks > 10, "{sparks} at {left},{top}");
    }

    // The flag: lit cloth, the stem of its N dark, and nothing below it.
    let flag = at(ROUND + SECONDS + GOES + 4.0);
    assert!(flag.pixel(53, 128)[0] > 100, "{:?}", flag.pixel(53, 128));
    assert_eq!(flag.pixel(134, 128)[..3], [0, 0, 0], "a letter");
    assert_eq!(flag.pixel(128, 220)[..3], [0, 0, 0]);

    // The candle: a flame over the middle, dark at the sides.
    let candle = at(2.0 * ROUND + SECONDS + GOES + 5.0);
    assert!(
        candle.pixel(128, 122)[0] > 200,
        "{:?}",
        candle.pixel(128, 122)
    );
    assert_eq!(candle.pixel(10, 128)[..3], [0, 0, 0]);

    // Between the spark's arrival and any ending it seems to have gone out.
    for lap in 0..3 {
        let f = at(f64::from(lap) * ROUND + SECONDS + GOES - 0.01);
        assert!(black_share(&f) > 0.98, "{}", black_share(&f));
    }
}

#[test]
fn it_is_never_white_and_mostly_black_and_lights_little_at_full() {
    // The whole of the three rounds, a look every third of a second.
    for i in 0..(3.0 * ROUND * 3.0) as i32 {
        let t = f64::from(i) / 3.0;
        let f = render_sized(KIND, t, WHITE, 128, 128);
        let whitest = f
            .rgba
            .chunks_exact(4)
            .map(|p| p[0].min(p[1]).min(p[2]))
            .max()
            .unwrap();
        assert!(whitest <= 205, "{whitest} at {t} s");
        let bright = f.rgba.chunks_exact(4).filter(|p| p[0] > 200).count();
        assert!(bright < 128 * 128 / 25, "{bright} bright pixels at {t} s");
        assert!(black_share(&f) > 0.4, "{} at {t} s", black_share(&f));
        // A flash is a quarter of the picture changing by a tenth of full light. It never has
        // that much light to change, however its speed or its dial is thrown about.
        let lit = places(&f).iter().filter(|v| **v >= 0.1).count();
        assert!(lit < 16, "{lit} of 64 places lit at {t} s");
    }
}

#[test]
fn nothing_brightens_in_one_step_at_the_top_speed_any_address_gives() {
    // Thirty pictures a second of the look at speed 10, through each ending. The speed slider
    // stops at 4; a cue or `/source/<id>/speed` may set 10.
    for lap in 0..3 {
        let mut before: Option<Vec<f64>> = None;
        for i in 0..42 {
            let t = f64::from(lap) * ROUND + SECONDS + f64::from(i) * 10.0 / 30.0;
            let now = places(&render_sized(KIND, t, WHITE, 96, 96));
            if let Some(before) = &before {
                let rise = |v: &[f64]| v.iter().sum::<f64>() / 64.0;
                let whole = rise(&now) - rise(before);
                assert!(whole < 0.01, "the picture by {whole} at {t} s");
                for (a, b) in before.iter().zip(&now) {
                    assert!(b - a < 0.1, "a place by {} at {t} s", b - a);
                }
            }
            before = Some(now);
        }
    }
}

#[test]
fn the_burst_is_too_dim_to_be_a_flash_however_fast_it_comes() {
    // Its sparks fly differently each round: a dozen bursts, before, at and after their height.
    for burst in 0..12 {
        for x in [0.8, 1.0, SWELL, 1.4] {
            let t = f64::from(3 * burst) * ROUND + SECONDS + GOES + x;
            for (w, h) in [(256, 256), (341, 192)] {
                let most = places(&render_sized(KIND, t, WHITE, w, h))
                    .into_iter()
                    .fold(0.0, f64::max);
                assert!(most > 0.01, "it is the burst: {most} at {t} s");
                assert!(most < 0.08, "a place at {most}, {w}x{h}, {t} s");
            }
            // Drawn very small its sparks are a pixel wide and light more of it: still under
            // the quarter of the picture that makes a flash.
            let small = places(&render_sized(KIND, t, WHITE, 32, 32));
            let lit = small.iter().filter(|v| **v >= 0.1).count();
            assert!(lit < 16, "{lit} of 64 places lit at {t} s");
        }
    }
}

#[test]
fn no_place_flashes_three_times_a_second_at_speed_10_with_a_fast_song() {
    let mut low = vec![1.0_f64; 64];
    let mut high = vec![0.0_f64; 64];
    let mut rises: Vec<Vec<i32>> = vec![Vec::new(); 64];
    // All three rounds, at thirty pictures a second and three beats a second.
    for i in 0..(3.0 * ROUND * 3.0) as i32 {
        let since_beat = f64::from(i % 10) / 30.0;
        let pulse = AudioPulse {
            env: 0.8,
            bass: 0.7,
            beat_phase: (since_beat * 3.0) as f32,
            beat_hit: (-since_beat / 0.15).exp() as f32,
        };
        let f = render_live(KIND, f64::from(i) / 3.0, WHITE, 64, 64, pulse);
        for (place, v) in places(&f).into_iter().enumerate() {
            if v - low[place] >= 0.1 {
                rises[place].push(i);
                (low[place], high[place]) = (v, v);
            }
            high[place] = high[place].max(v);
            low[place] = low[place].min(v);
            // Only light that went down again can come up as another flash.
            if high[place] - v >= 0.1 {
                (low[place], high[place]) = (v, v);
            }
        }
    }
    assert!(
        rises.iter().any(|r| !r.is_empty()),
        "it sees the endings come up"
    );
    for r in &rises {
        for first in r {
            let in_a_second = r.iter().filter(|&&i| (*first..first + 30).contains(&i));
            assert!(in_a_second.count() <= 2, "{r:?}");
        }
    }
}

#[test]
fn it_comes_round_and_every_part_starts_from_nothing() {
    // As one round ends the next fuse's cord is laid, whole and unlit: the picture it starts on.
    for lap in 1..4 {
        let end = f64::from(lap) * ROUND;
        assert!(most_apart(&at(end - 1e-6), &at(end + 1e-6)) <= 1, "{end}");
    }
    // And no cut where the spark arrives or where an ending goes off.
    for lap in 0..3 {
        for seam in [SECONDS, SECONDS + GOES] {
            let t = f64::from(lap) * ROUND + seam;
            assert!(most_apart(&at(t - 1e-6), &at(t + 1e-6)) <= 1, "{t}");
        }
    }
    // An ember is dark as it is born and as it dies.
    let track = Track::on(&Canvas::new(64, 64));
    for k in 0..EMBERS {
        for i in 0..2000 {
            let m = Moment::at(f64::from(i) * 0.021, SECONDS);
            if let Some((_, bright, heat)) = ember(k, m, &track, 1.0, 0.0) {
                assert!((0.0..=1.0).contains(&bright) && heat <= HOT);
            }
        }
    }
}

#[test]
fn a_beat_throws_the_embers_and_makes_nothing_brighter() {
    let beat = AudioPulse {
        env: 0.7,
        bass: 0.5,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };
    for t in [4.0, 9.3, 20.0] {
        let (still, moved) = (at(t), render_live(KIND, t, WHITE, 256, 256, beat));
        assert_ne!(still, moved, "the embers jump at {t} s");
        let light = |f: &Frame| places(f).iter().sum::<f64>() / 64.0;
        assert!(
            light(&moved) - light(&still) < 0.001,
            "{} then {}",
            light(&still),
            light(&moved)
        );
    }
}

#[test]
fn it_draws_at_any_shape_the_same_each_time_and_ends_in_black() {
    for (w, h) in [(256, 256), (341, 192), (120, 213), (24, 24), (2, 2)] {
        for t in [0.0, 3.7, 30.0, 47.5, 110.0, 170.0] {
            let f = render_sized(KIND, t, WHITE, w, h);
            assert_eq!((f.width, f.height), (w, h));
            assert_eq!(f, render_sized(KIND, t, WHITE, w, h), "{w}x{h} at {t} s");
            if w < 24 {
                continue;
            }
            let lit = f.rgba.chunks_exact(4).filter(|p| p[0] > 20).count();
            assert!(lit > 5, "{lit} lit at {w}x{h}, {t} s");
            let (w, h) = (i64::from(w), i64::from(h));
            let black = |x, y| f.pixel(x, y)[..3] == [0, 0, 0];
            assert!((0..w).all(|x| black(x, 0) && black(x, h - 1)));
            assert!((0..h).all(|y| black(0, y) && black(w - 1, y)));
        }
    }
}

#[test]
fn the_dial_sets_how_long_it_burns_as_the_show_draws_it() {
    let dial = KIND.dial().unwrap();
    assert_eq!(dial.value(None), SECONDS);
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE).with_dial(Some(dial.at(20.0)), 0);
    let c = Canvas::new(256, 256);
    for t in [5.0, 20.0, 23.0] {
        let f = g.frame(t).unwrap();
        assert_eq!(*f, burning(t, 20.0, c, WHITE, AudioPulse::QUIET), "{t} s");
        assert_ne!(*f, at(t), "{t} s");
    }
    let corner = (INSET * 256.0) as usize;
    assert!(spark_row(&g.frame(20.0).unwrap()).abs_diff(corner) <= 1);
}

#[test]
fn a_dial_dragged_from_end_to_end_in_a_second_never_flashes_and_lights_the_fuse_anew() {
    // It begins calmly: a dim cord and nothing else.
    assert!(places(&at(0.0)).iter().all(|v| *v < 0.05));
    let c = Canvas::new(64, 64);
    for speed in [1.0_f32, 10.0] {
        let mut g = GeneratorSource::new(KIND, speed, WHITE);
        g.size = (64, 64);
        // Minutes into the show, with the flag up: the most light the look has.
        let start = (4.0 * ROUND + SECONDS + GOES + 4.2) / f64::from(speed);
        let mut low = places(&g.frame(start).unwrap());
        assert!(low.iter().any(|v| *v >= 0.1), "the flag is up");
        let mut rises = [0; 64];
        for i in 0..=30_u8 {
            let set = SourceKind::Generator {
                pattern: KIND,
                speed,
                color: WHITE,
                audio_reactive: false,
                beats_per_cycle: None,
                dial: Some(f32::from(i) / 30.0),
                restart_token: 0,
            };
            FrameSource::configure(&mut g, &set);
            let f = g.frame(start + f64::from(i + 1) / 30.0).unwrap();
            for (place, v) in places(&f).into_iter().enumerate() {
                if v - low[place] >= 0.1 {
                    rises[place] += 1;
                    low[place] = v;
                }
                low[place] = low[place].min(v);
            }
        }
        assert_eq!(rises, [0; 64], "speed {speed}");
        let last = g.frame(start + 31.0 / 30.0).unwrap();
        let new = burning(0.0, 600.0, c, WHITE, AudioPulse::QUIET);
        assert_eq!(*last, new, "a new fuse of ten minutes at speed {speed}");
        // It waits there until the dial has been still for half a second, and then burns.
        let waits = g.frame(start + 1.4).unwrap();
        assert_eq!(*waits, new, "the dial has only just stopped");
        let burns = g.frame(start + 1.8).unwrap();
        assert_ne!(*burns, new, "it burns at speed {speed}");
    }
}

#[test]
fn a_fuse_of_ten_seconds_and_one_of_ten_minutes_end_on_time_too() {
    let c = Canvas::new(256, 256);
    let corner = (INSET * 256.0) as usize;
    for burn in [10.0, 600.0] {
        let f = burning(burn, burn, c, WHITE, AudioPulse::QUIET);
        assert!(spark_row(&f).abs_diff(corner) <= 1, "{burn} s");
        let half = burning(0.5 * burn, burn, c, WHITE, AudioPulse::QUIET);
        assert!(spark_row(&half) > 100, "{burn} s: still on its way");
    }
}

//! Tests of *A cloud of its own* ([`super`]).

use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::FrameSource;
use lumap_core::project::{GeneratorKind, PHOTOSAFE_FLASHES_PER_SECOND};

const KIND: GeneratorKind = GeneratorKind::CloudOfItsOwn;
const WHITE: [f32; 4] = [1.0; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];
/// Square, a wide wall, a shelf, and a door.
const SHAPES: [(u32, u32); 4] = [(256, 256), (341, 192), (400, 100), (128, 256)];
/// The music loud, between two beats.
const LOUD: AudioPulse = AudioPulse {
    env: 0.9,
    bass: 1.0,
    beat_phase: 0.5,
    beat_hit: 0.0,
};

fn sum(f: &Frame) -> u64 {
    f.rgba
        .chunks_exact(4)
        .map(|p| p[..3].iter().map(|v| u64::from(*v)).sum::<u64>())
        .sum()
}

#[test]
fn the_water_never_passes_a_fifth_of_the_height_and_drains_away() {
    let mut highest = 0.0_f64;
    for i in 0..1440 {
        let t = f64::from(i) * 0.25;
        for k in 0..=20 {
            let deep = level(f64::from(k) / 20.0, t);
            assert!((0.0..0.2).contains(&deep), "{deep} deep at {t} s");
            highest = highest.max(deep);
        }
    }
    assert!(highest > 0.15, "it does rise: {highest}");
    // It leaves by the right-hand corner.
    assert!(level(0.95, 138.0) > 2.0 * level(0.05, 138.0));

    // And in the picture: near the left edge, clear of the rain and the boat, there is water
    // along the bottom just before the rain stops, black above a fifth of the height, and
    // nothing at all once it has drained.
    for (w, h) in SHAPES {
        let full = render_sized(KIND, 95.0, WHITE, w, h);
        let (h, fifth) = (i64::from(h), i64::from(h) * 4 / 5 - 1);
        assert!(full.pixel(1, h - 1)[2] > 40, "water at {w}x{h}");
        for y in 0..fifth {
            assert_eq!(full.pixel(1, y), BLACK, "row {y} of {w}x{h}");
        }
        let dry = render_sized(KIND, 152.0, WHITE, w, h as u32);
        assert_eq!(dry.pixel(1, h - 1), BLACK, "drained at {w}x{h}");
    }
}

#[test]
fn the_lightning_is_one_soft_glow_in_eight_seconds_at_a_quarter_of_full_light() {
    let step = 0.01;
    let (mut last, mut dark_until, mut starts) = (0.0, 0.0, Vec::new());
    for i in 0..9000 {
        let t = f64::from(i) * step;
        let glow = lightning(t, 1.0);
        assert!((0.0..=GLOW_MOST).contains(&glow), "{glow} at {t} s");
        if last == 0.0 && glow > 0.0 {
            starts.push(t);
            dark_until = t;
        }
        if glow > last && t - dark_until > 0.0 {
            assert!(t - dark_until < GLOW_RISE + 2.0 * step, "one rise a glow");
        }
        assert!((glow - last).abs() < 0.01, "no step at {t} s");
        last = glow;
    }
    assert!(starts.len() >= 11, "{starts:?}");
    for pair in starts.windows(2) {
        assert!(pair[1] - pair[0] > GLOW_EVERY - 0.1, "{pair:?}");
    }
    // At the fastest it is ever drawn: under one glow a second, risen over a fifth of one.
    let fastest = f64::from(KIND.fastest_safe_speed());
    assert!(fastest / GLOW_EVERY < 1.0);
    assert!(GLOW_RISE / fastest >= 0.2 - 1e-6);
    // It keeps the song's beat by its glows, and the sun has none.
    assert_eq!(KIND.cycle().unwrap().0, GLOW_EVERY);
    assert_eq!(lightning(120.6, 1.0), 0.0);
}

#[test]
fn the_music_makes_the_lightning_stronger_and_a_beat_changes_nothing() {
    // 8.6 s is the height of a glow, 12.5 s is between two.
    let quiet = render_sized(KIND, 8.6, WHITE, 192, 192);
    let loud = render_live(KIND, 8.6, WHITE, 192, 192, LOUD);
    assert!(sum(&loud) > sum(&quiet));
    let on_beat = AudioPulse {
        beat_hit: 1.0,
        beat_phase: 0.0,
        ..LOUD
    };
    assert_eq!(render_live(KIND, 8.6, WHITE, 192, 192, on_beat), loud);
    assert_eq!(
        render_live(KIND, 12.5, WHITE, 192, 192, LOUD),
        render_sized(KIND, 12.5, WHITE, 192, 192)
    );
}

/// The most times any one pixel brightens by a twelfth of full light or more within a second,
/// over pictures `rate` a second.
fn most_rises(frames: &[Arc<Frame>], rate: usize) -> usize {
    const STEP: u8 = 21;
    let pixels = frames[0].rgba.len() / 4;
    let mut most = 0;
    for p in 0..pixels {
        let value = |f: &Frame| f.rgba[p * 4..p * 4 + 3].iter().copied().max().unwrap();
        let first = value(&frames[0]);
        let (mut low, mut high, mut rising) = (first, first, false);
        let mut rises = Vec::new();
        for (i, f) in frames.iter().enumerate() {
            let v = value(f);
            if rising {
                high = high.max(v);
                if high - v >= STEP {
                    (rising, low) = (false, v);
                }
            } else {
                low = low.min(v);
                if v - low >= STEP {
                    (rising, high) = (true, v);
                    rises.push(i);
                }
            }
        }
        for (n, from) in rises.iter().enumerate() {
            let within = rises[n..].iter().filter(|i| **i < from + rate).count();
            most = most.max(within);
        }
    }
    most
}

#[test]
fn no_pixel_brightens_more_than_three_times_a_second_at_the_fastest_with_music() {
    const RATE: usize = 30;
    // Set to speed 10, as the show would run it, from several places in the round: the rain
    // and the lightning, the sun coming out, the water draining, the rain starting again.
    for from in [6.0, 94.0, 126.0, 168.0] {
        let mut g = GeneratorSource::new(KIND, 10.0, WHITE).with_audio_reactive(true);
        g.size = (64, 64);
        let start = from / f64::from(KIND.fastest_safe_speed());
        let frames: Vec<Arc<Frame>> = (0..3 * RATE)
            .map(|i| {
                let t = i as f64 / RATE as f64;
                // A fast song: 200 beats a minute.
                let beat = (t * 200.0 / 60.0).fract();
                g.set_audio_pulse(AudioPulse {
                    beat_hit: (-beat * 2.0).exp() as f32,
                    beat_phase: beat as f32,
                    ..LOUD
                });
                g.frame(start + t).unwrap()
            })
            .collect();
        let most = most_rises(&frames, RATE);
        assert!(
            most <= PHOTOSAFE_FLASHES_PER_SECOND as usize,
            "{most} rises in a second from {from} s"
        );
        if from == 6.0 {
            assert!(most >= 1, "the count does see a drop go by");
        }
    }
}

#[test]
fn nothing_is_near_white_and_most_of_the_picture_is_black() {
    for (w, h) in SHAPES {
        for t in [0.0, 2.5, 8.6, 50.0, 96.6, 108.0, 122.0, 140.0, 178.0] {
            let f = render_live(KIND, t, WHITE, w, h, LOUD);
            let brightest = f.rgba.chunks_exact(4).flat_map(|p| &p[..3]).max().unwrap();
            assert!(*brightest <= 225, "{brightest} at {w}x{h}, {t} s");
            assert!(*brightest > 40, "{brightest} at {w}x{h}, {t} s");
            let black = f.rgba.chunks_exact(4).filter(|p| *p == BLACK).count();
            let share = black as f64 / f64::from(w * h);
            assert!(share > 0.5, "{share} black at {w}x{h}, {t} s");
        }
    }
}

#[test]
fn it_comes_up_softly_and_the_round_comes_round_without_a_jump() {
    let at = |t: f64| render_sized(KIND, t, WHITE, 128, 128);
    // The first picture is a dim one, and two seconds in it has all its light.
    assert!(2 * sum(&at(0.0)) < sum(&at(ROUND)));
    let apart = |a: &Frame, b: &Frame| {
        let off: u64 = a
            .rgba
            .iter()
            .zip(&b.rgba)
            .map(|(p, q)| u64::from(p.abs_diff(*q)))
            .sum();
        off as f64 / a.rgba.len() as f64
    };
    for seam in [ROUND, 2.0 * ROUND] {
        let across = apart(&at(seam - 0.01), &at(seam + 0.01));
        let before = apart(&at(seam - 0.03), &at(seam - 0.01));
        assert!(across <= 2.5 * before + 0.6, "{across} against {before}");
    }
    for part in [storm, size, fill, sun, rainbow, mood] {
        assert!((part(0.0) - part(ROUND)).abs() < 1e-9);
        for i in 0..1800 {
            let r = f64::from(i) * 0.1;
            assert!((part(r + 0.1) - part(r)).abs() < 0.04, "a jump at {r} s");
        }
    }
}

#[test]
fn it_rains_itself_down_to_a_wisp_that_looks_pleased_under_a_rainbow_and_grows_back() {
    assert_eq!((size(0.0), storm(0.0), mood(0.0)), (1.0, 1.0, -1.0));
    assert!((size(122.0) - WISP).abs() < 1e-9);
    assert_eq!((storm(122.0), mood(122.0), sun(122.0)), (0.0, 1.0, 1.0));
    assert!((size(177.0) - 1.0).abs() < 1e-9);
    // Red outside and blue inside, over the wisp and never in the rain.
    let hues = |t: f64| {
        let f = render_sized(KIND, t, WHITE, 256, 256);
        let upper = &f.rgba[..256 * 180 * 4];
        let red = upper
            .chunks_exact(4)
            .filter(|p| p[0] > p[1].max(p[2]).saturating_add(25));
        let blue = upper
            .chunks_exact(4)
            .filter(|p| p[2] > p[0].max(p[1]).saturating_add(25));
        (red.count(), blue.count())
    };
    let (red, blue) = hues(122.0);
    assert!(red > 50 && blue > 50, "{red} red, {blue} blue");
    assert_eq!(hues(50.0).0, 0, "no red in the rain");
}

#[test]
fn it_wanders_a_shelf_and_stays_inside_every_picture() {
    let reach = |w: u32, h: u32| {
        let c = Canvas::new(w, h);
        let mut furthest = 0.0_f64;
        for i in 0..360 {
            let cloud = Cloud::at(f64::from(i) * 0.5, &c);
            assert!(cloud.x.abs() + 0.52 * cloud.wide < 0.5 * c.ax, "{w}x{h}");
            assert!(cloud.y - 0.32 * cloud.wide > -0.5 * c.ay, "{w}x{h}");
            furthest = furthest.max(cloud.x.abs());
        }
        furthest
    };
    assert!(reach(256, 256) < 0.07, "it stays on a lamp");
    assert!(reach(400, 100) > 1.0, "it wanders a shelf");
    for (w, h) in SHAPES {
        reach(w, h);
    }
}

#[test]
fn the_same_moment_is_the_same_picture_at_any_size() {
    for (w, h) in [(2, 2), (3, 90), (90, 3), (24, 24), (96, 54), (54, 96)] {
        for t in [-7.3, 0.0, 33.0, 121.0, 9000.4] {
            let f = render_live(KIND, t, WHITE, w, h, LOUD);
            assert_eq!((f.width, f.height), (w, h));
            assert_eq!(f, render_live(KIND, t, WHITE, w, h, LOUD), "{w}x{h}, {t} s");
        }
    }
}

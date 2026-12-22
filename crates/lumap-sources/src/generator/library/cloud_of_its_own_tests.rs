//! Tests of *A cloud of its own* ([`super`]).

use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::FrameSource;
use lumap_core::project::GeneratorKind;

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
fn the_lightning_is_one_slow_swell_in_twelve_seconds() {
    let step = 0.01;
    let (mut last, mut began, mut starts) = (0.0, 0.0, Vec::new());
    for i in 0..9000 {
        let t = f64::from(i) * step;
        let glow = lightning(t, 1.0);
        assert!((0.0..=GLOW_MOST).contains(&glow), "{glow} at {t} s");
        if last <= 0.0 && glow > 0.0 {
            starts.push(t);
            began = t;
        }
        if glow > last {
            assert!(t - began < GLOW_RISE + 2.0 * step, "one rise a glow");
        }
        // A hundredth of a second of the look is a thousandth at its fastest.
        assert!((glow - last).abs() < 0.002, "no step at {t} s");
        last = glow;
    }
    assert_eq!(starts.len(), 8, "{starts:?}");
    for pair in starts.windows(2) {
        assert!(pair[1] - pair[0] > GLOW_EVERY - 0.1, "{pair:?}");
    }
    // The fastest any generator runs: under one glow a second, risen over a fifth of one.
    let fastest = f64::from(KIND.fastest_safe_speed());
    assert!(fastest / GLOW_EVERY < 1.0);
    assert!(GLOW_RISE / fastest >= 0.2 - 1e-6);
    assert_eq!(lightning(122.0, 1.0), 0.0, "none while the sun is out");
    // And on the cloud, at its brightest against none at all, it is less than a flash: music
    // that jumped from one picture to the next could not make it one.
    let c = Canvas::new(192, 192);
    let (mut dark, mut lit) = (c.dots(), c.dots());
    let cloud = Cloud::at(14.0, &c);
    draw_cloud(&mut dark, &c, 14.0, cloud, 0.0);
    draw_cloud(&mut lit, &c, 14.0, cloud, GLOW_MOST);
    let most = dark
        .iter()
        .zip(&lit)
        .map(|(a, b)| light(*b) - light(*a))
        .fold(0.0, f64::max);
    assert!((0.05..0.098).contains(&most), "{most}");
}

#[test]
fn the_music_makes_the_lightning_stronger_and_a_beat_changes_nothing() {
    // 14 s is the height of a glow, 20 s is between two.
    let quiet = render_sized(KIND, 14.0, WHITE, 192, 192);
    let loud = render_live(KIND, 14.0, WHITE, 192, 192, LOUD);
    assert!(sum(&loud) > sum(&quiet));
    let on_beat = AudioPulse {
        beat_hit: 1.0,
        beat_phase: 0.0,
        ..LOUD
    };
    assert_eq!(render_live(KIND, 14.0, WHITE, 192, 192, on_beat), loud);
    assert_eq!(
        render_live(KIND, 20.0, WHITE, 192, 192, LOUD),
        render_sized(KIND, 20.0, WHITE, 192, 192)
    );
}

/// How much light a colour gives, 0 to 1, as `generator/flash_tests.rs` measures it.
fn light(rgb: [f64; 3]) -> f64 {
    let part = |c: f64| {
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(rgb[0]) + 0.7152 * part(rgb[1]) + 0.0722 * part(rgb[2])
}

/// The most times one place, its light given picture by picture, brightens within `rate`
/// pictures: a rise is a tenth of full light or more, as in `generator/flash_tests.rs`.
fn most_rises(lit: &[f64], rate: usize) -> usize {
    let (mut low, mut high, mut rising) = (lit[0], lit[0], false);
    let mut rises: Vec<usize> = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        if rising {
            high = high.max(v);
            if high - v >= 0.1 {
                (rising, low) = (false, v);
            }
        } else {
            low = low.min(v);
            if v - low >= 0.1 {
                (rising, high) = (true, v);
                rises.push(i);
            }
        }
    }
    let within = |from: &usize| {
        rises
            .iter()
            .filter(|i| (*from..*from + rate).contains(i))
            .count()
    };
    rises.iter().map(within).max().unwrap_or(0)
}

#[test]
fn the_rain_the_boat_and_the_edge_of_the_water_are_dimmer_than_a_flash() {
    let edge = [WATER[0] + LIP[0], WATER[1] + LIP[1], WATER[2] + LIP[2]];
    for color in [RAIN, edge, HULL, SAIL] {
        assert!(light(color) < 0.095, "{color:?}: {}", light(color));
    }
    // The count below does see a flash.
    let flicker: Vec<f64> = (0..60).map(|i| f64::from(i / 3 % 2) * 0.12).collect();
    assert_eq!(most_rises(&flicker, 30), 5);
}

#[test]
fn no_pixel_brightens_more_than_twice_a_second_at_ten_times_its_speed_whatever_the_music() {
    const RATE: usize = 30;
    // Nothing holds this look back and no song hurries it: ten is the fastest it is drawn.
    assert_eq!(KIND.fastest_safe_speed(), 10.0);
    assert_eq!(KIND.cycle(), None);
    // Loud all along; a song at 300 beats a minute, the most lumap takes; and nothing, then
    // everything, picture by picture.
    let music: [fn(usize) -> f32; 3] = [
        |_| 1.0,
        |i| (1.0 - (i as f32 * 5.0 / RATE as f32).fract()).powi(3),
        |i| (i % 2) as f32,
    ];
    // From `from` seconds into a round, for `long` seconds of the look: a whole round drawn
    // small, then what thin lines there are (the face, the boat) at the size a show draws them.
    let looks = [
        (64, 64, 0.0, 180.0),
        (160, 40, 180.0, 180.0),
        (192, 192, 100.0, 50.0),
        (341, 192, 45.0, 30.0),
        (181, 362, 100.0, 40.0),
    ];
    for (k, (w, h, from, long)) in looks.into_iter().enumerate() {
        let mut g = GeneratorSource::new(KIND, 50.0, WHITE)
            .with_audio_reactive(true)
            .with_beats_per_cycle(Some(1.0));
        g.size = (w, h);
        let bass = music[k % music.len()];
        let mut lit = vec![Vec::new(); (w * h) as usize];
        for i in 0..(long / 10.0 * RATE as f64) as usize {
            let level = bass(i);
            g.set_audio_pulse(AudioPulse {
                env: level,
                bass: level,
                beat_phase: 0.0,
                beat_hit: level,
            });
            let f = g.frame(from / 10.0 + i as f64 / RATE as f64).unwrap();
            for (place, p) in lit.iter_mut().zip(f.rgba.chunks_exact(4)) {
                let part = |k: usize| f64::from(p[k]) / 255.0;
                place.push(light([part(0), part(1), part(2)]));
            }
        }
        let most = lit.iter().map(|l| most_rises(l, RATE)).max().unwrap();
        assert!((1..=2).contains(&most), "{most} a second at {w}x{h}");
    }
}

#[test]
fn nothing_is_near_white_and_most_of_the_picture_is_black() {
    for (w, h) in SHAPES {
        // A glow at its height four times, then the sun, the rainbow and the pale cloud.
        for t in [0.0, 2.0, 14.0, 50.0, 86.0, 108.0, 122.0, 140.0, 178.0] {
            let f = render_live(KIND, t, WHITE, w, h, LOUD);
            let brightest = f.rgba.chunks_exact(4).flat_map(|p| &p[..3]).max().unwrap();
            assert!(*brightest <= 216, "{brightest} at {w}x{h}, {t} s");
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
    let parts: [fn(f64) -> f64; 6] = [storm, size, fill, sun, rainbow, mood];
    for part in parts {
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
    // Five rounds, and the furthest it is from the middle in them.
    let reach = |w: u32, h: u32| {
        let c = Canvas::new(w, h);
        let mut furthest = 0.0_f64;
        let mut last = Cloud::at(0.0, &c).x;
        for i in 0..1800 {
            let cloud = Cloud::at(f64::from(i) * 0.5, &c);
            assert!(cloud.x.abs() + 0.52 * cloud.wide < 0.5 * c.ax, "{w}x{h}");
            assert!(cloud.y - 0.32 * cloud.wide > -0.5 * c.ay, "{w}x{h}");
            assert!((cloud.x - last).abs() <= 0.5 * WANDER + 1e-9, "{w}x{h}");
            last = cloud.x;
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

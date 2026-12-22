//! Tests of *Under the wallpaper* ([`super`]).

use super::super::super::{render_sized, GeneratorSource};
use super::*;
use crate::timepiece::DEFAULT_SUN;
use crate::FrameSource;
use lumap_core::project::SourceKind;

const KIND: GeneratorKind = GeneratorKind::UnderTheWallpaper;
const WHITE: [f32; 4] = [1.0; 4];
const QUIET: AudioPulse = AudioPulse::QUIET;
const BEAT: AudioPulse = AudioPulse {
    env: 0.7,
    bass: 0.4,
    beat_phase: 0.0,
    beat_hit: 1.0,
};
/// Pictures a second where brightness is counted.
const RATE: usize = 60;

/// The March equinox at `hour` o'clock.
fn at(hour: f64) -> ShowHour {
    ShowHour {
        seconds: hour * 3600.0,
        date: (2026, 3, 20),
        sun: DEFAULT_SUN,
    }
}

/// The look at `t` on a square picture, with the dial at `dial`.
fn square(t: f64, side: u32, dial: Option<f32>) -> Frame {
    draw(t, Canvas::new(side, side), WHITE, QUIET, dial, None)
}

/// How much light a pixel gives, 0 to 1 (WCAG's relative luminance, as `flash_tests.rs` has it).
fn light(p: &[u8]) -> f64 {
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

/// How much light every pixel of a picture gives.
fn lights(f: &Frame) -> Vec<f64> {
    f.rgba.chunks_exact(4).map(light).collect()
}

/// The brightest of a pixel's red, green and blue.
fn top(p: &[u8]) -> u8 {
    p[0].max(p[1]).max(p[2])
}

/// The most times any one pixel brightens by a tenth of full light or more within a second, over
/// `count` pictures at [`RATE`] a second.
fn most_rises(count: usize, mut draw: impl FnMut(f64) -> Vec<f64>) -> usize {
    let first = draw(0.0);
    let mut rising = vec![false; first.len()];
    let mut turned = first;
    let mut rises: Vec<Vec<usize>> = vec![Vec::new(); turned.len()];
    for i in 1..count {
        for (k, v) in draw(i as f64 / RATE as f64).into_iter().enumerate() {
            // `turned` is the highest since it rose, or the lowest since it fell.
            if rising[k] {
                turned[k] = turned[k].max(v);
                if turned[k] - v >= 0.1 {
                    (rising[k], turned[k]) = (false, v);
                }
            } else {
                turned[k] = turned[k].min(v);
                if v - turned[k] >= 0.1 {
                    (rising[k], turned[k]) = (true, v);
                    rises[k].push(i);
                }
            }
        }
    }
    let in_a_second = |r: &Vec<usize>| {
        r.iter()
            .map(|i| r.iter().filter(|j| (*i..*i + RATE).contains(*j)).count())
            .max()
            .unwrap_or(0)
    };
    rises.iter().map(in_a_second).max().unwrap()
}

#[test]
fn the_lumps_never_leave_the_paper_and_never_jump() {
    for (w, h) in [(256, 256), (454, 144), (96, 300)] {
        let c = Canvas::new(w, h);
        for dial in [Some(0.0), None, Some(1.0)] {
            let mut before: Option<Vec<Lump>> = None;
            for i in 0..12_000 {
                let t = 2.0 + f64::from(i) / 120.0;
                let now = lumps(t, &c, QUIET, dial, Some(at(1.0)));
                assert_eq!(now.len(), 2);
                for l in &now {
                    let (right, bottom) = (0.5 * c.ax - TORN, 0.5 * c.ay - TORN);
                    assert!(
                        l.x.abs() + l.r <= right && l.y.abs() + l.r <= bottom,
                        "{w}x{h} at {t} s: {l:?}"
                    );
                }
                for (a, b) in before.iter().flatten().zip(&now) {
                    let step = (a.x - b.x).hypot(a.y - b.y);
                    assert!(
                        step < 0.03 * c.ax.max(c.ay),
                        "{w}x{h}, {t} s: a step of {step}"
                    );
                }
                before = Some(now);
            }
        }
    }
}

#[test]
fn it_runs_naps_and_never_goes_the_same_way_twice() {
    let c = Canvas::new(256, 256);
    let place = |t: f64| {
        let l = lumps(t, &c, QUIET, None, None)[0];
        (l.x, l.y)
    };
    let mut rounds = Vec::new();
    for round in 0..4 {
        let start = f64::from(round) * SLOT * ROUND as f64;
        let mut stops = Vec::new();
        for dash in 1..=5 {
            let (a, b) = (
                place(start + f64::from(dash) * SLOT),
                place(start + (f64::from(dash) + 0.99) * SLOT),
            );
            assert!(
                (a.0 - b.0).hypot(a.1 - b.1) > 0.2,
                "dash {dash} of {round} goes somewhere: {a:?} to {b:?}"
            );
            stops.push(b);
        }
        // The nap: three slots and more in one place.
        assert_eq!(place(start + 6.1 * SLOT), place(start + 7.9 * SLOT));
        rounds.push(stops);
    }
    for (i, a) in rounds.iter().enumerate() {
        assert!(rounds[i + 1..].iter().all(|b| a != b));
    }
}

#[test]
fn the_stripes_bend_round_the_lump_and_run_straight_elsewhere() {
    let c = Canvas::new(512, 512);
    // Up, and not yet off on its first dash.
    let t = SLOT;
    let l = lumps(t, &c, QUIET, Some(1.0), None)[0];
    let (bare, f) = (square(0.0, 512, Some(1.0)), square(t, 512, Some(1.0)));
    assert!(lumps(0.0, &c, QUIET, Some(1.0), None).is_empty());
    for y in 0..512 {
        for x in 0..512 {
            let (u, v) = c.uv(x, y);
            let (px, py) = c.sq(u, v);
            if (px - l.x).hypot(py - l.y) > l.r + c.px {
                let (x, y) = (i64::from(x), i64::from(y));
                assert_eq!(f.pixel(x, y), bare.pixel(x, y), "{x},{y} is flat paper");
            }
        }
    }
    // Along the line through its middle that neither faces the lamp nor turns away from it, the
    // shading changes nothing: what differs there is the pattern, pushed aside.
    let pixel = |p: f64| ((p + 0.5) * 512.0).floor() as i64;
    let (mx, my) = (pixel(l.x), pixel(l.y));
    let bent = (-33..=33)
        .filter(|k| {
            let (a, b) = (f.pixel(mx + k, my - k), bare.pixel(mx + k, my - k));
            a[0].abs_diff(b[0]) > 10
        })
        .count();
    assert!(bent >= 4, "{bent} pixels of the pattern moved");
    // Outwards on every side, most on the slope, not at all in the middle or at the rim.
    let half = 0.5 * l.r;
    assert!(l.push(l.x + half, l.y).0 > 0.0 && l.push(l.x - half, l.y).0 < 0.0);
    assert!(l.push(l.x, l.y + half).1 > 0.0 && l.push(l.x, l.y - half).1 < 0.0);
    assert_eq!(l.push(l.x, l.y), (0.0, 0.0));
    assert_eq!(l.push(l.x + 1.01 * l.r, l.y), (0.0, 0.0));
    // The upper left of it is lit and the lower right is in its own shade.
    let slope = (0.41 * l.r * 512.0) as i64;
    let patch = |f: &Frame, x: i64, y: i64| {
        let mut sum = 0.0;
        for dy in -4..=4 {
            for dx in -4..=4 {
                sum += light(&f.pixel(x + dx, y + dy));
            }
        }
        sum / 81.0
    };
    let (lit, was) = (
        patch(&f, mx - slope, my - slope),
        patch(&bare, mx - slope, my - slope),
    );
    assert!(lit > was + 0.2, "{lit} from {was}");
    let (shade, was) = (
        patch(&f, mx + slope, my + slope),
        patch(&bare, mx + slope, my + slope),
    );
    assert!(shade < 0.8 * was, "{shade} from {was}");
}

#[test]
fn no_place_brightens_more_than_three_times_a_second_at_the_fastest_with_music() {
    // Set far too fast, with a beat two and a half times a second, through the source a show runs.
    let mut g = GeneratorSource::new(KIND, 10.0, WHITE).with_audio_reactive(true);
    g.size = (64, 64);
    let n = most_rises(8 * RATE, |t| {
        let phase = (2.5 * t).fract();
        g.set_audio_pulse(AudioPulse {
            beat_phase: phase as f32,
            beat_hit: (-phase / 2.5 / 0.14).exp() as f32,
            ..BEAT
        });
        lights(&g.frame(t).unwrap())
    });
    assert!((1..=3).contains(&n), "{n} times in a second");
}

#[test]
fn no_place_brightens_more_than_three_times_a_second_with_two_of_them_at_night() {
    let c = Canvas::new(64, 64);
    let fastest = f64::from(KIND.fastest_safe_speed());
    for dial in [None, Some(1.0)] {
        let n = most_rises(7 * RATE, |t| {
            lights(&draw(t * fastest, c, WHITE, QUIET, dial, Some(at(1.0))))
        });
        assert!((1..=3).contains(&n), "{dial:?}: {n} times in a second");
    }
}

#[test]
fn only_one_moves_at_a_time_and_four_dashes_take_over_a_second() {
    for slot in -40..200 {
        assert!(!(darts_in(0, slot) && darts_in(1, slot)), "{slot}");
    }
    // From the end of one dash to the start of the third after it, at the fastest it may run.
    let apart = (3.0 - MOVING) * SLOT / f64::from(KIND.fastest_safe_speed());
    assert!(apart >= 1.0 - 1e-6, "{apart} s");
}

#[test]
fn the_paper_its_creases_and_the_dark_side_are_within_a_tenth_of_full_light() {
    let shown = |ink: [f64; 3]| light(&ink.map(|p| (p * 255.0).round() as u8));
    let darkest = shown(SAGE.map(|p| p * (1.0 - DARK)));
    assert!(shown(CREAM) - darkest < 0.1);
    const { assert!(CREASE < DARK) };
}

#[test]
fn dragging_the_dial_end_to_end_in_a_second_flashes_nothing() {
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE);
    g.size = (64, 64);
    let n = most_rises(3 * RATE, |t| {
        let dial = (t - 1.0).clamp(0.0, 1.0) as f32;
        let set = SourceKind::Generator {
            pattern: KIND,
            speed: 1.0,
            color: WHITE,
            audio_reactive: false,
            beats_per_cycle: None,
            dial: Some(dial),
            restart_token: 0,
        };
        FrameSource::configure(&mut g, &set);
        lights(&g.frame(180.0 + t).unwrap())
    });
    assert!(n <= 3, "{n} times in a second");
}

#[test]
fn nothing_is_white_and_only_the_crest_is_bright() {
    let c = Canvas::new(128, 128);
    let mut most = 0_u8;
    for i in 0..60 {
        let t = f64::from(i) * 0.37;
        let f = draw(t, c, WHITE, BEAT, Some(1.0), Some(at(1.0)));
        most = most.max(f.rgba.chunks_exact(4).map(top).max().unwrap());
        let bright = f.rgba.chunks_exact(4).filter(|p| top(p) > 130).count();
        let share = bright as f64 / f64::from(f.width * f.height);
        assert!(share < 0.04, "{share} of it is bright at {t} s");
    }
    assert!((150..=215).contains(&most), "the crest is {most} of 255");
    // The paper by itself is held dim.
    let bare = square(0.0, 128, None);
    assert!(bare.rgba.chunks_exact(4).all(|p| p[0] <= 101));
}

#[test]
fn the_paper_is_there_at_once_and_the_lump_swells_up_softly() {
    let mut before = lights(&square(0.0, 96, None));
    let still = square(0.2, 96, None);
    assert_eq!(
        still,
        square(0.0, 96, None),
        "paper, and nothing under it yet"
    );
    for i in 1..75 {
        let now = lights(&square(f64::from(i) / 60.0, 96, None));
        let step = now
            .iter()
            .zip(&before)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(step < 0.1, "a step of {step} at picture {i}");
        before = now;
    }
    assert_ne!(square(SLOT, 96, None), still, "and then there is one");
}

#[test]
fn it_is_drawn_on_any_shape_the_same_each_time_and_its_torn_edge_ends_in_black() {
    for (w, h) in [(320, 180), (180, 320), (200, 200)] {
        for t in [0.0, 3.3, 11.0] {
            let f = render_sized(KIND, t, WHITE, w, h);
            assert_eq!(f, render_sized(KIND, t, WHITE, w, h), "{w}x{h} at {t} s");
            assert!(f.is_consistent());
            let (right, bottom) = (i64::from(w) - 1, i64::from(h) - 1);
            let black = |x: i64, y: i64| f.pixel(x, y) == [0, 0, 0, 255];
            assert!((0..=right).all(|x| black(x, 0) && black(x, bottom)));
            assert!((0..=bottom).all(|y| black(0, y) && black(right, y)));
            let papered = f.rgba.chunks_exact(4).filter(|p| p[1] > 50).count();
            assert!(papered * 2 > (w * h) as usize, "{w}x{h}: {papered} pixels");
        }
    }
    let tiny = render_sized(KIND, 3.3, WHITE, 1, 1);
    assert_eq!((tiny.width, tiny.height), (2, 2));
}

#[test]
fn the_dial_is_how_big_the_lump_is() {
    let bare = square(0.0, 256, None);
    let changed = |dial: f32| {
        let f = square(SLOT, 256, Some(dial));
        let pixels = f.rgba.chunks_exact(4).zip(bare.rgba.chunks_exact(4));
        pixels.filter(|(a, b)| a != b).count()
    };
    let (small, large) = (changed(0.0), changed(1.0));
    assert!(small > 20 && large > 4 * small, "{small} and {large}");
    // And the source a show runs hears it.
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE).with_dial(Some(1.0), 0);
    assert_eq!(*g.frame(SLOT).unwrap(), square(SLOT, 256, Some(1.0)));
}

#[test]
fn late_at_night_there_are_two() {
    let c = Canvas::new(256, 256);
    let count = |hour: Option<ShowHour>| lumps(4.0, &c, QUIET, None, hour).len();
    assert_eq!((count(None), count(Some(at(12.0)))), (1, 1));
    assert_eq!((count(Some(at(22.99))), count(Some(at(5.01)))), (1, 1));
    assert_eq!((count(Some(at(23.5))), count(Some(at(4.0)))), (2, 2));
    // The second comes up with the clock, not all at once.
    let half = late(Some(at(23.01)));
    assert!((0.3..0.7).contains(&half), "{half}");
    // The source a show runs is told the hour, and draws the second for it.
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE);
    g.set_hour(Some(at(1.0)));
    let told = g.frame(4.0).unwrap();
    assert_eq!(*told, draw(4.0, c, WHITE, QUIET, None, Some(at(1.0))));
    assert_ne!(*told, render_sized(KIND, 4.0, WHITE, 256, 256));
}

#[test]
fn a_beat_is_a_hiccup_and_not_a_flash() {
    let c = Canvas::new(256, 256);
    let still = lights(&draw(SLOT, c, WHITE, QUIET, None, None));
    let hit = lights(&draw(SLOT, c, WHITE, BEAT, None, None));
    let grown = still.iter().zip(&hit).map(|(a, b)| b - a);
    let most = grown.fold(0.0, f64::max);
    assert!(most > 0.01 && most < 0.1, "{most}");
}

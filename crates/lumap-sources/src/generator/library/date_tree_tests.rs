//! The tree through the year: four dates told apart, a year with no seam, how it grows, how it
//! fits a door and a shelf, and that it is safe to look at.

use super::super::super::{render_sized, GeneratorSource};
use super::*;
use crate::timepiece::DEFAULT_SUN;
use crate::FrameSource;

const WHITE: [f32; 4] = [1.0; 4];
/// Long after the year has run: the tree is at rest on its day.
const AT_REST: f64 = 100.0;
/// The middle of a song, no beat of its own.
const SONG: AudioPulse = AudioPulse {
    env: 0.8,
    bass: 0.9,
    beat_phase: 0.5,
    beat_hit: 0.0,
};

/// The show on a date, at a time of day in seconds.
fn on(date: (i32, u32, u32), seconds: f64) -> ShowHour {
    ShowHour {
        seconds,
        date,
        sun: DEFAULT_SUN,
    }
}

/// The dial set to hold a day of the year.
fn held(day: u32) -> Option<f32> {
    Some(GeneratorKind::DateTree.dial().unwrap().at(f64::from(day)))
}

/// 15 January, 20 April, 10 July and 25 October, as days of the year.
const FOUR: [u32; 4] = [15, 110, 191, 298];

fn draw_on(day: u32, t: f64, w: u32, h: u32) -> Frame {
    let c = Canvas::new(w, h);
    tuned(t, c, WHITE, AudioPulse::QUIET, held(day), None)
}

fn count(f: &Frame, is: impl Fn(i32, i32, i32) -> bool) -> usize {
    f.rgba
        .chunks_exact(4)
        .filter(|p| is(i32::from(p[0]), i32::from(p[1]), i32::from(p[2])))
        .count()
}

fn pink(f: &Frame) -> usize {
    count(f, |r, g, b| r > b + 10 && b > g + 10 && r > 60)
}

fn green(f: &Frame) -> usize {
    count(f, |r, g, b| g > r + 20 && g > b + 20)
}

fn orange(f: &Frame) -> usize {
    count(f, |r, g, b| r > 150 && r > g + 30 && g > b + 10)
}

fn lit(f: &Frame) -> usize {
    count(f, |r, g, b| r + g + b > 30)
}

fn total(f: &Frame) -> u64 {
    f.rgba
        .chunks_exact(4)
        .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
        .sum()
}

/// The mean change of a pixel's red, green or blue, in 8-bit steps.
fn apart(a: &Frame, b: &Frame) -> f64 {
    let sum: u64 = a
        .rgba
        .iter()
        .zip(&b.rgba)
        .map(|(p, q)| u64::from(p.abs_diff(*q)))
        .sum();
    sum as f64 / (f64::from(a.width * a.height) * 3.0)
}

#[test]
fn four_dates_are_told_apart_at_a_glance() {
    // At the size on a wall, and as small as a tile in the Library.
    for size in [256, 96] {
        let [january, april, july, october] = FOUR.map(|d| draw_on(d, AT_REST, size, size));
        let seasons: [(fn(&Frame) -> usize, &str, &Frame); 3] = [
            (pink, "blossom", &april),
            (green, "green", &july),
            (orange, "orange", &october),
        ];
        for (colour, name, of) in seasons {
            let most = colour(of);
            assert!(most > (size * size) as usize / 20, "{name}: {most}");
            for other in [&january, &april, &july, &october] {
                if !std::ptr::eq(other, of) {
                    let less = colour(other);
                    assert!(less * 2 < most, "{name} at {size}: {less} and {most}");
                }
            }
        }
        assert!(
            lit(&january) * 5 < lit(&july) * 4,
            "bare twigs light less than leaves"
        );
    }
}

#[test]
fn a_bare_tree_in_january_has_snow_and_a_robin_on_it() {
    for size in [256, 96] {
        let f = draw_on(15, AT_REST, size, size);
        let snow = count(&f, |r, _, b| b > r + 10 && b > 120);
        assert!(snow > size as usize / 4, "{snow} snowy pixels at {size}");
        assert!(orange(&f) > size as usize / 48, "a robin at {size}");
        assert_eq!(green(&f), 0, "no leaf at {size}");
    }
}

#[test]
fn no_snow_lies_across_the_upright_trunk_where_its_pieces_meet() {
    let tree = Tree::of(&Canvas::new(256, 256));
    let trunk = tree
        .wood
        .iter()
        .filter(|w| w.cover > 0.0 && f64::from(w.grows) < TRUNK_SHARE);
    let most = trunk.map(|w| w.snow).fold(0.0, f32::max);
    assert!(most < 0.4, "{most}");
}

#[test]
fn the_last_night_of_the_year_meets_its_first_morning() {
    let c = Canvas::new(128, 128);
    let at = |hour| tuned(AT_REST, c, WHITE, AudioPulse::QUIET, None, Some(hour));
    // A year of 365 days and one of 366.
    for year in [2026, 2028] {
        let last = at(on((year, 12, 31), 86_399.0));
        let first = at(on((year + 1, 1, 1), 1.0));
        assert!(apart(&last, &first) < 0.05, "{}", apart(&last, &first));
    }
    // Nor does any other midnight jump: 25 October, when leaves are letting go.
    let (night, morning) = (
        at(on((2026, 10, 25), 86_399.0)),
        at(on((2026, 10, 26), 1.0)),
    );
    assert!(apart(&night, &morning) < 0.05);
}

#[test]
fn it_runs_through_a_whole_year_and_stops_at_the_day_of_the_show() {
    let day = |year, month, date| stops_at(None, Some(on((year, month, date), 0.0)));
    assert_eq!(day(2026, 1, 1), 0.0);
    assert_eq!(day(2026, 7, 10), 190.0);
    assert!((day(2028, 12, 31) - 365.0 * 365.0 / 366.0).abs() < 1e-9);
    // A held day wins over the show's; the dial at nought gives it back.
    let october = Some(on((2026, 10, 25), 0.0));
    assert_eq!(stops_at(held(15), october), 14.5);
    assert_eq!(stops_at(held(0), october), 297.0);
    // It starts on the day it stops, and on the way each day comes once, in order.
    let stop = 297.0;
    assert_eq!(day_at(0.0, stop), stop);
    assert_eq!(day_at(GROWS + RUNS, stop), stop);
    assert_eq!(day_at(1e6, stop), stop);
    let mut gone = 0.0;
    for i in 0..600 {
        let t = GROWS + RUNS * f64::from(i) / 600.0;
        let next = GROWS + RUNS * f64::from(i + 1) / 600.0;
        let step = (day_at(next, stop) - day_at(t, stop) + DAYS + 1.0).rem_euclid(DAYS) - 1.0;
        assert!((0.0..1.0).contains(&step) || step.abs() < 1e-6, "{step}");
        gone += step;
    }
    assert!((gone - DAYS).abs() < 1e-6, "{gone}");
}

#[test]
fn the_show_reaches_it_through_its_dial_and_its_date() {
    let c = Canvas::new(256, 256);
    // The dial, as the settings turn it.
    let mut source =
        GeneratorSource::new(GeneratorKind::DateTree, 1.0, WHITE).with_dial(held(191), 0);
    let july = tuned(AT_REST, c, WHITE, AudioPulse::QUIET, held(191), None);
    assert_eq!(*source.frame(AT_REST).unwrap(), july);
    // The date of the show, as the editor tells it every frame.
    let mut source = GeneratorSource::new(GeneratorKind::DateTree, 1.0, WHITE);
    let hour = Some(on((2026, 10, 25), 0.0));
    source.set_hour(hour);
    let october = tuned(AT_REST, c, WHITE, AudioPulse::QUIET, None, hour);
    assert_eq!(*source.frame(AT_REST).unwrap(), october);
    assert_ne!(july, october);
}

#[test]
fn it_grows_from_nothing_and_no_moment_of_the_year_is_a_cut() {
    let c = Canvas::new(96, 96);
    let at = |t| tuned(t, c, WHITE, AudioPulse::QUIET, held(191), None);
    let mut before = at(0.0);
    assert_eq!(total(&before), 0, "nothing yet");
    for i in 1..=660 {
        let now = at(f64::from(i) / 10.0);
        let change = apart(&before, &now);
        assert!(change < 12.0, "{change} at {} s", f64::from(i) / 10.0);
        before = now;
    }
    // Part of the way up, only the trunk is there: the middle of the bottom, and no crown.
    let young = at(2.0);
    assert!(young.pixel(48, 95)[0] > 40, "{:?}", young.pixel(48, 95));
    for y in 0..40 {
        for x in 0..96 {
            assert_eq!(young.pixel(x, y)[..3], [0, 0, 0], "{x},{y}");
        }
    }
}

#[test]
fn it_fits_a_door_a_shelf_and_a_square_and_stands_on_the_bottom_edge() {
    for (w, h) in [(256, 256), (512, 128), (120, 264), (341, 192)] {
        let f = draw_on(191, AT_REST, w, h);
        assert_eq!((f.width, f.height), (w, h));
        let on = |x: u32, y: u32| f.pixel(i64::from(x), i64::from(y))[..3] != [0, 0, 0];
        assert!(on(w / 2, h - 1), "the trunk meets the edge at {w}x{h}");
        let columns = (0..w).filter(|&x| (0..h).any(|y| on(x, y))).count();
        let rows = (0..h).filter(|&y| (0..w).any(|x| on(x, y))).count();
        assert!(columns * 10 > w as usize * 6, "{columns} across {w}x{h}");
        assert!(rows * 10 > h as usize * 8, "{rows} down {w}x{h}");
        // The sides and the top end in black, and the dark round the tree is true black.
        assert!((0..h).all(|y| !on(0, y) && !on(w - 1, y)), "{w}x{h}");
        assert!((0..w).all(|x| !on(x, 0)), "{w}x{h}");
        let black = count(&f, |r, g, b| r + g + b == 0);
        assert!(
            black * 10 > f.rgba.len() / 4 * 3,
            "{black} black at {w}x{h}"
        );
    }
    // Too small to hold a tree is no trouble.
    for (w, h) in [(2, 2), (2, 300), (300, 2), (16, 16)] {
        assert!(draw_on(298, AT_REST, w, h).is_consistent());
    }
}

#[test]
fn nothing_is_pure_white_and_pale_things_are_small() {
    for day in FOUR.into_iter().chain([1, 60, 85, 355]) {
        for (t, pulse) in [(AT_REST, AudioPulse::QUIET), (103.3, SONG)] {
            let f = tuned(t, Canvas::new(256, 256), WHITE, pulse, held(day), None);
            let brightest = f.rgba.chunks_exact(4).map(|p| p[0].max(p[1]).max(p[2]));
            assert!(brightest.max().unwrap() <= 236, "day {day}");
            let pale = count(&f, |r, g, b| r.min(g).min(b) > 180);
            assert!(pale * 10 < 256 * 256, "{pale} pale pixels on day {day}");
        }
    }
}

/// Pictures a second that the counts below look at.
const RATE: usize = 30;

/// The most times in any one second that a place, an eighth of the picture across, brightens by
/// a tenth of full light, over the 64 by 64 pictures `draw` gives for 0 up to `frames`.
fn most_rises(frames: usize, draw: impl Fn(usize) -> Frame) -> usize {
    let mut lit = vec![Vec::new(); 64];
    for i in 0..frames {
        let f = draw(i);
        for (n, place) in lit.iter_mut().enumerate() {
            let (left, top) = (n % 8 * 8, n / 8 * 8);
            let mut sum = 0;
            for y in top..top + 8 {
                for x in left..left + 8 {
                    let p = f.pixel(x as i64, y as i64);
                    sum += u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
                }
            }
            place.push(f64::from(sum) / (64.0 * 3.0 * 255.0));
        }
    }
    let mut most = 0;
    for place in &lit {
        let (mut low, mut high, mut rising) = (place[0], place[0], false);
        let mut rises = Vec::new();
        for (i, &v) in place.iter().enumerate() {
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
        for from in &rises {
            let near = rises.iter().filter(|i| (*from..from + RATE).contains(i));
            most = most.max(near.count());
        }
    }
    most
}

#[test]
fn no_place_brightens_more_than_three_times_a_second_at_ten_times_the_speed() {
    // The whole run and a while of rest, to loud music.
    let c = Canvas::new(64, 64);
    let most = most_rises(RATE * 9, |i| {
        let t = i as f64 / RATE as f64;
        let pulse = AudioPulse {
            bass: (0.6 + 0.4 * (2.0 * t).sin()) as f32,
            beat_hit: if i % 10 == 0 { 1.0 } else { 0.0 },
            ..SONG
        };
        tuned(10.0 * t, c, WHITE, pulse, held(298), None)
    });
    // Once at least: it grows out of the dark, so the count sees it.
    assert!((1..=3).contains(&most), "{most}");
}

#[test]
fn its_day_dragged_from_end_to_end_in_a_second_is_no_flashing() {
    // Minutes into the show, the day dragged up or down in one second, then held.
    let c = Canvas::new(64, 64);
    let ways: [(&str, fn(f64) -> f64); 2] = [("up", |f| f), ("down", |f| 1.0 - f)];
    for (name, way) in ways {
        let most = most_rises(RATE * 2, |i| {
            let t = 300.0 + i as f64 / RATE as f64;
            let dial = way((i as f64 / RATE as f64).min(1.0)) as f32;
            tuned(t, c, WHITE, AudioPulse::QUIET, Some(dial), None)
        });
        assert!((1..=3).contains(&most), "{name}: {most}");
    }
}

#[test]
fn at_rest_it_lives_and_the_music_stirs_it_but_a_beat_alone_does_not() {
    let c = Canvas::new(192, 192);
    for day in FOUR {
        let at = |t, pulse| tuned(t, c, WHITE, pulse, held(day), None);
        let still = at(AT_REST, AudioPulse::QUIET);
        assert_eq!(still, at(AT_REST, AudioPulse::QUIET), "the same picture");
        assert_ne!(still, at(AT_REST + 1.0, AudioPulse::QUIET), "day {day}");
        let beat = AudioPulse {
            beat_hit: 1.0,
            ..AudioPulse::QUIET
        };
        assert_eq!(still, at(AT_REST, beat), "a beat is no flash");
    }
    let july = |pulse| tuned(AT_REST, c, WHITE, pulse, held(191), None);
    assert_ne!(july(AudioPulse::QUIET), july(SONG), "leaves shiver");
    // Told nothing it is the tree of the March equinox.
    let untold = tuned(
        AT_REST,
        c,
        WHITE,
        AudioPulse::QUIET,
        None,
        Some(ShowHour::UNTOLD),
    );
    assert_eq!(
        render_sized(GeneratorKind::DateTree, AT_REST, WHITE, 192, 192),
        untold
    );
}

#[test]
fn the_trees_kept_are_few_and_the_same_as_new_ones() {
    let first = draw_on(191, AT_REST, 40, 40);
    for w in 41..60 {
        draw_on(191, 0.5, w, 40);
    }
    assert!(KEPT.lock().unwrap().len() <= KEPT_SIZES);
    assert_eq!(draw_on(191, AT_REST, 40, 40), first);
}

use super::*;
use crate::generator::{render_live, render_sized, GeneratorSource};
use crate::FrameSource;
use lumap_core::project::SourceKind;

const KIND: GeneratorKind = GeneratorKind::WillItHitTheCorner;
const WHITE: [f32; 4] = [1.0; 4];
/// A square, a door, a wide wall and a long beam.
const SHAPES: [(u32, u32); 4] = [(256, 256), (181, 362), (341, 192), (512, 128)];
/// When it goes into its first two corners at speed 1, four minutes apart.
const CORNERS: [f64; 2] = [120.0, 360.0];

/// The first and last lit column and row of a picture.
fn lit_box(f: &Frame) -> (u32, u32, u32, u32) {
    let (mut left, mut right, mut top, mut bottom) = (u32::MAX, 0, u32::MAX, 0);
    for y in 0..f.height {
        for x in 0..f.width {
            if f.pixel(i64::from(x), i64::from(y))[..3] != [0, 0, 0] {
                (left, right) = (left.min(x), right.max(x));
                (top, bottom) = (top.min(y), bottom.max(y));
            }
        }
    }
    (left, right, top, bottom)
}

#[test]
fn it_goes_exactly_into_a_corner_at_the_set_time_on_every_shape() {
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        for minutes in (1..=10).map(f64::from) {
            let (across, down) = crossings(&c, minutes * 60.0);
            assert_eq!((across % 2.0, down % 2.0), (1.0, 1.0), "{w}x{h}");
            let mut last = None;
            for n in 0..4 {
                let t = minutes * 60.0 * (0.5 + f64::from(n));
                let m = Moment::at(t, &c, minutes);
                // From the badge's side to the picture's edge, across and down, in pixels.
                let gap = |at: f64, long: f64| (at.min(long - at) - HALF) / c.px;
                let gaps = (gap(m.at.0, c.ax), gap(m.at.1, c.ay));
                assert!(
                    gaps.0 < 0.501 && gaps.1 < 0.501,
                    "{w}x{h}, corner {n} at {t} s: {gaps:?} pixels off"
                );
                // The next one is the corner across from it.
                let corner = (m.at.0 > 0.5 * c.ax, m.at.1 > 0.5 * c.ay);
                if let Some((right, bottom)) = last {
                    assert_eq!(corner, (!right, !bottom), "{w}x{h}, corner {n}");
                }
                last = Some(corner);
            }
        }
        // And so it is drawn: lit right into the corner, and nothing else lit yet.
        for t in CORNERS {
            let (left, right, top, bottom) = lit_box(&render_sized(KIND, t, WHITE, w, h));
            assert!(left == 0 || right == w - 1, "{w}x{h} at {t} s");
            assert!(top == 0 || bottom == h - 1, "{w}x{h} at {t} s");
            let side = 2.0 * HALF / c.px;
            for lit in [right - left + 1, bottom - top + 1] {
                assert!((f64::from(lit) - side).abs() <= 2.0, "{w}x{h}: {lit}");
            }
        }
    }
}

#[test]
fn it_never_leaves_the_surface_and_goes_into_no_corner_in_between() {
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        for minutes in (1..=10).map(f64::from) {
            let seconds = minutes * 60.0;
            for i in 0..(seconds * 20.0) as u32 {
                let t = f64::from(i) / 20.0;
                let m = Moment::at(t, &c, minutes);
                for (at, long) in [(m.at.0, c.ax), (m.at.1, c.ay)] {
                    assert!(
                        at - HALF > 0.0 && at + HALF < long,
                        "{w}x{h} at {t} s: {at} of {long}"
                    );
                }
                if (t - 0.5 * seconds).abs() > 1.0 {
                    assert!(m.miss > 0.5 * c.px, "{w}x{h}, {minutes} min: in at {t} s");
                }
            }
        }
    }
}

#[test]
fn it_nearly_goes_in_several_times_first_and_winces_only_then() {
    for (w, h) in [(256, 256), (181, 362), (341, 192)] {
        let c = Canvas::new(w, h);
        let (mut misses, mut wincing) = (0, false);
        // From just after the first corner to just before the second.
        for i in 0..4600 {
            let m = Moment::at(CORNERS[0] + 7.0 + f64::from(i) / 20.0, &c, MINUTES);
            let now = m.wince > 0.5;
            misses += usize::from(now && !wincing);
            wincing = now;
            assert!(!now || m.miss < 0.2, "{w}x{h}: it winces at nothing");
        }
        assert!(misses >= 4, "{w}x{h}: {misses} near misses");
        // It does not wince at the one that goes in: it cheers.
        let m = Moment::at(CORNERS[0], &c, MINUTES);
        assert_eq!((m.wince, m.cheer), (0.0, 1.0));
    }
}

#[test]
fn it_sets_out_green_from_the_middle_looking_where_it_goes() {
    let c = Canvas::new(181, 362);
    let m = Moment::at(0.0, &c, MINUTES);
    assert!((m.at.0 - 0.5 * c.ax).abs() < 1e-9 && (m.at.1 - 0.5 * c.ay).abs() < 1e-9);
    assert_eq!(m.colour, COLOURS[0]);
    let mut colours = 1;
    let mut before = m;
    for i in 1..6000 {
        let m = Moment::at(f64::from(i) / 100.0, &c, MINUTES);
        let (dx, dy) = (m.at.0 - before.at.0, m.at.1 - before.at.1);
        // Away from an edge it looks the way it moves, and it is one of its five colours or
        // on the way from one to the next.
        assert!(m.look.0.abs() < 0.5 || m.look.0 * dx > 0.0, "{i}");
        assert!(m.look.1.abs() < 0.5 || m.look.1 * dy > 0.0, "{i}");
        for (now, then) in m.colour.iter().zip(before.colour) {
            assert!((now - then).abs() < 0.07, "{i}");
        }
        colours += usize::from(COLOURS.contains(&m.colour) && !COLOURS.contains(&before.colour));
        before = m;
    }
    assert!(colours >= 8, "a minute of bounces: {colours}");
}

#[test]
fn a_bounce_changes_the_colour_and_not_the_light() {
    for colour in COLOURS {
        let given = light(colour);
        assert!((given - 0.5).abs() < 0.03, "{colour:?} gives {given}");
    }
}

/// A white tint, strong ones, a warm one, one only just off white and a dim grey.
const TINTS: [[f32; 4]; 9] = [
    WHITE,
    [1.0, 0.0, 0.0, 1.0],
    [0.0, 1.0, 0.0, 1.0],
    [0.0, 0.0, 1.0, 1.0],
    [0.0, 1.0, 1.0, 1.0],
    [1.0, 1.0, 0.0, 1.0],
    [1.0, 0.5, 0.25, 1.0],
    [1.0, 1.0, 0.95, 1.0],
    [0.3, 0.3, 0.3, 1.0],
];

#[test]
fn its_face_is_another_colour_and_no_tint_makes_it_or_a_bounce_another_light() {
    let mix = |a: [f64; 3], b: [f64; 3], by: f64| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * by);
    for (i, (colour, face)) in COLOURS.into_iter().zip(FACES).enumerate() {
        let apart: f64 = (0..3).map(|n| (colour[n] - face[n]).abs()).sum();
        assert!(apart > 0.7, "{i}: a face that shows: {apart}");
        for drawn in [colour, face] {
            let kept = even(drawn, WHITE);
            let moved = (0..3).any(|n| (kept[n] - drawn[n]).abs() > 1e-9);
            assert!(!moved, "{i}: white leaves its colours: {kept:?}");
        }
    }
    for tint in TINTS {
        let tinted = |rgb: [f64; 3]| light([0, 1, 2].map(|i| rgb[i] * f64::from(tint[i])));
        let mut bodies = (1.0_f64, 0.0_f64);
        for (i, (colour, face)) in COLOURS.into_iter().zip(FACES).enumerate() {
            // All through a turn of the colour, and through the soft edge of an eye.
            for turned in (0..=20).map(|n| f64::from(n) / 20.0) {
                let next = (i + 1) % 5;
                let body = even(mix(colour, COLOURS[next], turned), tint);
                let face = even(mix(face, FACES[next], turned), tint);
                let given = tinted(body);
                bodies = (bodies.0.min(given), bodies.1.max(given));
                for edge in (0..=20).map(|n| f64::from(n) / 20.0) {
                    let gap = (given - tinted(mix(body, face, edge))).abs();
                    assert!(gap < 0.09, "{tint:?}, {i}, {turned}, {edge}: {gap}");
                }
            }
        }
        assert!(bodies.1 - bodies.0 < 0.08, "{tint:?}: {bodies:?}");
    }
}

/// How much light each eighth of a picture across and down gives, row by row.
fn place_light(f: &Frame) -> Vec<f64> {
    let (w, h) = (f.width as usize, f.height as usize);
    let mut lit = vec![(0.0, 0.0); 64];
    for (i, p) in f.rgba.chunks_exact(4).enumerate() {
        let (x, y) = (i % w, i / w);
        let place = &mut lit[y * 8 / h * 8 + x * 8 / w];
        place.0 += light([p[0], p[1], p[2]].map(|v| f64::from(v) / 255.0));
        place.1 += 1.0;
    }
    lit.into_iter().map(|(sum, n)| sum / n).collect()
}

/// How often `lit` rises by a tenth of full light in the worst second of it, at 30 a second.
fn most_rises(lit: &[f64]) -> usize {
    let (mut low, mut high, mut up) = (lit[0], lit[0], false);
    let mut rises = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        if up {
            high = high.max(v);
            if high - v >= 0.1 {
                (up, low) = (false, v);
            }
        } else {
            low = low.min(v);
            if v - low >= 0.1 {
                (up, high) = (true, v);
                rises.push(i);
            }
        }
    }
    let in_a_second = |i: &usize| rises.iter().filter(|r| (*i..i + 30).contains(r)).count();
    rises.iter().map(in_a_second).max().unwrap_or(0)
}

#[test]
fn no_place_lights_up_more_than_twice_a_second_even_at_speed_ten() {
    assert_eq!(
        KIND.safe_speed(10.0),
        10.0,
        "it is drawn as fast as it is set"
    );
    for (w, h) in [(64, 64), (48, 96), (96, 54)] {
        let c = Canvas::new(w, h);
        for minutes in [1.0, 4.0] {
            let (across, down) = crossings(&c, minutes * 60.0);
            assert!((across + down) / (minutes * 6.0) <= 2.0, "{w}x{h}");
        }
        // An eighth of the picture each way is a place; two corners go by.
        let mut places = vec![Vec::new(); 64];
        for i in 0..1440 {
            let f = render_sized(KIND, f64::from(i) / 3.0, WHITE, w, h);
            for (place, lit) in places.iter_mut().zip(place_light(&f)) {
                place.push(lit);
            }
        }
        let worst = places.iter().map(|p| most_rises(p)).max().unwrap();
        assert!((1..=2).contains(&worst), "{w}x{h}: {worst} a second");
    }
}

#[test]
fn no_pixel_lights_up_more_than_three_times_a_second_under_any_tint_or_beat() {
    // Drawn large enough for an eye to be whole pixels: the first corner and the bounces before
    // it at speed 10, then a slow drift, the beat hitting on every other picture.
    let (w, h) = (96, 96);
    for tint in TINTS {
        for (from, speed) in [(90.0, 10.0), (100.0, 0.5)] {
            let mut pixels = vec![Vec::new(); 96 * 96];
            for i in 0..150 {
                let pulse = AudioPulse {
                    env: 1.0,
                    bass: 1.0,
                    beat_phase: 0.0,
                    beat_hit: (i % 2) as f32,
                };
                let t = from + speed * f64::from(i) / 30.0;
                let f = render_live(KIND, t, tint, w, h, pulse);
                for (pixel, p) in pixels.iter_mut().zip(f.rgba.chunks_exact(4)) {
                    pixel.push(light([p[0], p[1], p[2]].map(|v| f64::from(v) / 255.0)));
                }
            }
            let worst = pixels.iter().map(|p| most_rises(p)).max().unwrap();
            assert!(worst <= 3, "{tint:?} at speed {speed}: {worst} a second");
        }
    }
}

/// The look as a project holds it, with its dial at `dial`.
fn set_to(speed: f32, dial: f32) -> SourceKind {
    SourceKind::Generator {
        pattern: KIND,
        speed,
        color: WHITE,
        audio_reactive: false,
        beats_per_cycle: None,
        dial: Some(dial),
        restart_token: 0,
    }
}

#[test]
fn the_dial_dragged_from_end_to_end_while_it_runs_does_not_flash() {
    let mut g = GeneratorSource::new(KIND, 10.0, WHITE);
    g.size = (64, 64);
    let mut places = vec![Vec::new(); 64];
    // Two and a half minutes into a show at the fastest speed, looked at 30 times a second: a
    // second of it left alone, a drag through 30 steps in a second, then a step every 0.6 s,
    // as slowly as it can start off again in between, and a second left alone.
    for i in 0..240 {
        let step = i - 30;
        if (0..30).contains(&step) || ((30..180).contains(&step) && step % 18 == 0) {
            FrameSource::configure(&mut g, &set_to(10.0, (step % 30) as f32 / 29.0));
        }
        let f = g.frame(150.0 + f64::from(i) / 30.0).unwrap();
        if step == 29 {
            let start = render_sized(KIND, 0.0, WHITE, 64, 64);
            assert_eq!(*f, start, "it waits in the middle");
        }
        for (place, lit) in places.iter_mut().zip(place_light(&f)) {
            place.push(lit);
        }
    }
    let worst = places.iter().map(|p| most_rises(p)).max().unwrap();
    assert!((1..=3).contains(&worst), "{worst} a second");
}

#[test]
fn the_dial_sets_the_minutes_from_one_corner_to_the_next() {
    // Ten minutes, so it is in its first corner after five; at four it is nowhere near one.
    for (dial, minutes, hits) in [(Some(1.0), 10.0, true), (None, 4.0, false)] {
        let mut g = GeneratorSource::new(KIND, 1.0, WHITE).with_dial(dial, 0);
        let f = g.frame(300.0).unwrap();
        let c = Canvas::new(256, 256);
        assert_eq!(*f, bounce(300.0, c, WHITE, AudioPulse::QUIET, minutes));
        let (left, right, top, bottom) = lit_box(&f);
        let touches = (left == 0 || right == 255) && (top == 0 || bottom == 255);
        assert_eq!(touches, hits, "{minutes} minutes");
    }
}

#[test]
fn it_is_never_white_and_leaves_the_wall_black() {
    for (w, h) in SHAPES {
        for t in [0.0, 5.5, 119.5, 120.0, 121.0, 122.5, 124.5, 361.5] {
            let f = render_sized(KIND, t, WHITE, w, h);
            let pixels = f.rgba.chunks_exact(4);
            assert!(
                pixels.clone().all(|p| p[0].min(p[1]).min(p[2]) < 200),
                "{w}x{h} at {t} s: a white pixel"
            );
            let black = pixels.filter(|p| p[..3] == [0, 0, 0]).count();
            let share = black as f64 / f64::from(w * h);
            assert!(
                share > 0.85 && share < 0.999,
                "{w}x{h} at {t} s: {share} black"
            );
        }
    }
}

#[test]
fn the_corners_light_grows_out_of_it_and_fades_away() {
    let c = Canvas::new(181, 362);
    for corner in [(0.0, 0.0), (1.0, 1.0)] {
        let shown = |since: f64| -> f64 {
            let mut dots = vec![[0.0; 3]; 181 * 362];
            celebrate(&mut dots, &c, corner, since);
            dots.iter().flatten().sum()
        };
        let steps: Vec<f64> = (0..=180).map(|i| shown(f64::from(i) / 30.0)).collect();
        let most = steps.iter().copied().fold(0.0, f64::max);
        assert!(most > 100.0, "{most}");
        assert!(steps[0] < 1e-9 && steps[180] < 1e-9);
        for pair in steps.windows(2) {
            assert!((pair[1] - pair[0]).abs() < 0.1 * most, "a jump: {pair:?}");
        }
    }
    // It runs out from the corner along both edges: near it first, the far ends later.
    let mut dots = vec![[0.0; 3]; 181 * 362];
    celebrate(&mut dots, &c, (0.0, 0.0), 1.0);
    let lit = |x: usize, y: usize| dots[y * 181 + x][1] > 0.1;
    assert!(lit(40, 0) && lit(0, 40));
    assert!(!lit(180, 0) && !lit(0, 361));
}

#[test]
fn it_blinks_on_the_beat_and_the_music_takes_none_of_its_light() {
    let between = AudioPulse {
        env: 0.8,
        bass: 0.6,
        beat_phase: 0.5,
        beat_hit: 0.0,
    };
    let beat = AudioPulse {
        beat_phase: 0.0,
        beat_hit: 1.0,
        ..between
    };
    let draw = |pulse| render_live(KIND, 1.0, WHITE, 256, 256, pulse);
    let quiet = render_sized(KIND, 1.0, WHITE, 256, 256);
    assert_eq!(draw(between), quiet, "the same as with no music");
    let blinking = draw(beat);
    assert_ne!(blinking, quiet);
    let changed = blinking
        .rgba
        .chunks_exact(4)
        .zip(quiet.rgba.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count();
    // Its eyes, of a badge 56 pixels a side.
    assert!((4..200).contains(&changed), "{changed} pixels");
}

#[test]
fn it_draws_the_same_every_time_at_any_size_and_any_time() {
    for (w, h) in [(2, 2), (40, 7), (7, 40), (96, 54), (54, 96), (64, 64)] {
        for t in [-500.0, 0.0, 121.0, 1e7] {
            let f = render_sized(KIND, t, WHITE, w, h);
            assert_eq!((f.width, f.height), (w, h));
            assert_eq!(f, render_sized(KIND, t, WHITE, w, h));
            assert!(f.rgba.chunks_exact(4).any(|p| p[..3] != [0, 0, 0]));
        }
    }
}

//! Tests of *Colours you made up* ([`super`]): the grey is grey, the colours are even and
//! opposite, and what a room sees of it is safe.

use super::*;
use crate::generator::{render_live, render_sized, GeneratorSource};
use crate::FrameSource;
use lumap_core::project::SourceKind;

const KIND: GeneratorKind = GeneratorKind::ColoursYouMadeUp;
const WHITE: [f32; 4] = [1.0; 4];
/// Into a round: staring, with the words gone, and the grey picture.
const STARING: f64 = FADE_IN + 0.9 * STARE;
const GREYED: f64 = FADE_IN + STARE + 0.5 * GREY;

/// The look as the show draws it, `t` seconds in.
fn at(t: f64, w: u32, h: u32) -> Frame {
    render_sized(KIND, t, WHITE, w, h)
}

/// The brightest red, green or blue in a picture.
fn brightest(f: &Frame) -> u8 {
    f.rgba
        .chunks_exact(4)
        .flat_map(|p| p[..3].iter().copied())
        .max()
        .unwrap()
}

/// How much light a pixel gives, 0 to 1.
fn light(p: [u8; 4]) -> f64 {
    brightness([0, 1, 2].map(|i| to_light(f64::from(p[i]) / 255.0)))
}

#[test]
fn the_grey_picture_has_no_colour_at_all() {
    for scene in 0..4 {
        let f = at(f64::from(scene) * round(STARE) + GREYED, 256, 192);
        assert!(
            f.rgba.chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2]),
            "picture {scene} has a colour in it"
        );
        // It is a picture, not a flat grey, and nowhere near white.
        let shades: std::collections::HashSet<u8> = f.rgba.chunks_exact(4).map(|p| p[0]).collect();
        assert!(shades.len() > 40, "picture {scene}: {} greys", shades.len());
        assert!(brightest(&f) <= 204, "picture {scene}: {}", brightest(&f));
    }
}

#[test]
fn the_stared_at_picture_is_strongly_coloured_and_equally_bright_all_over() {
    let c = Canvas::new(256, 192);
    for scene in 0..4 {
        let f = at(f64::from(scene) * round(STARE) + STARING, c.w, c.h);
        let (mut seen, mut strong) = (0, 0);
        for y in 0..c.h {
            for x in 0..c.w {
                let (u, v) = c.uv(x, y);
                let (px, py) = c.sq(u, v);
                // Inside the soft edge, and off the dot.
                if c.border(u, v) < 0.08 || px.hypot(py) < 0.05 {
                    continue;
                }
                let p = f.pixel(i64::from(x), i64::from(y));
                assert!(
                    (light(p) - EVEN).abs() < 0.015,
                    "picture {scene} at {x},{y}: {p:?} gives {}",
                    light(p)
                );
                seen += 1;
                let (most, least) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
                strong += u32::from(most - least > 80);
            }
        }
        assert!(
            strong * 2 > seen,
            "picture {scene}: {strong} of {seen} strong"
        );
    }
}

#[test]
fn a_red_poppy_is_stared_at_as_blue_green_and_a_blue_sky_as_orange() {
    let [r, g, b] = opposite(RED);
    assert!(r < 0.1 && g > 0.5 && b > 0.5, "{r} {g} {b}");
    let [r, g, b] = opposite(sky(0.0));
    assert!(r > g && g > b && b < 0.1, "{r} {g} {b}");
    let [r, g, b] = opposite(YELLOW);
    assert!(b > 0.7 && r < 0.3 && g < 0.6, "{r} {g} {b}");
    // What has no colour has no opposite: the even grey.
    let plain = opposite([0.5; 3]);
    assert!(plain.iter().all(|p| (p - from_light(EVEN)).abs() < 1e-9));
    // On the wall: the poppy at (0.68, 0.72), off its dark heart.
    let one = round(STARE);
    let p = at(one + STARING, 200, 200).pixel(148, 134);
    assert!(p[1] > 120 && p[2] > 120 && p[0] < 60, "{p:?}");
}

#[test]
fn a_round_is_one_change_to_grey_between_fades() {
    let start = moment(0.0, STARE);
    assert_eq!((start.level, start.words, start.dot), (0.0, 1.0, 1.0));
    let staring = moment(STARING, STARE);
    assert_eq!((staring.level, staring.turned), (1.0, 0.0));
    assert_eq!((staring.words, staring.dot), (0.0, 1.0), "only the dot");
    let grey = moment(GREYED, STARE);
    assert_eq!((grey.level, grey.turned, grey.dot), (1.0, 1.0, 1.0));
    // The rest is truly dark, and gets the next picture ready.
    let dark = FADE_IN + STARE + GREY + FADE_OUT + 1.0;
    let rest = moment(dark, STARE);
    assert_eq!((rest.level, rest.dot, rest.scene), (0.0, 0.0, 1));
    assert_eq!(brightest(&at(dark, 64, 48)), 0);
    // Four pictures, then the first again; backwards in time it is still one of them.
    let scenes = [0.0, 1.0, 2.0, 3.0, 4.0, -1.0].map(|n| moment(n * round(STARE), STARE).scene);
    assert_eq!(scenes, [0, 1, 2, 3, 0, 3]);
    // Nothing is ever cut: in a sixtieth of a second no part moves by more than an eighth.
    for i in 0..(60.0 * 4.0 * round(STARE)) as u32 {
        let t = f64::from(i) / 60.0;
        let (now, next) = (moment(t, STARE), moment(t + 1.0 / 60.0, STARE));
        for (a, b) in [
            (now.level, next.level),
            (now.words, next.words),
            (now.dot, next.dot),
            (now.level * now.turned, next.level * next.turned),
        ] {
            assert!((a - b).abs() < 0.125, "{a} to {b} at {t} s");
        }
    }
}

#[test]
fn a_longer_staring_time_puts_the_change_off_and_nothing_else() {
    for stare in [12.0, 20.0, 30.0] {
        assert_eq!(moment(FADE_IN + stare - 0.01, stare).turned, 0.0);
        assert_eq!(moment(FADE_IN + stare + TURN, stare).turned, 1.0);
        assert_eq!(moment(round(stare) - 0.5 * LEAD, stare).dot, 0.5);
    }
    let c = Canvas::new(48, 48);
    assert_ne!(
        timed(FADE_IN + 13.0, c, WHITE, 12.0),
        timed(FADE_IN + 13.0, c, WHITE, 30.0)
    );
    // The dial says it in seconds, and a source set to it is drawn with it.
    let dial = KIND.dial().unwrap();
    assert_eq!(dial.label, "Staring time (12 to 30 s)");
    assert_eq!(dial.value(None), STARE);
    assert_eq!((dial.value(Some(0.0)), dial.value(Some(1.0))), (12.0, 30.0));
    let t = FADE_IN + 13.0;
    for (set, stare) in [(Some(0.0), 12.0), (Some(1.0), 30.0), (None, STARE)] {
        let mut g = GeneratorSource::new(KIND, 1.0, WHITE).with_dial(set, 0);
        let expected = timed(t, Canvas::new(256, 256), WHITE, stare);
        assert_eq!(*g.frame(t).unwrap(), expected, "{set:?}");
    }
}

#[test]
fn it_comes_round_with_no_jump() {
    for n in 1..=4 {
        let seam = f64::from(n) * round(STARE);
        let (before, after) = (at(seam - 0.01, 160, 160), at(seam + 0.01, 160, 160));
        assert!(brightest(&before) > 100, "the dot is there first");
        let most = before
            .rgba
            .iter()
            .zip(&after.rgba)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(most <= 3, "a pixel jumps by {most} at {seam} s");
    }
}

#[test]
fn nothing_is_near_white_and_nowhere_brightens_more_than_three_times_a_second() {
    // Every picture, at the fastest speed and the shortest staring time there are, thirty
    // pictures a second. Just big enough to have the words, whose shade lifts as they go.
    let (c, stare) = (Canvas::new(WORDS_FROM, WORDS_FROM), 12.0);
    assert!(!lettering(&c).is_empty());
    let frames = (30.0 * 4.0 * round(stare) / 10.0) as usize;
    let rises = rises((0..frames).map(|i| {
        let f = timed(i as f64 / 3.0, c, WHITE, stare);
        assert!(brightest(&f) < 230, "{} at picture {i}", brightest(&f));
        Arc::new(f)
    }));
    // All but the soft edge brightens, so the count sees what it is there to count.
    let brightened = rises.iter().filter(|r| !r.is_empty()).count();
    assert!(brightened > rises.len() / 2, "{brightened} places");
    let n = most_in_a_second(&rises);
    assert!(n <= 3, "a place brightens {n} times in a second");
}

/// The pictures at which each place brightens, over pictures of one size: a rise is a tenth of
/// full light up from the last dip, and is over when the light has come a tenth down again.
fn rises(pictures: impl Iterator<Item = Arc<Frame>>) -> Vec<Vec<usize>> {
    let (mut low, mut high, mut rises) = (Vec::new(), Vec::new(), Vec::new());
    for (i, f) in pictures.enumerate() {
        let places = f.rgba.len() / 4;
        low.resize(places, 0.0);
        high.resize(places, 0.0);
        rises.resize(places, Vec::new());
        for (k, p) in f.rgba.chunks_exact(4).enumerate() {
            let v = light([p[0], p[1], p[2], p[3]]);
            if high[k] > 0.0 {
                high[k] = f64::max(high[k], v);
                if high[k] - v >= 0.1 {
                    (low[k], high[k]) = (v, 0.0);
                }
            } else {
                low[k] = f64::min(low[k], v);
                if v - low[k] >= 0.1 {
                    high[k] = v;
                    rises[k].push(i);
                }
            }
        }
    }
    rises
}

/// The most rises any one place has in a second of thirty pictures.
fn most_in_a_second(rises: &[Vec<usize>]) -> usize {
    let from = |r: &[usize], first: usize| {
        let second = first..first + 30;
        r.iter().filter(|&i| second.contains(i)).count()
    };
    rises
        .iter()
        .flat_map(|r| r.iter().map(move |first| from(r, *first)))
        .max()
        .unwrap_or(0)
}

#[test]
fn dragging_the_staring_time_while_it_runs_does_not_flash() {
    let c = Canvas::new(WORDS_FROM, WORDS_FROM);
    let beginning = timed(0.0, c, WHITE, STARE);
    // Ten minutes and an hour into the show, from one end to the other: in a second, a step
    // every picture; and slowly at the fastest speed, a second of staring at each step, when
    // the picture would have time to come up between two steps.
    for (start, speed, steps, every) in [
        (600.0, 1.0, 30, 1),
        (3665.0, 1.0, 30, 1),
        (3665.0, 10.0, 18, 6),
    ] {
        // A second before the drag, the drag, and three seconds after it.
        let dragged = steps * every;
        let dial = |i: usize| (i.saturating_sub(30) / every).min(steps) as f32 / steps as f32;
        let time = |i: usize| start + i as f64 / 30.0;
        let mut g = GeneratorSource::new(KIND, speed, WHITE).with_dial(Some(0.0), 0);
        g.size = (c.w, c.h);
        let mut set = lumap_core::looks::defaults_for(KIND);
        let shown = rises((0..30 + dragged + 90).map(|i| {
            if let SourceKind::Generator {
                speed: s,
                color,
                dial: d,
                ..
            } = &mut set
            {
                (*s, *color, *d) = (speed, WHITE, Some(dial(i)));
            }
            FrameSource::configure(&mut g, &set);
            let f = g.frame(time(i)).unwrap();
            if (30 + every..=30 + dragged).contains(&i) {
                // Nothing but the dot and the words, from the first step to the last.
                assert_eq!(*f, beginning, "picture {i} from {start} s");
            }
            f
        }));
        let n = most_in_a_second(&shown);
        assert!(
            n <= 3,
            "{n} times in a second from {start} s, speed {speed}"
        );
        // Once the dial has been still for a while it runs on from there.
        assert_ne!(*g.frame(time(30 + dragged + 89)).unwrap(), beginning);
        // Without starting again, the quick drag is the flashing this is here to stop.
        if every == 1 {
            let seconds = |i: usize| KIND.dial().unwrap().value(Some(dial(i)));
            let cut =
                rises((0..30 + dragged).map(|i| Arc::new(timed(time(i), c, WHITE, seconds(i)))));
            let n = most_in_a_second(&cut);
            assert!(n > 3, "{n} times in a second: the count sees no flash");
        }
    }
}

#[test]
fn the_music_changes_nothing_and_the_same_moment_is_the_same_picture() {
    let beat = AudioPulse {
        env: 0.8,
        bass: 0.9,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };
    for t in [0.0, 5.0, STARING, GREYED] {
        let plain = at(t, 96, 64);
        assert_eq!(plain, at(t, 96, 64), "{t} s");
        assert_eq!(plain, render_live(KIND, t, WHITE, 96, 64, beat), "{t} s");
    }
}

#[test]
fn it_draws_at_any_shape_and_writes_only_where_it_can_be_read() {
    for (w, h) in [(512, 128), (128, 512), (256, 256), (2, 2)] {
        for t in [0.0, 5.0, STARING, GREYED] {
            let f = at(t, w, h);
            assert_eq!((f.width, f.height), (w, h));
            assert!(brightest(&f) > 0 || w == 2, "{w}x{h} at {t} s");
        }
    }
    // The words, whole inside the picture on a wall and on a door; none on a small tile.
    for (w, h) in [(341, 192), (181, 362), (256, 256)] {
        let words = lettering(&Canvas::new(w, h));
        assert_eq!(words.len(), (w * h) as usize);
        let across = |x: u32| (0..h).any(|y| words[(y * w + x) as usize][1] > 0);
        assert!(words.iter().any(|p| p[1] > 180), "{w}x{h}: letters");
        assert!(!across(0) && !across(w - 1), "{w}x{h}: cut off at a side");
    }
    assert!(lettering(&Canvas::new(96, 54)).is_empty());
}

#[test]
fn it_shows_something_from_the_very_first_moment() {
    // Where it is shown first is at 0 s: the dot in its soft light, on black.
    let f = at(0.0, 54, 30);
    let seen = f.rgba.chunks_exact(4).filter(|p| p[0] > 4).count();
    assert!(seen > 40, "{seen} pixels");
    assert_eq!(f.pixel(0, 0), [0, 0, 0, 255]);
}

#[test]
fn start_again_starts_the_staring_again() {
    assert!(KIND.has_beginning());
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE);
    let grey = g.frame(GREYED).unwrap();
    assert_eq!(*grey, at(GREYED, 256, 256));
    let mut again = lumap_core::looks::defaults_for(KIND);
    if let SourceKind::Generator { restart_token, .. } = &mut again {
        *restart_token = 1;
    }
    FrameSource::configure(&mut g, &again);
    assert_eq!(*g.frame(GREYED).unwrap(), at(0.0, 256, 256));
}

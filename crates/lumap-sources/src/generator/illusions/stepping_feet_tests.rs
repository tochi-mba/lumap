//! Stepping feet on the pictures it draws: the feet never leave each other's side, they fit any
//! surface, and nothing in the look can flash, whatever the speed, the tint or the music.

use super::*;
use crate::generator::{render_live, render_sized, GeneratorSource};
use crate::{AudioPulse, FrameSource};
use lumap_core::project::GeneratorKind;

const WHITE: [f32; 4] = [1.0; 4];
/// Pictures a second in the counts below.
const RATE: usize = 60;
/// A moment in the middle of the stripes being gone.
const BARE: f64 = 18.0;

fn feet(t: f64, w: u32, h: u32) -> Frame {
    render_sized(GeneratorKind::SteppingFeet, t, WHITE, w, h)
}

/// How much light a colour gives, 0 to 1 (WCAG's relative luminance).
fn light(p: [f64; 3]) -> f64 {
    let part = |c: f64| {
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])
}

/// The light of every pixel of a picture.
fn lights(f: &Frame) -> Vec<f64> {
    f.rgba
        .chunks_exact(4)
        .map(|p| light([p[0], p[1], p[2]].map(|c| f64::from(c) / 255.0)))
        .collect()
}

/// The most times any one pixel of `pictures` rises by a tenth of full light within a second.
fn most_rises(pictures: &[Vec<f64>]) -> usize {
    (0..pictures[0].len())
        .map(|i| {
            let mut low = f64::INFINITY;
            let mut rose = Vec::new();
            for (at, picture) in pictures.iter().enumerate() {
                low = low.min(picture[i]);
                if picture[i] - low >= 0.1 {
                    rose.push(at);
                    low = picture[i];
                }
            }
            rose.iter()
                .map(|from| {
                    rose.iter()
                        .filter(|r| (*from..from + RATE).contains(r))
                        .count()
                })
                .max()
                .unwrap_or(0)
        })
        .max()
        .unwrap_or(0)
}

/// The worst music there could be on picture `i`: its light whole and at its least by turns,
/// `every` pictures each.
fn hostile(i: usize, every: usize) -> AudioPulse {
    AudioPulse {
        env: 1.0,
        bass: 1.0,
        beat_phase: 0.0,
        beat_hit: if (i / every).is_multiple_of(2) {
            1.0
        } else {
            0.0
        },
    }
}

#[test]
fn the_feet_never_leave_each_others_side_and_never_change_pace() {
    // On a door 96 pixels across a pair of stripes is 12 pixels, so the feet climb one pixel in
    // this many seconds, and each picture is the first one moved up by a pixel more.
    let a_pixel = 1.0 / (12.0 * PACE);
    let lane = |f: &Frame, x: i64| -> Vec<bool> {
        (0..192)
            .map(|y| f.pixel(x, y)[..3].iter().any(|c| *c > 40))
            .collect()
    };
    let first = lane(&feet(16.0, 96, 192), 29);
    assert!(first.contains(&true) && first.contains(&false));
    for i in 0..58usize {
        let f = feet(16.0 + i as f64 * a_pixel, 96, 192);
        let (left, right) = (lane(&f, 29), lane(&f, 66));
        assert_eq!(left, right, "side by side, picture {i}");
        assert_eq!(left[..192 - i], first[i..], "{i} pixels further up");
    }
}

#[test]
fn both_ends_of_a_foot_meet_the_same_kind_of_stripe() {
    // Between the feet the floor shows; where the foot's lane differs from it, there is a foot.
    let f = feet(4.0, 96, 192);
    let lit = |y: i64| f.pixel(48, y)[2] > 90;
    let pairs = (1..192).filter(|y| lit(*y) && !lit(y - 1)).count();
    assert_eq!(pairs, 16, "pairs of stripes up the door");
    let covered = (0..192)
        .filter(|y| (0..3).any(|i| f.pixel(29, *y)[i].abs_diff(f.pixel(48, *y)[i]) > 12))
        .count();
    // Two whole feet are on the door, each two pairs of stripes (24 pixels) long.
    assert!((46..=50).contains(&covered), "{covered} pixels of foot");
}

#[test]
fn one_foot_hides_on_the_lit_stripes_and_the_other_on_the_dark_ones() {
    let (stripe, orange, indigo) = (light(LIT), light(ORANGE), light(INDIGO));
    assert!((stripe - orange).abs() < 0.01, "{stripe} and {orange}");
    assert!(indigo < 0.2 * stripe, "{indigo} beside {stripe}");
    assert!(indigo > 0.01, "but it is not black: {indigo}");
}

#[test]
fn the_stripes_go_and_come_back_softly_and_leave_the_feet_on_black() {
    assert_eq!((floor_there(0.0), floor_there(14.0)), (1.0, 1.0));
    assert_eq!((floor_there(15.5), floor_there(20.5)), (0.0, 0.0));
    for i in 0..3000 {
        let t = f64::from(i) / 60.0 - 10.0;
        let step = (floor_there(t + 1.0 / 60.0) - floor_there(t)).abs();
        assert!(step < 0.02, "{step} in one picture at {t} s");
    }
    let middle = |t: f64| {
        let f = feet(t, 96, 192);
        (0..192).filter(|y| f.pixel(48, *y)[2] > 90).count()
    };
    assert_eq!(middle(4.0), 96, "half the floor is lit");
    let bare = feet(BARE, 96, 192);
    assert!((0..192).all(|y| bare.pixel(48, y) == [0, 0, 0, 255]));
}

#[test]
fn the_feet_keep_their_shape_and_size_on_any_surface() {
    for (w, h) in [(96, 192), (128, 128), (384, 96), (192, 108)] {
        let f = feet(17.0, w, h);
        let short = f64::from(w.min(h));
        // The first couple's middle at 17 s is 6.04 pairs of stripes along the floor.
        let long = f64::from(w.max(h));
        let pairs = (long / short / PAIR).round();
        let along = 6.04 / pairs * long;
        let (x, y) = if w > h {
            (along, 0.31 * short)
        } else {
            (0.31 * short, long - along)
        };
        let (x, y) = (x as i64, y as i64);
        let on = |x: i64, y: i64| {
            (0..i64::from(w)).contains(&x)
                && (0..i64::from(h)).contains(&y)
                && f.pixel(x, y)[0] > 100
        };
        let run = |dx: i64, dy: i64| (0..400).take_while(|i| on(x + dx * i, y + dy * i)).count();
        let sideways = (run(1, 0) + run(-1, 0)).saturating_sub(1) as f64 / short;
        let upwards = (run(0, 1) + run(0, -1)).saturating_sub(1) as f64 / short;
        let (foot_long, foot_wide) = if w > h {
            (sideways, upwards)
        } else {
            (upwards, sideways)
        };
        assert!((foot_long - 0.25).abs() < 0.03, "{w}x{h}: {foot_long} long");
        assert!((foot_wide - 0.2).abs() < 0.03, "{w}x{h}: {foot_wide} wide");
        // And neither foot is cut off by the sides of the floor.
        for i in 0..w.max(h) {
            for from_side in [0, 1, w.min(h) / 8] {
                for side in [from_side, w.min(h) - 1 - from_side] {
                    let (x, y) = if w > h { (i, side) } else { (side, i) };
                    assert_eq!(
                        f.pixel(i64::from(x), i64::from(y)),
                        [0, 0, 0, 255],
                        "{w}x{h} at {x},{y}"
                    );
                }
            }
        }
    }
}

#[test]
fn nothing_in_it_is_near_white_or_bright_enough_for_the_music_to_flash() {
    for i in 0..44 {
        let f = feet(f64::from(i) * 0.5, 64, 64);
        let brightest = lights(&f).into_iter().fold(0.0, f64::max);
        // What the song leaves of a colour at its lowest is over 0.44 of its light, so with no
        // more than this a dark place that lights up rises by a tenth once and never twice.
        assert!((0.12..=0.143).contains(&brightest), "{brightest}");
    }
}

#[test]
fn no_place_rises_more_than_three_times_a_second_at_any_speed_with_any_music() {
    let tints = [WHITE, [1.0, 0.5, 0.25, 1.0], [1.0, 0.0, 0.0, 1.0]];
    let mut worst = 0;
    for ((w, h), tint) in [(24, 24), (24, 48), (96, 24)].into_iter().zip(tints) {
        // Each covers the stripes going and coming back.
        for (speed, from) in [(10.0, 0.0), (-10.0, 0.0), (3.0, 16.0)] {
            // The song held still, then flickering on every picture and ten and five times a
            // second.
            for every in [usize::MAX, 1, 3, 6] {
                let pictures: Vec<Vec<f64>> = (0..150)
                    .map(|i| {
                        lights(&render_live(
                            GeneratorKind::SteppingFeet,
                            from + speed * i as f64 / RATE as f64,
                            tint,
                            w,
                            h,
                            hostile(i, every),
                        ))
                    })
                    .collect();
                let rises = most_rises(&pictures);
                assert!(
                    rises <= 3,
                    "{rises} rises in a second: {w}x{h}, speed {speed}, music {every}, {tint:?}"
                );
                worst = worst.max(rises);
            }
        }
    }
    assert!(worst >= 2, "the count sees the feet go by: {worst}");
}

#[test]
fn its_speed_dragged_from_end_to_end_in_a_second_does_not_flash() {
    let mut g =
        GeneratorSource::new(GeneratorKind::SteppingFeet, 1.0, WHITE).with_audio_reactive(true);
    g.size = (24, 24);
    let pictures: Vec<Vec<f64>> = (0..180)
        .map(|i| {
            // Up from 1 to 10 in twenty steps over the second second, and there after that.
            let step = (i.max(RATE) - RATE).min(RATE) / 3;
            g.configure(1.0 + 0.45 * step as f32, WHITE);
            g.set_audio_pulse(hostile(i, 2));
            lights(&g.frame(100.0 + i as f64 / RATE as f64).unwrap())
        })
        .collect();
    let rises = most_rises(&pictures);
    assert!((1..=3).contains(&rises), "{rises} rises in a second");
}

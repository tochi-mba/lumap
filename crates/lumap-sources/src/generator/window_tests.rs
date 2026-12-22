//! The window that is not there: where its light falls at each hour, its colour, its soft
//! end before the frame, and what moves it.

use super::super::helpers::{render_tuned, Tuning};
use super::super::{render_live, render_sized};
use super::*;
use lumap_core::project::GeneratorKind;

const WHITE: [f32; 4] = [1.0; 4];

/// The equinox at `hour` o'clock, the sun up from six to six.
fn at(hour: f64) -> ShowHour {
    UNTOLD.with_seconds(hour * 3600.0)
}

fn draw(t: f64, w: u32, h: u32, hour: f64) -> Frame {
    light(
        t,
        Canvas::new(w, h),
        WHITE,
        AudioPulse::QUIET,
        Some(at(hour)),
    )
}

/// The summed light of a picture, all three colours.
fn total(f: &Frame) -> u64 {
    f.rgba
        .chunks_exact(4)
        .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
        .sum()
}

fn brightest(f: &Frame) -> u8 {
    f.rgba
        .chunks_exact(4)
        .map(|p| p[0].max(p[1]).max(p[2]))
        .max()
        .unwrap_or(0)
}

#[test]
fn at_every_hour_the_light_fades_to_black_inside_the_picture() {
    for (w, h) in [(256, 256), (341, 192), (120, 213)] {
        let c = Canvas::new(w, h);
        // Every hour on the hour, and just before sunrise and just after sunset.
        for hour in (0..24).map(f64::from).chain([5.75, 18.25]) {
            for t in [0.0, 13.7] {
                let f = draw(t, w, h, hour);
                assert!(brightest(&f) > 20, "{hour} h at {w}x{h} lights something");
                for y in 0..h {
                    for x in 0..w {
                        let (u, v) = c.uv(x, y);
                        if c.border(u, v) <= 0.5 * MARGIN {
                            assert_eq!(
                                f.pixel(i64::from(x), i64::from(y))[..3],
                                [0, 0, 0],
                                "{x},{y} of {w}x{h} at {hour} h"
                            );
                        }
                    }
                }
            }
        }
    }
}

/// What the lit patch looks like, summed over a few moments so the leaves even out: how far
/// across its middle is from the picture's, how far the middle of its lower half is across
/// from that of its upper half (its slant), how many rows it spans, and its green and blue as
/// shares of its red where it is bright.
fn patch(hour: f64) -> (f64, f64, u32, f64, f64) {
    let (w, h) = (256u32, 256u32);
    // Four moments with no car going past (one can, faintly, just after sunset). They are
    // minutes apart: the leaves stir slowly, so moments nearer than that are one picture.
    let frames: Vec<Frame> = [0.0, 70.0, 190.0, 310.0, 430.0, 550.0, 670.0, 790.0]
        .into_iter()
        .filter(|&t| car(t).is_none())
        .take(4)
        .map(|t| draw(t, w, h, hour))
        .collect();
    assert_eq!(frames.len(), 4);
    let peak = frames.iter().map(brightest).max().unwrap();
    let (mut top, mut bottom) = (u32::MAX, 0);
    for f in &frames {
        for y in 0..h {
            for x in 0..w {
                let p = f.pixel(i64::from(x), i64::from(y));
                if u32::from(p[0]) * 4 > u32::from(peak) {
                    top = top.min(y);
                    bottom = bottom.max(y);
                }
            }
        }
    }
    let middle_row = u32::midpoint(top, bottom);
    // Light-weighted middles across: the whole patch, its upper half and its lower half.
    let mut sums = [(0.0, 0.0); 3];
    let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
    for f in &frames {
        for y in 0..h {
            for x in 0..w {
                let p = f.pixel(i64::from(x), i64::from(y));
                let lum = f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2]);
                let half = if y < middle_row { 1 } else { 2 };
                for k in [0, half] {
                    sums[k].0 += lum * f64::from(x);
                    sums[k].1 += lum;
                }
                if u32::from(p[0]) * 2 >= u32::from(peak) {
                    r += f64::from(p[0]);
                    g += f64::from(p[1]);
                    b += f64::from(p[2]);
                }
            }
        }
    }
    let middle = |k: usize| sums[k].0 / sums[k].1 + 0.5 - f64::from(w) / 2.0;
    (
        middle(0),
        middle(2) - middle(1),
        bottom - top + 1,
        g / r,
        b / r,
    )
}

#[test]
fn the_patch_leans_away_from_the_sun_and_takes_its_colour_at_the_hours_held() {
    let (seven_x, seven_lean, seven_rows, seven_g, seven_b) = patch(7.0);
    let (one_x, one_lean, one_rows, one_g, one_b) = patch(13.0);
    let (six_x, six_lean, six_rows, six_g, six_b) = patch(18.0);
    // At seven the sun is low on the left: the light lies right of the middle and leans
    // right as it goes down. At six it is low on the right, so all of that the other way.
    assert!(seven_x > 8.0 && seven_lean > 10.0, "{seven_x} {seven_lean}");
    assert!(six_x < -8.0 && six_lean < -10.0, "{six_x} {six_lean}");
    // At one it is high, a little past noon: the patch is short, nearly upright and nearer
    // the middle.
    assert!(
        one_x.abs() < seven_x.min(-six_x),
        "{one_x} {seven_x} {six_x}"
    );
    assert!(one_lean.abs() * 2.0 < seven_lean, "{one_lean} {seven_lean}");
    assert!(one_lean.abs() * 2.0 < -six_lean, "{one_lean} {six_lean}");
    assert!(one_rows + 15 < seven_rows, "{one_rows} {seven_rows}");
    assert!(one_rows + 15 < six_rows, "{one_rows} {six_rows}");
    // Pink in the morning, near white at one, orange before sunset.
    assert!((0.55..0.8).contains(&seven_g), "{seven_g}");
    assert!((0.45..0.75).contains(&seven_b), "{seven_b}");
    assert!(one_g > 0.88 && one_b > 0.78, "{one_g} {one_b}");
    assert!(six_g < 0.6 && six_b < 0.3, "{six_g} {six_b}");
    assert!(seven_b > six_b + 0.25 && one_b > seven_b + 0.1);
    // At eleven at night it is faint street light, warm and far dimmer than the sun.
    let calm = [0.0, 60.0, 120.0]
        .into_iter()
        .find(|&t| car(t).is_none())
        .unwrap();
    let night = draw(calm, 256, 256, 23.0);
    let noon = draw(0.0, 256, 256, 13.0);
    assert!(
        u32::from(brightest(&night)) * 2 < u32::from(brightest(&noon)),
        "{} {}",
        brightest(&night),
        brightest(&noon)
    );
    let warm = night.rgba.chunks_exact(4).all(|p| p[0] >= p[2]);
    assert!(warm && brightest(&night) > 20);
}

#[test]
fn the_sky_follows_the_sun_without_a_jump_at_sunset() {
    let noon = sky(at(12.0));
    assert!(noon.across.abs() < 1e-9 && (noon.high - 1.0).abs() < 1e-9);
    assert_eq!(noon.day, 1.0);
    assert_eq!(sky(at(23.0)).day, 0.0);
    assert_eq!(sky(at(3.0)).day, 0.0);
    // Still some sun at sunset, and none half an hour after.
    let sunset = sky(at(18.0)).day;
    assert!(sunset > 0.5 && sunset < 1.0, "{sunset}");
    assert_eq!(sky(at(18.5)).day, 0.0);
    // Minute by minute across sunset and sunrise, the sun's share never jumps.
    for (from, to) in [(17.5, 19.0), (5.0, 6.5)] {
        let mut last = sky(at(from)).day;
        let mut m = from;
        while m < to {
            m += 1.0 / 60.0;
            let now = sky(at(m)).day;
            assert!((now - last).abs() < 0.06, "{m} h: {last} to {now}");
            last = now;
        }
    }
    // The low sun's colour: pink on the left, orange on the right, white when high.
    let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12);
    let low = |across| Sky {
        across,
        high: 0.0,
        day: 1.0,
    };
    assert!(close(sun_colour(low(-1.0)), DAWN));
    assert!(close(sun_colour(low(1.0)), DUSK));
    assert!(close(sun_colour(noon), NOON));
}

#[test]
fn the_dial_holds_an_hour_and_at_its_start_follows_the_clock() {
    let dial = GeneratorKind::WindowLight.dial();
    let told = at(21.25);
    assert_eq!(hour_for(dial, None, Some(told)), Some(told));
    assert_eq!(hour_for(dial, Some(0.0), Some(told)), Some(told));
    assert_eq!(hour_for(dial, None, None), None);
    // Held at noon, it keeps the day it is told, or the equinox.
    assert_eq!(hour_for(dial, Some(0.5), Some(told)), Some(at(12.0)));
    assert_eq!(hour_for(dial, Some(0.5), None), Some(at(12.0)));
    // A look without the dial follows the clock.
    assert_eq!(hour_for(None, Some(0.5), Some(told)), Some(told));
    // So the dial held at noon draws what the show's clock at noon draws.
    let held = Tuning {
        dial: Some(0.5),
        hour: None,
    };
    let clock = Tuning {
        dial: None,
        hour: Some(at(12.0)),
    };
    let kind = GeneratorKind::WindowLight;
    assert_eq!(
        render_tuned(kind, 3.0, WHITE, 96, 64, AudioPulse::QUIET, held),
        render_tuned(kind, 3.0, WHITE, 96, 64, AudioPulse::QUIET, clock)
    );
    // Told nothing it draws ten in the morning.
    assert_eq!(
        render_sized(kind, 3.0, WHITE, 96, 64),
        light(
            3.0,
            Canvas::new(96, 64),
            WHITE,
            AudioPulse::QUIET,
            Some(at(10.0))
        )
    );
}

#[test]
fn the_leaves_stir_with_the_wind_and_thin_with_the_bass() {
    let kind = GeneratorKind::WindowLight;
    let now = render_sized(kind, 4.0, WHITE, 128, 128);
    assert_eq!(
        now,
        render_sized(kind, 4.0, WHITE, 128, 128),
        "the same clock"
    );
    assert_ne!(
        now,
        render_sized(kind, 4.5, WHITE, 128, 128),
        "the leaves stir"
    );
    let bass = AudioPulse {
        env: 0.6,
        bass: 0.8,
        beat_phase: 0.3,
        beat_hit: 0.0,
    };
    let thinned = render_live(kind, 4.0, WHITE, 128, 128, bass);
    assert!(
        total(&thinned) > total(&now),
        "more light comes through the leaves on the bass"
    );
    // The shadows are thinner where they lie, not moved: no place is darker for the bass, and
    // none lighter by more than the bass can thin them (0.06 of 255, and the rounding).
    for (still, on_bass) in now.rgba.iter().zip(&thinned.rgba) {
        assert!(
            (*still..=still.saturating_add(17)).contains(on_bass),
            "{still} to {on_bass}"
        );
    }
    assert_eq!(thinned, render_live(kind, 4.0, WHITE, 128, 128, bass));
}

#[test]
fn now_and_then_a_car_passes_in_the_night() {
    // Half way through the first car.
    let t = car_start(0) + 0.5 * CAR_TAKES;
    let (gone, _) = car(t).unwrap();
    assert!((gone - 0.5).abs() < 1e-9);
    // Cars come one at a time, about as often as the look says.
    let seen = (0..4000)
        .filter(|i| {
            let t = f64::from(*i) * 0.25;
            car(t).is_some() && car(t - 0.25).is_none()
        })
        .count();
    assert_eq!(seen, 20, "a car in each {CAR_EVERY} s");
    let quiet = [t - 3.0, t + 3.0, t + 10.0]
        .into_iter()
        .find(|&q| car(q).is_none())
        .unwrap();
    let passing = draw(t, 256, 256, 23.0);
    let still = draw(quiet, 256, 256, 23.0);
    assert!(
        total(&passing) > total(&still) * 3 / 2,
        "{} {}",
        total(&passing),
        total(&still)
    );
    // By day no car is seen: the sun's patch alone, wherever the clock is.
    let day = sky(at(13.0));
    assert_eq!(day.day, 1.0);
}

/// A wall, a very wide one, a square and a door.
const SHAPES: [(u32, u32); 4] = [(341, 192), (400, 100), (256, 256), (128, 256)];

#[test]
fn the_window_is_1_8_times_its_old_size_and_the_same_shape_on_any_surface() {
    // At noon the patch was 0.28 of the short side across and 0.24 down.
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        let noon = sun_patch(sky(at(12.0)), &c);
        assert!((noon.w - 1.8 * 0.28).abs() < 1e-9, "{w}x{h}: {}", noon.w);
        assert!((noon.l - 1.8 * 0.24).abs() < 1e-9, "{w}x{h}: {}", noon.l);
        // And that is what is lit: all of it, with a soft edge of at most 0.04 on each side,
        // not stretched to the surface.
        let f = draw(0.0, w, h, 12.0);
        let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
        for y in 0..h {
            for x in 0..w {
                if f.pixel(i64::from(x), i64::from(y))[..3] != [0, 0, 0] {
                    (left, right) = (left.min(x), right.max(x));
                    (top, bottom) = (top.min(y), bottom.max(y));
                }
            }
        }
        let short = f64::from(w.min(h));
        let across = f64::from(right - left + 1) / short;
        let down = f64::from(bottom - top + 1) / short;
        assert!((0.5..0.6).contains(&across), "{w}x{h}: {across} across");
        assert!((0.42..0.52).contains(&down), "{w}x{h}: {down} down");
    }
}

#[test]
fn at_every_hour_the_whole_window_fits_and_is_larger_than_it_was() {
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        // A low sun's long slant has room on a wide wall. On a door or a square it takes what
        // there is, a third larger than it was at the least.
        let least = if w > h { 1.7 } else { 1.3 };
        for quarter in 0..96 {
            let hour = f64::from(quarter) / 4.0;
            let s = sky(at(hour));
            let long = 0.24 + 0.2 * (1.0 - s.high);
            for (p, old) in [
                (sun_patch(s, &c), (0.28, long)),
                (lamp_patch(&c), (0.26, 0.3)),
            ] {
                let half_x = 0.5 * (p.w + p.shear.abs() * p.l) + p.blur1 * p.shear.hypot(1.0);
                let half_y = 0.5 * p.l + p.blur1;
                assert!(
                    p.cx.abs() + half_x <= 0.5 * c.ax - MARGIN + 1e-9
                        && p.cy.abs() + half_y <= 0.5 * c.ay - MARGIN + 1e-9,
                    "{hour} h at {w}x{h}: {p:?} is cut"
                );
                let (across, down) = (p.w / old.0, p.l / old.1);
                assert!((across - down).abs() < 1e-9, "{hour} h at {w}x{h}: {p:?}");
                assert!(across >= least, "{hour} h at {w}x{h}: {across}");
            }
        }
    }
}

/// How much light each step of one 8-bit colour gives, 0 to 1 (WCAG's relative luminance).
fn light_of_each_step() -> [f64; 256] {
    std::array::from_fn(|i| {
        let c = i as f64 / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// Pictures a second where rises are counted.
const RATE: usize = 60;

/// The most times any one pixel's light rises by a tenth of full light or more in one second,
/// over `pictures` pictures. A rise is counted from the lowest light since the last fall.
fn most_rises(pictures: usize, draw: impl Fn(usize) -> Frame) -> usize {
    struct Place {
        low: f64,
        high: f64,
        rose: Option<bool>,
        at: Vec<usize>,
    }
    let of = light_of_each_step();
    let mut worst = 0;
    let mut places: Vec<Place> = Vec::new();
    for i in 0..pictures {
        let f = draw(i);
        let lit = f.rgba.chunks_exact(4).map(|p| {
            0.2126 * of[usize::from(p[0])]
                + 0.7152 * of[usize::from(p[1])]
                + 0.0722 * of[usize::from(p[2])]
        });
        if places.is_empty() {
            places = lit
                .map(|v| Place {
                    low: v,
                    high: v,
                    rose: None,
                    at: Vec::new(),
                })
                .collect();
            continue;
        }
        for (p, v) in places.iter_mut().zip(lit) {
            (p.low, p.high) = (p.low.min(v), p.high.max(v));
            if p.rose != Some(true) && v - p.low >= 0.1 {
                (p.rose, p.high) = (Some(true), v);
                p.at.push(i);
                let recent = p.at.iter().filter(|n| **n + RATE > i).count();
                worst = worst.max(recent);
            } else if p.rose != Some(false) && p.high - v >= 0.1 {
                (p.rose, p.low) = (Some(false), v);
            }
            match p.rose {
                Some(true) => p.low = v,
                Some(false) => p.high = v,
                None => {}
            }
        }
    }
    worst
}

/// Music at its worst: the bass all or nothing, picture by picture.
fn hostile(i: usize) -> AudioPulse {
    AudioPulse {
        env: 1.0,
        bass: f32::from((i % 2) as u8),
        beat_phase: 0.0,
        beat_hit: 1.0,
    }
}

/// Small pictures of a square, a wall and a door.
const SMALL: [(u32, u32); 3] = [(36, 36), (48, 27), (24, 48)];

#[test]
fn no_place_brightens_more_than_three_times_a_second_at_full_speed_whatever_the_music() {
    for (w, h) in SMALL {
        for speed in [10.0, -10.0] {
            // By day, before sunset, and at night with cars going past.
            for hour in [13.0, 17.0, 23.0] {
                let tuning = Tuning {
                    dial: Some((hour / 24.0) as f32),
                    hour: None,
                };
                let n = most_rises(6 * RATE, |i| {
                    let t = speed * i as f64 / RATE as f64;
                    let kind = GeneratorKind::WindowLight;
                    render_tuned(kind, t, WHITE, w, h, hostile(i), tuning)
                });
                assert!(n <= 3, "{n} at {hour} h, {w}x{h}, speed {speed}");
            }
        }
    }
}

#[test]
fn the_drags_of_the_hour_tried_here_brighten_no_place_more_than_three_times() {
    // A sample, not a proof: some drags from other hours and moments reach four, and an hour
    // sent to and fro reaches more (`todo/window-light-hour-eased.md`). From wherever the wind
    // and the cars are, at speed 10 with the worst music: a second of following the clock at
    // ten, a day in twenty steps, and a second held at the end.
    for (w, h) in SMALL {
        for start in 0..12 {
            let n = most_rises(3 * RATE, |i| {
                let t = f64::from(start) * 137.31 + 10.0 * i as f64 / RATE as f64;
                let step = (i.saturating_sub(RATE) / 3).min(19);
                let tuning = Tuning {
                    dial: Some(step as f32 / 19.0),
                    hour: Some(UNTOLD),
                };
                let kind = GeneratorKind::WindowLight;
                render_tuned(kind, t, WHITE, w, h, hostile(i), tuning)
            });
            assert!(n <= 3, "{n} at {w}x{h}, start {start}");
        }
    }
}

#[test]
fn nothing_the_window_lights_is_pure_white() {
    for hour in 0..24 {
        for i in [0, 1] {
            let hour = Some(at(f64::from(hour)));
            let f = light(3.0, Canvas::new(96, 96), WHITE, hostile(i), hour);
            assert!(f.rgba.chunks_exact(4).all(|p| p[2] < 235), "{hour:?}");
        }
    }
}

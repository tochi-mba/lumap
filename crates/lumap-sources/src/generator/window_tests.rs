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
    // A 16:9 wall leaves room for the enlarged low-sun patch to sit off-centre away from the sun.
    let (w, h) = (455u32, 256u32);
    // Four moments with no car going past (one can, faintly, just after sunset).
    let frames: Vec<Frame> = [0.0, 7.0, 19.0, 31.0, 43.0, 55.0, 67.0, 79.0]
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
fn the_leaves_stir_with_the_wind_and_sway_with_the_bass() {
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
    let swaying = render_live(kind, 4.0, WHITE, 128, 128, bass);
    assert_ne!(swaying, now, "the branches sway with the bass");
    assert_eq!(swaying, render_live(kind, 4.0, WHITE, 128, 128, bass));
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

#[test]
fn the_window_light_is_1_8_times_its_old_size() {
    assert!((SCALE - 1.8).abs() < 1e-12);
    let c = Canvas::new(512, 256);
    let noon = sun_patch(sky(at(12.0)), &c);
    assert!((noon.w - 0.28 * 1.8).abs() < 1e-9);
    assert!((noon.l - 0.24 * 1.8).abs() < 1e-9);
    let lamp = lamp_patch(&c);
    assert!((lamp.w - 0.26 * 1.8).abs() < 1e-9);
    assert!((lamp.l - 0.30 * 1.8).abs() < 1e-9);
    let (cars, _) = car_patches(0.5, 1.0, &c);
    assert!((cars[0].w - 0.20 * 1.8).abs() < 1e-9);
    assert!((cars[0].l - 0.26 * 1.8).abs() < 1e-9);

    // Check the rendered noon patch on a wide canvas matches 1.8x the old ~72x61 px span.
    let frames: Vec<Frame> = [0.0, 7.0, 19.0, 31.0]
        .into_iter()
        .map(|t| draw(t, 512, 256, 12.0))
        .collect();
    let peak = frames.iter().map(brightest).max().unwrap();
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (u32::MAX, 0, u32::MAX, 0);
    for y in 0..256 {
        for x in 0..512 {
            let best = frames
                .iter()
                .map(|f| f.pixel(i64::from(x), i64::from(y))[0])
                .max()
                .unwrap_or(0);
            if u32::from(best) * 2 >= u32::from(peak) {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    let width = max_x - min_x + 1;
    let height = max_y - min_y + 1;
    assert!((115..=145).contains(&width), "width {width}");
    assert!((96..=126).contains(&height), "height {height}");
}

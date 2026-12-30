//! Shared D7 photosafety, white-cap, and fade-envelope test harness for room effects.
//!
//! The flash counter mirrors `lumap-sources::generator::flash_tests`: WCAG relative luminance
//! across an 8x8 grid of 4x4 sample points at 30 frames a second, counting a transition when
//! luminance moves by at least 0.1 while its darker side is under 0.8, and reporting the worst
//! 1-second window shared by at least a quarter of the picture. Straight-alpha pixels are
//! weighted by opacity so transparent black and faded-out frames read as dark.

#![allow(clippy::float_cmp)]

use super::*;
use crate::image::Rgba;
use crate::paint::light;
use lumap_core::geom::Vec2;
use lumap_core::project::PHOTOSAFE_FLASHES_PER_SECOND;

/// Frame rate and grid dimensions matching the generator flash harness.
pub(crate) const RATE: usize = 30;
const PLACES: usize = 8;
const POINTS: usize = 4;
/// Minimum rise time for a big moment's brighten curve (a third of a second).
pub(crate) const MIN_MOMENT_RISE_SECS: f32 = 1.0 / 3.0;
/// Maximum frame-to-frame step permitted for a smooth 2 s envelope at 30 fps.
const MAX_ENVELOPE_STEP: f32 = 0.055;

/// Effective WCAG relative luminance of a straight-alpha RGBA pixel, 0 to 1.
pub(crate) fn pixel_luminance(p: [u8; 4]) -> f64 {
    let alpha = f64::from(p[3]) / 255.0;
    if alpha <= 0.0 {
        return 0.0;
    }
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    alpha * (0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2]))
}

/// Mean effective luminance of every pixel in a straight-alpha frame.
pub(crate) fn mean_luminance(frame: &Rgba) -> f64 {
    if frame.data.is_empty() {
        return 0.0;
    }
    let sum: f64 = frame
        .data
        .chunks_exact(4)
        .map(|px| pixel_luminance([px[0], px[1], px[2], px[3]]))
        .sum();
    sum / (frame.data.len() / 4) as f64
}

/// Effective luminance for each cell of the 8x8 grid sampled across `frame`.
pub(crate) fn grid_luminance(frame: &Rgba) -> Vec<f64> {
    let across = PLACES * POINTS;
    let mut lit = vec![0.0; PLACES * PLACES];
    if frame.width == 0 || frame.height == 0 || !frame.is_consistent() {
        return lit;
    }
    for y in 0..across {
        for x in 0..across {
            let at = |i: usize, size: u32| (i * size as usize / across) as u32;
            let p = frame.get(at(x, frame.width), at(y, frame.height));
            lit[y / POINTS * PLACES + x / POINTS] += pixel_luminance(p) / (POINTS * POINTS) as f64;
        }
    }
    lit
}

/// The most flashes a single place has in any 1-second window.
pub(crate) fn worst_second(lit: &[f64]) -> usize {
    if lit.is_empty() {
        return 0;
    }
    let (mut low, mut high) = (lit[0], lit[0]);
    let mut rising = None;
    let mut turns = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        (low, high) = (low.min(v), high.max(v));
        if rising != Some(true) && v - low >= 0.1 && low < 0.8 {
            (rising, high) = (Some(true), v);
            turns.push(i);
        } else if rising != Some(false) && high - v >= 0.1 && v < 0.8 {
            (rising, low) = (Some(false), v);
            turns.push(i);
        }
        match rising {
            Some(true) => low = v,
            Some(false) => high = v,
            None => {}
        }
    }
    let in_a_second = |i: &usize| turns.iter().filter(|t| (*i..i + RATE).contains(t)).count();
    turns.iter().map(in_a_second).max().unwrap_or(0) / 2
}

/// Worst flash rate (flashes/s) shared by at least a quarter of the picture across `frames`.
pub(crate) fn max_flashes_per_second(frames: &[Vec<f64>]) -> usize {
    if frames.is_empty() {
        return 0;
    }
    let mut per_place = (0..PLACES * PLACES)
        .map(|_| Vec::with_capacity(frames.len()))
        .collect::<Vec<_>>();
    for sample in frames {
        for (place, &v) in per_place.iter_mut().zip(sample) {
            place.push(v);
        }
    }
    let mut worst: Vec<usize> = per_place.iter().map(|l| worst_second(l)).collect();
    worst.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
    worst[worst.len() / 4]
}

/// True when any visible pixel hits pure un-tinted white `[255, 255, 255]`.
pub(crate) fn has_pure_white(frame: &Rgba) -> bool {
    frame
        .data
        .chunks_exact(4)
        .any(|px| px[3] > 0 && px[0] == 255 && px[1] == 255 && px[2] == 255)
}

/// Largest absolute step between consecutive values in `series`.
pub(crate) fn max_frame_jump(series: &[f64]) -> f64 {
    series
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f64::max)
}

/// Asserts a sequence of rendered frames stays within the D7 photosafe flash cap and never
/// emits pure un-tinted white.
pub(crate) fn assert_photosafe_and_no_pure_white(label: &str, frames: &[Rgba]) {
    let limit = PHOTOSAFE_FLASHES_PER_SECOND as usize;
    let samples: Vec<Vec<f64>> = frames.iter().map(grid_luminance).collect();
    let flashes = max_flashes_per_second(&samples);
    assert!(
        flashes <= limit,
        "{label}: {flashes} flashes/s exceeds D7 cap of {limit}"
    );
    for (i, frame) in frames.iter().enumerate() {
        assert!(
            !has_pure_white(frame),
            "{label}: frame {i} contains pure white [255, 255, 255]"
        );
    }
}

#[test]
fn harness_catches_over_limit_strobe_and_pure_white_frames() {
    let mut strobe = Vec::new();
    for i in 0..RATE * 3 {
        let mut frame = Rgba::new(32, 32);
        // 5 Hz full-frame square strobe (10 transitions/s -> 5 flashes/s).
        if (i / 3).is_multiple_of(2) {
            for px in frame.data.chunks_exact_mut(4) {
                px.copy_from_slice(&[230, 220, 200, 255]);
            }
        }
        strobe.push(frame);
    }
    let samples: Vec<Vec<f64>> = strobe.iter().map(grid_luminance).collect();
    let flashes = max_flashes_per_second(&samples);
    assert!(
        flashes > PHOTOSAFE_FLASHES_PER_SECOND as usize,
        "expected strobe to exceed 3 flashes/s, got {flashes}"
    );

    // Pure white pixel must be detected; tinted white must pass.
    let mut white = Rgba::new(8, 8);
    white.data[..4].copy_from_slice(&[255, 255, 255, 255]);
    assert!(has_pure_white(&white));

    let mut clear_white = Rgba::new(8, 8);
    clear_white.data[..4].copy_from_slice(&[255, 255, 255, 0]);
    assert!(!has_pure_white(&clear_white), "transparent pixel is dark");

    // Repeated uncapped `light::add` saturates to pure white and the harness catches it.
    let mut out = Rgba::default();
    light::begin(&mut out, 4, 4);
    let red = light::tint([1.0, 0.0, 0.0], 0.4, 0.0);
    for _ in 0..8 {
        light::add(&mut out, 1, 1, red);
    }
    light::finish(&mut out);
    assert!(
        has_pure_white(&out),
        "harness must catch pure-white saturation from repeated light::add"
    );
}

#[test]
fn fade_envelope_rises_and_falls_smoothly_over_two_seconds() {
    assert_eq!(FADE_IN_SECS, 2.0);
    assert_eq!(FADE_OUT_SECS, 2.0);

    let dt = 1.0 / RATE as f32;
    let mut env = FadeEnvelope::new();
    assert_eq!(env.level(), 0.0);
    assert!(env.is_dark());

    let mut levels = vec![env.level()];
    for _ in 0..(RATE * 2) {
        levels.push(env.step(dt, true));
    }
    assert!(
        (levels[RATE * 2] - 1.0).abs() < 1e-5,
        "should reach full at 2 s: {}",
        levels[RATE * 2]
    );
    assert!(
        levels[1] > 0.0 && levels[1] < 0.01,
        "way in should start gently: {}",
        levels[1]
    );
    assert!(levels.windows(2).all(|w| w[1] >= w[0]), "monotonic rise");
    let rise_jump = levels
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(
        rise_jump <= MAX_ENVELOPE_STEP,
        "way-in jump too large: {rise_jump}"
    );

    let mut out_levels = vec![env.level()];
    for _ in 0..(RATE * 2) {
        out_levels.push(env.step(dt, false));
    }
    assert!(env.is_dark() && env.level() == 0.0, "fully dark at 2 s");
    assert!(
        out_levels.windows(2).all(|w| w[1] <= w[0]),
        "monotonic fall"
    );
    let fall_jump = out_levels
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(
        fall_jump <= MAX_ENVELOPE_STEP,
        "way-out jump too large: {fall_jump}"
    );
    // Ease-out drops faster at the beginning than at the end.
    assert!(
        (out_levels[0] - out_levels[1]) > (out_levels[RATE * 2 - 1] - out_levels[RATE * 2]),
        "way out should settle softly"
    );
}

#[test]
fn fade_envelope_reversals_and_bad_dt_stay_smooth_and_cut_black_is_instant() {
    let dt = 1.0 / RATE as f32;
    let mut env = FadeEnvelope::new();
    let mut trace = vec![env.level()];
    // Rise for 0.6 s, reverse to fade out for 0.6 s, reverse back on for 0.4 s.
    for i in 0..(RATE * 2) {
        let on = !(18..36).contains(&i);
        trace.push(env.step(dt, on));
    }
    let max_step = trace
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(
        max_step <= MAX_ENVELOPE_STEP,
        "mid-fade reversal jumped by {max_step}"
    );

    // Non-finite and negative dt hold steady.
    let held = env.level();
    for bad_dt in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0] {
        assert_eq!(env.step(bad_dt, true), held);
    }

    // Blackout bypasses the 2 s way out and clears the frame on the exact same frame.
    let mut full = FadeEnvelope::started();
    let mut frame = Rgba::new(16, 16);
    for px in frame.data.chunks_exact_mut(4) {
        px.copy_from_slice(&[240, 200, 120, 255]);
    }
    full.cut_black();
    assert_eq!(full.level(), 0.0);
    assert!(full.is_dark());
    full.apply(&mut frame);
    assert!(
        frame.data.iter().all(|&v| v == 0),
        "cut_black must zero every pixel immediately"
    );

    // Custom zero/negative durations are clamped safely.
    let mut instant = FadeEnvelope::with_durations(f32::NAN, -2.0);
    assert_eq!(instant.step(dt, true), 1.0);
    assert_eq!(instant.step(dt, false), 0.0);
}

#[test]
fn kit_stack_under_hostile_full_drive_is_photosafe_tinted_and_smooth() {
    let dt = 1.0 / RATE as f32;
    let mut env = FadeEnvelope::new();
    let mut bloom = Bloom::default();
    let mut moments = BigMoments::new(42, 4.0, 6.0);
    let mut frames = Vec::with_capacity(RATE * 6);
    let mut mean_lums = Vec::with_capacity(RATE * 6);

    // Warm tinted white cap (never [255, 255, 255]).
    let tinted = [0.95, 0.80, 0.42];
    let mut moment_rises = Vec::new();

    for i in 0..(RATE * 6) {
        let secs = i as f32 * dt;
        // Hostile input: caller hammers CALLED every frame, stop after 4 s.
        let active = secs < 4.0;
        env.step(dt, active);
        if moments.step(dt, CALLED) {
            moment_rises.push(secs);
        }
        // Brighten over at least a third of a second on each moment.
        let pulse = swell(moments.since(), MIN_MOMENT_RISE_SECS, 1.0);
        let alpha = (0.55 + 0.35 * pulse).min(0.92);

        let mut frame = Rgba::default();
        light::begin(&mut frame, 32, 32);
        light::radial(&mut frame, Vec2::new(16.0, 16.0), 16.0, |d, _| {
            let glow = light::glow(d, 10.0);
            light::tint(tinted, alpha * glow, 0.15 * pulse * glow)
        });
        bloom.finish(&mut frame, 1.2);
        env.apply(&mut frame);

        mean_lums.push(mean_luminance(&frame));
        frames.push(frame);
    }

    assert_photosafe_and_no_pure_white("kit full drive", &frames);
    assert!(
        moment_rises.len() <= 2,
        "CALL_REST must throttle hammered calls over 6 s: {moment_rises:?}"
    );
    let jump = max_frame_jump(&mean_lums);
    assert!(
        jump <= 0.08,
        "mean luminance jumped too steeply during start/stop/moment: {jump}"
    );
    assert_eq!(mean_lums[0], 0.0, "starts dark");
    assert_eq!(
        mean_lums[frames.len() - 1],
        0.0,
        "ends dark after 2 s way out"
    );

    // Confirm mid-fade `apply` leaves clear black pixels black.
    let mut half = FadeEnvelope::new();
    for _ in 0..RATE {
        half.step(dt, true);
    }
    let mut frame = Rgba::new(4, 1);
    frame.data[..4].copy_from_slice(&[200, 150, 100, 200]);
    // Pixel 1 stays [0, 0, 0, 0].
    half.apply(&mut frame);
    assert!(frame.get(0, 0)[3] > 0 && frame.get(0, 0)[3] < 200);
    assert_eq!(frame.get(1, 0), [0; 4]);
}

/// Shared hostile full-drive runner: 2 s fade-in, 2 s full drive, 2 s fade-out at 30 fps.
/// Checks both raw un-faded frames and `FadeEnvelope`-wrapped frames for D7 flash safety,
/// absence of pure `[255, 255, 255]`, smooth start/stop luminance transitions, and instant
/// `cut_black()` clearing.
pub(super) fn verify_effect_full_drive(
    label: &str,
    mut render_frame: impl FnMut(usize, f32, &mut Rgba),
) {
    let dt = 1.0 / RATE as f32;
    let total = RATE * 6;
    let mut env = FadeEnvelope::new();
    let mut raw_frames = Vec::with_capacity(total);
    let mut faded_frames = Vec::with_capacity(total);
    let mut faded_lums = Vec::with_capacity(total);
    let mut peak_raw_lum = 0.0f64;

    for i in 0..total {
        let mut raw = Rgba::default();
        render_frame(i, dt, &mut raw);
        peak_raw_lum = peak_raw_lum.max(mean_luminance(&raw));

        let mut faded = raw.clone();
        env.step(dt, i < RATE * 4);
        env.apply(&mut faded);
        faded_lums.push(mean_luminance(&faded));
        raw_frames.push(raw);
        faded_frames.push(faded);
    }

    assert!(peak_raw_lum > 0.001, "{label}: effect produced no light");
    assert_photosafe_and_no_pure_white(&format!("{label} (raw)"), &raw_frames);
    assert_photosafe_and_no_pure_white(&format!("{label} (faded)"), &faded_frames);
    assert_eq!(faded_lums[0], 0.0, "{label}: must start dark");
    assert_eq!(
        faded_lums[total - 1],
        0.0,
        "{label}: must end dark after 2 s way out"
    );
    let jump = max_frame_jump(&faded_lums);
    assert!(
        jump <= 0.08,
        "{label}: mean luminance jumped by {jump} on start/stop"
    );

    // Blackout must clear a bright rendered frame immediately without waiting for fade-out.
    let mut blackout = FadeEnvelope::started();
    let mut frame = raw_frames[RATE * 3].clone();
    blackout.cut_black();
    blackout.apply(&mut frame);
    assert!(
        frame.data.iter().all(|&b| b == 0),
        "{label}: cut_black must zero every pixel immediately"
    );
}

pub(super) fn hostile_lamps(i: usize, trigger: f32) -> super::super::Lamps {
    let shift = if (i / 3).is_multiple_of(2) {
        trigger
    } else {
        0.0
    };
    [
        super::super::Lamp {
            number: 0,
            pos: [40.0, 45.0],
            rgb: [1.0, 1.0, 1.0],
            trigger: shift,
            held: 1.0,
            shake: 1.0,
        },
        super::super::Lamp {
            number: 1,
            pos: [120.0, 45.0],
            rgb: [1.0, 1.0, 1.0],
            trigger: shift,
            held: 1.0,
            shake: 1.0,
        },
    ]
    .into_iter()
    .collect()
}

pub(super) fn hostile_light_drive(i: usize, dt: f32) -> super::super::light_kit::Drive<'static> {
    let on = (i / 3).is_multiple_of(2);
    let pulse = if on { 1.0 } else { 0.0 };
    super::super::light_kit::Drive {
        color: [1.0, 1.0, 1.0, 1.0],
        intensity: 1.0,
        audio: pulse,
        raw_beat: if i >= RATE * 3 { CALLED } else { pulse },
        respect_clutter: false,
        lamps: hostile_lamps(i, 1.0),
        trigger: pulse,
        people: None,
        t: i as f64 * f64::from(dt),
        dt: f64::from(dt),
        real_dt: None,
    }
}

pub(super) fn shelves_fixture() -> (crate::image::Gray, RoomFields) {
    let (w, h) = (160u32, 90u32);
    let solids = crate::image::Gray::from_fn(w, h, |x, y| {
        if (y == 45 && (20..90).contains(&x)) || (y == 65 && (90..150).contains(&x)) {
            255
        } else {
            0
        }
    });
    let none = crate::image::Gray::new(w, h);
    let fields = super::super::portals::tests::scan(w, h, &solids, &none, &none);
    (solids, fields)
}

#[test]
fn bounce_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (solids, fields) = shelves_fixture();
    let mut bounce = super::super::bounce::Bounce::new(&fields, Some(&solids), 7);
    verify_effect_full_drive("Bounce", |i, dt, out| {
        bounce.render(out, &fields, &hostile_light_drive(i, dt));
    });
}

#[test]
fn marbles_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (solids, fields) = shelves_fixture();
    let mut run = super::super::marbles::MarbleRun::new(&fields, Some(&solids), 7);
    verify_effect_full_drive("MarbleRun", |i, dt, out| {
        run.render(out, &fields, &hostile_light_drive(i, dt));
    });
}

#[test]
fn topography_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (w, h) = (160u32, 90u32);
    let (cx, cy, r) = (w as f32 / 2.0, h as f32 / 2.0, 55.0f32);
    let far = (w + h) as f32;
    let relief = crate::room_fields::Field::from_fn(w, h, |x, y| {
        let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
        (1.0 - d / r).max(0.0)
    });
    let fields = RoomFields {
        width: w,
        height: h,
        edge_dt: crate::room_fields::Field::filled(w, h, far),
        edge_grad: crate::room_fields::VecField::new(w, h),
        crease_dt: crate::room_fields::Field::filled(w, h, far),
        crease_grad: crate::room_fields::VecField::new(w, h),
        structural_edge_dt: crate::room_fields::Field::filled(w, h, far),
        relief_grad: relief.gradient(),
        relief,
        steps_proj: crate::room_fields::Field::new(w, h),
        unreached_mask: crate::room_fields::Field::new(w, h),
        unreached_edges: crate::room_fields::Field::new(w, h),
        unreached_dt: crate::room_fields::Field::filled(w, h, far),
        unreached_grad: crate::room_fields::VecField::new(w, h),
        clutter_keep: crate::room_fields::Field::filled(w, h, 1.0),
        albedo_luma: crate::room_fields::Field::filled(w, h, 0.5),
        darkness_pref: crate::room_fields::Field::filled(w, h, 0.5),
        blur_px: crate::room_fields::Field::new(w, h),
        anchors: RoomAnchors::default(),
        reach: crate::reach::Reach::whole(w, h),
    };
    let mut topo = super::super::topography::Topography::new(&fields, 7);
    verify_effect_full_drive("Topography", |i, dt, out| {
        topo.render(out, &fields, &hostile_light_drive(i, dt));
    });
}

#[test]
fn fireflies_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::nature::fixture::fields(
        (160, 90),
        None,
        None,
        None,
        &[super::super::nature::fixture::feature(
            FeatureKind::Ledge,
            0.1,
            0.6,
            0.9,
            0.62,
        )],
    );
    let people = crate::image::Gray::new(160, 90);
    let mut swarm = super::super::fireflies::Fireflies::new(&fields, 7);
    verify_effect_full_drive("Fireflies", |i, dt, out| {
        let on = (i / 3).is_multiple_of(2);
        let pulse = if on { 1.0 } else { 0.0 };
        let drive = super::super::nature::Drive {
            fields: &fields,
            people: &people,
            lamps: hostile_lamps(i, 1.0),
            trigger: pulse,
            audio: pulse,
            beat: pulse,
            raw_beat: if i >= RATE * 3 { CALLED } else { pulse },
            intensity: 1.0,
            respect_clutter: false,
            real_dt: None,
        };
        swarm.step(&drive, dt);
        swarm.render(out, [1.0, 1.0, 1.0, 1.0], &drive);
    });
}

pub(super) fn nature_room_fixture() -> (RoomFields, crate::image::Gray) {
    let edges = crate::image::Gray::from_fn(160, 90, |x, y| {
        if x == 80 || (y == 50 && (20..140).contains(&x)) {
            255
        } else {
            0
        }
    });
    let fields = super::super::nature::fixture::fields(
        (160, 90),
        Some(&edges),
        None,
        None,
        &[super::super::nature::fixture::feature(
            FeatureKind::Ledge,
            0.125,
            0.55,
            0.875,
            0.57,
        )],
    );
    (fields, crate::image::Gray::new(160, 90))
}

#[test]
fn ripples_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (fields, people) = nature_room_fixture();
    let mut tank = super::super::ripples::AcousticRipples::new(&fields, 7);
    verify_effect_full_drive("AcousticRipples", |i, dt, out| {
        let on = (i / 3).is_multiple_of(2);
        let pulse = if on { 1.0 } else { 0.0 };
        let drive = super::super::nature::Drive {
            fields: &fields,
            people: &people,
            lamps: hostile_lamps(i, 1.0),
            trigger: pulse,
            audio: pulse,
            beat: pulse,
            raw_beat: if i >= RATE * 3 { CALLED } else { pulse },
            intensity: 1.0,
            respect_clutter: false,
            real_dt: None,
        };
        tank.step(&drive, dt);
        tank.render(out, [1.0, 1.0, 1.0, 1.0], &drive);
    });
}

#[test]
fn waterfall_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (fields, people) = nature_room_fixture();
    let mut fall = super::super::waterfall::Waterfall::new(&fields, 7);
    verify_effect_full_drive("Waterfall", |i, dt, out| {
        let on = (i / 3).is_multiple_of(2);
        let pulse = if on { 1.0 } else { 0.0 };
        let drive = super::super::nature::Drive {
            fields: &fields,
            people: &people,
            lamps: hostile_lamps(i, 1.0),
            trigger: pulse,
            audio: pulse,
            beat: pulse,
            raw_beat: if i >= RATE * 3 { CALLED } else { pulse },
            intensity: 1.0,
            respect_clutter: false,
            real_dt: None,
        };
        fall.step(&drive, dt);
        fall.render(out, [1.0, 1.0, 1.0, 1.0], &drive);
    });
}

#[test]
fn ripples_and_waterfall_enforce_per_lamp_trigger_cooldown() {
    let (fields, people) = nature_room_fixture();
    let mut tank = super::super::ripples::AcousticRipples::new(&fields, 11);
    let mut fall = super::super::waterfall::Waterfall::new(&fields, 11);
    let mut tank_hits = 0usize;
    let mut fall_hits = 0usize;
    let dt = 1.0 / RATE as f32;
    // Hammer a single lamp's trigger on/off every 3 frames (0.1 s) for 2 s.
    for i in 0..(RATE * 2) {
        let trigger = if (i / 3).is_multiple_of(2) { 1.0 } else { 0.0 };
        let lamps: super::super::Lamps = [super::super::Lamp {
            number: 0,
            pos: [60.0, 40.0],
            rgb: [1.0, 0.5, 0.2],
            trigger,
            held: 0.0,
            shake: 0.0,
        }]
        .into_iter()
        .collect();
        let drive = super::super::nature::Drive {
            lamps,
            ..super::super::nature::Drive::quiet(&fields, &people, 1.0)
        };
        tank.step(&drive, dt);
        if tank.take_touches() & 1 != 0 {
            tank_hits += 1;
        }
        fall.step(&drive, dt);
        if fall.take_touches() & 1 != 0 {
            fall_hits += 1;
        }
    }
    // Over 2 s with a 0.45 s cooldown, at most 5 triggers can fire (well below 10).
    assert!((1..=5).contains(&tank_hits), "ripples hits: {tank_hits}");
    assert!((1..=5).contains(&fall_hits), "waterfall hits: {fall_hits}");
}

#[test]
fn laser_sweep_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let mut sweep = super::super::laser_sweep::LaserSweep::new(&fields, 7);
    verify_effect_full_drive("LaserSweep", |i, dt, out| {
        super::super::wonder_kit::Wonder::render(
            &mut sweep,
            out,
            &fields,
            &hostile_light_drive(i, dt),
        );
    });
}

#[test]
fn vines_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let (fields, people) = nature_room_fixture();
    let mut vines = super::super::vines::ShadowVines::new(&fields, 7);
    verify_effect_full_drive("ShadowVines", |i, dt, out| {
        let on = (i / 3).is_multiple_of(2);
        let pulse = if on { 1.0 } else { 0.0 };
        let drive = super::super::nature::Drive {
            fields: &fields,
            people: &people,
            lamps: hostile_lamps(i, 1.0),
            trigger: pulse,
            audio: pulse,
            beat: pulse,
            raw_beat: if i >= RATE * 3 { CALLED } else { pulse },
            intensity: 1.0,
            respect_clutter: false,
            real_dt: None,
        };
        vines.step(&drive, dt);
        vines.render(out, [1.0, 1.0, 1.0, 1.0], &drive);
    });
}

#[test]
fn black_hole_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let mut hole = super::super::black_hole::BlackHole::new(&fields, 7);
    verify_effect_full_drive("BlackHole", |i, dt, out| {
        super::super::wonder_kit::Wonder::render(
            &mut hole,
            out,
            &fields,
            &hostile_light_drive(i, dt),
        );
    });
}

#[test]
fn blueprint_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let mut bp = super::super::blueprint::Blueprint::new(&fields, 7);
    verify_effect_full_drive("Blueprint", |i, dt, out| {
        super::super::wonder_kit::Wonder::render(
            &mut bp,
            out,
            &fields,
            &hostile_light_drive(i, dt),
        );
    });
}

#[test]
fn cobwebs_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let mut webs = super::super::cobwebs::Cobwebs::new(&fields, 7);
    verify_effect_full_drive("Cobwebs", |i, dt, out| {
        super::super::wonder_kit::Wonder::render(
            &mut webs,
            out,
            &fields,
            &hostile_light_drive(i, dt),
        );
    });
}

#[test]
fn window_light_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let mut sun = super::super::window_light::WindowLight::new(&fields, 7);
    verify_effect_full_drive("WindowLight", |i, dt, out| {
        super::super::wonder_kit::Wonder::render(
            &mut sun,
            out,
            &fields,
            &hostile_light_drive(i, dt),
        );
    });
}

#[test]
fn thunderstorm_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let mut storm = super::super::thunderstorm::Thunderstorm::new(&fields, 7);
    verify_effect_full_drive("Thunderstorm", |i, dt, out| {
        super::super::wonder_kit::Wonder::render(
            &mut storm,
            out,
            &fields,
            &hostile_light_drive(i, dt),
        );
    });
}

#[test]
fn tide_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let mut tide = super::super::tide::Tide::new(&fields, 7);
    verify_effect_full_drive("Tide", |i, dt, out| {
        super::super::wonder_kit::Wonder::render(
            &mut tide,
            out,
            &fields,
            &hostile_light_drive(i, dt),
        );
    });
}

#[test]
fn peekaboo_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let mut peek = super::super::peekaboo::Peekaboo::new(&fields, 7);
    verify_effect_full_drive("Peekaboo", |i, dt, out| {
        super::super::wonder_kit::Wonder::render(
            &mut peek,
            out,
            &fields,
            &hostile_light_drive(i, dt),
        );
    });
}

#[test]
fn lanterns_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let mut lanterns = super::super::lanterns::Lanterns::new(&fields, 7);
    verify_effect_full_drive("Lanterns", |i, dt, out| {
        super::super::wonder_kit::Wonder::render(
            &mut lanterns,
            out,
            &fields,
            &hostile_light_drive(i, dt),
        );
    });
}

#[test]
fn frost_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let mut frost = super::super::frost::Frost::new(&fields, 7);
    verify_effect_full_drive("Frost", |i, dt, out| {
        super::super::wonder_kit::Wonder::render(
            &mut frost,
            out,
            &fields,
            &hostile_light_drive(i, dt),
        );
    });
}

#[test]
fn christmas_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    let fields = super::super::wonder_kit::fixture::room(0);
    let evening = super::super::christmas::Evening::default();
    let mut room = super::super::christmas::ChristmasRoom::new(&fields, &evening.look, false, 7);
    verify_effect_full_drive("ChristmasRoom", |i, dt, out| {
        room.render(out, &fields, &hostile_light_drive(i, dt), &evening);
    });
}

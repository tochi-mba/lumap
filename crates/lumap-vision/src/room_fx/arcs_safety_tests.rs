//! Photosensitivity (D7), colour-cap and smoothed-hand safety tests for Tesla arcs.

#![allow(clippy::float_cmp)]
use super::*;
use crate::room_fields::{Anchor, Field, Peak, RoomAnchors, VecField};

const RATE: usize = 30;
const MINUTE_FRAMES: usize = RATE * 60;
const PLACES: usize = 8;
const POINTS: usize = 4;

fn test_fields(w: u32, h: u32) -> RoomFields {
    let far = (w + h) as f32;
    let anchors = RoomAnchors {
        corners: vec![
            Anchor {
                at: [10.0, 10.0],
                normal: [0.0, -1.0],
                score: 1.0,
            },
            Anchor {
                at: [80.0, 14.0],
                normal: [0.0, -1.0],
                score: 1.0,
            },
            Anchor {
                at: [150.0, 12.0],
                normal: [0.0, -1.0],
                score: 1.0,
            },
            Anchor {
                at: [150.0, 78.0],
                normal: [0.0, 1.0],
                score: 1.0,
            },
            Anchor {
                at: [80.0, 76.0],
                normal: [0.0, 1.0],
                score: 1.0,
            },
            Anchor {
                at: [12.0, 78.0],
                normal: [0.0, 1.0],
                score: 1.0,
            },
        ],
        peaks: vec![Peak {
            at: [80.0, 45.0],
            height: 0.6,
        }],
        ..RoomAnchors::default()
    };
    RoomFields {
        width: w,
        height: h,
        edge_dt: Field::filled(w, h, far),
        edge_grad: VecField::new(w, h),
        crease_dt: Field::filled(w, h, far),
        crease_grad: VecField::new(w, h),
        structural_edge_dt: Field::filled(w, h, far),
        relief: Field::new(w, h),
        relief_grad: VecField::new(w, h),
        steps_proj: Field::new(w, h),
        unreached_mask: Field::new(w, h),
        unreached_edges: Field::new(w, h),
        unreached_dt: Field::filled(w, h, far),
        unreached_grad: VecField::new(w, h),
        clutter_keep: Field::filled(w, h, 1.0),
        albedo_luma: Field::filled(w, h, 0.5),
        darkness_pref: Field::filled(w, h, 0.5),
        blur_px: Field::new(w, h),
        anchors,
        reach: crate::reach::Reach::whole(w, h),
    }
}

/// WCAG relative luminance of a straight RGBA pixel (`0..=1`).
fn luminance(p: [u8; 4]) -> f64 {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let a = f64::from(p[3]) / 255.0;
    (0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])) * a
}

/// Samples relative luminance across an 8x8 grid of regions (same method as `flash_tests.rs`).
fn sample_places(out: &Rgba) -> Vec<f64> {
    let across = PLACES * POINTS;
    let mut lit = vec![0.0; PLACES * PLACES];
    for y in 0..across {
        for x in 0..across {
            let px = (x * out.width as usize / across) as u32;
            let py = (y * out.height as usize / across) as u32;
            lit[y / POINTS * PLACES + x / POINTS] +=
                luminance(out.get(px, py)) / (POINTS * POINTS) as f64;
        }
    }
    lit
}

/// Most flashes in any one-second window (same turn-counting rule as `flash_tests.rs`).
fn worst_second_flashes(lit: &[f64]) -> usize {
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

#[test]
fn full_minute_at_full_drive_stays_at_or_below_three_flashes_per_second() {
    let fields = test_fields(160, 90);
    let mut arcs = RoomArcs::new(&fields, 17);
    let mut out = Rgba::default();
    let mut grid: Vec<Vec<f64>> = (0..PLACES * PLACES)
        .map(|_| Vec::with_capacity(MINUTE_FRAMES))
        .collect();
    let mut strike_starts: Vec<usize> = Vec::new();
    let mut pure_white_pixels = 0usize;
    let mut prev_bolts = 0usize;

    for frame in 0..MINUTE_FRAMES {
        let t = frame as f64 / RATE as f64;
        // Hostile full drive: full intensity, full audio, 8 Hz beat pulses, held trigger.
        let beat = if (t * 8.0).fract() < 0.25 { 1.0 } else { 0.0 };
        let drive = Drive {
            color: [1.0, 1.0, 1.0, 1.0],
            intensity: 1.0,
            audio: 1.0,
            raw_beat: beat,
            trigger: 1.0,
            t,
            dt: 1.0 / RATE as f64,
            ..Drive::default()
        };
        arcs.render(&mut out, &fields, &drive);
        let cur_bolts = arcs.bolts.len();
        if cur_bolts > prev_bolts {
            strike_starts.push(frame);
        }
        prev_bolts = cur_bolts;
        for px in out.data.chunks_exact(4) {
            if px[3] > 0 && px[0] >= 250 && px[1] >= 250 && px[2] >= 250 {
                pure_white_pixels += 1;
            }
        }
        for (cell, v) in grid.iter_mut().zip(sample_places(&out)) {
            cell.push(v);
        }
    }

    let mut worst_per_cell: Vec<usize> = grid.iter().map(|c| worst_second_flashes(c)).collect();
    worst_per_cell.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
    let quarter_area_flashes = worst_per_cell[worst_per_cell.len() / 4];
    let single_worst_cell = worst_per_cell[0];
    assert!(
        quarter_area_flashes <= 3,
        "quarter-area flashes/s = {quarter_area_flashes} (worst cell {single_worst_cell})"
    );
    assert!(
        single_worst_cell <= 3,
        "worst single cell flashed {single_worst_cell}/s over 60 s"
    );
    // Count new strike-event starts in every 1-second sliding window.
    let max_rises_per_sec = strike_starts
        .iter()
        .map(|&s| {
            strike_starts
                .iter()
                .filter(|&&t| (s..s + RATE).contains(&t))
                .count()
        })
        .max()
        .unwrap_or(0);
    assert!(
        max_rises_per_sec <= 3,
        "strike event starts peaked at {max_rises_per_sec}/s over 60 s"
    );
    assert_eq!(
        pure_white_pixels, 0,
        "found {pure_white_pixels} pure-white pixels during full-drive minute"
    );
}

#[test]
fn hammering_trigger_within_a_third_second_brightens_instead_of_adding_flashes() {
    let fields = test_fields(160, 90);
    let mut arcs = RoomArcs::new(&fields, 3);
    let mut out = Rgba::default();
    let first = Drive {
        intensity: 0.8,
        trigger: 1.0,
        t: 0.0,
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    arcs.render(&mut out, &fields, &first);
    let after_first = arcs.bolts.len();
    assert!(after_first > 0, "first trigger starts a strike");
    // Press trigger again 0.1 s later (inside 1/3 s guard): no extra bolt spawned.
    let mut energy_before = 0.0f32;
    for i in 1..=3 {
        let calm = Drive {
            intensity: 0.8,
            trigger: 0.0,
            t: f64::from(i) / 30.0,
            dt: 1.0 / 30.0,
            ..Drive::default()
        };
        arcs.render(&mut out, &fields, &calm);
        energy_before = arcs.bolts.iter().map(|b| b.energy).fold(0.0, f32::max);
    }
    let second = Drive {
        intensity: 0.8,
        trigger: 1.0,
        t: 4.0 / 30.0,
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    arcs.render(&mut out, &fields, &second);
    assert_eq!(
        arcs.bolts.len(),
        after_first,
        "rapid re-trigger must not spawn another strike flash"
    );
    let energy_after = arcs.bolts.iter().map(|b| b.energy).fold(0.0, f32::max);
    assert!(
        energy_after >= energy_before,
        "rapid re-trigger brightens running strike ({energy_before} -> {energy_after})"
    );
}

#[test]
fn isolated_mask_noise_with_no_hand_draws_no_bolt_to_noise() {
    let fields = test_fields(160, 90);
    let mut arcs = RoomArcs::new(&fields, 11);
    let mut out = Rgba::default();
    let mut noise_points = Vec::new();
    for frame in 0..60u32 {
        let mut noisy = Gray::new(160, 90);
        // Scattered isolated pixels changing every frame, no solid hand.
        for k in 0..12u32 {
            let x = (frame * 37 + k * 29 + 7) % 156 + 2;
            let y = (frame * 53 + k * 19 + 5) % 86 + 2;
            noisy.set(x, y, 255);
            noise_points.push([x as f32 + 0.5, y as f32 + 0.5]);
        }
        let drive = Drive {
            intensity: 1.0,
            people: Some(&noisy),
            t: f64::from(frame) / 30.0,
            dt: 1.0 / 30.0,
            ..Drive::default()
        };
        assert_eq!(RoomArcs::hand(&drive, 160, 90), None);
        arcs.render(&mut out, &fields, &drive);
        for bolt in &arcs.bolts {
            assert!(
                !noise_points.contains(&bolt.path[0]),
                "bolt jumped to noise pixel {:?} on frame {frame}",
                bolt.path[0]
            );
        }
    }
}

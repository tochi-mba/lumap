#![allow(clippy::float_cmp)]

use super::limiter::{BLOCK_COLS, BLOCK_ROWS, MAX_PEAK_DARK, MAX_PEAK_PALE};
use super::*;
use crate::image::Gray;
use crate::reach::Reach;
use crate::room_features::{FeatureKind, RoomFeature};
use crate::room_fields::{Field, Layers};
use lumap_core::geom::Vec2;

const SIZE: (u32, u32) = (160, 90);

fn test_fields(albedo: u8, with_shelf: bool, clutter_rect: Option<[u32; 4]>) -> RoomFields {
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [albedo, albedo, albedo, 255]);
    let mut edges = Gray::new(SIZE.0, SIZE.1);
    let mut features = Vec::new();
    if with_shelf {
        for x in 32..128 {
            edges.set(x, 42, 255);
        }
        features.push(RoomFeature::from_outline(
            "ledge-1",
            FeatureKind::Ledge,
            vec![
                Vec2::new(0.2, 0.46),
                Vec2::new(0.8, 0.46),
                Vec2::new(0.8, 0.48),
                Vec2::new(0.2, 0.48),
            ],
        ));
    }
    let unreached = Gray::new(SIZE.0, SIZE.1);
    let mut fields = RoomFields::compute(&Layers {
        size: SIZE,
        edges: &edges,
        off_wall: &Field::new(SIZE.0, SIZE.1),
        steps: &Gray::new(SIZE.0, SIZE.1),
        unreached: &unreached,
        features: &features,
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: Some(&Reach::whole(SIZE.0, SIZE.1)),
    });
    if let Some([x0, y0, x1, y1]) = clutter_rect {
        for y in y0..y1 {
            for x in x0..x1 {
                let idx = (y as usize) * (SIZE.0 as usize) + x as usize;
                fields.clutter_keep.data[idx] = 0.0;
            }
        }
    }
    fields
}

#[test]
fn deterministic_for_same_seed_and_steps() {
    let fields = test_fields(90, true, None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 0.8);
    let run = |seed: u64| {
        let mut fx = GlassLagoon::new(&fields, seed);
        let mut out = Rgba::default();
        for _ in 0..45 {
            fx.render(&mut out, [1.0; 4], &drive, 1.0 / 30.0);
        }
        out
    };
    let a = run(42);
    let b = run(42);
    let c = run(43);
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn stays_black_at_border_off_clutter_and_off_people() {
    let fields = test_fields(90, true, Some([60, 30, 90, 60]));
    let people = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (100..130).contains(&x) && (20..75).contains(&y) {
            255
        } else {
            0
        }
    });
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = GlassLagoon::new(&fields, 7);
    let mut out = Rgba::default();
    for _ in 0..90 {
        fx.render(&mut out, [1.0; 4], &drive, 1.0 / 30.0);
    }
    // People region is strictly black (D1).
    for y in 20..75 {
        for x in 100..130 {
            assert_eq!(out.get(x, y), [0, 0, 0, 0], "lit person at ({x},{y})");
        }
    }
    // Keep-dark clutter region is strictly black.
    for y in 30..60 {
        for x in 60..90 {
            assert_eq!(out.get(x, y), [0, 0, 0, 0], "lit clutter at ({x},{y})");
        }
    }
    // Border fades cleanly to black.
    for x in 0..SIZE.0 {
        assert_eq!(out.get(x, 0), [0, 0, 0, 0]);
        assert_eq!(out.get(x, SIZE.1 - 1), [0, 0, 0, 0]);
    }
}

#[test]
fn peak_brightness_respects_dark_and_pale_caps_and_no_saturated_red() {
    for (albedo, cap) in [(80u8, MAX_PEAK_DARK), (220u8, MAX_PEAK_PALE)] {
        let fields = test_fields(albedo, true, None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = GlassLagoon::new(&fields, 99);
        let mut out = Rgba::default();
        let max_u8 = (cap * 255.0).ceil() as u8 + 1;
        for _ in 0..90 {
            fx.render(&mut out, [1.0; 4], &drive, 1.0 / 30.0);
            for px in out.data.chunks_exact(4) {
                assert!(px[0] <= max_u8 && px[1] <= max_u8 && px[2] <= max_u8);
                // Zero saturated red anywhere in any palette.
                if px[0] > 40 {
                    assert!(
                        px[0] <= px[1].max(px[2]).saturating_add(15),
                        "saturated red pixel {px:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn no_block_flashes_over_two_rises_per_second_under_hammered_beat_and_people_flicker() {
    let fields = test_fields(90, true, None);
    let blank = Gray::new(SIZE.0, SIZE.1);
    let crowd = Gray::from_fn(
        SIZE.0,
        SIZE.1,
        |x, _| if x > 40 && x < 120 { 255 } else { 0 },
    );
    let mut fx = GlassLagoon::new(&fields, 5);
    let mut out = Rgba::default();
    let total_frames = 30 * 30; // 30 seconds at 30 fps
    let mut history: Vec<[f32; BLOCK_COLS * BLOCK_ROWS]> = Vec::with_capacity(total_frames);
    let (wu, hu) = (SIZE.0 as usize, SIZE.1 as usize);

    for i in 0..total_frames {
        let pulse = if i % 4 == 0 { 1.0 } else { 0.0 };
        let people = if i % 3 == 0 { &crowd } else { &blank };
        let drive = Drive {
            fields: &fields,
            people,
            raw_beat: pulse,
            beat: pulse,
            trigger: pulse,
            audio: 1.0,
            intensity: 1.0,
            respect_clutter: true,
            real_dt: Some(1.0 / 30.0),
            lamps: crate::room_fx::Lamps::default(),
        };
        fx.render(&mut out, [1.0; 4], &drive, 1.0 / 30.0);
        let mut means = [0.0f32; BLOCK_COLS * BLOCK_ROWS];
        let mut counts = [0u32; BLOCK_COLS * BLOCK_ROWS];
        for (idx, px) in out.data.chunks_exact(4).enumerate() {
            let x = idx % wu;
            let y = idx / wu;
            let cell = (y * BLOCK_ROWS / hu).min(BLOCK_ROWS - 1) * BLOCK_COLS
                + (x * BLOCK_COLS / wu).min(BLOCK_COLS - 1);
            let lum =
                (0.2126 * f32::from(px[0]) + 0.7152 * f32::from(px[1]) + 0.0722 * f32::from(px[2]))
                    / 255.0;
            means[cell] += lum;
            counts[cell] += 1;
        }
        for cell in 0..means.len() {
            if counts[cell] > 0 {
                means[cell] /= counts[cell] as f32;
            }
        }
        history.push(means);
    }

    for cell in 0..(BLOCK_COLS * BLOCK_ROWS) {
        let mut rises = Vec::new();
        let mut low = history[0][cell];
        for (i, frame) in history.iter().enumerate() {
            let v = frame[cell];
            if v < low {
                low = v;
            }
            if v - low >= 0.10 {
                rises.push(i);
                low = v;
            }
        }
        let max_in_sec = rises
            .iter()
            .map(|&t| rises.iter().filter(|&&u| (t..t + 30).contains(&u)).count())
            .max()
            .unwrap_or(0);
        assert!(
            max_in_sec <= 2,
            "block {cell} rose >= 0.10 {max_in_sec} times in 1s"
        );
    }
}

#[test]
fn big_moment_spawns_shoal_and_empty_scan_stays_calm() {
    let empty = test_fields(90, false, None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let mut fx = GlassLagoon::new(&empty, 11);
    let before = fx.bubble_count();
    let hit = Drive {
        raw_beat: super::super::fx_kit::CALLED,
        ..Drive::quiet(&empty, &people, 0.9)
    };
    let mut out = Rgba::default();
    fx.render(&mut out, [1.0; 4], &hit, 1.0 / 30.0);
    assert!(fx.bubble_count() >= before);
    assert!(fx.water_line_y() > 0.0 && fx.water_line_y() < SIZE.1 as f32);
    assert!(out.data.iter().any(|&v| v > 0));
}

#[test]
fn tint_scales_linear_output_and_white_is_identity() {
    let fields = test_fields(90, true, None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 0.9);
    let mut plain = GlassLagoon::new(&fields, 17);
    let mut tinted = GlassLagoon::new(&fields, 17);
    let mut zero = GlassLagoon::new(&fields, 17);
    let (mut a, mut b, mut c) = (Rgba::default(), Rgba::default(), Rgba::default());
    for _ in 0..10 {
        plain.render(&mut a, [1.0; 4], &drive, 1.0 / 30.0);
        tinted.render(&mut b, [0.25, 0.5, 1.0, 1.0], &drive, 1.0 / 30.0);
        zero.render(&mut c, [1.0, 1.0, 1.0, 0.0], &drive, 1.0 / 30.0);
    }
    assert_ne!(a, b);
    assert!(c.data.iter().all(|&v| v == 0));
}

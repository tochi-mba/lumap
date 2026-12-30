use super::*;
use crate::reach::Reach;
use crate::room_fields::{Field, Layers};
use crate::Gray;

const SIZE: (u32, u32) = (160, 90);

fn fields_with(albedo: u8, cover: Option<[u32; 4]>, clutter: Option<[u32; 4]>) -> RoomFields {
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [albedo, albedo, albedo, 255]);
    let mut off_wall = Field::new(SIZE.0, SIZE.1);
    let mut edges = Gray::new(SIZE.0, SIZE.1);
    if let Some([x0, y0, x1, y1]) = cover {
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y as usize * SIZE.0 as usize + x as usize;
                off_wall.data[i] = 0.85;
                if x == x0 || x + 1 == x1 || y == y0 || y + 1 == y1 {
                    edges.set(x, y, 255);
                }
            }
        }
    }
    let mut fields = RoomFields::compute(&Layers {
        size: SIZE,
        edges: &edges,
        off_wall: &off_wall,
        steps: &Gray::new(SIZE.0, SIZE.1),
        unreached: &Gray::new(SIZE.0, SIZE.1),
        features: &[],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: Some(&Reach::whole(SIZE.0, SIZE.1)),
    });
    if let Some([x0, y0, x1, y1]) = clutter {
        for y in y0..y1 {
            for x in x0..x1 {
                fields.clutter_keep.data[y as usize * SIZE.0 as usize + x as usize] = 0.0;
            }
        }
    }
    fields
}

#[test]
fn deterministic_for_same_seed_and_time() {
    let fields = fields_with(90, Some([55, 25, 95, 65]), None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 0.9);
    let run = |seed: u64| {
        let mut fx = LongOne::new(&fields, seed);
        let mut out = Rgba::default();
        for _ in 0..90 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        out
    };
    assert_eq!(run(4), run(4));
    assert_ne!(run(4), run(5));
}

#[test]
fn ten_minute_run_keeps_length_and_bounds_head_speed() {
    let fields = fields_with(90, Some([50, 20, 90, 70]), None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let look = LongOneLook {
        length: 2.0,
        speed: 0.08,
        beat_bands: 0.5,
    };
    let mut fx = LongOne::new(&fields, 17);
    let target_len = look.length * fx.grid_size().0 as f32;
    let max_speed = look.speed * fx.grid_size().0 as f32 + 1e-3;
    // 2400 * 0.25 s = 600 s (ten simulated minutes).
    for _ in 0..2400 {
        fx.advance(&drive, &look, 0.25, 0.25);
        assert!((fx.body_length_px() - target_len).abs() < 1e-2);
        assert!(
            fx.head_speed_px() <= max_speed,
            "head speed {} > {}",
            fx.head_speed_px(),
            max_speed
        );
    }
}

#[test]
fn stays_black_on_borders_clutter_and_people() {
    let fields = fields_with(90, None, Some([40, 20, 70, 70]));
    let people = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (95..125).contains(&x) && (15..75).contains(&y) {
            255
        } else {
            0
        }
    });
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = LongOne::new(&fields, 7);
    let mut out = Rgba::default();
    for _ in 0..90 {
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
    }
    for y in 20..70 {
        for x in 40..70 {
            assert_eq!(out.get(x, y), [0, 0, 0, 0]);
        }
    }
    for y in 15..75 {
        for x in 95..125 {
            assert_eq!(out.get(x, y), [0, 0, 0, 0]);
        }
    }
    for x in 0..SIZE.0 {
        assert_eq!(out.get(x, 0), [0, 0, 0, 0]);
        assert_eq!(out.get(x, SIZE.1 - 1), [0, 0, 0, 0]);
    }
}

#[test]
fn peak_caps_respect_dark_and_pale_walls() {
    for (albedo, cap) in [(80u8, MAX_PEAK_DARK), (220u8, MAX_PEAK_PALE)] {
        let fields = fields_with(albedo, None, None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = LongOne::new(&fields, 13);
        let mut out = Rgba::default();
        let max_u8 = (cap * 255.0).ceil() as u8 + 1;
        for _ in 0..120 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
            for px in out.data.chunks_exact(4) {
                assert!(px[0] <= max_u8 && px[1] <= max_u8 && px[2] <= max_u8);
            }
        }
    }
}

#[test]
fn beat_bands_at_180_bpm_stay_within_three_hz_and_block_rise_limit() {
    let fields = fields_with(90, Some([55, 25, 95, 65]), None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let mut fx = LongOne::new(&fields, 19);
    let mut out = Rgba::default();
    let mut history = Vec::with_capacity(600);
    let (wu, hu) = (SIZE.0 as usize, SIZE.1 as usize);
    // 180 BPM = one beat every 10 frames at 30 fps.
    for i in 0..600 {
        let pulse = if i % 10 == 0 { 1.0 } else { 0.0 };
        let drive = Drive {
            fields: &fields,
            people: &people,
            raw_beat: pulse,
            beat: pulse,
            trigger: pulse,
            audio: 1.0,
            intensity: 1.0,
            respect_clutter: true,
            real_dt: Some(1.0 / 30.0),
            lamps: crate::room_fx::Lamps::default(),
        };
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
        let mut means = [0.0f32; BLOCK_COLS * BLOCK_ROWS];
        let mut counts = [0u32; BLOCK_COLS * BLOCK_ROWS];
        for (idx, px) in out.data.chunks_exact(4).enumerate() {
            let cell = block_cell(idx, wu, hu);
            means[cell] +=
                (0.2126 * f32::from(px[0]) + 0.7152 * f32::from(px[1]) + 0.0722 * f32::from(px[2]))
                    / 255.0;
            counts[cell] += 1;
        }
        for (m, &cnt) in means.iter_mut().zip(&counts) {
            if cnt > 0 {
                *m /= cnt as f32;
            }
        }
        history.push(means);
    }
    for c in 0..(BLOCK_COLS * BLOCK_ROWS) {
        let mut rises = Vec::new();
        let mut low = history[0][c];
        for (i, frame) in history.iter().enumerate() {
            if frame[c] < low {
                low = frame[c];
            }
            if frame[c] - low >= 0.10 {
                rises.push(i);
                low = frame[c];
            }
        }
        let max_per_sec = rises
            .iter()
            .map(|&t| {
                rises
                    .iter()
                    .filter(|&&u| (t + 1..t + 30).contains(&u))
                    .count()
            })
            .max()
            .unwrap_or(0);
        assert!(max_per_sec <= 2, "block {c}: {max_per_sec} rises/s");
    }
}

#[test]
fn sleeps_coiled_and_dim_and_wakes() {
    let fields = fields_with(90, None, None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = LongOne::new(&fields, 27);
    let (mut awake_out, mut sleep_out) = (Rgba::default(), Rgba::default());
    for _ in 0..60 {
        fx.render_default(&mut awake_out, &drive, 1.0 / 30.0);
    }
    let awake_peak = awake_out
        .data
        .chunks_exact(4)
        .flat_map(|px| [px[0], px[1], px[2]])
        .max()
        .unwrap_or(0);
    fx.set_sleeping(true);
    assert!(fx.is_sleeping());
    for _ in 0..30 {
        fx.render_default(&mut sleep_out, &drive, 1.0 / 30.0);
    }
    let sleep_peak = sleep_out
        .data
        .chunks_exact(4)
        .flat_map(|px| [px[0], px[1], px[2]])
        .max()
        .unwrap_or(0);
    assert!(
        sleep_peak < awake_peak,
        "sleep {sleep_peak} should be dimmer than awake {awake_peak}"
    );
    fx.set_sleeping(false);
    assert!(!fx.is_sleeping());
}

#[test]
fn fades_in_and_out_over_two_seconds_and_cuts_black() {
    let fields = fields_with(90, None, None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = LongOne::new(&fields, 31);
    let mut out = Rgba::default();
    fx.render_default(&mut out, &drive, 0.0);
    assert!(out.data.iter().all(|&b| b == 0));
    for _ in 0..60 {
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
    }
    assert!(out.data.iter().any(|&b| b > 0));
    fx.set_active(false);
    for _ in 0..60 {
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
    }
    assert!(out.data.iter().all(|&b| b == 0));
    fx.set_active(true);
    for _ in 0..60 {
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
    }
    assert!(out.data.iter().any(|&b| b > 0));
    fx.cut_black();
    fx.render_default(&mut out, &drive, 0.0);
    assert!(out.data.iter().all(|&b| b == 0));
}

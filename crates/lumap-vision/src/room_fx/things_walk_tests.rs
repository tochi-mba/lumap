use super::*;
use crate::reach::Reach;
use crate::room_fields::{Field, Layers};
use crate::Gray;

const SIZE: (u32, u32) = (160, 90);

fn fields_with(albedo: u8, objects: &[[u32; 4]], clutter: Option<[u32; 4]>) -> RoomFields {
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [albedo, albedo, albedo, 255]);
    let mut off_wall = Field::new(SIZE.0, SIZE.1);
    let mut edges = Gray::new(SIZE.0, SIZE.1);
    for &[x0, y0, x1, y1] in objects {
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
                let i = y as usize * SIZE.0 as usize + x as usize;
                fields.clutter_keep.data[i] = 0.0;
            }
        }
    }
    fields
}

#[test]
fn deterministic_for_same_seed_and_time() {
    let fields = fields_with(90, &[[35, 32, 55, 58]], None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 0.9);
    let run = |seed: u64| {
        let mut fx = ThingsWalk::new(&fields, seed);
        let mut out = Rgba::default();
        for _ in 0..90 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        out
    };
    assert_eq!(run(9), run(9));
    assert_ne!(run(9), run(10));
}

#[test]
fn walker_steps_away_and_leaves_home_spot_dark() {
    let fields = fields_with(90, &[[35, 32, 55, 58]], None);
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (35..55).contains(&x) && (32..58).contains(&y) {
            [230, 40, 40, 255]
        } else {
            [90, 90, 90, 255]
        }
    });
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = ThingsWalk::with_photo(&fields, &photo, 11);
    assert!(fx.has_objects());
    let home = fx.walker_home(0).unwrap_or([0.0, 0.0]);
    let mut out = Rgba::default();
    for _ in 0..90 {
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
    }
    let pos = fx.walker_pos(0).unwrap_or([0.0, 0.0]);
    let dist = (pos[0] - home[0]).hypot(pos[1] - home[1]);
    assert!(
        dist > 8.0,
        "expected object to walk away from home, dist={dist}"
    );
    assert!(
        fx.home_spot_light(0) < 0.05,
        "home spotlight should be dark while away: {}",
        fx.home_spot_light(0)
    );
}

#[test]
fn stays_black_on_borders_clutter_and_people() {
    let fields = fields_with(90, &[[35, 32, 55, 58]], Some([40, 20, 70, 70]));
    let people = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (95..125).contains(&x) && (15..75).contains(&y) {
            255
        } else {
            0
        }
    });
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = ThingsWalk::new(&fields, 7);
    let mut out = Rgba::default();
    for _ in 0..120 {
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
        let fields = fields_with(albedo, &[[35, 32, 55, 58]], None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = ThingsWalk::new(&fields, 13);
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
fn beat_hops_stay_within_three_hz_and_block_rise_limit() {
    let fields = fields_with(90, &[[35, 32, 55, 58]], None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let mut fx = ThingsWalk::new(&fields, 19);
    let mut out = Rgba::default();
    let mut history = Vec::with_capacity(600);
    let (wu, hu) = (SIZE.0 as usize, SIZE.1 as usize);
    for i in 0..600 {
        let pulse = if i % 3 == 0 { 1.0 } else { 0.0 };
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
            let lum =
                (0.2126 * f32::from(px[0]) + 0.7152 * f32::from(px[1]) + 0.0722 * f32::from(px[2]))
                    / 255.0;
            means[cell] += lum;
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
            let v = frame[c];
            if v < low {
                low = v;
            }
            if v - low >= 0.10 {
                rises.push(i);
                low = v;
            }
        }
        let max_per_sec = rises
            .iter()
            .map(|&t| rises.iter().filter(|&&u| (t..t + 30).contains(&u)).count())
            .max()
            .unwrap_or(0);
        assert!(max_per_sec <= 2, "block {c}: {max_per_sec} rises/s");
    }
}

#[test]
fn fades_in_and_out_over_two_seconds_and_cuts_black() {
    let fields = fields_with(90, &[], None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = ThingsWalk::new(&fields, 31);
    assert!(!fx.has_objects());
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

use super::*;
use crate::reach::Reach;
use crate::room_features::FeatureKind;
use crate::room_fields::{Field, Layers};
use crate::room_fx::nature::fixture::feature;
use crate::Gray;

const SIZE: (u32, u32) = (160, 90);

fn fields_with(albedo: u8, obstacles: &[[u32; 4]], clutter: Option<[u32; 4]>) -> RoomFields {
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [albedo, albedo, albedo, 255]);
    let (mut off_wall, mut edges) = (Field::new(SIZE.0, SIZE.1), Gray::new(SIZE.0, SIZE.1));
    for &[x0, y0, x1, y1] in obstacles {
        for y in y0..y1 {
            for x in x0..x1 {
                off_wall.data[y as usize * SIZE.0 as usize + x as usize] = 0.85;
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
    let fields = fields_with(90, &[[28, 32, 46, 58], [114, 32, 132, 58]], None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 0.9);
    let run = |seed: u64| {
        let (mut fx, mut out) = (SlimeRoads::new(&fields, seed), Rgba::default());
        for _ in 0..45 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        out
    };
    assert_eq!(run(42), run(42));
    assert_ne!(run(42), run(43));
}

#[test]
fn stays_black_on_borders_clutter_and_people() {
    let fields = fields_with(90, &[], Some([40, 20, 70, 70]));
    let people = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (95..125).contains(&x) && (15..75).contains(&y) {
            255
        } else {
            0
        }
    });
    let drive = Drive::quiet(&fields, &people, 1.0);
    let (mut fx, mut out) = (SlimeRoads::new(&fields, 7), Rgba::default());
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
        let fields = fields_with(albedo, &[], None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let (mut fx, mut out) = (SlimeRoads::new(&fields, 13), Rgba::default());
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
fn beat_pulses_stay_within_three_hz_and_block_rise_limit() {
    let fields = fields_with(90, &[[28, 32, 46, 58], [114, 32, 132, 58]], None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let (mut fx, mut out) = (SlimeRoads::new(&fields, 19), Rgba::default());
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
        let (mut means, mut counts) = (
            [0.0f32; BLOCK_COLS * BLOCK_ROWS],
            [0u32; BLOCK_COLS * BLOCK_ROWS],
        );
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
        let (mut rises, mut low) = (Vec::new(), history[0][c]);
        for (i, frame) in history.iter().enumerate() {
            low = low.min(frame[c]);
            if frame[c] - low >= 0.10 {
                rises.push(i);
                low = frame[c];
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
fn grows_roads_between_two_obstacles() {
    let fields = fields_with(90, &[[28, 32, 46, 58], [114, 32, 132, 58]], None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = SlimeRoads::new(&fields, 23);
    assert!(
        fx.food_nodes().len() >= 2,
        "expected anchors on both obstacles"
    );
    let mut out = Rgba::default();
    for _ in 0..180 {
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
    }
    let lit_corridor = (20..70)
        .flat_map(|y| (52..108).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let px = out.get(x, y);
            px[0] > 0 || px[1] > 0 || px[2] > 0
        })
        .count();
    assert!(
        lit_corridor >= 20,
        "expected roads linking obstacles, got {lit_corridor} px"
    );
}

#[test]
fn anchors_to_rails_and_unreached_rims_and_stays_off_unreached_interiors() {
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [95, 95, 95, 255]);
    let unreached = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (60..130).contains(&x) && (26..72).contains(&y) {
            255
        } else {
            0
        }
    });
    let rail = feature(FeatureKind::Ledge, 0.08, 0.22, 0.34, 0.25);
    let fields = RoomFields::compute(&Layers {
        size: SIZE,
        edges: &Gray::new(SIZE.0, SIZE.1),
        off_wall: &Field::new(SIZE.0, SIZE.1),
        steps: &Gray::new(SIZE.0, SIZE.1),
        unreached: &unreached,
        features: &[rail],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: Some(&Reach::whole(SIZE.0, SIZE.1)),
    });
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = SlimeRoads::new(&fields, 37);
    assert!(fx.has_anchors);
    assert!(fx.food_nodes().len() >= 2);
    let mut out = Rgba::default();
    for _ in 0..150 {
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
    }
    assert!(out.data.iter().any(|&b| b > 0));
    for y in 28..70 {
        for x in 62..128 {
            assert_eq!(
                out.get(x, y),
                [0, 0, 0, 0],
                "bleed inside unreached at ({x},{y})"
            );
        }
    }
    for x in 0..SIZE.0 {
        assert_eq!(out.get(x, 0), [0, 0, 0, 0]);
        assert_eq!(out.get(x, SIZE.1 - 1), [0, 0, 0, 0]);
    }
}

#[test]
fn fades_in_and_out_over_two_seconds_and_cuts_black() {
    let fields = fields_with(90, &[], None);
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let (mut fx, mut out) = (SlimeRoads::new(&fields, 31), Rgba::default());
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

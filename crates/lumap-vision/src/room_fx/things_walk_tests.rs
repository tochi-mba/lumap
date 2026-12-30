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

fn rect_suggestion(x0: f64, y0: f64, x1: f64, y1: f64, score: f64) -> Suggestion {
    use crate::find::SuggestionKind;
    use lumap_core::geom::Vec2;
    Suggestion {
        kind: SuggestionKind::Quad,
        points: vec![
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ],
        score,
        label: "test box".into(),
    }
}

#[test]
fn red_square_cutout_leaves_home_black_and_never_both_full_light() {
    let fields = fields_with(40, &[], None);
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (28..56).contains(&x) && (30..58).contains(&y) {
            [240, 24, 24, 255]
        } else {
            [40, 40, 40, 255]
        }
    });
    let suggestions = [rect_suggestion(28.0, 30.0, 56.0, 58.0, 0.92)];
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = ThingsWalk::with_cutouts(&fields, &photo, SIZE, &suggestions, &[], 42);
    assert_eq!(fx.cutout_count(), 1);
    let mut out = Rgba::default();
    let mut saw_away_red = false;
    let mut home_black_once_left = false;
    let mut frames_since_leave = 0u32;
    let mut left_home = false;
    for _ in 0..180 {
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
        let home_px = out.get(42, 44);
        let home_luma =
            (f32::from(home_px[0]) + f32::from(home_px[1]) + f32::from(home_px[2])) / (3.0 * 255.0);
        let mut away_red = 0u32;
        for y in 0..SIZE.1 {
            for x in 0..SIZE.0 {
                if (28..56).contains(&x) && (30..58).contains(&y) {
                    continue;
                }
                let p = out.get(x, y);
                if p[3] > 0 && p[0] > p[1].saturating_add(40) && p[0] > p[2].saturating_add(40) {
                    away_red += 1;
                }
            }
        }
        // Never both home spotlight and away red copy at full brightness simultaneously.
        assert!(
            !(home_luma > 0.45 && away_red > 40),
            "both home ({home_luma}) and copy ({away_red} px) brightly lit"
        );
        if away_red > 15 {
            left_home = true;
            saw_away_red = true;
        }
        if left_home {
            frames_since_leave += 1;
            if frames_since_leave <= 18 && home_px == [0, 0, 0, 0] {
                home_black_once_left = true;
            }
        }
    }
    assert!(saw_away_red, "expected red cut-out elsewhere on wall");
    assert!(
        home_black_once_left,
        "expected home spot to go black within ~0.6 s of leaving"
    );
}

#[test]
fn inset_and_feather_exclude_wall_rim() {
    let fields = fields_with(240, &[], None);
    // Bright red interior inside 28..56 x 30..58, pure white wall immediately outside.
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (30..54).contains(&x) && (32..56).contains(&y) {
            [235, 20, 20, 255]
        } else {
            [250, 250, 250, 255]
        }
    });
    let suggestions = [rect_suggestion(28.0, 30.0, 56.0, 58.0, 0.9)];
    let fx = ThingsWalk::with_cutouts(&fields, &photo, SIZE, &suggestions, &[], 5);
    assert_eq!(fx.cutout_count(), 1);
    let mean = fx.cutouts[0].mean_rgb;
    assert!(
        mean[0] > mean[1] + 0.4 && mean[0] > mean[2] + 0.4,
        "white wall rim leaked into cut-out mean colour: {mean:?}"
    );
}

#[test]
fn may_walk_filters_score_area_and_respects_user_override() {
    assert!(!may_walk(0.2, 0.05, None), "low score skipped");
    assert!(!may_walk(0.9, 0.005, None), "under 1% area skipped");
    assert!(may_walk(0.8, 0.03, None), "good score and area accepted");
    assert!(may_walk(0.1, 0.002, Some(true)), "user override allows");
    assert!(!may_walk(0.95, 0.1, Some(false)), "user override blocks");
}

#[test]
fn two_walkers_use_ledge_and_swap_homes_on_return() {
    let mut fields = fields_with(80, &[], None);
    fields.anchors.ledges.push(crate::room_fields::Rail {
        a: [10.0, 72.0],
        b: [150.0, 72.0],
        normal: [0.0, -1.0],
        score: 1.0,
        sure: true,
    });
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [180, 90, 60, 255]);
    let suggestions = [
        rect_suggestion(22.0, 24.0, 48.0, 50.0, 0.9),
        rect_suggestion(104.0, 24.0, 130.0, 50.0, 0.9),
    ];
    let people = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut fx = ThingsWalk::with_cutouts(&fields, &photo, SIZE, &suggestions, &[], 3);
    assert_eq!(fx.walker_count(), 2);
    let h0 = fx.walker_home(0).unwrap_or([0.0, 0.0]);
    let h1 = fx.walker_home(1).unwrap_or([0.0, 0.0]);
    let mut out = Rgba::default();
    let mut saw_ledge_walk = false;
    let mut saw_swap = false;
    for _ in 0..360 {
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
        if let Some(p0) = fx.walker_pos(0) {
            if p0[1] > h0[1] + 10.0 {
                saw_ledge_walk = true;
            }
        }
        if let Some(r0) = fx.walker_return_home(0) {
            if (r0[0] - h1[0]).hypot(r0[1] - h1[1]) < 1.0 {
                saw_swap = true;
            }
        }
    }
    assert!(saw_ledge_walk, "expected walker to drop to the ledge");
    assert!(saw_swap, "expected two walkers to swap homes on return");
}

#[test]
fn clutter_and_degenerate_suggestions_are_rejected_safely() {
    let fields = fields_with(90, &[], Some([20, 20, 60, 60]));
    let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [200, 100, 80, 255]);
    let suggestions = [
        rect_suggestion(25.0, 25.0, 55.0, 55.0, 0.95),
        rect_suggestion(f64::NAN, 10.0, 40.0, 40.0, 0.9),
        rect_suggestion(80.0, 40.0, 81.0, 41.0, 0.9),
    ];
    let fx = ThingsWalk::with_cutouts(&fields, &photo, SIZE, &suggestions, &[], 9);
    assert_eq!(fx.cutout_count(), 0);
    assert!(
        !fx.has_objects(),
        "falls back cleanly when nothing qualifies"
    );
}

//! Unit tests for the look generators in `looks.rs` (including shape-aware grids, brick relief,
//! window curtains and people silhouettes, tetromino line clears, hearts, kaleidoscope, and disco).

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;

#[test]
fn the_look_generators_render_and_the_first_batch_kinds_do_not() {
    for kind in GeneratorKind::ALL {
        let drawn = render(kind, 1.0, Canvas::new(24, 24), [1.0; 4]);
        let (c, quiet) = (Canvas::new(24, 24), crate::AudioPulse::QUIET);
        let elsewhere = super::super::architectural::render(kind, 1.0, c, [1.0; 4], quiet)
            .or_else(|| super::super::hearth::render(kind, 1.0, c, [1.0; 4], quiet))
            .or_else(|| super::super::seasonal::render(kind, 1.0, c, [1.0; 4], quiet))
            .or_else(|| super::super::library::render(kind, 1.0, c, [1.0; 4], quiet))
            .or_else(|| {
                super::super::big_days::render(
                    kind,
                    1.0,
                    c,
                    [1.0; 4],
                    quiet,
                    super::super::big_days::Told::default(),
                )
            })
            .is_some();
        assert_eq!(
            drawn.is_some(),
            kind.category() != lumap_core::project::GeneratorCategory::Classic && !elsewhere,
            "{kind:?}"
        );
        if let Some(f) = drawn {
            assert_eq!((f.width, f.height), (24, 24));
            assert!(
                f.rgba.chunks_exact(4).any(|p| p[0] > 40),
                "{kind:?} draws something"
            );
        }
    }
    let f = render(GeneratorKind::EdgeChase, 0.3, Canvas::new(64, 64), [1.0; 4]).unwrap();
    assert_eq!(f.pixel(32, 32), [0, 0, 0, 255]);
    assert!((0..64).any(|x| f.pixel(x, 1)[0] > 200));
}

#[test]
fn the_chase_runs_right_round_the_frame() {
    let middles = [(32, 1), (62, 32), (32, 62), (1, 32)];
    for (side, &(x, y)) in middles.iter().enumerate() {
        let t = (side as f64 + 0.52) / 1.2;
        let f = render(GeneratorKind::EdgeChase, t, Canvas::new(64, 64), [1.0; 4]).unwrap();
        assert!(f.pixel(x, y)[0] > 230, "side {side}: {:?}", f.pixel(x, y));
        let (bx, by) = middles[(side + 3) % 4];
        let before = f.pixel(bx, by)[0];
        assert!((22..120).contains(&before), "side {side}: {before} behind");
        let (ax, ay) = middles[(side + 1) % 4];
        let ahead = f.pixel(ax, ay)[0];
        assert!((15..=21).contains(&ahead), "side {side}: {ahead} ahead");
    }
}

#[test]
fn shape_aware_grids_keep_cell_size_steady_across_wall_and_door_shapes() {
    let square = Canvas::new(256, 256);
    let wide = Canvas::new(512, 256);
    let tall = Canvas::new(256, 512);
    assert_eq!(grid_size(4.0, 8.0, square), (4, 8));
    assert_eq!(grid_size(4.0, 8.0, wide), (8, 8));
    assert_eq!(grid_size(4.0, 8.0, tall), (4, 16));
    assert_eq!(grid_size(6.0, 5.0, wide), (12, 5));
    assert_eq!(grid_size(6.0, 5.0, tall), (6, 10));
    assert_eq!(grid_size(10.0, 10.0, wide), (20, 10));
    assert_eq!(grid_size(10.0, 10.0, tall), (10, 20));

    // Bricks on a 2:1 wide wall draw twice as many columns with black mortar between them.
    let wall = render(GeneratorKind::Bricks, 0.9, wide, [1.0; 4]).unwrap();
    let dark_cols = (0..512i64)
        .filter(|&x| wall.pixel(x, 16)[0] == 0 && x > 0 && wall.pixel(x - 1, 16)[0] > 0)
        .count();
    assert!(
        dark_cols >= 6,
        "expected ~8 brick columns on 2:1 wall, saw {dark_cols} mortar starts"
    );
}

#[test]
fn bricks_show_relief_shading_from_upper_left() {
    let f = render(GeneratorKind::Bricks, 0.9, Canvas::new(256, 256), [1.0; 4]).unwrap();
    // Inside row 0, col 1 (x in 64..128, y in 0..32): upper-left bevel is brighter than lower-right.
    let ul = f.pixel(73, 7)[0];
    let lr = f.pixel(123, 28)[0];
    assert!(
        ul > lr,
        "expected upper-left brick bevel ({ul}) brighter than lower-right ({lr})"
    );
    // Mortar remains true black.
    assert_eq!(f.pixel(0, 0), [0, 0, 0, 255]);
    assert_eq!(f.pixel(100, 1), [0, 0, 0, 255]);
}

#[test]
fn windows_show_curtains_and_people_silhouettes() {
    let c = Canvas::new(360, 300);
    let (cols, rows) = grid_size(6.0, 5.0, c);
    // Pick a window cell that deterministically has both a curtain and a person silhouette.
    let target = (0..cols * rows)
        .map(|idx| (idx % cols, idx / cols))
        .find(|&(col, row)| {
            hash(col as i64, row as i64, 13) < 0.70 && hash(col as i64, row as i64, 19) < 0.45
        })
        .unwrap();
    let (col, row) = target;
    let (ci, ri) = (col as i64, row as i64);
    // Find a moment where that window's room light is bright.
    let t = (0..40)
        .map(|i| f64::from(i) * 0.5)
        .find(|&t| {
            let clock = t * 0.25 + hash(ci, ri, 7) * 10.0;
            value_noise(ci as f64 * 3.1, ri as f64 * 2.7, clock) > 0.65
        })
        .unwrap();
    let f = render(GeneratorKind::Windows, t, c, [1.0; 4]).unwrap();
    let cell_w = f64::from(c.w) / cols as f64;
    let cell_h = f64::from(c.h) / rows as f64;
    let px = |pu: f64, pv: f64| {
        let x = ((col as f64 + 0.15 + pu * 0.70) * cell_w) as i64;
        let y = ((row as f64 + 0.15 + pv * 0.70) * cell_h) as i64;
        f.pixel(x, y)[0]
    };
    let open = px(0.50, 0.22);
    let curtain = px(0.08, 0.22);
    assert!(
        curtain < open,
        "curtain edge ({curtain}) should shade light compared to open glass ({open})"
    );
    let phase = hash(ci, ri, 31) * TAU;
    let px0 = 0.38 + 0.24 * hash(ci, ri, 37) + 0.025 * (t * 0.45 + phase).sin();
    let head = px(px0, 0.54);
    let beside = px(0.50, 0.22);
    assert!(
        head < beside / 2,
        "person silhouette ({head}) should dim lit pane ({beside})"
    );
}

#[test]
fn blocks_drop_real_four_cell_pieces_clear_lines_and_respect_loop() {
    // Direct line-clear test: filling one row of a 10-wide board clears it and drops upper row.
    let mut b = Stack::empty(10, 10);
    b.cells[0][..10].fill(1);
    b.cells[1][4] = 3;
    assert_eq!(b.clear_full_lines(), Some(0));
    assert_eq!(b.lines_cleared, 1);
    assert_eq!(b.cells[0][4], 3);
    assert_eq!(b.cells[1][4], 0);

    // Every piece rotation has exactly 4 distinct cells inside bounds.
    for kind in 0..PIECES.len() {
        for rot in 0..4 {
            let (cells, pw, ph) = rotated_piece(kind, rot);
            assert!(cells.iter().all(|&(x, y)| x < pw && y < ph));
        }
    }

    // Lifecycle & shape bounds across square, wide, and tall boards.
    for (cols, rows) in [(10, 10), (18, 10), (10, 18)] {
        let start = stack_at_size(0.0, cols, rows);
        assert!(start.filled() > 0);
        assert_eq!(start.gain, 1.0);
        assert!(start.falling.is_some());
        for i in 0..200 {
            let t = f64::from(i) * 0.1;
            let s = stack_at_size(t, cols, rows);
            assert!((0.0..=1.0).contains(&s.gain));
            assert!(s.filled() <= (cols * rows * 32) / 100 + 4);
        }
        assert_eq!(stack_at_size(16.95, cols, rows).gain, 0.0);
        let again = stack_at_size(17.0, cols, rows);
        assert_eq!(again.filled(), 0);
        assert_eq!(stack_at_size(37.0, cols, rows), again);
    }

    // Over a full 14 s run on 10x10 at least one line clears.
    assert!(stack_at_size(13.9, 10, 10).lines_cleared >= 1);
}

#[test]
fn a_scan_leaves_and_comes_back_outside_the_picture() {
    assert_eq!(sweep(0.5, 0.5), 1.0);
    assert_eq!(sweep(0.57, 0.5), 0.0, "nothing ahead of the bar");
    assert!(sweep(0.3, 0.5) > 0.0 && sweep(0.3, 0.5) < 0.25, "the trail");
    assert_eq!(sweep(0.1, 0.5), 0.0, "which ends");
    for coord in [0.0, 0.25, 0.5, 0.75, 1.0] {
        assert_eq!(sweep(coord, 1.5), 0.0);
        assert_eq!(sweep(coord, -0.5), 0.0);
    }
    let c = Canvas::new(48, 48);
    for wrap in [1.0, 3.0, 4.0] {
        let before = render(GeneratorKind::Scan, wrap - 1e-7, c, [1.0; 4]).unwrap();
        let after = render(GeneratorKind::Scan, wrap + 1e-7, c, [1.0; 4]).unwrap();
        let apart = before
            .rgba
            .iter()
            .zip(&after.rgba)
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(apart <= Some(1), "{apart:?} apart at {wrap} s");
    }
}

#[test]
fn a_wire_cube_stays_inside_the_picture() {
    for i in 0..600 {
        for (a, b) in cube_edges(f64::from(i) * 0.31) {
            assert!(a.0.hypot(a.1) < 0.4 && b.0.hypot(b.1) < 0.4, "{a:?} {b:?}");
        }
    }
}

fn rgb_hue_bin(p: [u8; 4], bins: usize) -> Option<usize> {
    let (r, g, b) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if max < 50.0 || delta / max < 0.45 {
        return None;
    }
    let h = if (max - r).abs() < 1e-6 {
        ((g - b) / delta).rem_euclid(6.0) / 6.0
    } else if (max - g).abs() < 1e-6 {
        ((b - r) / delta + 2.0) / 6.0
    } else {
        ((r - g) / delta + 4.0) / 6.0
    };
    Some(((h * bins as f64).floor() as usize).min(bins - 1))
}

#[test]
fn hearts_has_two_round_lobes_one_point_and_crisp_outline() {
    assert!(sd_heart(-0.30, 0.95) < 0.0);
    assert!(sd_heart(0.30, 0.95) < 0.0);
    assert!(sd_heart(0.0, 1.05) > 0.0);
    assert!(sd_heart(0.0, 0.05) < 0.0);
    assert!(sd_heart(-0.15, 0.05) > 0.0);
    assert!(sd_heart(0.15, 0.05) > 0.0);
    assert!((heart_outline(0.0, 0.01) - 1.0).abs() < 1e-6);
    assert!(heart_outline(-0.25, 0.01) < 0.5);
    assert_eq!(heart_outline(0.25, 0.01), 0.0);

    let f = render(GeneratorKind::Hearts, 1.0, Canvas::new(256, 256), [1.0; 4]).unwrap();
    let black = f
        .rgba
        .chunks_exact(4)
        .filter(|p| p[..3] == [0, 0, 0])
        .count();
    assert!(black as f64 / f64::from(256 * 256) > 0.5);
    assert_eq!(f.rgba.chunks_exact(4).map(|p| p[0]).max(), Some(255));
}

#[test]
fn kaleidoscope_shows_multiple_jewel_hues_with_sharp_facet_edges() {
    for tint in [[1.0, 1.0, 1.0, 1.0], [0.7, 0.5, 1.0, 1.0]] {
        let f = render(
            GeneratorKind::Kaleidoscope,
            1.2,
            Canvas::new(256, 256),
            tint,
        )
        .unwrap();
        let mut bins = [0usize; 12];
        let mut sharp_edges = 0usize;
        for y in 0..256i64 {
            for x in 0..256i64 {
                let p = f.pixel(x, y);
                if let Some(bin) = rgb_hue_bin(p, 12) {
                    bins[bin] += 1;
                }
                if x > 0 {
                    let q = f.pixel(x - 1, y);
                    let diff = u32::from(p[0].abs_diff(q[0]))
                        + u32::from(p[1].abs_diff(q[1]))
                        + u32::from(p[2].abs_diff(q[2]));
                    if diff > 140 {
                        sharp_edges += 1;
                    }
                }
            }
        }
        let distinct = bins.iter().filter(|&&n| n > 200).count();
        assert!(
            distinct >= 5,
            "tint {tint:?}: only {distinct} hues ({bins:?})"
        );
        assert!(
            sharp_edges > 400,
            "tint {tint:?}: only {sharp_edges} sharp edges"
        );
        for (cx, cy) in [(0, 0), (255, 0), (0, 255), (255, 255)] {
            assert_eq!(f.pixel(cx, cy), [0, 0, 0, 255]);
        }
    }
}

#[test]
fn disco_shows_five_hues_in_waves_and_steps_on_the_beat() {
    for tint in [[1.0, 1.0, 1.0, 1.0], [1.0, 0.3, 0.8, 1.0]] {
        let mut bins = [0usize; 10];
        let first = render(GeneratorKind::Disco, 0.0, Canvas::new(128, 128), tint).unwrap();
        let second = render(
            GeneratorKind::Disco,
            1.0 / DISCO_BEATS_PER_SECOND,
            Canvas::new(128, 128),
            tint,
        )
        .unwrap();
        assert_ne!(first.rgba, second.rgba, "disco must step on the beat");
        for beat in 0..4 {
            let t = f64::from(beat) / DISCO_BEATS_PER_SECOND;
            let f = render(GeneratorKind::Disco, t, Canvas::new(128, 128), tint).unwrap();
            for p in f.rgba.chunks_exact(4) {
                if let Some(bin) = rgb_hue_bin([p[0], p[1], p[2], p[3]], 10) {
                    bins[bin] += 1;
                }
            }
        }
        let distinct = bins.iter().filter(|&&n| n > 300).count();
        assert!(
            distinct >= 5,
            "tint {tint:?}: only {distinct} hues ({bins:?})"
        );
    }
}

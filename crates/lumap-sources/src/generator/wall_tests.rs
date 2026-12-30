//! What the looks throw at a real wall, checked across all of them: true black wherever a look
//! lights nothing, no jump where a loop comes round, a strobe slow enough to be safe, and
//! pictures that keep their shape on a surface that is not square.

use super::{native_size, render, render_sized, GeneratorSource};
use crate::{Frame, FrameSource};
use lumap_core::project::{GeneratorKind, PHOTOSAFE_FLASHES_PER_SECOND, STROBE_FLASHES_PER_SECOND};

const WHITE: [f32; 4] = [1.0; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// How much of a picture is true black.
fn black_share(f: &Frame) -> f64 {
    let black = f
        .rgba
        .chunks_exact(4)
        .filter(|p| p[..3] == [0, 0, 0])
        .count();
    black as f64 / f64::from(f.width * f.height)
}

/// The brightest red in a picture.
fn brightest(f: &Frame) -> u8 {
    f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap_or(0)
}

/// Whether the outermost ring of pixels is all true black.
fn ends_in_black(f: &Frame) -> bool {
    let (w, h) = (i64::from(f.width), i64::from(f.height));
    (0..w).all(|x| f.pixel(x, 0) == BLACK && f.pixel(x, h - 1) == BLACK)
        && (0..h).all(|y| f.pixel(0, y) == BLACK && f.pixel(w - 1, y) == BLACK)
}

#[test]
fn the_edge_looks_light_their_lines_and_nothing_else() {
    for t in [0.0, 1.0, 2.6] {
        let f = render(GeneratorKind::Outline, t, WHITE, 256);
        assert_eq!(f.pixel(128, 128), BLACK, "inside the outline at {t} s");
        assert!(f.pixel(0, 128)[0] > 200, "the outline itself");
        assert!(black_share(&f) > 0.6, "{} at {t} s", black_share(&f));
    }

    // A second in, the bar is half way across and the other is off the picture: black ahead
    // of it and black behind its trail.
    let f = render(GeneratorKind::Scan, 1.0, WHITE, 256);
    assert!(f.pixel(128, 128)[0] > 200, "{:?}", f.pixel(128, 128));
    assert_eq!(f.pixel(200, 128), BLACK, "ahead of the bar");
    assert_eq!(f.pixel(10, 128), BLACK, "behind its trail");
    assert!(black_share(&f) > 0.5, "{}", black_share(&f));

    // The cube never reaches the border, whichever way it is turned.
    for t in [0.0, 1.3, 4.4] {
        let f = render(GeneratorKind::Wireframe, t, WHITE, 256);
        assert!(brightest(&f) > 200, "the cube at {t} s");
        for y in 0..256 {
            for x in 0..256 {
                let from_middle =
                    (f64::from(x) + 0.5 - 128.0).hypot(f64::from(y) + 0.5 - 128.0) / 256.0;
                if from_middle > 0.42 {
                    assert_eq!(
                        f.pixel(i64::from(x), i64::from(y)),
                        BLACK,
                        "{x},{y} at {t} s"
                    );
                }
            }
        }
    }

    let f = render(GeneratorKind::GridPulse, 0.4, WHITE, 256);
    assert_eq!(f.pixel(16, 16), BLACK, "between the lines");
    assert!(
        f.pixel(0, 16)[0] > 140 && f.pixel(32, 16)[0] > 140,
        "on them"
    );
    assert!(black_share(&f) > 0.75, "{}", black_share(&f));

    let f = render(GeneratorKind::Radar, 0.7, WHITE, 256);
    for (x, y) in [(0, 0), (255, 0), (0, 255), (255, 255), (20, 20)] {
        assert_eq!(f.pixel(x, y), BLACK, "outside the dish at {x},{y}");
    }
}

#[test]
fn the_facade_looks_leave_their_gaps_black() {
    for t in [0.0, 1.0, 2.3] {
        let f = render(GeneratorKind::Windows, t, WHITE, 256);
        assert_eq!(f.pixel(0, 0), BLACK, "the frame round the windows");
        assert!(black_share(&f) > 0.45, "{} at {t} s", black_share(&f));
        assert!(brightest(&f) > 60, "somebody is home at {t} s");
    }

    let f = render(GeneratorKind::Bricks, 0.9, WHITE, 256);
    assert_eq!(f.pixel(0, 0), BLACK, "the mortar");
    for y in 0..3 {
        assert_eq!(f.pixel(100, y), BLACK, "the mortar along the top, row {y}");
    }
    assert!(f.pixel(100, 16)[0] > 50, "a brick");
    assert!(black_share(&f) > 0.08, "{}", black_share(&f));
    assert!(brightest(&f) > 150);

    for t in [0.0, 5.0, 13.9] {
        let f = render(GeneratorKind::Blocks, t, WHITE, 256);
        assert!(black_share(&f) > 0.6, "{} at {t} s", black_share(&f));
        assert!(brightest(&f) > 130, "blocks at {t} s");
    }
    // The stack has faded right out before it starts again.
    let gone = render(GeneratorKind::Blocks, 16.95, WHITE, 256);
    assert!(gone.rgba.chunks_exact(4).all(|p| p == BLACK));

    for t in [0.2, 1.2, 3.3] {
        let f = render(GeneratorKind::Disco, t, WHITE, 256);
        assert!(black_share(&f) > 0.3, "{} at {t} s", black_share(&f));
        assert!(brightest(&f) > 150, "tiles at {t} s");
    }
}

#[test]
fn water_fire_and_sky_are_black_where_nothing_burns_or_shines() {
    for t in [0.0, 1.0, 7.7] {
        let f = render(GeneratorKind::Water, t, WHITE, 256);
        assert!(black_share(&f) > 0.4, "{} at {t} s", black_share(&f));
        assert!(brightest(&f) > 100, "rings at {t} s");
    }

    for t in [0.0, 5.0] {
        let f = render(GeneratorKind::Stars, t, WHITE, 256);
        assert!(black_share(&f) > 0.85, "{} at {t} s", black_share(&f));
        assert!(brightest(&f) > 150, "stars at {t} s");
    }

    for t in [0.0, 1.0, 3.0] {
        let f = render(GeneratorKind::Hearts, t, WHITE, 256);
        assert!(black_share(&f) > 0.5, "{} at {t} s", black_share(&f));
        assert_eq!(brightest(&f), 255, "hearts at {t} s");
    }

    // The aurora hangs across the middle of a black sky, violet at its top and the look's
    // own colour (green, of the white it is given here) below.
    for t in [0.0, 7.7, 12.0] {
        let f = render(GeneratorKind::Aurora, t, WHITE, 128);
        for y in [0, 1, 2, 126, 127] {
            assert!(
                (0..128).all(|x| f.pixel(x, y) == BLACK),
                "row {y} of the sky at {t} s"
            );
        }
        assert!(black_share(&f) > 0.2, "{} at {t} s", black_share(&f));
        let violet = f
            .rgba
            .chunks_exact(4)
            .filter(|p| p[0] > p[1].saturating_add(20))
            .count();
        let green = f
            .rgba
            .chunks_exact(4)
            .filter(|p| p[1] > p[0].saturating_add(20))
            .count();
        assert!(
            violet > 100 && green > 100,
            "{violet} violet, {green} green at {t} s"
        );
    }

    // Fire is the colour of its heat: white at its heart, yellow, then red, then nothing. It
    // burns all along the bottom and is out before the top.
    for t in [0.0, 3.0] {
        let f = render(GeneratorKind::Fire, t, WHITE, 128);
        for y in 0..2 {
            assert!((0..128).all(|x| f.pixel(x, y) == BLACK), "row {y} at {t} s");
        }
        assert!(
            (0..128).all(|x| f.pixel(x, 127)[0] > 200),
            "the bed at {t} s"
        );
        assert!(f.rgba.chunks_exact(4).all(|p| p[0] >= p[1] && p[1] >= p[2]));
        let white_hot = f.rgba.chunks_exact(4).filter(|p| p[2] > 200).count();
        let embers = f
            .rgba
            .chunks_exact(4)
            .filter(|p| p[0] > 60 && p[1] == 0)
            .count();
        assert!(
            white_hot > 50 && embers > 10,
            "{white_hot} white, {embers} red at {t} s"
        );
    }

    // A candle is one flame in the middle of the dark.
    for t in [0.0, 3.0] {
        let f = render(GeneratorKind::Candle, t, WHITE, 256);
        assert!(
            ends_in_black(&f),
            "the candle's halo ends inside the picture at {t} s"
        );
        assert!(f.pixel(128, 160)[0] > 200, "{:?}", f.pixel(128, 160));
        assert!(black_share(&f) > 0.4, "{} at {t} s", black_share(&f));
    }
}

#[test]
fn a_photograph_ends_in_black_on_every_side() {
    for kind in [
        GeneratorKind::AstrolabeVault,
        GeneratorKind::KyotoWindow,
        GeneratorKind::CathedralCorridor,
    ] {
        let (w, h) = native_size(kind);
        for (w, h) in [(w, h), (w / 2, h / 2), (96, 54)] {
            for t in [0.0, 6.1] {
                let f = render_sized(kind, t, WHITE, w, h);
                assert!(ends_in_black(&f), "{kind:?} at {w}x{h}, {t} s");
                assert!(
                    brightest(&f) > 40,
                    "{kind:?} at {w}x{h}, {t} s shows something"
                );
            }
        }
    }
}

/// How far apart two pictures are: the mean change of a pixel's red, green or blue, in 8-bit
/// steps.
fn apart(a: &Frame, b: &Frame) -> f64 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let sum: u64 = a
        .rgba
        .chunks_exact(4)
        .zip(b.rgba.chunks_exact(4))
        .map(|(p, q)| (0..3).map(|i| u64::from(p[i].abs_diff(q[i]))).sum::<u64>())
        .sum();
    sum as f64 / (f64::from(a.width * a.height) * 3.0)
}

/// Asserts that `kind` does not jump at `seam` seconds: the picture changes no more across
/// that moment than it does over the same fiftieth of a second just before and just after.
fn assert_no_jump(kind: GeneratorKind, seam: f64) {
    let (w, h) = native_size(kind);
    let at = |t: f64| render_sized(kind, t, WHITE, w / 2, h / 2);
    let frames = [
        at(seam - 0.03),
        at(seam - 0.01),
        at(seam + 0.01),
        at(seam + 0.03),
    ];
    let before = apart(&frames[0], &frames[1]);
    let across = apart(&frames[1], &frames[2]);
    let after = apart(&frames[2], &frames[3]);
    assert!(
        across <= 2.5 * before.max(after) + 0.6,
        "{kind:?} jumps at {seam} s: {across:.2} across it, {before:.2} before and {after:.2} after"
    );
}

#[test]
fn no_look_jumps_where_its_loop_comes_round() {
    for kind in GeneratorKind::ALL {
        // These two change on the beat: that is what they are. How fast the strobe does is
        // checked on its own below.
        if matches!(kind, GeneratorKind::Strobe | GeneratorKind::Disco) {
            continue;
        }
        // The scenes loop every 12 s; the scanner, the lilac chaser and the old stack of
        // blocks came round at 20 s.
        for seam in [12.0, 20.0] {
            assert_no_jump(kind, seam);
        }
    }
    // Where each of these comes round, or sends something back to where it started.
    for seam in [1.0, 3.0, 4.0] {
        assert_no_jump(GeneratorKind::Scan, seam);
    }
    assert_no_jump(GeneratorKind::Blocks, 17.0);
    assert_no_jump(GeneratorKind::LilacChaser, 4.0);
    assert_no_jump(GeneratorKind::Waterfall, 9.0);
    assert_no_jump(GeneratorKind::NeonSubway, 24.0);
    assert_no_jump(GeneratorKind::EdgeChase, 4.0 / 1.2);
}

#[test]
fn the_strobe_flashes_slower_than_three_times_a_second() {
    // Four seconds of it at the speed it comes with, looked at 240 times a second.
    let mut source = GeneratorSource::new(GeneratorKind::Strobe, 1.0, WHITE);
    let lit: Vec<bool> = (0..960)
        .map(|i| source.frame(f64::from(i) / 240.0).unwrap().pixel(0, 0)[0] > 127)
        .collect();
    assert!(lit[0], "it starts lit");
    let flashes = lit.windows(2).filter(|pair| !pair[0] && pair[1]).count();
    assert!((9..=10).contains(&flashes), "{flashes} flashes in 4 s");
    let a_second = flashes as f64 / 4.0;
    assert!(a_second < f64::from(PHOTOSAFE_FLASHES_PER_SECOND));
    assert!(a_second <= f64::from(STROBE_FLASHES_PER_SECOND));
    // Lit half the time, dark half the time: never a flicker shorter than a fifth of a second.
    let on = lit.iter().filter(|l| **l).count();
    assert!((470..=490).contains(&on), "{on} of 960 lit");
    let mut run = 1;
    for pair in lit.windows(2).take(900) {
        if pair[0] == pair[1] {
            run += 1;
        } else {
            assert!(run >= 47, "a flash only {run} looks long");
            run = 1;
        }
    }
}

/// Asserts that a show gets the tall scene `kind` as it is on a place of its own shape, and on
/// a 16:9 wall the same pixels in the middle of a picture of the wall's shape. (It used to be
/// given the tall picture there too, and the wall stretched it 3.2 times too wide.)
fn assert_whole_on_a_wide_wall(kind: GeneratorKind) {
    let (w, h) = native_size(kind);
    let mut source = GeneratorSource::new(kind, 1.0, WHITE);
    assert!(!source.set_shown_aspect(Some(f64::from(w) / f64::from(h))));
    let own = source.frame(0.5).unwrap();
    assert_eq!((own.width, own.height), (w, h), "{kind:?}");
    assert!(source.set_shown_aspect(Some(16.0 / 9.0)), "{kind:?}");
    let wall = source.frame(0.5).unwrap();
    let wide = (f64::from(h) * 16.0 / 9.0).round() as u32;
    assert_eq!((wall.width, wall.height), (wide, h), "{kind:?}");
    assert!(ends_in_black(&wall), "{kind:?}");
    // All but the soft border of the art, where the reflection beside it begins.
    let from = i64::from((wide - w) / 2);
    for y in 0..i64::from(h) {
        for x in 20..i64::from(w) - 20 {
            assert_eq!(
                wall.pixel(from + x, y),
                own.pixel(x, y),
                "{kind:?} at {x},{y}"
            );
        }
    }
}

#[test]
fn a_scene_from_a_tall_photograph_is_drawn_tall() {
    // Each scene painted from a photograph that is not square, the photograph, and how much
    // of its width and height the scene shows.
    let scenes = [
        (GeneratorKind::AbyssalHallway, "abyssal_hallway", 0.96, 0.96),
        (GeneratorKind::EscherStairwell, "escher_stairwell", 1.0, 1.0),
        (GeneratorKind::GhibliWorkshop, "ghibli_workshop", 1.0, 1.0),
        (GeneratorKind::MonolithRift, "monolith_rift", 1.0, 1.0),
        (GeneratorKind::NeonSubway, "neon_subway", 1.0, 1.0),
        (GeneratorKind::NocturnalAlley, "nocturnal_alley", 0.96, 0.96),
        (GeneratorKind::OrbitalAirlock, "orbital_airlock", 0.96, 0.96),
        (GeneratorKind::PaperForest, "paper_forest", 1.0, 1.0),
        (
            GeneratorKind::StainedGlassWaltz,
            "stained_glass_waltz",
            1.0,
            1.0,
        ),
        (
            GeneratorKind::StopmotionVillage,
            "stopmotion_village",
            1.0,
            1.0,
        ),
        (GeneratorKind::UkiyoeStorm, "ukiyoe_storm", 1.0, 1.0),
    ];
    let drawn_tall = [
        GeneratorKind::AstrolabeVault,
        GeneratorKind::CathedralCorridor,
        GeneratorKind::KyotoWindow,
    ];
    let photographs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scenes");
    for (kind, name, across, down) in scenes {
        let (pw, ph) = image::image_dimensions(photographs.join(format!("{name}.jpg"))).unwrap();
        let shown = f64::from(pw) * across / (f64::from(ph) * down);
        let (w, h) = native_size(kind);
        assert!(h > w, "{kind:?} is tall: {w}x{h}");
        let drawn = f64::from(w) / f64::from(h);
        assert!(
            (drawn / shown - 1.0).abs() < 0.01,
            "{kind:?} is drawn {w}x{h} ({drawn:.4}) from a photograph cut to {shown:.4}"
        );
        // At least the 256 pixels across it had when every scene was a square.
        assert!(w >= 224 && h >= 384, "{kind:?}: {w}x{h}");
        assert_whole_on_a_wide_wall(kind);
    }
    for kind in drawn_tall {
        let (w, h) = native_size(kind);
        assert!(h > w && w >= 224 && h >= 384, "{kind:?}: {w}x{h}");
        assert_whole_on_a_wide_wall(kind);
    }
    // Every other generator is square until it is told where it is shown.
    let tall: Vec<GeneratorKind> = scenes.iter().map(|s| s.0).chain(drawn_tall).collect();
    for kind in GeneratorKind::ALL {
        if !tall.contains(&kind) {
            assert_eq!(native_size(kind), (256, 256), "{kind:?}");
        }
    }
}

/// How many pixels across and down the lit part of a picture is.
fn lit_box(f: &Frame) -> (u32, u32) {
    let (mut left, mut right, mut top, mut bottom) = (u32::MAX, 0, u32::MAX, 0);
    for y in 0..f.height {
        for x in 0..f.width {
            if f.pixel(i64::from(x), i64::from(y)) != BLACK {
                left = left.min(x);
                right = right.max(x);
                top = top.min(y);
                bottom = bottom.max(y);
            }
        }
    }
    (right - left + 1, bottom - top + 1)
}

#[test]
fn what_is_round_stays_round_on_a_wall_that_is_not_square() {
    // A 16:9 wall, a tall door, and a square: the radar's dish, the moon and the compass are
    // as many pixels across as down on each, and fill the picture's short side.
    for (w, h) in [(341, 192), (192, 341), (256, 256)] {
        let short = w.min(h);
        for kind in [
            GeneratorKind::Radar,
            GeneratorKind::KintsugiMoon,
            GeneratorKind::CompassRose,
        ] {
            let (across, down) = lit_box(&render_sized(kind, 2.0, WHITE, w, h));
            assert!(
                across.abs_diff(down) <= 2,
                "{kind:?} on {w}x{h}: {across} across, {down} down"
            );
            assert!(
                across.min(down) + 40 >= short && across.max(down) <= short + 1,
                "{kind:?} on {w}x{h}: {across} by {down} of {short}"
            );
        }
    }
    // A scene painted from a square photograph is shown whole in the middle of a wide wall.
    let f = render_sized(GeneratorKind::FloatingSaturn, 2.0, WHITE, 341, 192);
    for x in (0..70).chain(271..341) {
        assert_eq!(f.pixel(x, 96), BLACK, "beside the picture at {x}");
    }
    assert!(brightest(&f) > 40);
}

#[test]
fn fixed_aspect_scenes_crop_within_135_and_mirror_sides_beyond() {
    use super::scenes::{aspect_fit, fit_frame, AspectFit, ASPECT_CROP_LIMIT};

    assert!((ASPECT_CROP_LIMIT - 1.35).abs() < 1e-12);
    assert_eq!(aspect_fit(1.0, 1.35), AspectFit::Crop);
    assert_eq!(aspect_fit(1.35, 1.0), AspectFit::Crop);
    assert_eq!(aspect_fit(1.0, 1.36), AspectFit::MirrorSides);
    assert_eq!(aspect_fit(1.36, 1.0), AspectFit::MirrorSides);
    // 9:16 photo on a 16:9 wall is 3.16x wider: soft mirrored sides.
    assert_eq!(aspect_fit(9.0 / 16.0, 16.0 / 9.0), AspectFit::MirrorSides);
    // 3:4 photo on a square wall is 1.33x wider: cropped evenly.
    assert_eq!(aspect_fit(3.0 / 4.0, 1.0), AspectFit::Crop);

    // Draw a 90x120 (3:4) test frame with a white circle in the centre and bright side bands
    // so both unstretched geometry and mirrored side fills are directly observable.
    let make_circle_card = |w: u32, h: u32, alpha: u8| {
        let r = f64::from(w.min(h)) * 0.28;
        let (cx, cy) = (f64::from(w) * 0.5, f64::from(h) * 0.5);
        Frame::from_fn(w, h, |x, y| {
            let d = (f64::from(x) + 0.5 - cx).hypot(f64::from(y) + 0.5 - cy);
            if d <= r {
                [255, 255, 255, alpha]
            } else if x < 12 || x >= w - 12 {
                [200, 120, 40, alpha]
            } else {
                [0, 0, 0, alpha]
            }
        })
    };

    // Crop mode (1.333 <= 1.35): 90x120 cropped to 120x120 keeps the circle round and fills edges.
    let card = make_circle_card(90, 120, 255);
    let cropped = fit_frame(&card, 120, 120);
    assert_eq!((cropped.width, cropped.height), (120, 120));
    let white_box = |f: &Frame| {
        let (mut l, mut r, mut t, mut b) = (u32::MAX, 0, u32::MAX, 0);
        for y in 0..f.height {
            for x in 0..f.width {
                let p = f.pixel(i64::from(x), i64::from(y));
                if p[0] > 200 && p[1] > 200 && p[2] > 200 {
                    l = l.min(x);
                    r = r.max(x);
                    t = t.min(y);
                    b = b.max(y);
                }
            }
        }
        (r - l + 1, b - t + 1)
    };
    let (cw, ch) = white_box(&cropped);
    assert!(
        cw.abs_diff(ch) <= 2,
        "cropped circle stays round: {cw}x{ch}"
    );
    // Side bands reach the left and right edges (no pillarbox bars).
    assert!(cropped.pixel(0, 60)[0] > 150 && cropped.pixel(119, 60)[0] > 150);

    // MirrorSides mode (9:16 on 16:9 -> 3.16 > 1.35): circle stays round, sides are softly
    // mirrored and dimmed, outer 1-pixel border stays black, and alpha is preserved.
    let tall = make_circle_card(90, 160, 128);
    let wide = fit_frame(&tall, 320, 180);
    assert_eq!((wide.width, wide.height), (320, 180));
    let (ww, wh) = white_box(&wide);
    assert!(
        ww.abs_diff(wh) <= 2,
        "mirrored circle stays round: {ww}x{wh}"
    );
    assert!(
        wide.rgba.chunks_exact(4).all(|p| p[3] == 128),
        "alpha preserved"
    );
    // Outermost ring RGB is black while alpha stays 128.
    for x in 0..320 {
        assert_eq!(&wide.pixel(x, 0)[..3], &[0, 0, 0]);
        assert_eq!(&wide.pixel(x, 179)[..3], &[0, 0, 0]);
    }
    for y in 0..180 {
        assert_eq!(&wide.pixel(0, y)[..3], &[0, 0, 0]);
        assert_eq!(&wide.pixel(319, y)[..3], &[0, 0, 0]);
    }
    // Just outside the centred picture (width ~= 101 -> left edge ~= 109), the mirrored
    // wing carries soft dimmed warm light rather than a hard black bar or full brightness.
    let wing = wide.pixel(100, 90);
    assert!(
        wing[0] > 10 && wing[0] < 120,
        "soft dimmed mirrored wing: {wing:?}"
    );
    assert!(
        wing[0] > wing[1] && wing[1] > wing[2],
        "keeps warm hue: {wing:?}"
    );

    // Tall fixed-aspect look rendered onto a 16:9 canvas ends in black on every side.
    let alley = render_sized(GeneratorKind::NocturnalAlley, 2.0, WHITE, 192, 108);
    assert!(ends_in_black(&alley));
    assert!(brightest(&alley) > 40);
}

#[test]
fn quarter_size_glow_adds_light_near_bright_parts_and_leaves_black_black() {
    use super::glow;

    // All-black stays exact black.
    let mut black = Frame::solid(64, 64, BLACK);
    glow::apply(&mut black, glow::DEFAULT_THRESHOLD, glow::DEFAULT_STRENGTH);
    assert!(black.rgba.chunks_exact(4).all(|p| p == BLACK));

    // Pixels below the bright-pass threshold produce no glow and leave black untouched.
    let mut dim = Frame::from_fn(64, 64, |x, y| {
        if (28..36).contains(&x) && (28..36).contains(&y) {
            [100, 100, 100, 255]
        } else {
            BLACK
        }
    });
    let before_dim = dim.clone();
    glow::apply(&mut dim, glow::DEFAULT_THRESHOLD, glow::DEFAULT_STRENGTH);
    assert_eq!(dim, before_dim);

    // A bright green dot on pure black gets a soft green halo nearby, keeps red and blue at
    // zero, preserves alpha, and leaves distant black pixels strictly [0, 0, 0].
    let mut spot = Frame::from_fn(128, 128, |x, y| {
        if (60..68).contains(&x) && (60..68).contains(&y) {
            [0, 255, 0, 128]
        } else {
            [0, 0, 0, 128]
        }
    });
    glow::apply(&mut spot, glow::DEFAULT_THRESHOLD, glow::DEFAULT_STRENGTH);
    // Adjacent dark pixel receives soft green glow.
    let near = spot.pixel(57, 64);
    assert!(near[1] > 0, "expected glow near bright spot, got {near:?}");
    // Red/blue stay strictly zero and alpha stays 128 everywhere.
    assert!(spot
        .rgba
        .chunks_exact(4)
        .all(|p| p[0] == 0 && p[2] == 0 && p[3] == 128));
    // Distant corners stay pure black.
    for (x, y) in [(0, 0), (127, 0), (0, 127), (127, 127), (10, 10), (118, 118)] {
        assert_eq!(spot.pixel(x, y), [0, 0, 0, 128], "far black at {x},{y}");
    }

    // Border-preserving glow keeps the outermost 1-pixel ring black even next to a bright edge.
    let mut edge = Frame::from_fn(64, 64, |x, y| {
        if (1..5).contains(&x) && (1..5).contains(&y) {
            [255, 255, 255, 255]
        } else {
            BLACK
        }
    });
    glow::apply_inside_border(&mut edge, glow::DEFAULT_THRESHOLD, glow::DEFAULT_STRENGTH);
    assert!(ends_in_black(&edge), "border stays true black");
    assert!(edge.pixel(6, 3)[0] > 0, "glow still spreads inward");
}

#[test]
fn the_lift_stays_outside_shared_glow_while_its_inner_floors_use_it() {
    use super::uses_shared_glow;

    assert!(!uses_shared_glow(GeneratorKind::TheLift));
    for floor in [
        GeneratorKind::AbyssalHallway,
        GeneratorKind::PaperForest,
        GeneratorKind::NocturnalAlley,
        GeneratorKind::OrbitalAirlock,
    ] {
        assert!(uses_shared_glow(floor), "{floor:?} should use shared glow");
    }

    // Even with shared glow active, a bright-tinted tall scene on a 16:9 canvas keeps a
    // true-black outer border and does not blow out the frame to solid white.
    let wide = render_sized(GeneratorKind::OrbitalAirlock, 1.5, WHITE, 192, 108);
    assert!(ends_in_black(&wide));
    let full_white = wide
        .rgba
        .chunks_exact(4)
        .filter(|p| p[0] == 255 && p[1] == 255 && p[2] == 255)
        .count();
    assert!(
        (full_white as f64) < 0.05 * f64::from(wide.width * wide.height),
        "too many pure-white pixels: {full_white}"
    );
}

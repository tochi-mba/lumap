#![allow(clippy::unwrap_used)]

use super::*;
use crate::shadow;
use std::ops::Range;

/// A thirtieth of a second: one frame.
const DT: f64 = 1.0 / 30.0;

/// A mask with one block of shadow.
fn block(size: (u32, u32), xs: Range<u32>, ys: Range<u32>) -> Gray {
    Gray::from_fn(size.0, size.1, |x, y| {
        if xs.contains(&x) && ys.contains(&y) {
            255
        } else {
            0
        }
    })
}

/// A tint with no camera watching.
fn plain(color: [f32; 4]) -> Look<'static> {
    Look {
        color,
        backdrop: None,
    }
}

#[test]
fn the_backlight_lifts_a_dark_wall_and_leaves_a_bright_one_alone() {
    assert!((wash_alpha(0) - WASH).abs() < 1e-6);
    for b in [0u8, 20, 40, 60, 76] {
        let (dark, a) = (f32::from(b) / 255.0, wash_alpha(b));
        assert!((dark + a * (1.0 - dark) - WASH).abs() < 1e-5, "{b}");
    }
    for b in [77u8, 128, 255] {
        assert!(wash_alpha(b) <= 0.0, "{b}");
    }
    assert!(wash_over(f32::NAN) <= 0.0);
    let backdrop = Gray::from_fn(4, 2, |x, _| if x < 2 { 0 } else { 200 });
    let mut out = Rgba::default();
    wash(&mut out, &backdrop);
    assert_eq!((out.width, out.height), (4, 2));
    let lit = out.get(0, 1);
    assert_eq!(lit[..3], [255, 255, 255]);
    assert!((76..=77).contains(&lit[3]), "{lit:?}");
    assert_eq!(out.get(3, 0), [0; 4]);
}

#[test]
fn a_shadow_fills_softly_in_the_tint_at_its_opacity() {
    let mask = block((120, 80), 40..80, 20..60);
    let mut play = ShadowPlay::new(120, 80);
    let mut out = Rgba::default();
    let look = plain([1.0, 0.5, 0.0, 0.5]);
    for _ in 0..30 {
        play.fill(&mut out, &mask, &look, DT, 0.0);
    }
    assert_eq!((out.width, out.height), (120, 80));
    // Well inside: the tint's colour, moving between dim and bright, at the tint's opacity.
    let inside = out.get(60, 40);
    assert!((126..=129).contains(&inside[3]), "{inside:?}");
    assert!(
        inside[0] > inside[1] && inside[1] > 0 && inside[2] == 0,
        "{inside:?}"
    );
    assert!(play.coverage(60, 40) > 0.99 && play.coverage(500, 500) <= 0.0);
    // Outside: nothing.
    assert_eq!(out.get(10, 10), [0; 4]);
    // The edge between columns 39 and 40 is a ramp a few pixels wide, not a step.
    let alpha = |x: u32| out.get(x, 40)[3];
    assert_eq!(alpha(36), 0);
    assert!(
        alpha(39) > 0 && alpha(39) < alpha(40),
        "{} {}",
        alpha(39),
        alpha(40)
    );
    assert!(alpha(40) < inside[3], "{}", alpha(40));
    assert_eq!(alpha(43), inside[3]);
}

#[test]
fn the_fill_fades_in_holds_through_a_dropped_frame_and_fades_away() {
    let mask = block((120, 80), 40..80, 20..60);
    let none = Gray::new(120, 80);
    let mut play = ShadowPlay::new(120, 80);
    let mut out = Rgba::default();
    let look = plain([1.0; 4]);
    let middle = |out: &Rgba| out.get(60, 40)[3];
    play.fill(&mut out, &mask, &look, DT, 0.0);
    assert!(
        middle(&out) < 100,
        "a first glimpse is not a flash: {}",
        middle(&out)
    );
    for _ in 0..29 {
        play.fill(&mut out, &mask, &look, DT, 0.0);
    }
    assert_eq!(middle(&out), 255);
    // The camera loses the shadow for one frame: the fill is still there.
    play.fill(&mut out, &none, &look, DT, 0.0);
    assert!(middle(&out) > 230, "{}", middle(&out));
    for _ in 0..10 {
        play.fill(&mut out, &mask, &look, DT, 0.0);
    }
    assert_eq!(middle(&out), 255);
    // The shadow leaves: the fill fades, never flickers, and is gone within a second.
    let mut fading = Vec::new();
    for _ in 0..30 {
        play.fill(&mut out, &none, &look, DT, 0.0);
        fading.push(middle(&out));
    }
    assert!(fading.windows(2).all(|p| p[1] <= p[0]), "{fading:?}");
    assert_eq!(fading.last(), Some(&0));
    assert!(out.data.iter().all(|&v| v == 0));
    // A mask of another size and time that is no time draw nothing and break nothing.
    play.fill(&mut out, &Gray::new(3, 3), &look, f64::NAN, f64::NAN);
    assert_eq!(out.data.len(), 120 * 80 * 4);
    assert!(out.data.iter().all(|&v| v == 0));
}

/// The luma of what reaches the wall: `frame` laid over `backdrop`.
fn on_the_wall(backdrop: &Gray, frame: &Rgba, x: u32, y: u32) -> f64 {
    let px = frame.get(x, y);
    let a = f64::from(px[3]) / 255.0;
    let luma = 0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2]);
    luma * a + f64::from(backdrop.get(x, y)) * (1.0 - a)
}

/// What the camera sees of a wall that reads `black` unlit and `white` fully lit: `frame`
/// over `backdrop`, and no projector light at all where `shade` is.
fn camera(backdrop: &Gray, frame: &Rgba, shade: &Gray, (white, black): (u8, u8)) -> Gray {
    Gray::from_fn(backdrop.width, backdrop.height, |x, y| {
        if shade.get(x, y) > 0 {
            return black;
        }
        let lit = on_the_wall(backdrop, frame, x, y) / 255.0;
        black + (f64::from(white - black) * lit).round() as u8
    })
}

#[test]
fn what_a_shadow_effect_draws_never_reads_as_a_shadow_itself() {
    let size = (160, 90);
    let (white, black) = (200u8, 20u8);
    let (bright, dark) = (
        Gray::from_fn(160, 90, |_, _| white),
        Gray::from_fn(160, 90, |_, _| black),
    );
    // A dark wall on the left, a bright picture on the right.
    let backdrop = Gray::from_fn(160, 90, |x, _| if x < 80 { 0 } else { 220 });
    // What the camera is told to expect: the backdrop and the backlight, never the fill.
    let mut steady = Rgba::default();
    wash(&mut steady, &backdrop);
    let told = Gray::from_fn(160, 90, |x, y| {
        on_the_wall(&backdrop, &steady, x, y).round() as u8
    });
    let expected = shadow::expected(&bright, &dark, &told);
    let settings = shadow::ShadowSettings::default();
    // Somebody stands in front of each half, then steps a little to the right. The tint is
    // a pure blue, far darker to a camera than either wall.
    let stand = |dx: u32| {
        Gray::from_fn(160, 90, |x, y| {
            let column = (30 + dx..60 + dx).contains(&x) || (100 + dx..130 + dx).contains(&x);
            if column && (20..70).contains(&y) {
                255
            } else {
                0
            }
        })
    };
    let look = Look {
        color: [0.05, 0.05, 1.0, 1.0],
        backdrop: Some(&backdrop),
    };
    let mut play = ShadowPlay::new(size.0, size.1);
    let mut frame = Rgba::default();
    wash(&mut frame, &backdrop);
    for i in 0..70u32 {
        let shade = stand(if i < 25 { 0 } else { 12 });
        let seen = camera(&backdrop, &frame, &shade, (white, black));
        let mask = shadow::mask(&seen, &expected, &settings);
        // Frame after frame the shadows found are the shadows there are: nothing the effect
        // drew a frame ago, and nothing it left behind when they moved, is taken for one.
        assert!(mask == shade, "frame {i}");
        play.fill(&mut frame, &mask, &look, DT, f64::from(i) * DT);
        if i == 24 {
            // Filled, in the tint, where the shadow is...
            let px = frame.get(45, 45);
            assert!(px[3] == 255 && px[2] > px[0], "{px:?}");
            // ...the backlight and nothing else on the dark wall beside it...
            let beside = frame.get(10, 45);
            assert_eq!(beside[..3], [255, 255, 255]);
            assert!((76..=77).contains(&beside[3]), "{beside:?}");
            // ...and nothing at all over the bright picture.
            assert_eq!(frame.get(150, 45)[3], 0);
        }
        if i == 25 {
            // The step: columns 30 to 41 are lit wall again and still carry the fill.
            let left = frame.get(34, 45);
            assert!(left[3] > 200, "{left:?}");
            assert!(on_the_wall(&backdrop, &frame, 34, 45) >= 75.0);
        }
    }
    // A second later the fill has let go of where they were.
    assert!(play.coverage(34, 45) <= 0.0);
    assert!(play.coverage(50, 45) > 0.99);
}

/// A time at which monster 1 has its eyes open, and one at which they are shut.
fn open_and_shut() -> (f64, f64) {
    let at = |shut: bool| {
        (0..2000)
            .map(|i| f64::from(i) * 0.01)
            .find(|&t| blinking(1, t) == shut)
            .unwrap()
    };
    (at(false), at(true))
}

#[test]
fn a_monster_has_eyes_and_teeth_that_blink_and_fade() {
    // A shadow 100 by 120: its eyes are 9 px discs at (96, 47) and (124, 47), its teeth hang
    // from row 68.
    let mask = block((240, 160), 60..160, 20..140);
    let none = Gray::new(240, 160);
    let mut play = ShadowPlay::new(240, 160);
    let mut out = Rgba::default();
    let look = plain([1.0, 0.2, 0.2, 1.0]);
    let (open, shut) = open_and_shut();
    play.monsters(&mut out, &mask, &look, DT, open);
    assert_eq!(play.monsters_seen(), 1);
    assert!(
        out.get(96, 40)[3] < 60,
        "it appears, it does not pop: {:?}",
        out.get(96, 40)
    );
    for _ in 0..29 {
        play.monsters(&mut out, &mask, &look, DT, open);
    }
    assert_eq!(out.get(96, 40), [255; 4], "the white of an eye");
    assert_eq!(out.get(124, 40), [255; 4], "and of the other");
    assert_eq!(out.get(90, 70), [255, 51, 51, 255], "a tooth, in the tint");
    assert_eq!(out.get(96, 100)[3], 0, "the body is left alone");
    assert_eq!(out.get(20, 40)[3], 0);
    // Eyes shut: a slit where the eye was.
    play.monsters(&mut out, &mask, &look, DT, shut);
    assert_eq!(out.get(96, 40)[3], 0);
    assert_eq!(out.get(96, 46), [255; 4]);
    // One frame without its shadow and it is still there...
    play.monsters(&mut out, &none, &look, DT, open);
    assert_eq!(play.monsters_seen(), 1);
    assert!(out.get(96, 40)[3] > 200, "{:?}", out.get(96, 40));
    // ...a second without it and it has faded away.
    for _ in 0..30 {
        play.monsters(&mut out, &none, &look, DT, open);
    }
    assert_eq!(play.monsters_seen(), 0);
    assert!(out.data.iter().all(|&v| v == 0));
    // Shadows too small for a face get none, and neither does a mask of another size.
    let speck = block((240, 160), 10..20, 10..20);
    play.monsters(&mut out, &speck, &look, DT, open);
    play.monsters(&mut out, &Gray::new(5, 5), &look, DT, f64::NAN);
    assert_eq!(play.monsters_seen(), 0);
}

#[test]
fn eyes_and_teeth_are_cut_to_the_shadow_and_glide_when_it_shakes() {
    // An L: the same box as a whole block, but nothing where the right eye and most of the
    // teeth would be, and the left eye half out of it.
    let ell = Gray::from_fn(240, 160, |x, y| {
        let foot = (60..160).contains(&x) && (100..140).contains(&y);
        let leg = (60..100).contains(&x) && (20..140).contains(&y);
        if foot || leg {
            255
        } else {
            0
        }
    });
    let mut play = ShadowPlay::new(240, 160);
    let mut out = Rgba::default();
    let look = plain([1.0; 4]);
    let (open, _) = open_and_shut();
    for _ in 0..30 {
        play.monsters(&mut out, &ell, &look, DT, open);
    }
    assert_eq!(play.monsters_seen(), 1);
    assert_eq!(out.get(92, 46)[3], 255, "the half of the eye on the shadow");
    assert_eq!(out.get(104, 46)[3], 0, "and the half off it");
    for y in 0..96 {
        for x in 104..240 {
            assert_eq!(
                out.get(x, y)[3],
                0,
                "light outside the shadow at ({x}, {y})"
            );
        }
    }
    // A shadow whose edge the camera puts four pixels left or right from frame to frame:
    // one monster, the same one, whose face moves a fraction of that.
    let (a, b) = (
        block((240, 160), 60..160, 20..140),
        block((240, 160), 64..164, 20..140),
    );
    let mut play = ShadowPlay::new(240, 160);
    let mut lefts = Vec::new();
    for i in 0..40 {
        let mask = if i % 2 == 0 { &a } else { &b };
        play.monsters(&mut out, mask, &look, DT, open);
        assert_eq!(play.monsters_seen(), 1, "frame {i}");
        assert_eq!(play.monsters[0].id, 1, "frame {i}");
        lefts.push(play.monsters[0].lo.x);
    }
    for pair in lefts[20..].windows(2) {
        assert!((pair[1] - pair[0]).abs() < 1.0, "{pair:?}");
    }
    assert!(lefts[39] > 60.5 && lefts[39] < 64.5, "{}", lefts[39]);
    // Two shadows, two monsters.
    let two = Gray::from_fn(240, 160, |x, y| {
        let column = (20..80).contains(&x) || (150..220).contains(&x);
        if column && (30..130).contains(&y) {
            255
        } else {
            0
        }
    });
    let mut play = ShadowPlay::new(240, 160);
    play.monsters(&mut out, &two, &look, DT, open);
    assert_eq!(play.monsters_seen(), 2);
    assert_ne!(play.monsters[0].id, play.monsters[1].id);
}

#[test]
fn every_monster_blinks_in_its_own_time_and_never_for_a_single_frame() {
    let at = |i: u32| f64::from(i) * 0.01;
    for id in 1..=8u64 {
        // Twenty seconds: a handful of blinks, eyes open most of the time.
        let shut = (0..2000).filter(|&i| blinking(id, at(i))).count();
        assert!(shut > 0 && shut < 300, "{id}: {shut}");
    }
    let apart = (0..2000)
        .filter(|&i| blinking(1, at(i)) != blinking(2, at(i)))
        .count();
    assert!(apart > 0, "monsters 1 and 2 blink as one");
    // A blink once begun lasts: fourteen hundredths of a second later the eyes are still shut.
    let begun = (1..2000)
        .find(|&i| blinking(1, at(i)) && !blinking(1, at(i - 1)))
        .unwrap();
    assert!((0..=14).all(|j| blinking(1, at(begun + j))));
}

#[test]
fn with_a_camera_watching_the_backlight_is_under_everything() {
    // A dark wall on the left of the frame, a bright picture on the right.
    let backdrop = Gray::from_fn(16, 9, |x, _| if x < 8 { 0 } else { 230 });
    let mask = block((160, 90), 30..60, 20..70);
    let look = Look {
        color: [0.0, 0.0, 1.0, 1.0],
        backdrop: Some(&backdrop),
    };
    let backlight = |px: [u8; 4]| px[..3] == [255, 255, 255] && (76..=77).contains(&px[3]);
    let mut play = ShadowPlay::new(160, 90);
    let mut out = Rgba::default();
    for _ in 0..30 {
        play.fill(&mut out, &mask, &look, DT, 0.0);
    }
    assert!(backlight(out.get(10, 45)), "{:?}", out.get(10, 45));
    assert_eq!(out.get(150, 45)[3], 0);
    // In the shadow: blue, with no channel under the backlight's level.
    let px = out.get(45, 45);
    assert_eq!(px[3], 255);
    assert!(
        (75..=78).contains(&px[0]) && px[1] == px[0] && px[2] > px[0],
        "{px:?}"
    );
    // Monsters stand on the same backlight.
    let mut play = ShadowPlay::new(160, 90);
    for _ in 0..30 {
        play.monsters(&mut out, &mask, &look, DT, 0.0);
    }
    assert!(backlight(out.get(10, 45)), "{:?}", out.get(10, 45));
    assert_eq!(out.get(150, 45)[3], 0);
    assert_eq!(play.monsters_seen(), 1);
    // With no shadow anywhere the backlight is all there is.
    let mut play = ShadowPlay::new(160, 90);
    play.fill(&mut out, &Gray::new(160, 90), &look, DT, 0.0);
    assert!(backlight(out.get(10, 45)) && backlight(out.get(45, 45)));
    assert_eq!(out.get(150, 45)[3], 0);
}

#[test]
fn the_steady_pool_fades_to_pure_black_on_all_four_edges_and_spares_the_shadow() {
    let (w, h) = (160u32, 90u32);
    let dark = Gray::new(w, h);
    let mut out = Rgba::default();
    pool(&mut out, &dark);

    // Every pixel on all four edges (and within a 5% margin) is pure black [0, 0, 0, 0].
    for x in 0..w {
        for y in [0, 1, 2, h - 3, h - 2, h - 1] {
            assert_eq!(out.get(x, y), [0; 4], "edge ({x}, {y}) not black");
        }
    }
    for y in 0..h {
        for x in [0, 1, 2, 3, w - 4, w - 3, w - 2, w - 1] {
            assert_eq!(out.get(x, y), [0; 4], "edge ({x}, {y}) not black");
        }
    }
    // Corners are well inside the black region.
    assert_eq!(out.get(12, 8), [0; 4]);
    assert_eq!(out.get(w - 13, h - 9), [0; 4]);

    // Middle of the pool reaches steady WASH brightness, fading monotonically to the edge.
    let center = out.get(w / 2, h / 2);
    assert_eq!(center[..3], [255, 255, 255]);
    assert!((76..=77).contains(&center[3]), "{center:?}");
    let row_alphas: Vec<u8> = (0..=w / 2).map(|x| out.get(x, h / 2)[3]).collect();
    assert!(
        row_alphas.windows(2).all(|p| p[1] >= p[0]),
        "pool should rise smoothly from black edge to center: {row_alphas:?}"
    );

    // ShadowPlay::pool cuts out the caught shadow so no light lands inside it, while keeping all
    // four edges pure black.
    let shadow = block((w, h), 68..92, 28..62);
    let mut play = ShadowPlay::new(w, h);
    let look = Look {
        color: [1.0; 4],
        backdrop: Some(&dark),
    };
    for _ in 0..30 {
        play.pool(&mut out, &shadow, &look, DT);
    }
    assert_eq!(out.get(80, 45), [0; 4], "inside shadow stays dark");
    assert!(
        (76..=77).contains(&out.get(55, 45)[3]),
        "pool lit beside shadow"
    );
    assert_eq!(out.get(0, 45), [0; 4]);
    assert_eq!(out.get(w - 1, 45), [0; 4]);
    assert_eq!(out.get(80, 0), [0; 4]);
    assert_eq!(out.get(80, h - 1), [0; 4]);
}

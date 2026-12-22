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
fn the_fill_is_a_soft_rim_beside_the_shadow_and_never_in_it() {
    // Somebody 40 wide and 130 tall. The line under their head is at row 81.7, and light keeps
    // 5.8 px off them.
    let mask = block((240, 160), 100..140, 20..150);
    let mut play = ShadowPlay::new(240, 160);
    let mut out = Rgba::default();
    let look = plain([1.0, 0.5, 0.0, 0.5]);
    for _ in 0..60 {
        play.fill(&mut out, &mask, &look, DT, 0.0);
    }
    assert_eq!((out.width, out.height), (240, 160));
    // Beside them: the tint's colour at about the tint's opacity, on both sides.
    for x in [148, 91] {
        let rim = out.get(x, 120);
        assert!((110..=128).contains(&rim[3]), "{x}: {rim:?}");
        assert!(rim[0] > rim[1] && rim[1] > 0 && rim[2] == 0, "{x}: {rim:?}");
    }
    // It comes up over a few pixels, and ends.
    let alpha = |x: u32| out.get(x, 120)[3];
    assert_eq!(alpha(144), 0, "too near them");
    assert!(alpha(146) > 0 && alpha(146) < alpha(148), "{}", alpha(146));
    assert!(alpha(151) > 0 && alpha(151) < alpha(149), "{}", alpha(151));
    assert_eq!(alpha(160), 0);
    for y in 0..160 {
        for x in 0..240 {
            if mask.get(x, y) > 0 || y < 81 {
                assert_eq!(out.get(x, y), [0; 4], "light on them at ({x}, {y})");
            }
        }
    }
}

#[test]
fn the_fill_comes_in_softly_holds_through_a_dropped_frame_and_fades_away() {
    let mask = block((240, 160), 100..140, 20..150);
    let none = Gray::new(240, 160);
    let mut play = ShadowPlay::new(240, 160);
    let mut out = Rgba::default();
    let look = plain([1.0, 1.0, 1.0, 0.5]);
    let rim = |out: &Rgba| out.get(148, 120)[3];
    for _ in 0..9 {
        play.fill(&mut out, &mask, &look, DT, 0.0);
        assert_eq!(rim(&out), 0, "a first glimpse is not a flash");
    }
    for _ in 0..51 {
        play.fill(&mut out, &mask, &look, DT, 0.0);
    }
    assert!(rim(&out) > 110, "{}", rim(&out));
    // The camera loses the shadow for one frame: the rim is still there.
    play.fill(&mut out, &none, &look, DT, 0.0);
    assert!(rim(&out) > 85, "{}", rim(&out));
    for _ in 0..20 {
        play.fill(&mut out, &mask, &look, DT, 0.0);
    }
    assert!(rim(&out) > 110, "{}", rim(&out));
    // The shadow is gone: the rim fades, never flickers, and is gone within a second.
    let mut fading = Vec::new();
    for _ in 0..30 {
        play.fill(&mut out, &none, &look, DT, 0.0);
        fading.push(rim(&out));
    }
    assert!(fading.windows(2).all(|p| p[1] <= p[0]), "{fading:?}");
    assert_eq!(fading.last(), Some(&0));
    assert!(out.data.iter().all(|&v| v == 0));
    // A mask of another size and time that is no time draw nothing and break nothing.
    play.fill(&mut out, &Gray::new(3, 3), &look, f64::NAN, f64::NAN);
    assert_eq!(out.data.len(), 240 * 160 * 4);
    assert!(out.data.iter().all(|&v| v == 0));
}

#[test]
fn colour_fills_the_place_somebody_leaves_and_fades() {
    let mut play = ShadowPlay::new(240, 160);
    let mut out = Rgba::default();
    let look = plain([1.0, 0.5, 0.0, 1.0]);
    let at = |x: u32| block((240, 160), x..x + 40, 20..150);
    let place = |out: &Rgba| out.get(110, 120)[3];
    for _ in 0..60 {
        play.fill(&mut out, &at(100), &look, DT, 0.0);
    }
    // They walk 60 px to the right in a second and stay there.
    let mut seen = Vec::new();
    for i in 1..=100_u32 {
        play.fill(&mut out, &at(100 + (2 * i).min(60)), &look, DT, 0.0);
        seen.push(place(&out));
    }
    assert!(seen[..12].iter().all(|&a| a == 0), "still theirs: {seen:?}");
    let most = seen.iter().copied().max().unwrap();
    assert!(most > 140, "filled: {seen:?}");
    assert_eq!(seen[90..], [0; 10], "and faded");
    // Never at the height of the head that was there.
    assert_eq!(out.get(110, 40), [0; 4]);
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
    let (mut rim, mut left) = (false, false);
    for i in 0..90u32 {
        let shade = stand(if i < 40 { 0 } else { 12 });
        let seen = camera(&backdrop, &frame, &shade, (white, black));
        let mask = shadow::mask(&seen, &expected, &settings);
        // Frame after frame the shadows found are the shadows there are: nothing the effect
        // drew a frame ago, and nothing it left behind when they moved, is taken for one.
        assert!(mask == shade, "frame {i}");
        play.fill(&mut frame, &mask, &look, DT, f64::from(i) * DT);
        for y in 0..90 {
            for x in 0..160 {
                let lit = on_the_wall(&backdrop, &frame, x, y);
                let least = f64::from(told.get(x, y));
                assert!(lit >= least - 1.5, "frame {i}: dark at ({x}, {y})");
            }
        }
        if i == 39 {
            // In the shadow, and on the wall away from it: the backlight and nothing else.
            for (x, y) in [(45, 45), (10, 45)] {
                let px = frame.get(x, y);
                assert_eq!(px[..3], [255, 255, 255]);
                assert!((76..=77).contains(&px[3]), "{px:?}");
            }
            // Beside it: the tint.
            let px = frame.get(66, 60);
            rim = px[3] > 200 && px[2] > px[0];
        }
        // The step: columns 30 to 37 are lit wall again, and the colour comes there.
        let px = frame.get(32, 60);
        left |= i > 41 && px[3] > 150 && px[2] > px[0];
    }
    assert!(rim, "a rim beside the shadow");
    assert!(left, "colour where they were");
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
fn a_monster_has_eyes_and_teeth_beside_the_shadow_that_blink_and_fade() {
    // A shadow 100 by 120. The line under the head is at row 78.2, so its eyes are 7 px discs at
    // (177, 88) and (199, 88), to its right where there is more room, and its teeth hang from
    // row 105.
    let mask = block((240, 160), 60..160, 20..140);
    let none = Gray::new(240, 160);
    let mut play = ShadowPlay::new(240, 160);
    let mut out = Rgba::default();
    let look = plain([1.0, 0.2, 0.2, 1.0]);
    let (open, shut) = open_and_shut();
    for _ in 0..9 {
        play.monsters(&mut out, &mask, &look, DT, open);
        assert!(out.data.iter().all(|&v| v == 0), "it does not pop");
    }
    assert_eq!(play.monsters_seen(), 1);
    for _ in 0..41 {
        play.monsters(&mut out, &mask, &look, DT, open);
    }
    for x in [179, 200] {
        let eye = out.get(x, 82);
        assert!(eye[3] > 250, "{eye:?}");
        assert!(
            eye[0] > eye[1] && eye[0] <= 206,
            "paler, never white: {eye:?}"
        );
    }
    let tooth = out.get(174, 106);
    assert!(tooth[3] > 250, "{tooth:?}");
    assert_eq!(tooth[..3], [255, 51, 51], "a tooth, in the tint");
    for y in 0..160 {
        for x in 0..240 {
            if x < 165 || y < 78 {
                assert_eq!(out.get(x, y), [0; 4], "on them at ({x}, {y})");
            }
        }
    }
    // Eyes shut: a slit where the eye was.
    play.monsters(&mut out, &mask, &look, DT, shut);
    assert_eq!(out.get(179, 82)[3], 0);
    assert!(out.get(179, 87)[3] > 250);
    // One frame without its shadow and it is still there...
    play.monsters(&mut out, &none, &look, DT, open);
    assert_eq!(play.monsters_seen(), 1);
    assert!(out.get(179, 82)[3] > 170, "{:?}", out.get(179, 82));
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
fn a_face_glides_when_its_shadow_shakes_and_changes_sides_when_it_runs_out_of_room() {
    let look = plain([1.0; 4]);
    let (open, _) = open_and_shut();
    let mut out = Rgba::default();
    // A shadow whose edge the camera puts four pixels left or right from frame to frame:
    // one monster, the same one, whose face moves a fraction of that and stays lit.
    let (a, b) = (
        block((240, 160), 60..160, 20..140),
        block((240, 160), 64..164, 20..140),
    );
    let mut play = ShadowPlay::new(240, 160);
    let mut lefts = Vec::new();
    for i in 0..60 {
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
    assert!(out.data.chunks_exact(4).any(|p| p[3] > 200), "still lit");
    // Somebody walks to the right edge and stands there: the face is on their left.
    let mut play = ShadowPlay::new(240, 160);
    for i in 0..200_u32 {
        let x = (60 + i).min(170);
        let mask = block((240, 160), x..x + 60, 20..140);
        play.monsters(&mut out, &mask, &look, DT, open);
    }
    let mut lit = 0;
    for y in 0..160 {
        for x in 0..240 {
            if out.get(x, y)[3] > 0 {
                assert!(x < 165, "light on them or right of them at ({x}, {y})");
                lit += 1;
            }
        }
    }
    assert!(lit > 50, "{lit}");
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
    for _ in 0..60 {
        play.fill(&mut out, &mask, &look, DT, 0.0);
    }
    assert!(backlight(out.get(10, 45)), "{:?}", out.get(10, 45));
    assert!(backlight(out.get(45, 45)), "{:?}", out.get(45, 45));
    assert_eq!(out.get(150, 45)[3], 0);
    // Beside the shadow: blue, with no channel under the backlight's level.
    let px = out.get(65, 60);
    assert!(
        px[3] > 240 && px[0] >= 75 && px[1] == px[0] && px[2] > px[0],
        "{px:?}"
    );
    // Monsters stand on the same backlight, and nothing of them is darker than it.
    let mut play = ShadowPlay::new(160, 90);
    for _ in 0..60 {
        play.monsters(&mut out, &mask, &look, DT, 0.0);
    }
    assert!(backlight(out.get(10, 45)), "{:?}", out.get(10, 45));
    assert!(backlight(out.get(45, 45)), "{:?}", out.get(45, 45));
    assert_eq!(out.get(150, 45)[3], 0);
    assert_eq!(play.monsters_seen(), 1);
    assert!(out.data.chunks_exact(4).any(|p| p[3] > 200 && p[2] > p[0]));
    for y in 0..90 {
        for x in 0..80 {
            assert!(on_the_wall(&Gray::new(160, 90), &out, x, y) >= 75.0);
        }
    }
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

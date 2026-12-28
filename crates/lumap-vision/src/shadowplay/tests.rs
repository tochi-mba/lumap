#![allow(clippy::unwrap_used)]

use super::monsters::blinking;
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

/// The effect in `color`, `t` seconds in, with nothing else going on.
fn drive(color: [f32; 4], t: f64) -> Drive<'static> {
    Drive {
        color,
        intensity: 1.0,
        t,
        dt: DT,
        ..Drive::default()
    }
}

/// What `rgba` reads to a camera, 0 to 255, by the weights the camera's expectation uses.
fn luma(px: [u8; 4]) -> f64 {
    0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2])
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
fn a_shadow_is_filled_with_a_moving_sky_at_the_tint_s_opacity() {
    let mask = block((120, 80), 40..80, 20..60);
    let mut play = ShadowPlay::new(120, 80);
    let mut out = Rgba::default();
    let mut seen = Vec::new();
    for i in 0..60 {
        play.fill(
            &mut out,
            &mask,
            None,
            &drive([1.0, 0.5, 0.0, 0.5], f64::from(i) * DT),
        );
        seen.push(out.get(60, 40));
    }
    assert_eq!((out.width, out.height), (120, 80));
    assert!((120..=140).contains(&seen[30][3]), "{:?}", seen[30]);
    assert_ne!(seen[30], seen[59], "the sky moves");
    assert!(play.coverage(60, 40) > 0.99 && play.coverage(500, 500) <= 0.0);
    // Two places in it are not the same colour.
    assert_ne!(out.get(46, 26), out.get(72, 54));
    // One person, no dancers while somebody is there, and the far corner dark.
    assert_eq!(play.people(), 1);
    assert_eq!(out.get(2, 2), [0; 4]);
}

#[test]
fn the_fill_comes_quickly_holds_through_a_dropped_frame_and_trails_away() {
    let mask = block((120, 80), 40..80, 20..60);
    let none = Gray::new(120, 80);
    let mut play = ShadowPlay::new(120, 80);
    let mut out = Rgba::default();
    let look = drive([1.0; 4], 0.0);
    for _ in 0..4 {
        play.fill(&mut out, &mask, None, &look);
    }
    assert!(
        play.coverage(60, 40) > 0.9,
        "a tenth of a second and it is there"
    );
    play.fill(&mut out, &none, None, &look);
    assert!(
        play.coverage(60, 40) > 0.9,
        "one lost picture takes nothing"
    );
    // The shadow leaves: it fades, never flickers, and is gone within a second.
    let mut fading = Vec::new();
    for _ in 0..30 {
        play.fill(&mut out, &none, None, &look);
        fading.push(play.coverage(60, 40));
    }
    assert!(fading.windows(2).all(|p| p[1] <= p[0]), "{fading:?}");
    assert!(fading[29] <= 0.0);
    // A mask of another size and time that is no time break nothing.
    let odd = Drive {
        t: f64::NAN,
        dt: f64::NAN,
        ..look
    };
    play.fill(&mut out, &Gray::new(3, 3), None, &odd);
    assert_eq!(out.data.len(), 120 * 80 * 4);
}

#[test]
fn somebody_who_walks_is_lit_a_little_ahead_of_what_the_camera_saw() {
    let mut play = ShadowPlay::new(240, 120);
    let mut out = Rgba::default();
    // Eight tenths of the frame's height a second to the right.
    let at = |i: u32| 30 + i * 32 / 10;
    for i in 0..30 {
        let mask = block((240, 120), at(i)..at(i) + 30, 20..110);
        play.fill(&mut out, &mask, None, &drive([1.0; 4], f64::from(i) * DT));
    }
    let front = at(29) + 30;
    assert!(
        play.coverage(front + 4, 60) > 0.4,
        "{}",
        play.coverage(front + 4, 60)
    );
    assert!(play.coverage(front + 24, 60) <= 0.0, "not far ahead");
}

/// The luma of what reaches the wall: `frame` laid over `backdrop`.
fn on_the_wall(backdrop: &Gray, frame: &Rgba, x: u32, y: u32) -> f64 {
    let px = frame.get(x, y);
    let a = f64::from(px[3]) / 255.0;
    luma(px) * a + f64::from(backdrop.get(x, y)) * (1.0 - a)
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

fn never_a_shadow(monsters: bool) {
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
    let mut play = ShadowPlay::new(size.0, size.1);
    let mut frame = Rgba::default();
    wash(&mut frame, &backdrop);
    for i in 0..70u32 {
        let shade = stand(if i < 25 { 0 } else { 12 });
        let seen = camera(&backdrop, &frame, &shade, (white, black));
        let mask = shadow::mask(&seen, &expected, &settings);
        // Frame after frame the shadows found are the shadows there are: nothing the effect
        // drew a frame ago, and nothing it left behind when they moved, is taken for one.
        let extra = mask
            .data
            .iter()
            .zip(&shade.data)
            .filter(|(m, s)| m > s)
            .count();
        assert_eq!(
            extra, 0,
            "frame {i}, monsters {monsters}: shadow where nobody is"
        );
        let found = mask.data.iter().filter(|v| **v > 0).count();
        assert!(found > 2700, "frame {i}: a shadow is lost ({found} px)");
        let look = drive([0.05, 0.05, 1.0, 1.0], f64::from(i) * DT);
        // Both effects make the same promise.
        if monsters {
            play.monsters(&mut frame, &mask, Some(&backdrop), &look);
        } else {
            play.fill(&mut frame, &mask, Some(&backdrop), &look);
        }
    }
    // A second later the fill has let go of where they were.
    assert!(play.coverage(34, 45) <= 0.0);
    assert!(play.coverage(50, 45) > 0.99);
}

#[test]
fn what_a_shadow_effect_draws_never_reads_as_a_shadow_itself() {
    never_a_shadow(false);
    never_a_shadow(true);
}

#[test]
fn the_backlight_is_coloured_and_reads_exactly_as_bright_as_the_camera_is_told() {
    let dark = Gray::new(16, 9);
    let mut told = Rgba::default();
    pool(&mut told, &Gray::new(320, 180));
    let mut play = ShadowPlay::new(320, 180).pooled();
    let mut out = Rgba::default();
    for i in 0..20 {
        let look = drive([0.85, 0.3, 1.0, 1.0], 40.0 + f64::from(i) * DT);
        play.fill(&mut out, &Gray::new(320, 180), Some(&dark), &look);
    }
    let black = Gray::new(320, 180);
    let mut coloured = 0;
    for y in (0..180).step_by(7) {
        for x in (0..320).step_by(7) {
            let (want, is) = (
                on_the_wall(&black, &told, x, y),
                on_the_wall(&black, &out, x, y),
            );
            assert!(is >= want - 2.5, "({x}, {y}): {is} for {want}");
            assert!(
                is <= want + 14.0,
                "({x}, {y}): {is} for {want}, hiding a shadow"
            );
            let px = out.get(x, y);
            coloured += usize::from(px[3] > 30 && px[2] > px[1].saturating_add(40));
        }
    }
    assert!(coloured > 100, "{coloured}");
    // Dark at every edge of the frame.
    for x in 0..320 {
        assert_eq!((out.get(x, 0), out.get(x, 179)), ([0; 4], [0; 4]));
    }
}

#[test]
fn an_empty_room_has_dancers_and_a_choir_and_they_leave_when_somebody_comes() {
    let none = Gray::new(320, 180);
    for monsters in [false, true] {
        let mut play = ShadowPlay::new(320, 180);
        let mut out = Rgba::default();
        let mut go = |play: &mut ShadowPlay, mask: &Gray, i: u32| {
            let look = drive([0.75, 1.0, 0.3, 1.0], f64::from(i) * DT);
            if monsters {
                play.monsters(&mut out, mask, None, &look);
            } else {
                play.fill(&mut out, mask, None, &look);
            }
            out.data.chunks_exact(4).filter(|p| p[3] > 60).count()
        };
        assert_eq!(go(&mut play, &none, 0), 0);
        let mut lit = 0;
        for i in 1..90 {
            lit = go(&mut play, &none, i);
        }
        assert!(
            lit > 1500,
            "monsters {monsters}: {lit} px lit with nobody there"
        );
        assert_eq!(play.people(), 0);
        // Somebody walks in at the far left: only they are lit a second and a half later.
        let mask = block((320, 180), 10..50, 60..180);
        for i in 90..140 {
            go(&mut play, &mask, i);
        }
        assert_eq!(play.people(), 1);
        let still = (0..180).any(|y| (120..320).any(|x| play.coverage(x, y) > 0.0));
        assert!(!still, "monsters {monsters}: the players have left");
    }
}

#[test]
fn every_lamp_has_a_player_of_its_colour_and_feels_its_trigger() {
    let none = Gray::new(320, 180);
    let lamp = |number, x, rgb, trigger| crate::room_fx::Lamp {
        number,
        pos: [x, 80.0],
        rgb,
        trigger,
        held: 0.0,
        shake: 0.0,
    };
    for monsters in [false, true] {
        let mut play = ShadowPlay::new(320, 180);
        let mut out = Rgba::default();
        for i in 0..40 {
            let pulled = if i == 20 { 1.0 } else { 0.0 };
            let look = Drive {
                lamps: [
                    lamp(1, 60.0, [1.0, 0.0, 0.0], 0.0),
                    lamp(4, 240.0, [0.0, 0.1, 1.0], pulled),
                ]
                .into_iter()
                .collect(),
                ..drive([1.0; 4], f64::from(i) * DT)
            };
            if monsters {
                play.monsters(&mut out, &none, None, &look);
            } else {
                play.fill(&mut out, &none, None, &look);
            }
            let want = if i == 20 { 1 << 4 } else { 0 };
            assert_eq!(play.take_strikes(), want, "frame {i}");
        }
        let sum = |xs: Range<u32>, c: usize| -> u64 {
            let at = |x| (0..180).map(move |y| (x, y));
            let of = |(x, y)| u64::from(out.get(x, y)[c]) * u64::from(out.get(x, y)[3]);
            xs.flat_map(at).map(of).sum()
        };
        assert!(
            sum(0..150, 0) > 2 * sum(0..150, 2),
            "monsters {monsters}: red"
        );
        assert!(
            sum(170..320, 2) > 2 * sum(170..320, 0),
            "monsters {monsters}: blue"
        );
    }
}

#[test]
fn a_big_moment_comes_by_itself_within_twenty_seconds() {
    let mut play = ShadowPlay::new(120, 80);
    let mut out = Rgba::default();
    let mut came = 0;
    for i in 0..600 {
        let look = drive([1.0, 0.4, 0.2, 1.0], f64::from(i) * DT);
        play.fill(&mut out, &Gray::new(120, 80), None, &look);
        came += usize::from(play.moments.since() <= 0.0);
    }
    assert!((1..=2).contains(&came), "{came}");
}

#[test]
fn a_person_seen_in_pieces_has_one_face_and_it_glides() {
    // A head over a body with a gap where the neck was lost, and a far hand.
    let pieces = |dx: u32| {
        Gray::from_fn(240, 160, |x, y| {
            let x = x.wrapping_sub(dx);
            let head = (90..120).contains(&x) && (20..48).contains(&y);
            let body = (75..135).contains(&x) && (56..150).contains(&y);
            let hand = (143..152).contains(&x) && (60..72).contains(&y);
            if head || body || hand {
                255
            } else {
                0
            }
        })
    };
    let mut play = ShadowPlay::new(240, 160);
    let mut out = Rgba::default();
    let look = drive([1.0, 0.2, 0.2, 1.0], 0.0);
    for _ in 0..30 {
        play.monsters(&mut out, &pieces(0), None, &look);
        assert_eq!(play.people(), 1);
    }
    let b = play.bodies[0];
    assert_eq!(b.id, 1);
    assert!(
        (75.0..135.0).contains(&b.face[0]) && (20.0..110.0).contains(&b.face[1]),
        "{:?}",
        b.face
    );
    assert!(b.room > 10.0, "{}", b.room);
    // Capped white of an eye and teeth in it (never pure 255).
    let white = out
        .data
        .chunks_exact(4)
        .filter(|p| p[..3].iter().all(|v| (181..=225).contains(v)) && p[3] > 225);
    assert!(white.count() > 30);
    // The camera puts its edge four pixels left or right from picture to picture.
    let mut xs = Vec::new();
    for i in 0..40 {
        play.monsters(
            &mut out,
            &pieces(if i % 2 == 0 { 4 } else { 0 }),
            None,
            &look,
        );
        assert_eq!((play.people(), play.bodies[0].id), (1, 1), "frame {i}");
        xs.push(play.bodies[0].face[0]);
    }
    let jump = xs[20..].windows(2).map(|p| (p[1] - p[0]).abs());
    assert!(jump.fold(0.0, f32::max) < 2.5, "{xs:?}");
    // Gone a second later, and a speck gets no face at all.
    for _ in 0..30 {
        play.monsters(&mut out, &Gray::new(240, 160), None, &look);
    }
    assert_eq!(play.people(), 0);
    play.monsters(&mut out, &block((240, 160), 10..18, 10..18), None, &look);
    assert_eq!(play.people(), 0);
}

#[test]
fn eyes_go_to_the_nearest_lamp_and_the_mouth_opens_on_the_beat() {
    let mask = block((240, 160), 80..160, 30..150);
    let gaze = |x: f32| {
        let mut play = ShadowPlay::new(240, 160);
        let mut out = Rgba::default();
        for i in 0..30 {
            let look = Drive {
                lamps: crate::room_fx::Lamps::one([x, 80.0], [1.0; 3]),
                ..drive([1.0; 4], f64::from(i) * DT)
            };
            play.monsters(&mut out, &mask, None, &look);
        }
        play.bodies[0].gaze[0]
    };
    assert!(gaze(5.0) < -0.5 && gaze(235.0) > 0.5);
    let mut play = ShadowPlay::new(240, 160);
    let mut out = Rgba::default();
    let mut open = [0.0f32; 2];
    for i in 0..60 {
        let since = f64::from(i % 15) * DT;
        let pulse = (-since / 0.15).exp() as f32;
        let look = Drive {
            raw_beat: pulse,
            audio: 0.7 * pulse,
            ..drive([1.0; 4], f64::from(i) * DT)
        };
        play.monsters(&mut out, &mask, None, &look);
        if i >= 45 {
            let k = usize::from(i % 15 > 9);
            open[k] = open[k].max(play.bodies[0].mouth);
        }
    }
    assert!(open[0] > 0.45 && open[1] < 0.6 * open[0], "{open:?}");
}

#[test]
fn every_monster_blinks_in_its_own_time_and_never_for_a_single_frame() {
    let at = |i: u32| f64::from(i) * 0.01;
    for id in 1..=8u64 {
        // Twenty seconds: a handful of blinks, eyes open most of the time.
        let shut = (0..2000).filter(|&i| blinking(id, at(i)) > 0.0).count();
        assert!(shut > 0 && shut < 300, "{id}: {shut}");
    }
    let apart = (0..2000).filter(|&i| (blinking(1, at(i)) - blinking(2, at(i))).abs() > 0.5);
    assert!(apart.count() > 0, "monsters 1 and 2 blink as one");
    let begun = (1..2000)
        .find(|&i| blinking(1, at(i)) > 0.0 && blinking(1, at(i - 1)) <= 0.0)
        .unwrap();
    assert!((0..=14).all(|j| blinking(1, at(begun + j)) > 0.0));
}

#[test]
fn the_steady_pool_fades_to_pure_black_on_all_four_edges() {
    let (w, h) = (160u32, 90u32);
    let mut out = Rgba::default();
    pool(&mut out, &Gray::new(w, h));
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
    let center = out.get(w / 2, h / 2);
    assert_eq!(center[..3], [255, 255, 255]);
    assert!((76..=77).contains(&center[3]), "{center:?}");
    let row: Vec<u8> = (0..=w / 2).map(|x| out.get(x, h / 2)[3]).collect();
    assert!(row.windows(2).all(|p| p[1] >= p[0]), "{row:?}");
}

fn alpha_luma(px: [u8; 4]) -> f64 {
    let a = f64::from(px[3]) / 255.0;
    (0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2])) * a
}

fn safety_drive(t: f64) -> Drive<'static> {
    Drive {
        color: [1.0, 0.5, 0.2, 1.0],
        intensity: 1.0,
        t,
        dt: DT,
        ..Drive::default()
    }
}

fn wcag_luma(p: [u8; 4]) -> f64 {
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

fn worst_second_flashes(lit: &[f64], rate: usize) -> usize {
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
    let in_a_second = |i: &usize| turns.iter().filter(|t| (*i..i + rate).contains(t)).count();
    turns.iter().map(in_a_second).max().unwrap_or(0) / 2
}

#[test]
fn a_child_holding_a_hand_whom_the_camera_loses_gets_no_light_on_the_face() {
    let (w, h) = (120u32, 80u32);
    let backdrop = Gray::new(w, h);
    let mut expected_pool = Rgba::default();
    pool(&mut expected_pool, &backdrop);
    // Grown-up on the left, child holding their hand on the right.
    let both = Gray::from_fn(w, h, |x, y| {
        let adult = (25..50).contains(&x) && (12..75).contains(&y);
        let child = (52..72).contains(&x) && (34..75).contains(&y);
        if adult || child {
            255
        } else {
            0
        }
    });
    let adult_only = Gray::from_fn(w, h, |x, y| {
        if (25..50).contains(&x) && (12..75).contains(&y) {
            255
        } else {
            0
        }
    });
    let mut guard = MaskDropGuard::new(w, h);
    let mut forbidden = Gray::new(w, h);
    let mut play = ShadowPlay::new(w, h).pooled();
    let mut out = Rgba::default();

    // First half second: camera sees both adult and child.
    for i in 0..15u32 {
        let safe = guard.update(&both, 1.0 / 30.0);
        forbid_shadow_margin(safe, 3, &mut forbidden);
        play.fill(
            &mut out,
            safe,
            Some(&backdrop),
            &safety_drive(f64::from(i) * DT),
        );
        keep_out_of_shadow(&mut out, &forbidden, Some(&backdrop));
    }
    // Camera loses the child for 0.3 s (~9 frames) while keeping the adult.
    for i in 15..24u32 {
        let safe = guard.update(&adult_only, 1.0 / 30.0);
        forbid_shadow_margin(safe, 3, &mut forbidden);
        play.fill(
            &mut out,
            safe,
            Some(&backdrop),
            &safety_drive(f64::from(i) * DT),
        );
        keep_out_of_shadow(&mut out, &forbidden, Some(&backdrop));
        // Every pixel on the child's face stays at or below the steady backlight.
        for y in 36..50 {
            for x in 55..69 {
                let is = alpha_luma(out.get(x, y));
                let max_allowed = alpha_luma(expected_pool.get(x, y)) + 0.5;
                assert!(
                    is <= max_allowed,
                    "frame {i} lit child face at ({x}, {y}): {is} > {max_allowed}"
                );
            }
        }
    }
}

#[test]
fn dropped_mask_every_sixth_frame_switches_at_most_three_times_per_second() {
    let (w, h) = (64u32, 48u32);
    let person = Gray::from_fn(w, h, |x, y| {
        if (20..44).contains(&x) && (10..42).contains(&y) {
            255
        } else {
            0
        }
    });
    let empty = Gray::new(w, h);
    let mut guard = MaskDropGuard::new(w, h);
    let mut states = Vec::with_capacity(300);
    for frame in 0..300u32 {
        let incoming = if frame % 6 == 5 { &empty } else { &person };
        guard.update(incoming, 1.0 / 30.0);
        states.push(guard.is_active());
    }
    let switches: usize = states.windows(2).filter(|p| p[0] != p[1]).count();
    assert_eq!(
        switches, 0,
        "transient 1-in-6 drops caused {switches} switches"
    );
    // Now verify sustained absence clears cleanly once past MASK_DROP_HOLD_SECS.
    for _ in 0..15 {
        guard.update(&empty, 1.0 / 30.0);
    }
    assert!(!guard.is_active(), "sustained absence clears after hold");
}

#[test]
fn keep_out_of_shadow_removes_light_inside_dilated_margin_for_both_effects() {
    let (w, h) = (120u32, 80u32);
    let backdrop = Gray::new(w, h);
    let mut expected_pool = Rgba::default();
    pool(&mut expected_pool, &backdrop);
    let mask = Gray::from_fn(w, h, |x, y| {
        if (40..80).contains(&x) && (20..60).contains(&y) {
            255
        } else {
            0
        }
    });
    let mut forbidden = Gray::new(w, h);
    forbid_shadow_margin(&mask, 4, &mut forbidden);

    for monsters in [false, true] {
        let mut play = ShadowPlay::new(w, h).pooled();
        let mut out = Rgba::default();
        for age in 0..30u32 {
            let look = safety_drive(f64::from(age) * DT);
            if monsters {
                play.monsters(&mut out, &mask, Some(&backdrop), &look);
            } else {
                play.fill(&mut out, &mask, Some(&backdrop), &look);
            }
            keep_out_of_shadow(&mut out, &forbidden, Some(&backdrop));
            for y in 0..h {
                for x in 0..w {
                    if forbidden.get(x, y) > 0 {
                        let is = alpha_luma(out.get(x, y));
                        let base = alpha_luma(expected_pool.get(x, y));
                        assert!(
                            is <= base + 0.5,
                            "monsters={monsters} age={age} ({x},{y}): {is} > {base}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn cap_white_tint_prevents_pure_white_and_blinks_ease_smoothly() {
    let capped = cap_white_tint([1.0, 1.0, 1.0], MONSTER_EYE_MAX);
    assert!(capped.iter().all(|&c| c <= MONSTER_EYE_MAX + 1e-6));
    assert!(
        (capped[0] - capped[2]).abs() > 0.04,
        "capped white stays softly tinted: {capped:?}"
    );
    // Monster blinking in monsters.rs eases smoothly over multiple frames at 30 fps.
    let samples: Vec<f32> = (0..600).map(|i| blinking(1, f64::from(i) * DT)).collect();
    let start = (1..samples.len())
        .find(|&i| samples[i] > 0.0 && samples[i - 1] == 0.0)
        .unwrap_or(0);
    assert!(start > 0, "monster blinked at least once in 20 s");
    let len = samples[start..].iter().take_while(|&&v| v > 0.0).count();
    assert!(len >= 4, "blink lasted only {len} frames at 30 fps");
    assert!(
        samples[start..start + len]
            .iter()
            .any(|&v| v > 0.1 && v < 0.9),
        "blink must ease through intermediate values"
    );
}

#[test]
fn shadow_monsters_full_drive_has_no_pure_white_and_stays_under_three_flashes() {
    const RATE: usize = 30;
    const SECONDS: usize = 3;
    const PLACES: usize = 8;
    const POINTS: usize = 4;
    let (w, h) = (160u32, 90u32);
    let backdrop = Gray::new(w, h);
    let person = Gray::from_fn(w, h, |x, y| {
        let dx = x as f32 - 80.0;
        let dy = y as f32 - 50.0;
        if (dx / 24.0).powi(2) + (dy / 32.0).powi(2) <= 1.0 {
            255
        } else {
            0
        }
    });
    let mut play = ShadowPlay::new(w, h).pooled();
    let mut out = Rgba::default();
    let mut grid = (0..PLACES * PLACES)
        .map(|_| Vec::with_capacity(RATE * SECONDS))
        .collect::<Vec<_>>();
    let mut lit_frames = 0usize;

    for frame in 0..RATE * SECONDS {
        let t = frame as f64 / RATE as f64;
        let beat = if (t * 8.0).fract() < 0.25 { 1.0 } else { 0.0 };
        let look = Drive {
            color: [1.0, 0.5, 0.2, 1.0],
            intensity: 1.0,
            audio: 1.0,
            raw_beat: beat,
            t,
            dt: 1.0 / RATE as f64,
            ..Drive::default()
        };
        play.monsters(&mut out, &person, Some(&backdrop), &look);
        let mut any_lit = false;
        for p in out.data.chunks_exact(4) {
            if p[3] > 0 {
                any_lit = true;
                assert_ne!(
                    (p[0], p[1], p[2]),
                    (255, 255, 255),
                    "pure white pixel found in shadow monsters at frame {frame}"
                );
            }
        }
        if any_lit {
            lit_frames += 1;
        }
        let across = PLACES * POINTS;
        let mut sample = vec![0.0; PLACES * PLACES];
        for sy in 0..across {
            for sx in 0..across {
                let px = (sx * w as usize / across) as u32;
                let py = (sy * h as usize / across) as u32;
                sample[sy / POINTS * PLACES + sx / POINTS] +=
                    wcag_luma(out.get(px, py)) / (POINTS * POINTS) as f64;
            }
        }
        for (slot, v) in grid.iter_mut().zip(sample) {
            slot.push(v);
        }
    }
    assert!(lit_frames > 0, "monsters should render visible frames");
    let mut worst: Vec<usize> = grid
        .iter()
        .map(|series| worst_second_flashes(series, RATE))
        .collect();
    worst.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
    let quarter = worst[worst.len() / 4];
    assert!(
        quarter <= 3,
        "shadow monsters flashed {quarter} times/s across 25% of frame"
    );
}

#[test]
fn shadow_fill_full_drive_keeps_light_off_faces_and_stays_under_three_flashes() {
    const RATE: usize = 30;
    const SECONDS: usize = 3;
    const PLACES: usize = 8;
    const POINTS: usize = 4;
    let (w, h) = (160u32, 90u32);
    let backdrop = Gray::new(w, h);
    let mut expected_pool = Rgba::default();
    pool(&mut expected_pool, &backdrop);
    let person = Gray::from_fn(w, h, |x, y| {
        let dx = x as f32 - 80.0;
        let dy = y as f32 - 50.0;
        if (dx / 24.0).powi(2) + (dy / 32.0).powi(2) <= 1.0 {
            255
        } else {
            0
        }
    });
    let empty = Gray::new(w, h);
    let mut guard = MaskDropGuard::new(w, h);
    let mut forbidden = Gray::new(w, h);
    let mut play = ShadowPlay::new(w, h).pooled();
    let mut out = Rgba::default();
    let mut grid = (0..PLACES * PLACES)
        .map(|_| Vec::with_capacity(RATE * SECONDS))
        .collect::<Vec<_>>();
    let mut lit_outside = 0usize;
    let mut stripped_inside = 0usize;

    for frame in 0..RATE * SECONDS {
        let t = frame as f64 / RATE as f64;
        let beat = if (t * 8.0).fract() < 0.25 { 1.0 } else { 0.0 };
        let look = Drive {
            color: [1.0, 0.5, 0.2, 1.0],
            intensity: 1.0,
            audio: 1.0,
            raw_beat: beat,
            t,
            dt: 1.0 / RATE as f64,
            ..Drive::default()
        };
        // Simulate a 1-in-6 dropped camera frame while running at full audio/beat drive.
        let incoming = if frame % 6 == 5 { &empty } else { &person };
        let safe = guard.update(incoming, 1.0 / RATE as f32);
        forbid_shadow_margin(safe, 3, &mut forbidden);
        play.fill(&mut out, safe, Some(&backdrop), &look);
        // Confirm the raw effect drew light inside the silhouette before D1 masking.
        if frame >= 10 {
            stripped_inside += (24..38)
                .flat_map(|y| (68..92).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    alpha_luma(out.get(x, y)) > alpha_luma(expected_pool.get(x, y)) + 2.0
                })
                .count();
        }
        keep_out_of_shadow(&mut out, &forbidden, Some(&backdrop));

        for y in 0..h {
            for x in 0..w {
                let px = out.get(x, y);
                let is = alpha_luma(px);
                let base = alpha_luma(expected_pool.get(x, y));
                if forbidden.get(x, y) > 0 {
                    assert!(
                        is <= base + 0.5,
                        "frame {frame} leaked bright light onto person/face at ({x}, {y}): {is} > {base}"
                    );
                } else if is > base + 2.0 {
                    lit_outside += 1;
                }
            }
        }
        let across = PLACES * POINTS;
        let mut sample = vec![0.0; PLACES * PLACES];
        for sy in 0..across {
            for sx in 0..across {
                let px = (sx * w as usize / across) as u32;
                let py = (sy * h as usize / across) as u32;
                sample[sy / POINTS * PLACES + sx / POINTS] +=
                    wcag_luma(out.get(px, py)) / (POINTS * POINTS) as f64;
            }
        }
        for (slot, v) in grid.iter_mut().zip(sample) {
            slot.push(v);
        }
    }
    assert!(
        stripped_inside > 0,
        "test must confirm D1 masking removed raw fill light from the face"
    );
    assert!(
        lit_outside > 0,
        "shadow fill should still render visible rim/aura light outside the forbidden zone"
    );
    let mut worst: Vec<usize> = grid
        .iter()
        .map(|series| worst_second_flashes(series, RATE))
        .collect();
    worst.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
    let quarter = worst[worst.len() / 4];
    assert!(
        quarter <= 3,
        "shadow fill flashed {quarter} times/s across 25% of frame"
    );
}

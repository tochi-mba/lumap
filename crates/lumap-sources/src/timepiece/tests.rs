#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::*;

const WHITE: [f32; 4] = [1.0; 4];

fn look(face: ClockFace, seconds: bool, hours24: bool) -> Look {
    Look {
        face,
        seconds,
        hours24,
        color: WHITE,
        glow: 0.0,
        wide: false,
    }
}

#[test]
fn wide_digits_fill_a_wide_picture_and_are_not_squashed() {
    // 20:08: every digit as wide as a digit gets (a 1 lights only its right side).
    let mut l = look(ClockFace::Digital, false, true);
    l.wide = true;
    assert_eq!(l.picture(768), (768, 256));
    assert_eq!(look(ClockFace::Analog, true, true).picture(512), (512, 512));
    let hands = Look {
        wide: true,
        ..look(ClockFace::Analog, true, true)
    };
    assert_eq!(hands.picture(512), (512, 512), "hands stay round");
    let f = draw(l, time(20, 8, 0), 768);
    assert_eq!((f.width, f.height), (768, 256));
    // The lit pixels: their bounding box.
    let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0, u32::MAX, 0);
    for (i, p) in f.rgba.chunks(4).enumerate() {
        if p[3] > 0 {
            #[allow(clippy::cast_possible_truncation)]
            let (x, y) = (i as u32 % f.width, i as u32 / f.width);
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
        }
    }
    let (w, h) = (f64::from(x1 - x0), f64::from(y1 - y0));
    assert!(w > 0.7 * 768.0 && h > 0.8 * 256.0, "fills it: {w} by {h}");
    assert!(y0 > 4 && y1 < 252 && x0 > 30 && x1 < 738, "inside it");
    assert!((y0 + y1).abs_diff(256) < 6, "in the middle");
    // A digit is twice as tall as wide, as in the square picture: four digits and a
    // colon are about 2.8 times as wide as tall.
    assert!((w / h - 2.8).abs() < 0.25, "{}", w / h);
    // The source draws at the size its look asks for.
    let mut src = ClockSource::new(l, Box::new(FixedClock(time(20, 8, 0))));
    let frame = src.frame(0.0).unwrap();
    assert_eq!(
        (frame.width, frame.height),
        (CLOCK_SIZE * 3 / 2, CLOCK_SIZE / 2)
    );
}

#[test]
fn a_glow_surrounds_the_strokes_and_never_outshines_them() {
    let plain = look(ClockFace::Digital, false, true);
    let glowing = Look { glow: 1.0, ..plain };
    let (a, b) = (
        draw(plain, time(8, 8, 0), 256),
        draw(glowing, time(8, 8, 0), 256),
    );
    let lit_in = |f: &Frame| f.rgba.chunks(4).filter(|p| p[3] > 0).count();
    assert!(lit_in(&b) > lit_in(&a) * 2, "a halo adds lit pixels");
    for (p, q) in a.rgba.chunks(4).zip(b.rgba.chunks(4)) {
        assert!(q[3] >= p[3], "it only adds light");
        if p[3] == 0 {
            assert!(q[3] <= 154, "the halo is dimmer than a stroke: {}", q[3]);
        }
    }
    // Far from any stroke it is still clear, and nonsense is no glow at all.
    assert_eq!(lit(&b, 0.02, 0.05), 0);
    let odd = Look {
        glow: f32::NAN,
        ..plain
    };
    assert_eq!(draw(odd, time(8, 8, 0), 256), a);
}

/// Alpha at a point given in units of the picture's side.
fn lit(f: &Frame, x: f64, y: f64) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (px, py) = (
        (x * f64::from(f.width)) as u32,
        (y * f64::from(f.height)) as u32,
    );
    f.rgba[((py * f.width + px) * 4 + 3) as usize]
}

fn time(h: u32, m: u32, s: u32) -> f64 {
    f64::from(h * 3600 + m * 60 + s)
}

#[test]
fn times_are_read_from_text() {
    assert_eq!(parse_time("10:10:30"), Some(time(10, 10, 30)));
    assert_eq!(parse_time(" 7:05 "), Some(time(7, 5, 0)));
    assert_eq!(parse_time("00:00:00"), Some(0.0));
    assert_eq!(parse_time("23:59:59"), Some(86_399.0));
    for bad in [
        "",
        "10",
        "24:00",
        "10:60",
        "10:10:60",
        "10:10:10:10",
        "a:b",
        "10:",
        "100:10",
        "10:010",
        "-1:00",
        "10:10:",
    ] {
        assert_eq!(parse_time(bad), None, "{bad:?}");
    }
}

#[test]
fn clocks_stay_within_the_day() {
    assert_eq!(FixedClock(time(25, 0, 0)).seconds_of_day(), 3600.0);
    assert_eq!(FixedClock(-60.0).seconds_of_day(), 86_340.0);
    let now = SystemClock.seconds_of_day();
    assert!((0.0..DAY).contains(&now), "{now}");
}

#[test]
fn the_hands_point_at_the_time() {
    // three o'clock: the hour hand to the right, the minute hand up, the second hand up
    let f = draw(look(ClockFace::Analog, true, true), time(3, 0, 0), 256);
    assert_eq!(lit(&f, 0.5 + 0.15, 0.5), 255, "hour hand");
    assert_eq!(lit(&f, 0.5, 0.5 - 0.30), 255, "minute hand");
    assert_eq!(lit(&f, 0.5 - 0.15, 0.5 + 0.15), 0, "nothing lower left");
    assert_eq!(lit(&f, 0.5, 0.5 + 0.30), 0, "nothing straight down");
    assert_eq!(lit(&f, 0.5, 0.5), 255, "the hub");
    assert_eq!(lit(&f, 0.5 + 0.47, 0.5), 255, "the rim");
    assert_eq!(lit(&f, 0.5, 0.5 - 0.41), 255, "the tick at twelve");
    assert_eq!(lit(&f, 0.02, 0.02), 0, "clear outside the rim");

    // half past six: the hour hand between six and seven, the minute hand down
    let f = draw(look(ClockFace::Analog, false, true), time(6, 30, 0), 256);
    assert_eq!(lit(&f, 0.5, 0.5 + 0.30), 255, "minute hand down");
    let (hx, hy) = at(6.5 / 12.0, 0.18);
    assert_eq!(lit(&f, hx, hy), 255, "hour hand half way to seven");
    assert_eq!(lit(&f, 0.5, 0.5 - 0.30), 0);
}

#[test]
fn the_second_hand_is_there_only_when_asked_for_and_ticks() {
    let with = draw(look(ClockFace::Analog, true, true), time(12, 0, 15), 256);
    let without = draw(look(ClockFace::Analog, false, true), time(12, 0, 15), 256);
    assert_eq!(
        lit(&with, 0.5 + 0.30, 0.5),
        255,
        "fifteen seconds: to the right"
    );
    assert_eq!(lit(&without, 0.5 + 0.30, 0.5), 0);
    // it stands on the whole second
    let a = draw(look(ClockFace::Analog, true, true), 15.0, 128);
    let b = draw(look(ClockFace::Analog, true, true), 15.9, 128);
    let (x, y) = at(15.0 / 60.0, 0.37);
    assert_eq!(lit(&a, x, y), lit(&b, x, y));
}

#[test]
fn digits_show_the_time_in_both_styles() {
    let d = |v: &[i8]| -> Vec<Option<u8>> {
        v.iter().map(|&x| u8::try_from(x).ok()).collect::<Vec<_>>()
    };
    assert_eq!(
        glyphs(time(10, 10, 30), true, true),
        d(&[1, 0, -1, 1, 0, -1, 3, 0])
    );
    assert_eq!(glyphs(time(7, 5, 9), false, true), d(&[0, 7, -1, 0, 5]));
    assert_eq!(glyphs(time(0, 0, 0), false, true), d(&[0, 0, -1, 0, 0]));
    assert_eq!(
        glyphs(time(23, 59, 59), true, true),
        d(&[2, 3, -1, 5, 9, -1, 5, 9])
    );
    // twelve hours: midnight and noon are 12, no leading zero
    assert_eq!(glyphs(time(0, 5, 0), false, false), d(&[1, 2, -1, 0, 5]));
    assert_eq!(glyphs(time(12, 0, 0), false, false), d(&[1, 2, -1, 0, 0]));
    assert_eq!(glyphs(time(13, 30, 0), false, false), d(&[10, 1, -1, 3, 0]));
    assert_eq!(glyphs(time(22, 0, 0), false, false), d(&[1, 0, -1, 0, 0]));
    assert_eq!(glyphs(time(9, 0, 0), false, false), d(&[10, 9, -1, 0, 0]));
    assert_eq!(
        glyphs(DAY + 60.0, false, true),
        d(&[0, 0, -1, 0, 1]),
        "wraps"
    );
}

#[test]
fn every_digit_lights_its_own_strokes() {
    let count = |n: usize| SEGMENTS[n].count_ones();
    assert_eq!(
        (0..10).map(count).collect::<Vec<_>>(),
        [6, 2, 5, 5, 4, 5, 6, 3, 7, 6]
    );
    let all: std::collections::HashSet<u8> = SEGMENTS.into_iter().collect();
    assert_eq!(all.len(), 10, "no two digits look the same");
    // 08:08:08 is three zeros and three eights, two dots a colon; 11:11 two a digit
    assert_eq!(digital(time(8, 8, 8), true, true).len(), 3 * (6 + 7) + 4);
    assert_eq!(digital(time(11, 11, 0), false, true).len(), 4 * 2 + 2);
    assert_eq!(
        digital(time(1, 11, 0), false, false).len(),
        3 * 2 + 2,
        "blank lead"
    );
}

#[test]
fn digits_fit_the_picture_and_sit_in_the_middle() {
    for (seconds, hours24, t) in [
        (true, true, time(8, 8, 8)),
        (false, true, time(8, 8, 0)),
        (true, true, time(20, 8, 8)),
        (false, false, time(8, 8, 0)),
        (true, false, time(8, 8, 8)),
    ] {
        let strokes = digital(t, seconds, hours24);
        let xs = strokes.iter().flat_map(|s| [s.a.0 - s.r, s.b.0 + s.r]);
        let (lo, hi) = xs.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
        assert!(lo > 0.04 && hi < 0.96, "{lo} {hi}");
        assert!((lo + hi - 1.0).abs() < 0.02, "centred: {lo} {hi}");
        let ys = strokes.iter().flat_map(|s| [s.a.1 - s.r, s.b.1 + s.r]);
        let (lo, hi) = ys.fold((f64::MAX, f64::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
        assert!(
            lo > 0.1 && hi < 0.9 && (lo + hi - 1.0).abs() < 0.02,
            "{lo} {hi}"
        );
    }
    let f = draw(look(ClockFace::Digital, false, true), time(11, 11, 0), 256);
    assert_eq!(lit(&f, 0.02, 0.5), 0);
    assert!(f.rgba.chunks(4).any(|p| p[3] == 255));
    assert!(f.rgba.chunks(4).filter(|p| p[3] > 0).count() < 256 * 256 / 4);
}

#[test]
fn the_colour_is_honoured_and_the_rest_is_clear() {
    let mut l = look(ClockFace::Analog, true, true);
    l.color = [0.0, 1.0, 0.0, 0.5];
    let f = draw(l, time(3, 0, 0), 128);
    for p in f.rgba.chunks(4) {
        if p[3] > 0 {
            assert_eq!((p[0], p[1], p[2]), (0, 255, 0));
            assert!(p[3] <= 128);
        } else {
            assert_eq!(p, [0, 0, 0, 0]);
        }
    }
    assert!(f.rgba.chunks(4).any(|p| p[3] == 128));
    // out-of-range colours are tamed
    l.color = [7.0, -1.0, f32::NAN, 2.0];
    let f = draw(l, 0.0, 64);
    assert!(f
        .rgba
        .chunks(4)
        .any(|p| p[3] == 255 && p[0] == 255 && p[1] == 0));
}

struct Steps(Vec<f64>);

impl WallClock for Steps {
    fn seconds_of_day(&mut self) -> f64 {
        if self.0.len() > 1 {
            self.0.remove(0)
        } else {
            self.0[0]
        }
    }
}

#[test]
fn it_redraws_when_the_second_changes_and_not_before() {
    let clock = Steps(vec![10.1, 10.6, 10.99, 11.0, 11.5]);
    let mut src = ClockSource::new(look(ClockFace::Analog, true, true), Box::new(clock));
    let a = src.frame(0.0).unwrap();
    assert_eq!((a.width, a.height), (CLOCK_SIZE, CLOCK_SIZE));
    let b = src.frame(1.0).unwrap();
    let c = src.frame(2.0).unwrap();
    assert!(
        Arc::ptr_eq(&a, &b) && Arc::ptr_eq(&b, &c),
        "the same second"
    );
    let d = src.frame(3.0).unwrap();
    assert!(!Arc::ptr_eq(&c, &d), "the next second");
    assert_ne!(*c, *d, "the second hand moved");
    assert!(Arc::ptr_eq(&d, &src.frame(4.0).unwrap()));
    assert!(src.is_live() && src.rests());
}

#[test]
fn new_settings_redraw_it_and_other_kinds_are_ignored() {
    let mut src = ClockSource::new(
        look(ClockFace::Analog, true, true),
        Box::new(FixedClock(time(10, 10, 30))),
    );
    let a = src.frame(0.0).unwrap();
    let kind = |face| SourceKind::Clock {
        face,
        seconds: true,
        hours24: true,
        color: WHITE,
        glow: 0.0,
        wide: false,
    };
    src.configure(&kind(ClockFace::Analog));
    assert!(Arc::ptr_eq(&a, &src.frame(0.0).unwrap()), "nothing changed");
    src.configure(&SourceKind::Solid { color: WHITE });
    assert!(Arc::ptr_eq(&a, &src.frame(0.0).unwrap()), "not a clock");
    src.configure(&kind(ClockFace::Digital));
    let b = src.frame(0.0).unwrap();
    assert_ne!(*a, *b);
    assert_eq!(
        Look::of(&kind(ClockFace::Digital)).unwrap().face,
        ClockFace::Digital
    );
    assert_eq!(Look::of(&SourceKind::Solid { color: WHITE }), None);
}

#[test]
fn the_wall_clock_can_be_held_still() {
    // The variable is read when a clock is made; this test is the only one that sets it.
    std::env::set_var(FIXED_TIME_VAR, "10:10:30");
    assert_eq!(wall_clock().seconds_of_day(), time(10, 10, 30));
    std::env::set_var(FIXED_TIME_VAR, "nonsense");
    assert!((0.0..DAY).contains(&wall_clock().seconds_of_day()));
    std::env::remove_var(FIXED_TIME_VAR);
    assert!((0.0..DAY).contains(&wall_clock().seconds_of_day()));
}

#[test]
fn room_light_adaptation_thickens_bright_clock_and_dims_dark_clock() {
    let mut dark_look = look(ClockFace::Digital, false, true);
    dark_look.color = [0.25, 0.25, 0.25, 1.0];
    let base_bright = draw(dark_look, time(12, 34, 0), 128);
    let bright = draw_with_light(
        dark_look,
        time(12, 34, 0),
        128,
        Some(crate::room_light::LightAdaptation::for_luma(0.9)),
    );
    let lit = |f: &Frame| f.rgba.chunks(4).filter(|p| p[3] > 0).count();
    let max_red = |f: &Frame| {
        f.rgba
            .chunks(4)
            .filter(|p| p[3] > 0)
            .map(|p| p[0])
            .max()
            .unwrap_or(0)
    };
    assert!(
        lit(&bright) > lit(&base_bright),
        "bright room adaptation must thicken strokes"
    );
    assert!(
        max_red(&bright) > max_red(&base_bright),
        "bright room floor must raise dark stroke level"
    );

    let night_look = look(ClockFace::Digital, false, true);
    let base_night = draw(night_look, time(12, 34, 0), 128);
    let night = draw_with_light(
        night_look,
        time(12, 34, 0),
        128,
        Some(crate::room_light::LightAdaptation::for_luma(0.02)),
    );
    assert!(
        max_red(&night) < max_red(&base_night),
        "dark room peak must fall"
    );
    let max_blue = night
        .rgba
        .chunks(4)
        .filter(|p| p[3] > 0)
        .map(|p| p[2])
        .max()
        .unwrap_or(0);
    assert!(max_red(&night) > max_blue, "dark room should warm white");
}

#[test]
fn a_clock_draws_nothing_until_the_time_zone_is_ready() {
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
    struct WaitingClock {
        ready: Arc<AtomicBool>,
        offset: Arc<AtomicI32>,
    }
    impl WallClock for WaitingClock {
        fn ready(&self) -> bool {
            self.ready.load(Ordering::Relaxed)
        }
        fn seconds_of_day(&mut self) -> f64 {
            (time(10, 10, 0) + f64::from(self.utc_offset())).rem_euclid(DAY)
        }
        fn utc_offset(&mut self) -> i32 {
            self.offset.load(Ordering::Relaxed)
        }
        fn unix_secs(&mut self) -> i64 {
            FIXED_DATE_UNIX
        }
    }
    for face in [ClockFace::Digital, ClockFace::SolarHorizon] {
        let ready = Arc::new(AtomicBool::new(false));
        let offset = Arc::new(AtomicI32::new(0));
        let clock_look = look(face, false, true);
        let mut src = ClockSource::new(
            clock_look,
            Box::new(WaitingClock {
                ready: Arc::clone(&ready),
                offset: Arc::clone(&offset),
            }),
        );
        assert!(src.frame(0.0).is_none(), "{face:?} drew before zone");
        assert!(src.frame(0.05).is_none(), "{face:?} drew before zone");
        offset.store(3 * 3600, Ordering::Relaxed);
        ready.store(true, Ordering::Relaxed);
        let drawn = src.frame(0.1).unwrap();
        if face == ClockFace::Digital {
            let expected = draw(clock_look, time(13, 10, 0), CLOCK_SIZE);
            assert_eq!(*drawn, expected, "must show local 13:10, not UTC 10:10");
        }
    }
}

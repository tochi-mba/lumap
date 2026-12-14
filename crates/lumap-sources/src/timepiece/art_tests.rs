//! The art faces: Word, Split flap, Sun horizon and Bauhaus.

#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::art::{frame_key, minute_dot, phrase, word_board, GRID};
use super::flap::{flip_progress, flip_step, layout, FLIP};
use super::poster::{bauhaus_dial, bead, horizon, DayArc};
use super::*;
use crate::room_light::LightAdaptation;

fn look(face: ClockFace, seconds: bool, hours24: bool, wide: bool) -> Look {
    Look {
        face,
        seconds,
        hours24,
        color: [1.0; 4],
        glow: 0.0,
        wide,
    }
}

fn time(h: u32, m: u32, s: u32) -> f64 {
    f64::from(h * 3600 + m * 60 + s)
}

#[allow(clippy::unnecessary_wraps)] // every caller wants it as the draw functions take it
fn bright() -> Option<LightAdaptation> {
    let b = LightAdaptation::for_luma(0.9);
    assert!(b.drop_fine_detail);
    Some(b)
}

fn alpha(f: &Frame, x: u32, y: u32) -> u8 {
    f.rgba[((y * f.width + x) * 4 + 3) as usize]
}

fn lit_count(f: &Frame) -> usize {
    f.rgba.chunks(4).filter(|p| p[3] > 0).count()
}

/// The brightest alpha in the box from `(x0, y0)` to `(x1, y1)`, in pixels.
fn peak(f: &Frame, (x0, y0): (f32, f32), (x1, y1): (f32, f32)) -> u8 {
    let mut best = 0;
    for y in (y0.max(0.0) as u32)..(y1.max(0.0) as u32).min(f.height) {
        for x in (x0.max(0.0) as u32)..(x1.max(0.0) as u32).min(f.width) {
            best = best.max(alpha(f, x, y));
        }
    }
    best
}

fn corners_clear(f: &Frame) -> bool {
    let (w, h) = (f.width - 1, f.height - 1);
    [(0, 0), (w, 0), (0, h), (w, h)]
        .iter()
        .all(|&(x, y)| f.rgba[((y * f.width + x) * 4) as usize..][..4] == [0, 0, 0, 0])
}

const ART: [ClockFace; 4] = [
    ClockFace::Word,
    ClockFace::SplitFlip,
    ClockFace::SolarHorizon,
    ClockFace::Bauhaus,
];

#[test]
fn every_face_draws_the_same_twice_with_clear_corners_in_every_setting() {
    for face in ClockFace::ALL {
        for seconds in [false, true] {
            for hours24 in [false, true] {
                for wide in [false, true] {
                    for glow in [0.0, 1.0] {
                        let l = Look {
                            glow,
                            ..look(face, seconds, hours24, wide)
                        };
                        let at = time(21, 41, 20);
                        let a = draw(l, at, 384);
                        let b = draw(l, at, 384);
                        let what = format!("{face:?} s{seconds} h{hours24} w{wide} g{glow}");
                        assert_eq!(a, b, "{what}: the same picture twice");
                        let (w, h) = l.picture(384);
                        assert_eq!((a.width, a.height), (w, h), "{what}");
                        assert!(corners_clear(&a), "{what}: clear corners");
                        assert!(lit_count(&a) > 200, "{what}: something drawn");
                        let lit_room = draw_with_light(l, at, 384, bright());
                        assert!(corners_clear(&lit_room), "{what}: bright room corners");
                        assert!(lit_count(&lit_room) > 200, "{what}: bright room drawn");
                    }
                }
            }
        }
    }
}

#[test]
fn split_flap_and_bauhaus_go_wide_and_the_others_stay_square() {
    for face in ART {
        let l = look(face, true, true, true);
        let want = if face.can_go_wide() {
            (768, 256)
        } else {
            (768, 768)
        };
        assert_eq!(l.picture(768), want, "{face:?}");
    }
    let mut src = ClockSource::new(
        look(ClockFace::SplitFlip, false, true, true),
        Box::new(FixedClock(time(8, 5, 0))),
    );
    let f = src.frame(0.0).unwrap();
    assert_eq!((f.width, f.height), (CLOCK_SIZE * 3 / 2, CLOCK_SIZE / 2));
}

#[test]
fn the_art_faces_take_the_clocks_colour() {
    for face in ART {
        let l = Look {
            color: [0.0, 1.0, 0.0, 1.0],
            ..look(face, true, true, false)
        };
        let f = draw(l, time(10, 10, 30), 256);
        for p in f.rgba.chunks(4).filter(|p| p[3] > 0) {
            assert_eq!((p[0], p[2]), (0, 0), "{face:?} {p:?}");
        }
        // Out-of-range colours are tamed, not drawn as nothing or as noise.
        let wild = Look {
            color: [7.0, -1.0, f32::NAN, 2.0],
            ..l
        };
        let f = draw(wild, time(10, 10, 30), 128);
        assert!(f
            .rgba
            .chunks(4)
            .any(|p| p[3] > 0 && p[0] == 255 && p[1] == 0));
    }
}

fn words(h: u32, m: u32) -> Vec<&'static str> {
    phrase(h, m).iter().map(|w| w.text()).collect()
}

#[test]
fn the_word_clock_says_the_time_in_every_five_minutes() {
    let want: [&[&str]; 12] = [
        &["IT", "IS", "NINE", "OCLOCK"],
        &["IT", "IS", "FIVE", "PAST", "NINE"],
        &["IT", "IS", "TEN", "PAST", "NINE"],
        &["IT", "IS", "A", "QUARTER", "PAST", "NINE"],
        &["IT", "IS", "TWENTY", "PAST", "NINE"],
        &["IT", "IS", "TWENTY", "FIVE", "PAST", "NINE"],
        &["IT", "IS", "HALF", "PAST", "NINE"],
        &["IT", "IS", "TWENTY", "FIVE", "TO", "TEN"],
        &["IT", "IS", "TWENTY", "TO", "TEN"],
        &["IT", "IS", "A", "QUARTER", "TO", "TEN"],
        &["IT", "IS", "TEN", "TO", "TEN"],
        &["IT", "IS", "FIVE", "TO", "TEN"],
    ];
    for (bucket, phrase) in want.iter().enumerate() {
        let m = bucket as u32 * 5;
        assert_eq!(words(9, m), *phrase, "9:{m:02}");
        // The same words to the end of the five minutes, and in the evening.
        assert_eq!(words(9, m + 4), *phrase, "9:{:02}", m + 4);
        assert_eq!(words(21, m), *phrase, "21:{m:02}");
    }
    assert_eq!(words(0, 0), ["IT", "IS", "TWELVE", "OCLOCK"]);
    assert_eq!(words(12, 3), ["IT", "IS", "TWELVE", "OCLOCK"]);
    assert_eq!(words(23, 58), ["IT", "IS", "FIVE", "TO", "TWELVE"]);
    assert_eq!(words(11, 40), ["IT", "IS", "TWENTY", "TO", "TWELVE"]);
    assert_eq!(words(12, 35), ["IT", "IS", "TWENTY", "FIVE", "TO", "ONE"]);
    let hours = [
        "TWELVE", "ONE", "TWO", "THREE", "FOUR", "FIVE", "SIX", "SEVEN", "EIGHT", "NINE", "TEN",
        "ELEVEN",
    ];
    for h in 0..24 {
        assert_eq!(*words(h, 10).last().unwrap(), hours[(h % 12) as usize]);
        // No two lit words share a letter, and each reads in order down the board.
        let ws = phrase(h, 25);
        for (i, a) in ws.iter().enumerate() {
            for b in &ws[i + 1..] {
                assert!(
                    (a.row, a.col + a.len) <= (b.row, b.col),
                    "{a:?} before {b:?}"
                );
            }
        }
    }
    for line in GRID {
        assert_eq!(line.len(), 11, "{line}");
    }
}

#[test]
fn the_word_clock_lights_its_words_and_hides_the_rest_in_a_bright_room() {
    let size = 512;
    let l = look(ClockFace::Word, false, true, false);
    let at = time(9, 13, 0);
    let plain = draw(l, at, size);
    let lit_room = draw_with_light(l, at, size, bright());
    let (left, top, cell) = word_board(size as f32);
    let cell_peak = |f: &Frame, row: usize, col: usize| {
        let (x, y) = (left + col as f32 * cell, top + row as f32 * cell);
        peak(f, (x + 1.0, y + 1.0), (x + cell - 1.0, y + cell - 1.0))
    };
    // TEN (minutes) is lit, the R between IT and IS is a ghost.
    let ten = cell_peak(&plain, 1, 9);
    let ghost = cell_peak(&plain, 0, 2);
    assert!(ten > 150, "{ten}");
    assert!(ghost > 0 && ghost < 60, "{ghost}");
    assert_eq!(cell_peak(&lit_room, 0, 2), 0, "ghosts go in a bright room");
    assert!(cell_peak(&lit_room, 1, 9) > 150);
    // 9:13 is three minutes past: three corner dots lit, the fourth faint, gone when bright.
    let dot = |f: &Frame, i: usize| {
        let (x, y) = minute_dot(size as f32, i);
        peak(f, (x - 2.0, y - 2.0), (x + 2.0, y + 2.0))
    };
    for i in 0..3 {
        assert!(dot(&plain, i) > 150, "dot {i}");
    }
    assert!(dot(&plain, 3) > 0 && dot(&plain, 3) < 60);
    assert_eq!(dot(&lit_room, 3), 0);
    // A word clock reads to the minute: seconds change nothing.
    let with_seconds = look(ClockFace::Word, true, true, false);
    assert_eq!(
        draw(with_seconds, at, 256),
        draw(with_seconds, at + 37.0, 256)
    );
}

#[test]
fn split_flap_tiles_have_a_hinge_and_flip_just_before_the_change() {
    let l = look(ClockFace::SplitFlip, false, true, false);
    let size = 512;
    let before = draw(l, time(10, 9, 59), size);
    let after = draw(l, time(10, 10, 0), size);
    assert_ne!(before, after);
    // Still until the last moment of the minute.
    assert_eq!(before, draw(l, time(10, 9, 59) + 0.5, size));
    let mid = draw(l, time(10, 9, 59) + 1.0 - FLIP / 2.0, size);
    assert_ne!(mid, before, "falling");
    assert_ne!(mid, after, "not landed yet");
    // The hours (10) do not change, so their tile is the same; the minutes' tile moves.
    let tiles = layout(size as f32, size as f32, false);
    let region = |f: &Frame, t: flap::Tile| {
        let (x0, x1) = ((t.cx - t.hw) as u32, (t.cx + t.hw) as u32);
        let (y0, y1) = ((t.cy - t.hh) as u32, (t.cy + t.hh) as u32);
        (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .map(|(x, y)| alpha(f, x, y))
            .collect::<Vec<_>>()
    };
    assert_eq!(region(&mid, tiles[0]), region(&before, tiles[0]));
    assert_ne!(region(&mid, tiles[1]), region(&before, tiles[1]));
    // The hinge is a dark cut across each tile.
    for t in &tiles {
        let y = t.cy as u32;
        for x in ((t.cx - t.hw * 0.9) as u32)..((t.cx + t.hw * 0.9) as u32) {
            assert_eq!(alpha(&after, x, y), 0, "hinge at {x}");
        }
        // The plate is there, dim, beside the figures.
        let plate = alpha(
            &after,
            (t.cx - t.hw * 0.92) as u32,
            (t.cy - t.hh * 0.5) as u32,
        );
        assert!(plate > 10 && plate < 80, "{plate}");
    }
    // The timing: no flip outside the last FLIP seconds, or without a change.
    assert!(flip_progress(time(1, 0, 0) + 0.5).is_none());
    let e = flip_progress(time(1, 0, 0) + 1.0 - FLIP / 2.0).unwrap();
    assert!((e - 0.5).abs() < 0.01, "{e}");
    assert!(flip_step(false, time(1, 0, 30) + 0.95).is_none());
    assert!(flip_step(false, time(1, 0, 59) + 0.95).is_some());
    assert!(flip_step(true, time(1, 0, 30) + 0.95).is_some());
}

#[test]
fn a_split_flap_source_draws_the_fall_and_then_rests() {
    let base = time(10, 9, 59);
    let clock = tests_clock(vec![
        base + 0.2,
        base + 0.5,
        base + 0.85,
        base + 0.95,
        base + 1.0,
        base + 1.4,
    ]);
    let mut src = ClockSource::new(look(ClockFace::SplitFlip, false, true, false), clock);
    let still = src.frame(0.0).unwrap();
    assert!(
        Arc::ptr_eq(&still, &src.frame(0.0).unwrap()),
        "no change mid-minute"
    );
    let fall_a = src.frame(0.0).unwrap();
    let fall_b = src.frame(0.0).unwrap();
    assert!(
        !Arc::ptr_eq(&still, &fall_a) && *fall_a != *fall_b,
        "the fall moves"
    );
    let landed = src.frame(0.0).unwrap();
    assert!(
        Arc::ptr_eq(&landed, &src.frame(0.0).unwrap()),
        "rests again"
    );
    // The keys: a minute face redraws once a minute, and in steps while it falls.
    let l = look(ClockFace::SplitFlip, false, true, false);
    assert_eq!(frame_key(l, base + 0.5), frame_key(l, time(10, 9, 0)));
    let (k1, t1) = frame_key(l, base + 0.9);
    assert_ne!(k1, frame_key(l, base + 0.5).0);
    assert!(t1 > base + 1.0 - FLIP && t1 < base + 1.0, "{t1}");
}

fn tests_clock(steps: Vec<f64>) -> Box<dyn WallClock> {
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
    Box::new(Steps(steps))
}

fn london(month: u32, day: u32) -> SunTimes {
    lumap_core::sun::sun_times(51.5, 0.0, 2026, month, day, 0.0).unwrap()
}

#[test]
fn the_sun_horizon_arc_is_wider_and_taller_in_summer() {
    let u = 512.0;
    let (summer, winter) = (DayArc::of(london(6, 21), u), DayArc::of(london(12, 21), u));
    assert!(
        summer.rise_x < winter.rise_x - 20.0,
        "{summer:?} {winter:?}"
    );
    assert!(summer.set_x > winter.set_x + 20.0);
    assert!(summer.height > winter.height + 20.0);
    let l = look(ClockFace::SolarHorizon, false, true, false);
    // After midnight, so the sun is not up to light the sky with its halo.
    let at = time(0, 30, 0);
    let s = draw_with_sun(l, at, 512, None, Some(london(6, 21)));
    let w = draw_with_sun(l, at, 512, None, Some(london(12, 21)));
    assert_ne!(s, w);
    // The summer arc stands above the winter one: high above the horizon only in summer.
    let (_, _, y) = horizon(u);
    let band = |f: &Frame| {
        peak(
            f,
            (u * 0.45, y - summer.height - 4.0),
            (u * 0.55, y - winter.height - 30.0),
        )
    };
    assert!(band(&s) > 0 && band(&w) == 0, "{} {}", band(&s), band(&w));
}

#[test]
fn the_sun_rides_the_arc_by_day_and_the_moon_the_dip_by_night() {
    let u = 512.0;
    let (_, _, y) = horizon(u);
    let sun = london(6, 21);
    let ((_, noon_y), noon_sun) = bead(sun, 13.0, u);
    assert!(noon_sun && noon_y < y - 100.0, "{noon_y}");
    let ((_, night_y), night_sun) = bead(sun, 1.0, u);
    assert!(!night_sun && night_y > y, "{night_y}");
    // Drawn where it says, and the time is written under.
    let l = look(ClockFace::SolarHorizon, true, false, false);
    let f = draw_with_sun(l, time(13, 0, 0), 512, None, Some(sun));
    let ((bx, by), _) = bead(sun, 13.0, u);
    assert!(peak(&f, (bx - 3.0, by - 3.0), (bx + 3.0, by + 3.0)) > 150);
    assert!(
        peak(&f, (u * 0.3, u * 0.8), (u * 0.7, u * 0.9)) > 150,
        "the time"
    );
    // In a bright room the faint night dip goes; the arc and the sun stay.
    let lit_room = draw_with_sun(l, time(13, 0, 0), 512, bright(), Some(sun));
    let ((nx, ny), _) = bead(sun, 1.0, u);
    assert!(peak(&f, (nx - 6.0, ny - 6.0), (nx + 6.0, ny + 6.0)) > 0);
    assert_eq!(
        peak(&lit_room, (nx - 6.0, ny - 6.0), (nx + 6.0, ny + 6.0)),
        0
    );
    assert!(peak(&lit_room, (bx - 3.0, by - 3.0), (bx + 3.0, by + 3.0)) > 150);
    // A day with no sunrise: the horizon and the time, nothing else.
    let polar = draw_with_sun(l, time(13, 0, 0), 512, None, None);
    assert!(corners_clear(&polar) && lit_count(&polar) > 200);
    assert_eq!(peak(&polar, (bx - 3.0, by - 3.0), (bx + 3.0, by + 3.0)), 0);
}

#[test]
fn a_sun_horizon_source_follows_the_shows_place() {
    let mut src = ClockSource::new(
        look(ClockFace::SolarHorizon, false, true, false),
        Box::new(FixedClock(time(9, 0, 0))),
    );
    let home = src.frame(0.0).unwrap();
    assert!(Arc::ptr_eq(&home, &src.frame(0.0).unwrap()));
    // A quarter of the world east of where the time zone guesses the show is.
    let guess = f64::from(crate::live_input::localtime::utc_offset()) / 3600.0 * 15.0;
    let mut p = Project::default();
    p.ambient.location = Some(SunLocation {
        latitude: 35.0,
        longitude: (guess + 90.0 + 180.0).rem_euclid(360.0) - 180.0,
    });
    src.configure_project(&p);
    let away = src.frame(0.0).unwrap();
    assert_ne!(*home, *away, "the sun rises at another hour there");
    src.configure_project(&p);
    assert!(
        Arc::ptr_eq(&away, &src.frame(0.0).unwrap()),
        "same place, same picture"
    );
}

#[test]
fn bauhaus_sweeps_its_seconds_unless_the_room_is_bright() {
    let size = 512;
    let (cx, cy, r) = bauhaus_dial(size as f32, size as f32);
    // At :10 the sweep points at two o'clock, just past the rim, where nothing else is drawn
    // (the wedge is low on the left at 7:30 and the minute bar points down).
    let a = (10.0_f32 / 60.0 * std::f32::consts::TAU) - std::f32::consts::FRAC_PI_2;
    let tip = (cx + 1.04 * r * a.cos(), cy + 1.04 * r * a.sin());
    let sample = |f: &Frame| peak(f, (tip.0 - 2.0, tip.1 - 2.0), (tip.0 + 2.0, tip.1 + 2.0));
    let at = time(7, 30, 10);
    let with = draw(look(ClockFace::Bauhaus, true, true, false), at, size);
    let without = draw(look(ClockFace::Bauhaus, false, true, false), at, size);
    let lit_room = draw_with_light(
        look(ClockFace::Bauhaus, true, true, false),
        at,
        size,
        bright(),
    );
    assert!(sample(&with) > 100, "{}", sample(&with));
    assert_eq!(sample(&without), 0);
    assert_eq!(sample(&lit_room), 0);
    // 21:00 is written 21 or 9.
    let h24 = draw(
        look(ClockFace::Bauhaus, false, true, false),
        time(21, 0, 0),
        size,
    );
    let h12 = draw(
        look(ClockFace::Bauhaus, false, false, false),
        time(21, 0, 0),
        size,
    );
    assert_ne!(h24, h12);
    // The minute bar points at the minute: at :30 straight down.
    let bar = peak(&without, (cx - 2.0, cy + 0.7 * r), (cx + 2.0, cy + 0.8 * r));
    assert!(bar > 150, "{bar}");
}

#[test]
fn faces_that_read_to_the_minute_redraw_once_a_minute() {
    for face in ClockFace::ALL {
        let l = look(face, false, true, false);
        let a = frame_key(l, time(9, 41, 5));
        let b = frame_key(l, time(9, 41, 40));
        let minute_face = !matches!(face, ClockFace::Analog | ClockFace::Orbit);
        assert_eq!(a == b, minute_face, "{face:?}");
    }
    let word = look(ClockFace::Word, true, true, false);
    assert_eq!(
        frame_key(word, time(9, 41, 5)),
        frame_key(word, time(9, 41, 40))
    );
    let flap = look(ClockFace::SplitFlip, true, true, false);
    assert_ne!(
        frame_key(flap, time(9, 41, 5)),
        frame_key(flap, time(9, 41, 6))
    );
}

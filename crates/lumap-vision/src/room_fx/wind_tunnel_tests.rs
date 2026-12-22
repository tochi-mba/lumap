#![allow(clippy::float_cmp, clippy::unwrap_used)]

use super::*;
use crate::room_features::FeatureKind;
use crate::room_fields::{Field, Layers};
use crate::room_fx::fx_kit::CALLED;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};

/// A thirtieth of a second.
const FRAME: f64 = 1.0 / 30.0;
/// The picture of [`box_room`]: a cell of the wind's grid is a pixel of it.
const SIZE: (u32, u32) = (160, 90);

/// A wall with the outline of a box on it, from x 60 to 80 and y 35 to 55.
fn box_room() -> RoomFields {
    let edges = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        let inside = (60..=80).contains(&x) && (35..=55).contains(&y);
        let rim = x == 60 || x == 80 || y == 35 || y == 55;
        if inside && rim {
            255
        } else {
            0
        }
    });
    fields(SIZE, Some(&edges), None, None, &[])
}

/// A bare wall whose photo is all `grey`.
fn bare_wall(size: (u32, u32), grey: u8) -> RoomFields {
    let none = Gray::new(size.0, size.1);
    RoomFields::compute(&Layers {
        size,
        edges: &none,
        off_wall: &Field::new(size.0, size.1),
        steps: &none,
        unreached: &none,
        features: &[],
        photo: &Rgba::from_fn(size.0, size.1, |_, _| [grey, grey, grey, 255]),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    })
}

/// A quiet frame at full intensity.
fn full() -> Drive<'static> {
    Drive {
        intensity: 1.0,
        dt: FRAME,
        ..Drive::default()
    }
}

/// `frames` frames of `drive`; the last one.
fn after(wind: &mut WindTunnel, f: &RoomFields, drive: &Drive<'_>, frames: usize) -> Rgba {
    let mut out = Rgba::default();
    for _ in 0..frames {
        wind.render(&mut out, f, drive, FRAME);
    }
    out
}

/// The light a pixel puts on the wall, of 255: its brightest channel times its alpha.
fn light_of(px: &[u8]) -> f32 {
    f32::from(px[0].max(px[1]).max(px[2])) * f32::from(px[3]) / 255.0
}

fn brightest(out: &Rgba) -> f32 {
    out.data.chunks_exact(4).map(light_of).fold(0.0, f32::max)
}

#[test]
fn the_same_seed_gives_the_same_smoke_and_another_seed_other_smoke() {
    let f = box_room();
    let run = |seed: u32| after(&mut WindTunnel::new(&f, seed), &f, &full(), 150);
    let one = run(31);
    assert!(lit(&one) > 0 && clear_is_black(&one));
    assert_eq!(one, run(31));
    assert_ne!(one, run(32));
}

#[test]
fn the_air_parts_round_a_thing_fast_past_its_sides_and_slow_behind_it() {
    let f = box_room();
    let air = WindTunnel::new(&f, 1).air;
    assert_eq!((air.cols, air.rows, air.bodies.len()), (160, 90, 1));
    assert!(air.is_solid([70.5, 45.5]), "the inside of the outline too");
    assert!(!air.is_solid([58.5, 45.5]) && !air.is_solid([82.5, 45.5]));
    let wind = |x: f32, y: f32| air.wind_at([x, y], 0.0);
    // The air of the middle half has to go over or under: more than its share goes there.
    for y in [32.5, 58.5] {
        assert!(
            wind(70.5, y)[0] > 1.15,
            "past the side: {:?}",
            wind(70.5, y)
        );
    }
    // In front of it the air slows, and turns up over the top half and down under the bottom.
    assert!(wind(57.5, 45.5)[0] < 0.6, "{:?}", wind(57.5, 45.5));
    assert!(wind(57.5, 37.5)[1] < -0.1, "{:?}", wind(57.5, 37.5));
    assert!(wind(57.5, 53.5)[1] > 0.1, "{:?}", wind(57.5, 53.5));
    let lee = wind(85.5, 45.5);
    assert!(lee[0].hypot(lee[1]) < 0.5, "sheltered: {lee:?}");
    // Far off it is the wind it always was, and with nothing in the way it is everywhere.
    assert!(
        (wind(5.5, 8.5)[0] - 1.0).abs() < 0.2,
        "{:?}",
        wind(5.5, 8.5)
    );
    let bare = WindTunnel::new(&bare_wall(SIZE, 128), 1).air;
    assert_eq!(bare.wind_at([70.5, 45.5], 0.0), [1.0, 0.0]);
}

#[test]
fn eddies_leave_one_side_of_a_thing_and_then_the_other() {
    let f = box_room();
    let air = WindTunnel::new(&f, 1).air;
    let body = air.bodies[0];
    assert_eq!((body.back, body.y, body.size), (81.0, 45.5, 21.0));
    // Straight behind the box: up and down again as each eddy goes by.
    let p = [body.back + 1.5 * body.size, body.y];
    let swings: Vec<f32> = (0..420)
        .map(|gone| air.wind_at(p, f64::from(gone))[1])
        .collect();
    let most = swings.iter().copied().fold(f32::MIN, f32::max);
    let least = swings.iter().copied().fold(f32::MAX, f32::min);
    assert!(most > 0.1 && least < -0.1, "{least} to {most}");
    // Days of wind later they still come, and nothing goes faster than the air may.
    let late = air.wind_at(p, 1.0e7);
    assert!(late[0].hypot(late[1]) <= FASTEST + 1e-3);
    assert!(air
        .flow
        .data
        .iter()
        .all(|v| v[0].hypot(v[1]) <= FASTEST + 1e-3));
}

#[test]
fn smoke_streams_past_the_box_on_both_sides_and_never_over_it() {
    let f = box_room();
    let mut wind = WindTunnel::new(&f, 5);
    let mut out = Rgba::default();
    let (mut over, mut under) = (0, 0);
    for _ in 0..600 {
        wind.render(&mut out, &f, &full(), FRAME);
        for y in 0..SIZE.1 {
            let here = out.get(70, y)[3];
            match y {
                0..35 => over += usize::from(here > 0),
                35..=55 => assert_eq!(here, 0, "on the box at row {y}"),
                _ => under += usize::from(here > 0),
            }
        }
    }
    assert!(over > 0 && under > 0, "{over} over, {under} under");
}

#[test]
fn a_corner_of_the_room_does_not_stop_the_wind_but_a_thing_on_it_still_parts_it() {
    // A line from top to bottom is the room's own corner; a speck is nothing.
    let line = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        if x == 40 || (x, y) == (100, 20) {
            255
        } else {
            0
        }
    });
    let f = fields(SIZE, Some(&line), None, None, &[]);
    let air = WindTunnel::new(&f, 1).air;
    assert!(air.solid.iter().all(|s| !s));
    // A lamp that stands off the wall there is still a thing.
    let lamp = Field::from_fn(SIZE.0, SIZE.1, |x, y| {
        let here = (34..=46).contains(&x) && (40..=55).contains(&y);
        if here {
            1.0
        } else {
            0.0
        }
    });
    let f = fields(SIZE, Some(&line), Some(&lamp), None, &[]);
    let air = WindTunnel::new(&f, 1).air;
    assert!(air.is_solid([40.5, 47.5]) && !air.is_solid([40.5, 10.5]));
    assert_eq!(air.bodies.len(), 1);
}

#[test]
fn it_starts_from_black_with_one_streak_and_the_rest_come_after() {
    let f = bare_wall(SIZE, 128);
    let mut wind = WindTunnel::new(&f, 5);
    let first = after(&mut wind, &f, &full(), 1);
    assert!(
        brightest(&first) <= 1.0,
        "from black: {}",
        brightest(&first)
    );
    // Under two seconds in: one line across a bare wall, a few pixels thick.
    let one = after(&mut wind, &f, &full(), 50);
    let rows: Vec<u32> = (0..SIZE.1)
        .filter(|y| (0..SIZE.0).any(|x| one.get(x, *y)[3] > 0))
        .collect();
    assert!((1..=5).contains(&rows.len()), "{rows:?}");
    let many = after(&mut wind, &f, &full(), 300);
    assert!(lit(&many) > 4 * lit(&one), "{} {}", lit(&many), lit(&one));
    // Less smoke is fewer streaks.
    let thin = Drive {
        intensity: 0.0,
        ..full()
    };
    let little = after(&mut WindTunnel::new(&f, 5), &f, &thin, 351);
    assert!(lit(&little) < lit(&many) / 2);
}

/// What a pixel of `v` (of 255) gives as light, 0 to 1: the sRGB curve.
fn luminance(v: f32) -> f32 {
    let v = v / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// How many times `light` (a pixel's, 0 to 1, frame by frame) rises by a tenth of full light or
/// more after a fall as big (or the start), in the one second it does so most.
fn flashes(light: &[f32]) -> usize {
    let (mut low, mut high) = (light[0], light[0]);
    let mut rising = None;
    let mut rises = Vec::new();
    for (i, &v) in light.iter().enumerate() {
        (low, high) = (low.min(v), high.max(v));
        if rising != Some(true) && v - low >= 0.1 {
            (rising, high) = (Some(true), v);
            rises.push(i);
        } else if rising != Some(false) && high - v >= 0.1 {
            (rising, low) = (Some(false), v);
        }
        match rising {
            Some(true) => low = v,
            Some(false) => high = v,
            None => {}
        }
    }
    let second = |i: &usize| rises.iter().filter(|t| (*i..i + 30).contains(t)).count();
    rises.iter().map(second).max().unwrap_or(0)
}

#[test]
fn nothing_flashes_whatever_the_speed_the_music_and_the_camera_do() {
    let size = (80, 45);
    let f = bare_wall(size, 128);
    let mut wind = WindTunnel::new(&f, 9);
    // The worst a room can do: four times the speed, a hard beat five times a second, a camera
    // that takes the right half of the wall for a person now and then, and flickers, and a tint
    // whose alpha is switched off and on 3.75 times a second for two seconds in every four.
    // That is four rises in a second for light that is not held, or held to 0.45 a second.
    let crowd = Gray::from_fn(size.0, size.1, |x, _| if x >= 40 { 255 } else { 0 });
    let nobody = Gray::new(size.0, size.1);
    let mut series = vec![Vec::new(); (size.0 * size.1) as usize];
    let mut out = Rgba::default();
    for i in 0..480 {
        let beat = if i % 6 == 0 { 1.0 } else { 0.0 };
        let off = i % 120 >= 60 && i % 8 >= 4;
        let drive = Drive {
            dt: 4.0 * FRAME,
            audio: beat,
            raw_beat: beat,
            trigger: beat,
            color: [1.0, 1.0, 1.0, if off { 0.0 } else { 1.0 }],
            people: Some(if i % 60 < 8 && i % 2 == 0 {
                &crowd
            } else {
                &nobody
            }),
            ..full()
        };
        wind.render(&mut out, &f, &drive, FRAME);
        for (s, px) in series.iter_mut().zip(out.data.chunks_exact(4)) {
            s.push(light_of(px));
        }
    }
    // Rounding to 8 bits moves each frame by half a step at most.
    let pace = RATE * FRAME as f32 * 255.0 + 1.0;
    let mut tops = [0.0f32; 2];
    for (i, s) in series.iter().enumerate() {
        let right = i % size.0 as usize >= 40;
        for pair in s.windows(2) {
            assert!(pair[1] - pair[0] <= pace + 0.01, "{pair:?}");
            // Only off a person does light go faster than it comes.
            assert!(right || pair[0] - pair[1] <= pace + 0.01, "{pair:?}");
        }
        assert!(flashes(&s.iter().map(|v| v / 255.0).collect::<Vec<_>>()) <= 3);
        assert!(flashes(&s.iter().map(|v| luminance(*v)).collect::<Vec<_>>()) <= 3);
        // The same smoke, dark, over a white picture: where a tenth of light is the smallest step.
        let over_white: Vec<f32> = s.iter().map(|v| luminance(255.0 - v)).collect();
        assert!(flashes(&over_white) <= 3);
        let top = &mut tops[usize::from(right)];
        *top = s.iter().copied().fold(*top, f32::max);
    }
    assert!(tops[0] > 25.5 && tops[1] > 25.5, "light to flash: {tops:?}");
    // The counter counts: a light that blinks five times a second is told.
    let blink: Vec<f32> = (0..90)
        .map(|i| if i % 6 < 3 { 0.0 } else { 0.35 })
        .collect();
    assert!(flashes(&blink) > 3);
}

#[test]
fn a_tint_and_an_intensity_that_jump_about_never_make_the_picture_jump() {
    let size = (80, 45);
    let f = bare_wall(size, 128);
    let mut wind = WindTunnel::new(&f, 9);
    let tints = [
        [1.0, 1.0, 1.0, 1.0],
        [0.0, 0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 1.0],
    ];
    // What each channel of each pixel puts on the wall.
    let lights = |out: &Rgba| -> Vec<f32> {
        let of = |p: &[u8]| [p[0], p[1], p[2]].map(|c| f32::from(c) * f32::from(p[3]) / 255.0);
        out.data.chunks_exact(4).flat_map(of).collect()
    };
    let mut last = vec![0.0; (size.0 * size.1 * 3) as usize];
    let mut top = 0.0f32;
    // Six jumps a second, as a controller or a message may send them.
    for i in 0..360 {
        let drive = Drive {
            color: tints[i / 5 % 4],
            intensity: if i / 5 % 2 == 0 { 0.0 } else { 1.0 },
            ..full()
        };
        let light = lights(&after(&mut wind, &f, &drive, 1));
        for (now, was) in light.iter().zip(&last) {
            // The colour and the alpha are each rounded to 8 bits: under 0.85 a frame.
            let most = RATE * FRAME as f32 * 255.0 + 1.7;
            assert!((now - was).abs() <= most, "{was} to {now} at {i}");
        }
        top = light.iter().copied().fold(top, f32::max);
        last = light;
    }
    assert!(top > 10.0, "there was light to jump: {top}");
    // Held still, the tint gets there: a whole channel in 1 / 0.15 = 6.7 seconds, 200 frames.
    let red = Drive {
        color: [1.0, 0.0, 0.0, 1.0],
        ..full()
    };
    let out = after(&mut wind, &f, &red, 210);
    assert!(lit(&out) > 0);
    let is_red = |p: &[u8]| p[3] == 0 || p[..3] == [255, 0, 0];
    assert!(out.data.chunks_exact(4).all(is_red));
    // What the tint moves the light by is taken off what the smoke may: both go at once here.
    let was = wind.shown.clone();
    let dark = Drive {
        color: [0.0, 0.0, 0.0, 0.0],
        ..full()
    };
    after(&mut wind, &f, &dark, 1);
    let left = (RATE - PEAK * TINT_RATE) * FRAME as f32;
    let most = was.iter().zip(&wind.shown).map(|(a, b)| a - b);
    let most = most.fold(0.0, f32::max);
    assert!((most - left).abs() < 1e-5, "{most} of {left}");
}

#[test]
fn half_a_share_is_half_the_light_and_half_the_pace() {
    let f = bare_wall((80, 45), 128);
    let mut wind = WindTunnel::new(&f, 9);
    wind.set_share(0.5);
    let mut whole = WindTunnel::new(&f, 9);
    let mut last = vec![0.0; 80 * 45];
    let mut top = 0.0f32;
    for _ in 0..300 {
        let out = after(&mut wind, &f, &full(), 1);
        let all = after(&mut whole, &f, &full(), 1);
        let pixels = out.data.chunks_exact(4).zip(all.data.chunks_exact(4));
        for (was, (px, one)) in last.iter_mut().zip(pixels) {
            let now = light_of(px);
            // Rounding is half a step of this one and a quarter of the other's half; light too
            // faint to draw is another half.
            assert!(now <= 0.5 * light_of(one) + 1.5, "{now}");
            assert!((now - *was).abs() <= 0.5 * RATE * FRAME as f32 * 255.0 + 1.01);
            *was = now;
            top = top.max(now);
        }
    }
    assert!(top > 10.0 && top <= 0.5 * PEAK * 255.0 + 1.0, "{top}");
}

#[test]
fn it_is_never_near_white_and_dimmer_on_a_pale_wall() {
    // A white tint and as much of everything as there is, for twenty seconds.
    let loud = Drive {
        audio: 1.0,
        ..full()
    };
    let top = |grey: u8| {
        let f = bare_wall((160, 90), grey);
        let mut wind = WindTunnel::new(&f, 3);
        let mut out = Rgba::default();
        (0..600)
            .map(|_| {
                wind.render(&mut out, &f, &loud, FRAME);
                brightest(&out)
            })
            .fold(0.0, f32::max)
    };
    let (grey, pale) = (top(128), top(255));
    assert!(grey > 60.0 && grey <= PEAK * 255.0 + 1.0, "{grey}");
    assert!(pale > 20.0 && pale <= PEAK * 127.5 + 1.0, "{pale}");
}

#[test]
fn people_and_clutter_stay_dark_and_an_empty_room_is_as_calm_as_no_camera() {
    let f = bare_wall(SIZE, 128);
    let nobody = Gray::new(SIZE.0, SIZE.1);
    let seen = Drive {
        people: Some(&nobody),
        ..full()
    };
    let mut wind = WindTunnel::new(&f, 5);
    let empty = after(&mut wind, &f, &seen, 240);
    assert_eq!(empty, after(&mut WindTunnel::new(&f, 5), &f, &full(), 240));
    // Somebody comes in: a quarter of a second on nothing lights them, and nothing new comes.
    let spot = |x: u32, y: u32| (70..=95).contains(&x) && (20..=70).contains(&y);
    let person = Gray::from_fn(SIZE.0, SIZE.1, |x, y| if spot(x, y) { 255 } else { 0 });
    let on_them = |out: &Rgba| {
        (0..SIZE.1)
            .flat_map(|y| (0..SIZE.0).map(move |x| (x, y)))
            .filter(|&(x, y)| spot(x, y) && out.get(x, y)[3] > 0)
            .count()
    };
    assert!(on_them(&empty) > 0, "smoke where they will stand");
    let stood = Drive {
        people: Some(&person),
        ..full()
    };
    let around = after(&mut wind, &f, &stood, 8);
    assert_eq!(on_them(&around), 0);
    assert!(lit(&around) > 0, "the smoke goes on round them");
    // A mask that loses them for half a second does not light them; when they have gone the
    // smoke comes back.
    for _ in 0..15 {
        assert_eq!(on_them(&after(&mut wind, &f, &seen, 1)), 0);
    }
    assert!(on_them(&after(&mut wind, &f, &seen, 240)) > 0);

    // What the scan marked to keep dark is a thing in the wind, and dark.
    let shelf = [feature(FeatureKind::Clutter, 0.4, 0.4, 0.6, 0.6)];
    let f = fields(SIZE, None, None, None, &shelf);
    let mut wind = WindTunnel::new(&f, 5);
    assert!(wind.air.is_solid([80.5, 45.5]));
    let out = after(&mut wind, &f, &full(), 600);
    assert!(lit(&out) > 0);
    for y in 40..50 {
        for x in 70..90 {
            assert_eq!(out.get(x, y), [0; 4], "{x}, {y}");
        }
    }
}

#[test]
fn a_press_and_the_music_blow_harder_and_speed_0_holds_the_wind() {
    let f = bare_wall(SIZE, 128);
    let blown = |hit: f32, audio: f32| {
        let mut wind = WindTunnel::new(&f, 5);
        after(&mut wind, &f, &full(), 30);
        let press = Drive {
            raw_beat: hit,
            ..full()
        };
        after(&mut wind, &f, &press, 1);
        let on = Drive { audio, ..full() };
        after(&mut wind, &f, &on, 60);
        wind.gone
    };
    let calm = blown(0.0, 0.0);
    assert!(blown(CALLED, 0.0) > calm * 1.2, "a gust");
    assert!(blown(0.0, 0.6) > calm * 1.05, "the music leans on it");
    assert_eq!(blown(1.0, 0.0), calm, "one beat is no gust by itself");

    let mut wind = WindTunnel::new(&f, 5);
    after(&mut wind, &f, &full(), 120);
    let gone = wind.gone;
    let still = Drive { dt: 0.0, ..full() };
    let one = after(&mut wind, &f, &still, 90);
    assert_eq!(one, after(&mut wind, &f, &still, 30));
    assert_eq!(wind.gone, gone);
    // A clock that is no number does nothing worse.
    let odd = Drive {
        dt: f64::NAN,
        ..full()
    };
    let mut out = Rgba::default();
    wind.render(&mut out, &f, &odd, f64::NAN);
    assert_eq!(out, one);
}

#[test]
fn a_frame_with_nothing_in_it_is_drawn_without_a_word() {
    let none = RoomFields::default();
    let out = after(&mut WindTunnel::new(&none, 1), &none, &full(), 90);
    assert!(out.data.is_empty());
}

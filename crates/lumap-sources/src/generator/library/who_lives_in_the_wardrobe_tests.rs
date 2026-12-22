//! Who lives in the wardrobe: which lamps burn at which hour, that nobody is lit who is not
//! home, what the music does, and that nothing in it flashes or jumps.

use super::super::super::helpers::{render_tuned, Tuning};
use super::super::super::{render_sized, GeneratorSource};
use super::*;
use crate::{FrameSource, SongPlace};
use lumap_core::project::{GeneratorKind, SourceKind};

const KIND: GeneratorKind = GeneratorKind::WhoLivesInTheWardrobe;
const WHITE: [f32; 4] = [1.0; 4];
/// A door, a square panel and a wide front, as the show draws them.
const SHAPES: [(u32, u32); 3] = [(181, 362), (256, 256), (362, 181)];
/// Music with its tempo known, on the beat.
const SONG: AudioPulse = AudioPulse {
    env: 0.7,
    bass: 0.6,
    beat_phase: 0.0,
    beat_hit: 1.0,
};

fn at(hour: f64) -> ShowHour {
    ShowHour::UNTOLD.with_seconds(hour * 3600.0)
}

fn house(t: f64, (w, h): (u32, u32), hour: f64, pulse: AudioPulse) -> Frame {
    draw(t, Canvas::new(w, h), WHITE, pulse, Some(at(hour)))
}

fn rooms(c: &Canvas) -> usize {
    let (across, up) = grid(c);
    across * up
}

/// The brightest part of each pixel inside room `n`, two pixels clear of its walls.
fn inside(f: &Frame, n: usize) -> Vec<u8> {
    let c = Canvas::new(f.width, f.height);
    let room = cell(&c, n);
    let mut found = Vec::new();
    for y in 0..f.height {
        for x in 0..f.width {
            let (u, v) = c.uv(x, y);
            let (sx, sy) = c.sq(u, v);
            let up = room.floor - sy;
            let in_from_walls = (0.5 * room.wide - (sx - room.x).abs()).min(up.min(room.high - up));
            if in_from_walls > 2.0 * c.px {
                let p = f.pixel(i64::from(x), i64::from(y));
                found.push(p[0].max(p[1]).max(p[2]));
            }
        }
    }
    assert!(!found.is_empty(), "room {n} has an inside");
    found
}

/// The pixel at a point of room `n`, in the room's own units with `down` from its ceiling.
fn under_the_ceiling(f: &Frame, n: usize, across: f64, down: f64) -> [u8; 4] {
    let c = Canvas::new(f.width, f.height);
    let room = cell(&c, n);
    let x = room.x + room.flip * across * room.scale;
    let y = room.floor - room.high + down * room.scale;
    f.pixel(
        ((x / c.ax + 0.5) * f64::from(f.width)) as i64,
        ((y / c.ay + 0.5) * f64::from(f.height)) as i64,
    )
}

/// The mean change of a pixel's red, green or blue between two pictures, in 8-bit steps.
fn apart(a: &Frame, b: &Frame) -> f64 {
    let sum: u64 = a
        .rgba
        .iter()
        .zip(&b.rgba)
        .map(|(p, q)| u64::from(p.abs_diff(*q)))
        .sum();
    sum as f64 / (f64::from(a.width * a.height) * 3.0)
}

#[test]
fn eight_in_the_morning_eight_at_night_and_three_are_plainly_different() {
    let lamps = |hour: f64| -> Vec<bool> {
        let f = house(1.0, SHAPES[0], hour, AudioPulse::QUIET);
        (0..4)
            .map(|n| inside(&f, n).into_iter().max().unwrap() > 90)
            .collect()
    };
    // The parlour, the kitchen, the bath and the bedroom of a door, from the floor up.
    assert_eq!(lamps(8.0), [false, true, true, false]);
    assert_eq!(lamps(20.0), [true, true, false, true]);
    assert_eq!(lamps(3.0), [false, false, false, true]);
    for size in SHAPES {
        let [morning, evening, night] =
            [8.0, 20.0, 3.0].map(|h| house(1.0, size, h, AudioPulse::QUIET));
        for (a, b) in [(&morning, &evening), (&evening, &night), (&night, &morning)] {
            let change = apart(a, b);
            assert!(change > 8.0, "{size:?}: {change:.1}");
        }
    }
}

#[test]
fn an_empty_room_is_never_lit_and_a_lit_one_has_somebody_in_it() {
    for size in SHAPES {
        let c = Canvas::new(size.0, size.1);
        for half_hour in 0..48 {
            let hour = f64::from(half_hour) / 2.0;
            for pulse in [AudioPulse::QUIET, SONG] {
                let f = house(5.3, size, hour, pulse);
                let mut home = 0;
                for n in 0..rooms(&c) {
                    let on = lamp(n, hour * 3600.0);
                    let seen = inside(&f, n);
                    let (dark, bright) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
                    if on == 0.0 {
                        assert_eq!(*bright, 0, "room {n} of {size:?} at {hour} h is empty");
                    } else {
                        assert_eq!(on, 1.0, "no lamp is half way on the half hour");
                        // Nothing but a person is as dark as this in a lit room.
                        assert!(*dark < 20, "room {n} of {size:?} at {hour} h: {dark}");
                        assert!(*bright > 90, "room {n} of {size:?} at {hour} h: {bright}");
                        home += 1;
                    }
                }
                assert!(home > 0, "somebody is up at {hour} h in {size:?}");
            }
        }
    }
}

#[test]
fn at_three_one_window_is_lit_and_the_cat_walks_the_roof() {
    for n in 0..10 {
        let on = lamp(n, 3.0 * 3600.0);
        assert_eq!(on, if n == 3 { 1.0 } else { 0.0 }, "room {n}");
    }
    for size in SHAPES {
        let short = f64::from(size.0.min(size.1));
        let sky = (ROOF * short) as u32 - 2;
        let on_the_roof = |t: f64, hour: f64| -> Vec<u32> {
            let f = house(t, size, hour, AudioPulse::QUIET);
            (0..size.0)
                .filter(|&x| (0..sky).any(|y| f.pixel(i64::from(x), i64::from(y))[0] > 40))
                .collect()
        };
        assert!(on_the_roof(8.0, 20.0).is_empty(), "no cat in the evening");
        let (early, late) = (on_the_roof(5.0, 3.0), on_the_roof(11.0, 3.0));
        assert!(!early.is_empty() && !late.is_empty(), "{size:?}");
        assert!(early[0] < late[0], "{size:?}: it walks to the right");
        assert!(on_the_roof(0.0, 3.0).is_empty(), "it comes in from outside");
    }
}

#[test]
fn a_lamp_takes_half_a_second_and_no_two_change_together() {
    let mut changes = Vec::new();
    for n in 0..10 {
        let late = later(n);
        for &(on, off) in hours(n) {
            changes.extend([(on + late) * 3600.0, (off + late) * 3600.0]);
            let on = (on + late) * 3600.0;
            assert_eq!(lamp(n, on), 0.0, "room {n}");
            assert!((lamp(n, on + 0.5 * FADE) - 0.5).abs() < 1e-6, "room {n}");
            assert!(lamp(n, on + FADE) > 1.0 - 1e-6, "room {n}");
        }
        // Sixty pictures a second across every change so far: never a cut.
        for change in &changes {
            let mut last = lamp(n, change - 1.0);
            for i in 1..=120 {
                let now = lamp(n, change - 1.0 + f64::from(i) / 60.0);
                assert!((now - last).abs() < 0.06, "room {n} at {change}");
                last = now;
            }
        }
    }
    changes.sort_by(f64::total_cmp);
    for pair in changes.windows(2) {
        assert!(pair[1] - pair[0] > 60.0, "{pair:?}");
    }
}

#[test]
fn the_floors_bob_to_the_music_and_the_man_downstairs_bangs_on_every_fourth_beat() {
    let size = SHAPES[0];
    let between_beats = AudioPulse {
        beat_phase: 0.5,
        beat_hit: 0.0,
        ..SONG
    };
    let (beat, off) = (
        house(1.0, size, 20.0, SONG),
        house(1.0, size, 20.0, between_beats),
    );
    assert_ne!(inside(&beat, 1), inside(&off, 1), "the cook dances");
    assert_ne!(inside(&beat, 3), inside(&off, 3), "so does the reader");
    assert_eq!(inside(&beat, 0), inside(&off, 0), "he does not");
    // Two beats a second: the fourth of each bar is one and a half seconds in.
    for beats in 0..8 {
        let f = house(f64::from(beats) / 2.0, size, 20.0, SONG);
        let ceiling = under_the_ceiling(&f, 0, 0.1, 0.02)[0];
        if beats % 4 == 3 {
            assert!(ceiling < 30, "the broom is on the ceiling: {ceiling}");
        } else {
            assert!(ceiling > 50, "beat {beats}: {ceiling}");
        }
    }
    // Without music he sits and reads.
    let still = house(1.5, size, 20.0, AudioPulse::QUIET);
    assert!(under_the_ceiling(&still, 0, 0.1, 0.02)[0] > 50);
}

/// How much light each of eight by eight places of a picture gives, 0 to 1 (WCAG's relative
/// luminance).
fn places(f: &Frame) -> Vec<f64> {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let mut lit = vec![(0.0, 0.0); 64];
    for y in 0..f.height {
        for x in 0..f.width {
            let p = f.pixel(i64::from(x), i64::from(y));
            let place = &mut lit[(y * 8 / f.height * 8 + x * 8 / f.width) as usize];
            place.0 += 0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2]);
            place.1 += 1.0;
        }
    }
    lit.into_iter().map(|(sum, count)| sum / count).collect()
}

/// The most times any place of the pictures `draw` gives (sixty a second, for `seconds`)
/// comes up by a tenth of full light in one second.
fn most_rises(seconds: usize, mut draw: impl FnMut(usize) -> Vec<f64>) -> usize {
    let pictures: Vec<Vec<f64>> = (0..seconds * 60).map(&mut draw).collect();
    (0..64)
        .map(|place| {
            let (mut low, mut high, mut rising) = (f64::MAX, 0.0_f64, false);
            let mut rises = Vec::new();
            for (i, picture) in pictures.iter().enumerate() {
                let v = picture[place];
                if rising {
                    high = high.max(v);
                    if high - v >= 0.1 {
                        (rising, low) = (false, v);
                    }
                } else {
                    low = low.min(v);
                    if v - low >= 0.1 {
                        (rising, high) = (true, v);
                        rises.push(i);
                    }
                }
            }
            rises
                .iter()
                .map(|&from| {
                    rises
                        .iter()
                        .filter(|r| (from..from + 60).contains(r))
                        .count()
                })
                .max()
                .unwrap_or(0)
        })
        .max()
        .unwrap()
}

/// The look as the show runs it, at a third of a shape's size.
fn running(speed: f32, (w, h): (u32, u32)) -> GeneratorSource {
    let mut g = GeneratorSource::new(KIND, speed, WHITE);
    g.size = (w / 3, h / 3);
    g
}

#[test]
fn no_place_ever_gives_a_tenth_of_full_light_so_none_can_flash() {
    // The shapes a surface can have, from four times as tall to four times as wide, and the two
    // where the most lamplight falls in one place.
    let sizes = [(128, 512), (205, 319), (224, 287), (512, 128)];
    for size in SHAPES.into_iter().chain(sizes) {
        let mut most = 0.0_f64;
        for half_hour in 0..48 {
            let f = house(5.3, size, f64::from(half_hour) / 2.0, AudioPulse::QUIET);
            most = places(&f).into_iter().fold(most, f64::max);
            // One pixel at a time only the lamps give that much: 89 of 255 is a tenth of full
            // light, and nobody ever passes in front of a lamp.
            let over = f.rgba.chunks_exact(4).filter(|p| p[1] > 89).count();
            let share = over as f64 / f64::from(f.width * f.height);
            assert!(share < 0.005, "{size:?} at {half_hour}: {share}");
        }
        assert!(most < 0.1, "{size:?}: {most:.3}");
        assert!(most > 0.03, "{size:?} is seen at all: {most:.3}");
    }
}

#[test]
fn nowhere_does_it_brighten_by_a_tenth_at_any_speed_or_to_any_music() {
    for size in SHAPES {
        for speed in [1.0, 10.0] {
            let mut g = running(speed, size);
            let n = most_rises(4, |i| places(&g.frame(i as f64 / 60.0).unwrap()));
            assert_eq!(n, 0, "at speed {speed}, {size:?}");
            // Held on a fast song, and at a cycle far shorter than it should be asked for.
            let mut g = running(speed, size)
                .with_audio_reactive(true)
                .with_beats_per_cycle(Some(1.0));
            let n = most_rises(4, |i| {
                let beats = i as f64 / 60.0 * 3.0;
                g.set_song_place(Some(SongPlace { beats, bpm: 180.0 }));
                g.set_audio_pulse(AudioPulse {
                    beat_phase: beats.fract() as f32,
                    beat_hit: (-9.0 * beats.fract() / 3.0).exp() as f32,
                    ..SONG
                });
                places(&g.frame(i as f64 / 60.0).unwrap())
            });
            assert_eq!(n, 0, "to music at speed {speed}, {size:?}");
            // And music that comes and goes from one picture to the next.
            let mut g = running(speed, size).with_audio_reactive(true);
            let n = most_rises(2, |i| {
                g.set_audio_pulse(match i % 3 {
                    0 => AudioPulse::QUIET,
                    1 => SONG,
                    _ => AudioPulse {
                        bass: 1.0,
                        beat_phase: 0.5,
                        ..SONG
                    },
                });
                places(&g.frame(i as f64 / 60.0).unwrap())
            });
            assert_eq!(n, 0, "to broken music at speed {speed}, {size:?}");
        }
    }
    // The count does see a lamp that blinks.
    let blinks = most_rises(1, |i| vec![if i % 12 < 6 { 0.0 } else { 0.3 }; 64]);
    assert_eq!(blinks, 5);
}

#[test]
fn dragging_the_time_of_day_or_setting_the_clock_is_no_flash() {
    for size in SHAPES {
        let mut g = running(1.0, size);
        let n = most_rises(3, |i| {
            // Ten minutes into the show: twenty steps up in a second, twenty back down, and
            // then a clock that is told another hour twenty times a second.
            let step = i / 3;
            let dial = Some(match step {
                0..20 => step as f32 / 19.0,
                20..40 => (39 - step) as f32 / 19.0,
                _ => 0.0,
            });
            g.set_hour(Some(at(if step % 2 == 0 { 20.0 } else { 3.0 })));
            FrameSource::configure(
                &mut g,
                &SourceKind::Generator {
                    pattern: KIND,
                    speed: 1.0,
                    color: WHITE,
                    audio_reactive: false,
                    beats_per_cycle: None,
                    dial,
                    restart_token: 0,
                },
            );
            places(&g.frame(600.0 + i as f64 / 60.0).unwrap())
        });
        assert_eq!(n, 0, "{size:?}");
    }
}

#[test]
fn no_part_is_white_and_only_the_lamps_come_near() {
    for size in SHAPES {
        for hour in [3.0, 8.0, 12.0, 20.0, 22.0] {
            for pulse in [AudioPulse::QUIET, SONG] {
                let f = house(1.5, size, hour, pulse);
                let pixels = || f.rgba.chunks_exact(4).map(|p| p[0].max(p[1]).max(p[2]));
                assert!(pixels().max().unwrap() <= 180, "{size:?} at {hour} h");
                let bright = pixels().filter(|&p| p > 100).count();
                let share = bright as f64 / f64::from(f.width * f.height);
                assert!(share < 0.01, "{size:?} at {hour} h: {share}");
            }
        }
    }
}

#[test]
fn a_round_ends_where_it_began() {
    for size in SHAPES {
        for (hour, pulse) in [(20.0, SONG), (3.0, AudioPulse::QUIET)] {
            for t in [0.0, 1.5, 7.3] {
                let (a, b) = (
                    house(t, size, hour, pulse),
                    house(t + ROUND, size, hour, pulse),
                );
                // A step of rounding on a dithered pixel, no more.
                let most = a.rgba.iter().zip(&b.rgba).map(|(p, q)| p.abs_diff(*q));
                assert!(most.max().unwrap() <= 1, "{size:?} at {t} s");
            }
        }
    }
    assert_eq!(KIND.cycle(), Some((ROUND, 32.0)));
}

#[test]
fn the_dial_holds_an_hour_at_its_start_it_follows_the_clock_and_untold_it_is_evening() {
    let told = |dial: Option<f32>, hour: Option<f64>| {
        let set = Tuning {
            dial,
            hour: hour.map(at),
        };
        render_tuned(KIND, 3.0, WHITE, 96, 160, AudioPulse::QUIET, set)
    };
    let eight = KIND.dial().unwrap().at(8.0);
    assert_eq!(told(Some(eight), None), told(None, Some(8.0)));
    assert_eq!(told(Some(eight), Some(20.0)), told(None, Some(8.0)));
    assert_eq!(told(Some(0.0), Some(8.0)), told(None, Some(8.0)));
    assert_ne!(told(None, Some(8.0)), told(None, Some(20.0)));
    let untold = render_sized(KIND, 3.0, WHITE, 96, 160);
    assert_eq!(untold, told(None, Some(EVENING)));
    assert_eq!(untold, told(Some(0.0), None));
    // And the running look hears the show's clock.
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE);
    g.set_hour(Some(at(8.0)));
    let (w, h) = g.size();
    let morning = house(3.0, (w, h), 8.0, AudioPulse::QUIET);
    assert_eq!(*g.frame(3.0).unwrap(), morning);
}

#[test]
fn a_front_of_any_shape_has_ten_rooms_at_most_and_people_big_enough_to_read() {
    for (size, count) in SHAPES.into_iter().zip([4, 4, 10]) {
        let c = Canvas::new(size.0, size.1);
        assert_eq!(rooms(&c), count, "{size:?}");
        for n in 0..count {
            // From the top of the cook's head to the floor, in pixels of the picture.
            let tall = (COOKS[0].1 + 0.045) * cell(&c, n).scale / c.px;
            assert!(tall >= 25.0, "{size:?}: {tall:.0} pixels");
        }
    }
    for (w, h) in [(2, 2), (3, 200), (200, 3), (40, 90), (90, 40), (64, 64)] {
        let f = house(2.0, (w, h), 20.0, SONG);
        assert_eq!((f.width, f.height), (w, h));
        assert!(f.is_consistent());
        assert_eq!(f, house(2.0, (w, h), 20.0, SONG), "the same every time");
    }
}

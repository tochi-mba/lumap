#![allow(clippy::range_plus_one)]
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::room_fx::wonder_kit::fixture::{lit, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn the_thunderstorm_reads_the_room() {
    reads_the_room(Thunderstorm::new, 20);
}

/// A storm on `fields` struck by a trigger, then `frames` frames of a twentieth of a second
/// from the one its lightning falls in.
fn struck(fields: &RoomFields, seed: u32, frames: u32) -> (Thunderstorm, Rgba) {
    let mut storm = Thunderstorm::new(fields, seed);
    let mut out = Rgba::default();
    let step = |trigger: f32| Drive {
        trigger,
        dt: 0.05,
        ..Drive::default()
    };
    storm.render(&mut out, fields, &step(0.0));
    storm.render(&mut out, fields, &step(1.0));
    for _ in 0..FRAMES + 1 {
        if !storm.striking() {
            storm.render(&mut out, fields, &step(0.0));
        }
    }
    for _ in 0..frames {
        storm.render(&mut out, fields, &step(0.0));
    }
    (storm, out)
}

#[test]
fn the_flash_runs_from_the_front_of_the_room_to_the_back() {
    let f = room(0);
    // A twentieth of a second in: the box (standing off the wall) is lit, the bare wall below
    // the clouds hardly.
    let (storm, early) = struck(&f, 3, 1);
    assert!(storm.striking());
    let bright = |out: &Rgba, xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| -> u32 {
        let n = xs.len() as u32 * ys.len() as u32;
        let all = xs.flat_map(|x| ys.clone().map(move |y| (x, y)));
        all.map(|(x, y)| u32::from(out.get(x, y)[3])).sum::<u32>() / n
    };
    let front = bright(&early, 108..122, 48..62);
    let wall = |out: &Rgba| bright(out, 84..96, 44..60);
    assert!(front > 2 * wall(&early), "{front} and {}", wall(&early));
    // Three tenths of a second in, the flash has reached the wall.
    let (_, late) = struck(&f, 3, 6);
    assert!(wall(&late) > 2 * wall(&early).max(1));
}

#[test]
fn the_box_throws_a_hard_shadow_across_the_wall() {
    let f = room(0);
    for seed in [1, 2, 3, 4] {
        // The flash has reached the wall either side of the box.
        let (_, out) = struck(&f, seed, 6);
        let sum = |xs: std::ops::Range<u32>| -> u32 {
            xs.flat_map(|x| (45..69).map(move |y| (x, y)))
                .map(|(x, y)| u32::from(out.get(x, y)[3]))
                .sum()
        };
        let (left, right) = (sum(90..99), sum(131..140));
        let (hi, lo) = (left.max(right), left.min(right).max(1));
        assert!(
            hi * 4 > lo * 5,
            "seed {seed}: {left} left of it, {right} right of it"
        );
    }
}

#[test]
fn the_edges_stay_burnt_in_violet_and_then_the_room_goes_dark() {
    let f = room(1);
    let (storm, out) = struck(&f, 2, 30);
    assert!(storm.striking());
    // The shelf's line (row 66, x 80 to 149): violet, more blue than red.
    let px = out.get(100, 66);
    assert!(px[3] > 30, "{px:?}");
    assert!(px[2] > px[0], "{px:?}");
    // After the strike only moonlight is left on the edges.
    let (storm, out) = struck(&f, 2, 100);
    assert!(!storm.striking());
    assert!(out.get(100, 66)[3] < px[3], "the violet has gone");
    assert!(lit(&out) > 0);
}

/// Controllers at these places, numbered in order, one of them (if any) just pulled.
fn lamps(at: &[[f32; 2]], pulled: Option<usize>) -> Lamps {
    at.iter()
        .enumerate()
        .map(|(i, pos)| Lamp {
            number: i as u8,
            pos: *pos,
            rgb: [1.0, 0.0, 0.0],
            trigger: if pulled == Some(i) { 1.0 } else { 0.0 },
            ..Lamp::default()
        })
        .collect()
}

#[test]
fn lightning_strikes_the_controllers_one_after_another() {
    let f = room(0);
    let at = [[60.0, 60.0], [20.0, 70.0]];
    let mut storm = Thunderstorm::new(&f, 3);
    let mut out = Rgba::default();
    let mut hits = Vec::new();
    // Two strikes, each set off by a trigger nobody has located.
    for trigger in [0.0, 1.0, 0.0, 1.0] {
        let drive = |trigger: f32| Drive {
            trigger,
            lamps: lamps(&at, None),
            dt: 0.05,
            ..Drive::default()
        };
        storm.render(&mut out, &f, &drive(trigger));
        if trigger > 0.5 {
            for _ in 0..FRAMES + 1 {
                if !storm.striking() {
                    storm.render(&mut out, &f, &drive(0.0));
                }
            }
            hits.push(storm.strike.unwrap().target.hit);
            // The bolt comes down on it: lit just above the controller.
            let p = hits[hits.len() - 1];
            let above = (p[0] as u32 - 4..p[0] as u32 + 4).any(|x| out.get(x, 50)[3] > 60);
            assert!(above, "a bolt above {p:?}");
            // Until the storm is quiet again.
            for _ in 0..100 {
                if storm.striking() {
                    storm.render(&mut out, &f, &drive(0.0));
                }
            }
            assert!(!storm.striking());
        }
    }
    assert_eq!(hits, at);
    // One whose trigger was just pulled is struck before its turn.
    let pulled = Drive {
        trigger: 1.0,
        lamps: lamps(&at, Some(1)),
        dt: 0.05,
        ..Drive::default()
    };
    storm.render(&mut out, &f, &pulled);
    assert_eq!(storm.coming.unwrap().target.hit, at[1]);
}

/// The real seconds at which the whole picture flashed over `seconds` at `speed`, with every
/// trigger pulled as fast as it can be and loud music.
fn flashes(speed: f32, frame: f32, seconds: f32) -> Vec<f32> {
    let f = room(0);
    let mut storm = Thunderstorm::new(&f, 9);
    let mut out = Rgba::default();
    let mut at = Vec::new();
    let mut now = 0.0;
    let mut i = 0u32;
    while now < seconds {
        let drive = Drive {
            trigger: if i.is_multiple_of(2) { 1.0 } else { 0.0 },
            audio: if i % 4 < 2 { 1.0 } else { 0.0 },
            dt: f64::from(frame * speed),
            ..Drive::default()
        };
        let before = storm.flashes();
        storm.real_time(frame);
        storm.render(&mut out, &f, &drive);
        now += frame;
        if storm.flashes() > before {
            assert_eq!(storm.flashes(), before + 1);
            at.push(now);
        }
        i += 1;
    }
    at
}

#[test]
fn whatever_the_speed_whole_picture_flashes_keep_to_the_safe_limit() {
    for speed in [0.5, 1.0, 4.0, 20.0] {
        let at = flashes(speed, 1.0 / 30.0, 40.0);
        assert!(at.len() >= 2, "it does strike at speed {speed}: {at:?}");
        for pair in at.windows(2) {
            assert!(pair[1] - pair[0] >= 0.5, "speed {speed}: {pair:?}");
        }
        for first in &at {
            let within = at.iter().filter(|t| (*first..first + 1.0).contains(*t));
            assert!(within.count() <= 3, "speed {speed}: {at:?}");
        }
    }
}

#[test]
fn it_strikes_by_itself_and_it_rains_on_the_real_things_between() {
    let f = room(0);
    let mut storm = Thunderstorm::new(&f, 4);
    assert!(storm.rain.drips() > 3, "the shelf drips");
    let mut out = Rgba::default();
    let mut strikes = 0;
    let mut was = false;
    for _ in 0..1000 {
        let drive = Drive {
            dt: 0.1,
            ..Drive::default()
        };
        storm.render(&mut out, &f, &drive);
        strikes += u32::from(storm.striking() && !was);
        was = storm.striking();
        assert!(lit(&out) > 100, "never just black");
    }
    assert!((3..=9).contains(&strikes), "{strikes} in a hundred seconds");
}

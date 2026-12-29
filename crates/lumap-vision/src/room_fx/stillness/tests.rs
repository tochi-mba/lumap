#![allow(clippy::unwrap_used)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::{Lamp, Lamps};

const SIZE: (u32, u32) = (240, 135);
const FRAME: f32 = 1.0 / 30.0;

/// A room with a shelf over most of its width and an upright edge.
fn room() -> RoomFields {
    let edges = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (y == 90 && (30..210).contains(&x)) || (x == 60 && y > 20) {
            255
        } else {
            0
        }
    });
    let shelf = feature(FeatureKind::Ledge, 0.125, 88.0 / 135.0, 0.875, 92.0 / 135.0);
    fields(SIZE, Some(&edges), None, None, &[shelf])
}

/// Somebody standing with their left side at `x`, one arm out `arm` pixels.
fn person(x: u32, arm: u32) -> Gray {
    Gray::from_fn(SIZE.0, SIZE.1, |px, py| {
        let body = (x..x + 24).contains(&px) && py > 45;
        let out = (x + 24..x + 24 + arm).contains(&px) && (55..64).contains(&py);
        if body || out {
            255
        } else {
            0
        }
    })
}

/// The effect, and what a test drives it with.
struct Room {
    fields: RoomFields,
    fx: Stillness,
    out: Rgba,
}

impl Room {
    fn new(fields: RoomFields) -> Self {
        Self {
            fx: Stillness::new(&fields, 5),
            fields,
            out: Rgba::default(),
        }
    }

    fn drive<'a>(&'a self, people: &'a Gray) -> Drive<'a> {
        Drive::quiet(&self.fields, people, 0.75)
    }

    /// `frames` frames with `people` in the light, the camera as `sight`, `more` set.
    fn run(&mut self, people: &Gray, sight: Sight, frames: u32, more: impl Fn(&mut Drive<'_>)) {
        for _ in 0..frames {
            let mut drive = Drive::quiet(&self.fields, people, 0.75);
            more(&mut drive);
            self.fx.step(&drive, sight, FRAME, FRAME);
        }
    }

    fn picture(&mut self) -> &Rgba {
        let nobody = Gray::new(0, 0);
        let drive = Drive::quiet(&self.fields, &nobody, 0.75);
        self.fx.render(&mut self.out, [1.0, 0.5, 0.66, 1.0], &drive);
        &self.out
    }

    /// How many flowers are within `reach` pixels of `at`.
    fn near(&self, at: [f32; 2], reach: f32) -> usize {
        let far = |f: &&Flower| (f.at[0] - at[0]).hypot(f.at[1] - at[1]) < reach;
        self.fx.garden.flowers.iter().filter(far).count()
    }
}

#[test]
fn holding_still_grows_a_garden_and_a_wave_scatters_it_from_the_hand() {
    let mut room = Room::new(room());
    let still = person(100, 0);
    room.run(&still, Sight::Live, 90, |_| {});
    let early = room.fx.flowers();
    assert!(early >= 4, "three seconds are rewarded: {early}");
    // Breathing for as long again and more: a pixel each way.
    for i in 0..500u32 {
        let breath = person(100 - (i / 25) % 2, 0);
        room.run(&breath, Sight::Live, 1, |_| {});
    }
    let late = room.fx.flowers();
    assert!(late > early * 2 && late > 40, "{early}, then {late}");
    assert_eq!(room.fx.petals(), 0, "breathing scatters nothing");
    // They grow round the person and not on them.
    assert_eq!(room.near([112.0, 90.0], 8.0), 0);
    // An arm goes up: what it passes goes, and what is far away stays.
    let by_the_hand = room.near([140.0, 60.0], 22.0);
    let waving = person(100, 40);
    room.run(&waving, Sight::Live, 12, |_| {});
    assert!(by_the_hand > 2, "{by_the_hand}");
    assert!(room.near([140.0, 60.0], 22.0) * 2 < by_the_hand);
    assert!(room.fx.petals() > 10, "{}", room.fx.petals());
}

#[test]
fn petals_come_to_rest_on_the_real_shelf_and_fade() {
    let mut room = Room::new(room());
    room.run(&person(100, 0), Sight::Live, 400, |_| {});
    room.run(&person(100, 60), Sight::Live, 10, |_| {});
    let nobody = Gray::new(SIZE.0, SIZE.1);
    let mut lain = 0;
    for _ in 0..150 {
        room.run(&nobody, Sight::Live, 1, |_| {});
        let lying = room.fx.garden.petals.iter().filter(|p| p.lies.is_some());
        for p in lying {
            lain += 1;
            assert!((86.0..=90.0).contains(&p.at[1]), "on the shelf: {:?}", p.at);
        }
    }
    assert!(lain > 20, "{lain}");
}

#[test]
fn a_frozen_camera_is_not_somebody_still() {
    let mut room = Room::new(room());
    let still = person(100, 0);
    room.run(&still, Sight::Live, 150, |_| {});
    let (then, open) = (room.fx.flowers(), |r: &Room| {
        r.fx.garden.flowers.iter().map(|f| f.open).sum::<f32>()
    });
    let was = open(&room);
    room.run(&still, Sight::Frozen, 450, |_| {});
    assert!(room.fx.flowers() <= then, "nothing grows");
    assert!(open(&room) < was * 0.6, "they close: {}", open(&room));
    assert_eq!(room.fx.petals(), 0, "and none is thrown off");
    // It comes back with the person elsewhere: that is no movement either.
    room.run(&person(20, 0), Sight::Live, 6, |_| {});
    assert_eq!(room.fx.petals(), 0);
}

#[test]
fn an_empty_room_has_a_few_buds_and_with_no_camera_a_garden_of_its_own() {
    let nobody = Gray::new(SIZE.0, SIZE.1);
    let mut watched = Room::new(room());
    watched.run(&nobody, Sight::Live, 300, |_| {});
    let buds = watched.fx.flowers();
    assert!((2..=BUDS + 3).contains(&buds), "{buds}");
    assert!(watched
        .fx
        .garden
        .flowers
        .iter()
        .all(|f| f.open <= BUD + 0.01));
    let mut blind = Room::new(room());
    blind.run(&nobody, Sight::Blind, 600, |_| {});
    assert!(blind.fx.flowers() > buds * 2, "{}", blind.fx.flowers());
}

#[test]
fn a_lamp_held_still_grows_its_own_colour_and_lets_go_when_it_is_shaken_or_carried() {
    let nobody = Gray::new(SIZE.0, SIZE.1);
    let lamp = |number: u8, x: f32, rgb: [f32; 3]| Lamp {
        number,
        pos: [x, 60.0],
        rgb,
        ..Lamp::default()
    };
    let (red, blue) = ([1.0, 0.1, 0.1], [0.1, 0.2, 1.0]);
    for how in ["shaken", "pulled", "carried"] {
        let mut room = Room::new(room());
        let two = [lamp(0, 60.0, red), lamp(1, 190.0, blue)];
        room.run(&nobody, Sight::Blind, 240, |d| {
            d.lamps = two.into_iter().collect();
        });
        let of = |room: &Room, number: usize| room.fx.garden.count(LAMPS_FROM + number);
        let (a, b) = (of(&room, 0), of(&room, 1));
        assert!(a > 8 && b > 8, "{how}: {a} and {b}");
        for f in &room.fx.garden.flowers {
            let own = [red, blue][usize::from(f.owner == LAMPS_FROM + 1)];
            assert_eq!(f.dye.lamp, Some(own));
        }
        for i in 0..14u8 {
            let mut now = two;
            match how {
                "shaken" => now[0].shake = 1.0,
                "pulled" => now[0].trigger = 1.0,
                _ => now[0].pos[0] += f32::from(i) * 4.0,
            }
            room.run(&nobody, Sight::Blind, 1, |d| {
                d.lamps = now.into_iter().collect();
            });
        }
        assert!(of(&room, 0) * 2 < a, "{how}: {} of {a}", of(&room, 0));
        assert!(of(&room, 1) + 3 >= b, "{how}: the other one kept its own");
    }
}

#[test]
fn a_lamp_a_camera_places_a_little_differently_each_time_is_still() {
    let nobody = Gray::new(SIZE.0, SIZE.1);
    let mut room = Room::new(room());
    for i in 0..240u16 {
        let off = [0.0, 0.4, -0.3, 0.2][usize::from(i) % 4];
        room.run(&nobody, Sight::Blind, 1, |d| {
            d.lamps = Lamps::one([120.0 + off, 60.0 - off], [0.2, 1.0, 0.3]);
        });
    }
    assert!(room.fx.flowers() > 12 && room.fx.petals() == 0);
}

#[test]
fn the_beat_opens_flowers() {
    let nobody = Gray::new(SIZE.0, SIZE.1);
    let grown = |music: bool| {
        let mut room = Room::new(room());
        room.run(&nobody, Sight::Blind, 60, |_| {});
        for i in 0..240u16 {
            let beat = (-f32::from(i % 15) / 4.5).exp();
            room.run(&nobody, Sight::Blind, 1, |d| {
                if music {
                    (d.raw_beat, d.beat, d.audio) = (beat, beat * 0.5, beat * 0.5);
                }
            });
        }
        room.fx.flowers() + room.fx.petals() / 6
    };
    let (quiet, music) = (grown(false), grown(true));
    assert!(music > quiet + 6, "{quiet} without, {music} with");
}

#[test]
fn asked_for_the_big_moment_every_flower_opens_and_lets_go() {
    let mut room = Room::new(room());
    let still = person(100, 0);
    room.run(&still, Sight::Live, 200, |_| {});
    let call = |d: &mut Drive<'_>| d.raw_beat = crate::room_fx::fx_kit::CALLED;
    room.run(&still, Sight::Live, 1, call);
    room.run(&still, Sight::Live, 20, |_| {});
    let most = room.fx.flowers();
    assert!(most > 40, "{most}");
    assert!(room.fx.garden.flowers.iter().all(|f| f.open > 0.95));
    room.run(&still, Sight::Live, 4, |_| {});
    assert!(room.fx.petals() > most, "{} petals", room.fx.petals());
    // A hammered button brings no second one before the first is over.
    room.run(&still, Sight::Live, 30, call);
    assert!(room.fx.moment.is_none());
    room.run(&still, Sight::Live, 90, |_| {});
    assert!(room.fx.since < 3.0, "but one that was asked for does come");
}

#[test]
fn the_dark_stays_black_the_clutter_dark_and_the_person_out_of_the_light() {
    let mut room = Room::new(room());
    let still = person(100, 0);
    room.run(&still, Sight::Live, 450, |_| {});
    let out = room.picture().clone();
    assert!(clear_is_black(&out));
    let share = lit(&out) as f32 / (SIZE.0 * SIZE.1) as f32;
    assert!((0.03..0.9).contains(&share), "{share}");
    assert_eq!(out.get(4, 4), [0; 4], "far from everybody");
    let mean = |xs: std::ops::Range<u32>| {
        let n = xs.len() as u32 * 70;
        let px = xs.flat_map(|x| (60..130).map(move |y| (x, y)));
        px.map(|(x, y)| u32::from(out.get(x, y)[3])).sum::<u32>() / n
    };
    assert!(mean(107..117) * 2 < mean(80..98), "light on the person");
}

#[test]
fn the_same_seed_gives_the_same_show_and_no_pool_ever_grows() {
    let play = || {
        let mut room = Room::new(room());
        room.run(&person(100, 0), Sight::Live, 2, |_| {});
        room.picture();
        let holds = room.fx.capacity();
        for i in 0..900u32 {
            // Somebody restless, somebody pressing, and music.
            let people = person(60 + 80 * ((i / 200) % 2), 30 * u32::from(i % 90 > 80));
            room.run(&people, Sight::Live, 1, |d| {
                d.raw_beat = if i % 120 == 7 { 1.001 } else { 0.9 };
                d.lamps = Lamps::one([200.0, 40.0], [0.3, 1.0, 0.2]);
            });
            assert!(room.fx.flowers() <= Stillness::MOST_FLOWERS);
            assert!(room.fx.petals() <= Stillness::MOST_PETALS);
        }
        room.picture();
        assert_eq!(room.fx.capacity(), holds);
        room.out.data
    };
    assert_eq!(play(), play());
}

#[test]
fn an_evening_in_a_chair_is_calm_and_never_done() {
    let mut room = Room::new(room());
    let still = person(100, 0);
    room.run(&still, Sight::Live, 900, |_| {});
    let full = room.fx.flowers();
    // Three minutes on, at five steps a second: old ones come down, new ones open.
    let mut fell = 0;
    for _ in 0..900 {
        let drive = Drive::quiet(&room.fields, &still, 0.75);
        room.fx.step(&drive, Sight::Live, 0.2, 0.2);
        fell = fell.max(room.fx.petals());
        assert!(
            room.fx.flowers() * 2 > full,
            "{} of {full}",
            room.fx.flowers()
        );
    }
    assert!((1..300).contains(&fell), "{fell}");
}

#[test]
fn nonsense_in_draws_nothing_wrong() {
    let mut room = Room::new(room());
    let odd = Gray::new(3, 3);
    let more = |d: &mut Drive<'_>| {
        d.intensity = f32::NAN;
        d.audio = f32::INFINITY;
        d.lamps = Lamps::one([-900.0, 9000.0], [f32::NAN; 3]);
    };
    room.run(&odd, Sight::Live, 60, more);
    let drive = room.drive(&odd);
    let mut fx = room.fx.clone();
    fx.step(&drive, Sight::Live, f32::NAN, f32::INFINITY);
    fx.render(&mut Rgba::default(), [f32::NAN; 4], &drive);
    assert!(clear_is_black(room.picture()));
    // Fields of another size are not its room.
    let other = fields((20, 10), None, None, None, &[]);
    let before = room.fx.flowers();
    room.fx
        .step(&Drive::quiet(&other, &odd, 1.0), Sight::Blind, 1.0, 1.0);
    assert_eq!(room.fx.flowers(), before);
}

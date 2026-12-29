#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::Lamps;

const DT: f32 = 1.0 / 30.0;
const TINT: [f32; 4] = [0.82, 0.92, 1.0, 1.0];

/// A 240 by 180 wall with one ledge from x 60 to 180 at about y 90.
fn ledge_wall() -> RoomFields {
    let ledge = feature(FeatureKind::Ledge, 0.25, 0.5, 0.75, 0.52);
    fields((240, 180), None, None, None, &[ledge])
}

#[test]
fn drifts_grow_on_the_ledge_and_a_gust_takes_them_off() {
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut snow = Snowfall::new(&f, 3);
    assert_eq!(snow.ledges.len(), 1, "a real ledge: no ground is made up");
    let first = snow.settled();
    for _ in 0..360 {
        snow.step(&drive, DT);
    }
    let before = snow.settled();
    assert!(before > first * 1.2, "{first} to {before}");
    for (top, deep) in snow.drifts() {
        assert!((59.0..=181.0).contains(&top[0]), "{top:?}");
        assert!(deep >= 0.0 && (80.0..95.0).contains(&top[1]), "{top:?}");
    }
    // The first gust comes within 22 seconds, and leaves less than there was.
    let (mut least, mut smoke) = (before, 0);
    for _ in 0..420 {
        snow.step(&drive, DT);
        least = least.min(snow.settled());
        smoke = smoke.max(snow.motes());
    }
    assert!(least < 0.7 * before, "{before} to {least}");
    assert!(smoke > 5, "it smokes off: {smoke}");
}

#[test]
fn a_bare_wall_has_a_snowy_ground_and_the_same_seed_the_same_picture() {
    let f = fields((240, 180), None, None, None, &[]);
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 0.75);
    let picture = || {
        let mut snow = Snowfall::new(&f, 5);
        let mut out = Rgba::default();
        for _ in 0..30 {
            snow.step(&drive, DT);
            snow.render(&mut out, TINT, &drive);
        }
        assert!(snow.drifts().all(|(top, _)| top[1] > 130.0));
        out
    };
    let out = picture();
    assert_eq!(out, picture());
    assert!(lit(&out) > 0 && clear_is_black(&out));
    assert!(out.get(120, 171)[3] > 0, "the ground is lit");
}

#[test]
fn snow_lies_on_shoulders_and_is_shed_when_they_go() {
    let f = fields((240, 180), None, None, None, &[]);
    let block = |from: u32| {
        Gray::from_fn(240, 180, move |x, y| {
            if (from..from + 90).contains(&x) && y >= 60 {
                255
            } else {
                0
            }
        })
    };
    let (here, gone) = (block(40), Gray::new(240, 180));
    let mut snow = Snowfall::new(&f, 7);
    for _ in 0..150 {
        snow.step(&Drive::quiet(&f, &here, 1.0), DT);
    }
    assert!(snow.on_people() > 60.0, "{}", snow.on_people());
    let mut out = Rgba::default();
    snow.render(&mut out, TINT, &Drive::quiet(&f, &here, 1.0));
    assert!((58..60).any(|y| out.get(85, y)[3] > 60), "a white shoulder");
    let before = snow.motes();
    snow.step(&Drive::quiet(&f, &gone, 1.0), DT);
    assert_eq!(snow.on_people(), 0.0);
    assert!(snow.motes() > before + 10, "it falls off them");
}

#[test]
fn a_beat_makes_the_drifts_hop() {
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let mut snow = Snowfall::new(&f, 3);
    snow.step(&Drive::quiet(&f, &people, 1.0), DT);
    let quiet = snow.motes();
    // Half reactive, as a show is unless told otherwise.
    let beat = Drive {
        raw_beat: 1.0,
        beat: 0.5,
        ..Drive::quiet(&f, &people, 1.0)
    };
    snow.step(&beat, DT);
    assert!(snow.motes() > quiet, "{quiet} to {}", snow.motes());
}

#[test]
fn each_lamp_melts_the_drift_by_it_in_its_own_colour_and_a_pull_is_a_blast() {
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let lamps = |trigger: f32| -> Lamps {
        [
            (0, [75.0, 84.0], [1.0, 0.0, 0.0]),
            (1, [165.0, 84.0], [0.0, 1.0, 0.0]),
        ]
        .into_iter()
        .map(|(number, pos, rgb)| Lamp {
            number,
            pos,
            rgb,
            trigger: if number == 1 { trigger } else { 0.0 },
            held: 0.0,
            shake: 0.0,
        })
        .collect()
    };
    let with = |trigger: f32| Drive {
        lamps: lamps(trigger),
        ..Drive::quiet(&f, &people, 1.0)
    };
    let mut snow = Snowfall::new(&f, 3);
    for _ in 0..120 {
        snow.step(&with(0.0), DT);
    }
    let deep = |snow: &Snowfall, x: f32| {
        let near = |(top, d): ([f32; 2], f32)| ((top[0] - x).abs() < 1.0).then_some(d);
        snow.drifts().find_map(near).unwrap()
    };
    let middle = deep(&snow, 120.0);
    assert!(deep(&snow, 75.0) < middle && deep(&snow, 165.0) < middle);
    let mut out = Rgba::default();
    snow.render(&mut out, TINT, &with(0.0));
    let (red, green) = (out.get(75, 78), out.get(165, 78));
    assert!(red[3] > 0 && red[0] > red[1], "{red:?}");
    assert!(green[3] > 0 && green[1] > green[0], "{green:?}");
    assert_eq!(snow.take_touches(), 0);
    snow.step(&with(1.0), DT);
    assert_eq!(snow.take_touches(), 0b10, "only the one that was pulled");
    snow.step(&with(1.0), DT);
    assert_eq!(snow.take_touches(), 0, "held is not pulled again");
}

#[test]
fn nothing_grows_once_it_is_running_and_odd_time_is_no_time() {
    let f = ledge_wall();
    let people = Gray::from_fn(240, 180, |x, y| if x < 60 && y > 80 { 255 } else { 0 });
    let mut snow = Snowfall::new(&f, 9);
    let mut out = Rgba::default();
    let mut caps = None;
    for i in 0..400 {
        let drive = Drive {
            beat: if i % 15 < 2 { 1.0 } else { 0.0 },
            lamps: Lamps::one([100.0, 60.0], [0.2, 0.4, 1.0]),
            ..Drive::quiet(&f, &people, 1.0)
        };
        snow.step(&drive, DT);
        snow.render(&mut out, TINT, &drive);
        assert!(snow.motes() <= MOTES);
        if i > 5 {
            assert_eq!(*caps.get_or_insert(snow.capacities()), snow.capacities());
        }
    }
    let settled = snow.settled();
    for dt in [f32::NAN, 0.0, -1.0] {
        snow.step(&Drive::quiet(&f, &people, 1.0), dt);
    }
    assert_eq!(snow.settled(), settled);
    let tiny = fields((1, 1), None, None, None, &[]);
    let one = Gray::new(1, 1);
    let mut small = Snowfall::new(&tiny, 1);
    small.step(&Drive::quiet(&tiny, &one, 1.0), DT);
    small.render(&mut out, TINT, &Drive::quiet(&tiny, &one, 1.0));
}

#[test]
#[allow(clippy::too_many_lines)]
fn snow_full_drive_is_photosafe_no_pure_white_and_fades_smoothly() {
    use lumap_core::project::PHOTOSAFE_FLASHES_PER_SECOND;
    const RATE: usize = 30;
    const PLACES: usize = 8;
    const POINTS: usize = 4;
    let pixel_lum = |p: [u8; 4]| {
        let a = f64::from(p[3]) / 255.0;
        if a <= 0.0 {
            return 0.0;
        }
        let ch = |c: u8| {
            let v = f64::from(c) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        a * (0.2126 * ch(p[0]) + 0.7152 * ch(p[1]) + 0.0722 * ch(p[2]))
    };
    let mean_lum = |f: &Rgba| {
        if f.data.is_empty() {
            return 0.0;
        }
        f.data
            .chunks_exact(4)
            .map(|px| pixel_lum([px[0], px[1], px[2], px[3]]))
            .sum::<f64>()
            / (f.data.len() / 4) as f64
    };
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let mut snow = Snowfall::new(&f, 7);
    snow.cut_black();
    let total = RATE * 6;
    let mut lums = Vec::with_capacity(total);
    let mut per_place = (0..PLACES * PLACES)
        .map(|_| Vec::with_capacity(total))
        .collect::<Vec<_>>();
    let mut peak = 0.0f64;
    for i in 0..total {
        let pulse = if (i / 3).is_multiple_of(2) { 1.0 } else { 0.0 };
        let drive = Drive {
            fields: &f,
            people: &people,
            lamps: Lamps::one([100.0, 84.0], [1.0, 1.0, 1.0]),
            trigger: pulse,
            audio: pulse,
            beat: pulse,
            raw_beat: pulse,
            intensity: 1.0,
            respect_clutter: false,
            real_dt: None,
        };
        snow.set_active(i < RATE * 4);
        snow.step(&drive, DT);
        let mut out = Rgba::default();
        snow.render(&mut out, [1.0, 1.0, 1.0, 1.0], &drive);
        assert!(
            !out.data
                .chunks_exact(4)
                .any(|px| px[3] > 0 && px[0] == 255 && px[1] == 255 && px[2] == 255),
            "frame {i} contains pure white"
        );
        let m = mean_lum(&out);
        peak = peak.max(m);
        lums.push(m);
        let across = PLACES * POINTS;
        for y in 0..across {
            for x in 0..across {
                let p = out.get(
                    (x * out.width as usize / across) as u32,
                    (y * out.height as usize / across) as u32,
                );
                let cell = y / POINTS * PLACES + x / POINTS;
                if per_place[cell].len() <= i {
                    per_place[cell].push(0.0);
                }
                per_place[cell][i] += pixel_lum(p) / (POINTS * POINTS) as f64;
            }
        }
    }
    let mut worst: Vec<usize> = per_place
        .iter()
        .map(|lit| {
            let (mut lo, mut hi) = (lit[0], lit[0]);
            let (mut rising, mut turns) = (None, Vec::new());
            for (idx, &v) in lit.iter().enumerate() {
                (lo, hi) = (lo.min(v), hi.max(v));
                if rising != Some(true) && v - lo >= 0.1 && lo < 0.8 {
                    (rising, hi) = (Some(true), v);
                    turns.push(idx);
                } else if rising != Some(false) && hi - v >= 0.1 && v < 0.8 {
                    (rising, lo) = (Some(false), v);
                    turns.push(idx);
                }
                match rising {
                    Some(true) => lo = v,
                    Some(false) => hi = v,
                    None => {}
                }
            }
            turns
                .iter()
                .map(|t| turns.iter().filter(|u| (*t..t + RATE).contains(u)).count())
                .max()
                .unwrap_or(0)
                / 2
        })
        .collect();
    worst.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
    assert!(worst[worst.len() / 4] <= PHOTOSAFE_FLASHES_PER_SECOND as usize);
    assert!(peak > 0.001, "expected visible light");
    assert_eq!(lums[0], 0.0, "starts dark");
    assert_eq!(lums[total - 1], 0.0, "ends dark");
    let jump = lums
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f64::max);
    assert!(jump <= 0.08, "jump {jump}");
    let mut out = Rgba::default();
    snow.cut_black();
    snow.render(
        &mut out,
        [1.0, 1.0, 1.0, 1.0],
        &Drive::quiet(&f, &people, 1.0),
    );
    assert!(out.data.iter().all(|&b| b == 0), "cut_black");
}

#[test]
fn snow_clips_inside_solid_unreached_tv_and_ignores_stairstep_unreached_steps() {
    let tv = Gray::from_fn(240, 180, |x, y| {
        if (90..150).contains(&x) && (80..135).contains(&y) {
            255
        } else {
            0
        }
    });
    let blank = Gray::new(240, 180);
    let flat = crate::room_fields::Field::new(240, 180);
    // Blocky depth-step rows inside the TV must not spawn snow ledges.
    let steps = Gray::from_fn(240, 180, |x, y| {
        if (95..145).contains(&x) && (y == 90 || y == 106 || y == 122) {
            255
        } else {
            0
        }
    });
    let f = RoomFields::compute(&crate::room_fields::Layers {
        size: (240, 180),
        edges: &blank,
        off_wall: &flat,
        steps: &steps,
        unreached: &tv,
        features: &[],
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut snow = Snowfall::new(&f, 11);
    assert_eq!(
        snow.ledges.len(),
        1,
        "only ground fallback, no TV stair-steps"
    );
    let mut out = Rgba::default();
    for _ in 0..45 {
        snow.step(&drive, DT);
        snow.render(&mut out, TINT, &drive);
    }
    assert!(lit(&out) > 200, "snow renders outside the TV");
    for y in 80..135 {
        for x in 90..150 {
            assert_eq!(
                out.get(x, y),
                [0, 0, 0, 0],
                "bleed inside unreached TV at ({x}, {y})"
            );
        }
    }
}

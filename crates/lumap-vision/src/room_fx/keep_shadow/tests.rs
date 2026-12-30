#![allow(clippy::unwrap_used)]

use super::*;
use crate::image::Rgba;
use crate::room_features::FeatureKind;
use crate::room_fx::fx_kit::CALLED;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::{Lamp, Lamps};
use std::collections::VecDeque;

const DT: f32 = 1.0 / 30.0;
const GREEN: [f32; 4] = [0.25, 1.0, 0.5, 1.0];

/// A wall with one ledge across the middle of it.
fn wall(size: (u32, u32)) -> RoomFields {
    let ledge = feature(FeatureKind::Ledge, 0.1, 0.4, 0.9, 0.42);
    fields(size, None, None, None, &[ledge])
}

/// Somebody `tall` pixels high with their feet at `(x, y)` and their arms up.
fn somebody(mask: &mut Gray, x: f32, y: f32, tall: f32) {
    let limbs: [([f32; 2], [f32; 2], f32); 6] = [
        ([0.0, 0.92], [0.0, 0.93], 0.075),
        ([0.0, 0.80], [0.0, 0.52], 0.095),
        ([-0.05, 0.50], [-0.13, 0.03], 0.05),
        ([0.05, 0.50], [0.13, 0.03], 0.05),
        ([-0.08, 0.78], [-0.30, 0.98], 0.04),
        ([0.08, 0.78], [0.30, 0.98], 0.04),
    ];
    for (i, px) in mask.data.iter_mut().enumerate() {
        let (px_x, px_y) = (i as u32 % mask.width, i as u32 / mask.width);
        let at = [px_x as f32 + 0.5 - x, y - px_y as f32 - 0.5].map(|v| v / tall);
        let inside = limbs.iter().any(|(a, b, r)| {
            let ab = [b[0] - a[0], b[1] - a[1]];
            let t =
                ((at[0] - a[0]) * ab[0] + (at[1] - a[1]) * ab[1]) / (ab[0].powi(2) + ab[1].powi(2));
            let t = t.clamp(0.0, 1.0);
            (at[0] - a[0] - ab[0] * t).hypot(at[1] - a[1] - ab[1] * t) < *r
        });
        if inside {
            *px = 255;
        }
    }
}

/// A camera that shows the wall as it is.
fn sharp() -> Watch {
    Watch {
        camera: true,
        ..Watch::default()
    }
}

/// The effect on a wall, and the frames gone by.
struct Night {
    fields: RoomFields,
    keep: KeepShadow,
    watch: Watch,
    nobody: Gray,
    frames: u32,
}

impl Night {
    fn new(size: (u32, u32), watch: Watch) -> Self {
        let fields = wall(size);
        Self {
            keep: KeepShadow::new(&fields, 5),
            fields,
            watch,
            nobody: Gray::new(size.0, size.1),
            frames: 0,
        }
    }

    fn drive<'a>(&'a self, people: Option<&'a Gray>) -> Drive<'a> {
        Drive::quiet(&self.fields, people.unwrap_or(&self.nobody), 1.0)
    }

    fn frame(&mut self, people: Option<&Gray>, called: bool) {
        let mut drive = Drive::quiet(&self.fields, people.unwrap_or(&self.nobody), 1.0);
        drive.raw_beat = if called { CALLED } else { 0.0 };
        self.keep.watch(self.watch);
        self.keep.step(&drive, DT);
        self.frames += 1;
    }

    /// Goes on until `done`, or half a minute; the seconds it took.
    fn until(&mut self, people: Option<&Gray>, done: impl Fn(&KeepShadow) -> bool) -> f32 {
        let from = self.frames;
        while !done(&self.keep) {
            self.frame(people, false);
            assert!(self.frames - from < 900, "it never came");
        }
        (self.frames - from) as f32 * DT
    }

    /// Somebody stands there until the wall has been lit and is dark again.
    fn pose(&mut self, people: &Gray) {
        self.until(Some(people), |k| k.lit() > 0.0);
        self.until(Some(people), |k| k.lit() <= 0.0);
    }

    fn seconds(&mut self, people: Option<&Gray>, seconds: u32) {
        for _ in 0..seconds * 30 {
            self.frame(people, false);
        }
    }

    fn picture(&mut self, color: [f32; 4]) -> Rgba {
        let mut out = Rgba::default();
        let drive = Drive::quiet(&self.fields, &self.nobody, 1.0);
        self.keep.render(&mut out, color, &drive);
        out
    }
}

/// How much of `mask` and of what is kept is in both.
fn alike(keep: &KeepShadow, mask: &Gray) -> f32 {
    let (mut both, mut either) = (0u32, 0u32);
    for y in 0..mask.height {
        for x in 0..mask.width {
            let (a, b) = (keep.kept(x, y), mask.get(x, y) > 0);
            both += u32::from(a && b);
            either += u32::from(a || b);
        }
    }
    both as f32 / either.max(1) as f32
}

/// The light at `(x, y)` that reaches the wall, 0 to 1 a channel.
fn light_at(out: &Rgba, x: u32, y: u32) -> [f32; 3] {
    let i = (y * out.width + x) as usize * 4;
    let a = f32::from(out.data[i + 3]) / (255.0 * 255.0);
    [0, 1, 2].map(|c| f32::from(out.data[i + c]) * a)
}

#[test]
fn a_shadow_stays_where_it_was_when_the_person_has_gone() {
    let mut night = Night::new((320, 180), sharp());
    let mut pose = Gray::new(320, 180);
    somebody(&mut pose, 150.0, 172.0, 130.0);
    night.pose(&pose);
    let there = alike(&night.keep, &pose);
    assert!(there >= 0.95, "{there}");
    assert_eq!(night.keep.crowd(), (1, 0));
    // They step away, and it is there: dark in the picture, on a wall that glows.
    night.seconds(None, 5);
    assert!(alike(&night.keep, &pose) >= 0.95);
    let picture = night.picture(GREEN);
    let (body, beside) = (light_at(&picture, 150, 100), light_at(&picture, 230, 120));
    assert!(body[1] < 0.03 && beside[1] > 0.3, "{body:?} {beside:?}");
}

#[test]
fn a_shape_gets_up_and_goes_to_stand_on_the_ledge() {
    let mut night = Night::new((160, 90), sharp());
    let mut pose = Gray::new(160, 90);
    somebody(&mut pose, 60.0, 86.0, 64.0);
    night.pose(&pose);
    assert_eq!(night.keep.crowd(), (1, 0));
    night.seconds(None, 16);
    assert_eq!(night.keep.crowd(), (1, 0), "still on the way");
    night.seconds(None, 2);
    assert_eq!(night.keep.crowd(), (1, 1));
    // On the ledge, which is at 36 of 90, somebody small and dark in front of the light.
    let picture = night.picture(GREEN);
    let dark = |x: u32| (26..35).any(|y| light_at(&picture, x, y)[1] < 0.1);
    let count = (60..100).filter(|x| dark(*x)).count();
    assert!((1..20).contains(&count), "{count}");
}

#[test]
fn two_people_and_a_child_are_three_and_somebody_who_walks_through_is_nobody() {
    let mut night = Night::new((160, 90), sharp());
    let mut pose = Gray::new(160, 90);
    // The first two with their hands together: one shape, and still two people.
    somebody(&mut pose, 40.0, 86.0, 64.0);
    somebody(&mut pose, 76.0, 86.0, 64.0);
    somebody(&mut pose, 125.0, 86.0, 38.0);
    night.pose(&pose);
    assert_eq!(night.keep.crowd().0, 3);
    assert!(alike(&night.keep, &pose) > 0.9);

    let mut night = Night::new((160, 90), sharp());
    night.until(Some(&pose), |k| k.lit() > 0.0);
    let mut x = 10.0;
    while night.keep.lit() > 0.0 {
        let mut walker = Gray::new(160, 90);
        somebody(&mut walker, x, 86.0, 60.0);
        x = (x + 5.0) % 150.0;
        night.frame(Some(&walker), false);
    }
    assert_eq!(night.keep.crowd().0, 0);
}

#[test]
fn a_camera_a_second_behind_is_waited_for() {
    let late = 1.3f32;
    let watch = Watch {
        delay: late,
        ..sharp()
    };
    let mut night = Night::new((160, 90), watch);
    let mut pose = Gray::new(160, 90);
    somebody(&mut pose, 80.0, 86.0, 66.0);
    let blank = Gray::new(160, 90);
    // They leave as soon as the light goes, and the camera shows it all 1.3 s later.
    let behind = (late / DT).round() as usize;
    let mut seen: VecDeque<bool> = std::iter::repeat_n(true, behind).collect();
    let (mut lit_for, mut was) = (0.0, 0.0);
    let mut left = false;
    for _ in 0..16 * 30 {
        seen.push_back(!left);
        let there = seen.pop_front().unwrap();
        night.frame(Some(if there { &pose } else { &blank }), false);
        let lit = night.keep.lit();
        lit_for += if lit >= 1.0 { DT } else { 0.0 };
        left |= was >= 1.0 && lit < 1.0;
        was = lit;
    }
    assert!((late + 1.0..4.7).contains(&lit_for), "{lit_for}");
    assert!(left && alike(&night.keep, &pose) >= 0.9);
    assert_eq!(night.keep.crowd().0, 1);
}

#[test]
fn a_camera_that_stopped_or_has_not_caught_up_takes_nobody() {
    let mut pose = Gray::new(160, 90);
    somebody(&mut pose, 80.0, 86.0, 66.0);
    let everything = Gray::from_fn(160, 90, |_, _| 255);
    for (watch, mask) in [(Watch::default(), &pose), (sharp(), &everything)] {
        let mut night = Night::new((160, 90), watch);
        night.seconds(Some(mask), 1);
        night.frame(Some(mask), true);
        assert!(night.keep.closing(), "it answers all the same");
        night.pose(mask);
        assert_eq!(night.keep.crowd().0, 0);
        assert!(!(0..90).any(|y| (0..160).any(|x| night.keep.kept(x, y))));
    }
}

#[test]
fn the_light_comes_slowly_and_never_twice_in_eight_seconds() {
    let mut pose = Gray::new(160, 90);
    somebody(&mut pose, 80.0, 86.0, 66.0);
    let fields = wall((160, 90));
    let mut keep = KeepShadow::new(&fields, 5);
    keep.watch(Watch {
        real: Some(DT),
        ..sharp()
    });
    // A hammered button, at four times the speed.
    let mut drive = Drive::quiet(&fields, &pose, 1.0);
    drive.raw_beat = CALLED;
    let (mut was, mut starts) = (0.0f32, Vec::new());
    for i in 0..50 * 30u16 {
        keep.step(&drive, DT * 4.0);
        let lit = keep.lit();
        assert!((lit - was).abs() < 0.08, "a flash: {was} to {lit}");
        if was <= 0.0 && lit > 0.0 {
            starts.push(f32::from(i) * DT);
        }
        was = lit;
    }
    assert!(starts.len() >= 5, "{starts:?}");
    let apart = starts.windows(2).map(|s| s[1] - s[0]).fold(99.0, f32::min);
    assert!(apart >= APART_LEAST - 0.01, "{starts:?}");
}

#[test]
fn the_light_is_never_white_and_a_calmer_show_has_less_of_it() {
    let mut pose = Gray::new(160, 90);
    somebody(&mut pose, 80.0, 86.0, 66.0);
    let mut night = Night::new((160, 90), sharp());
    night.until(Some(&pose), |k| k.lit() >= 1.0);
    let brightest = |out: &Rgba| {
        let all = (0..90).flat_map(|y| (0..160).map(move |x| (x, y)));
        all.map(|(x, y)| light_at(out, x, y).into_iter().fold(1.0, f32::min))
            .fold(0.0, f32::max)
    };
    let full = brightest(&night.picture([1.0; 4]));
    assert!((0.6..0.96).contains(&full), "{full}");
    let drive = Drive {
        intensity: 0.2,
        ..night.drive(None)
    };
    let mut calm = Rgba::default();
    let mut keep = night.keep.clone();
    keep.render(&mut calm, [1.0; 4], &drive);
    let calm = brightest(&calm);
    assert!(calm < 0.65 * full, "{calm} of {full}");
}

#[test]
fn every_lamp_charges_the_wall_in_its_colour_from_where_it_stands() {
    let lamps = [
        ([30.0, 60.0], [1.0, 0.0, 0.0]),
        ([80.0, 20.0], [0.0, 0.0, 1.0]),
        ([130.0, 60.0], [1.0, 0.0, 0.0]),
    ];
    let color = [0.1, 1.0, 0.1, 1.0];
    let mut plain = Night::new((160, 90), Watch::default());
    plain.seconds(None, 4);
    let plain = plain.picture(color);
    for n in 1..=3u8 {
        let mut night = Night::new((160, 90), Watch::default());
        let standing: Lamps = (0..n)
            .map(|i| Lamp {
                number: i,
                pos: lamps[usize::from(i)].0,
                rgb: lamps[usize::from(i)].1,
                ..Lamp::default()
            })
            .collect();
        for _ in 0..120 {
            let drive = Drive {
                lamps: standing,
                ..Drive::quiet(&night.fields, &night.nobody, 1.0)
            };
            night.keep.step(&drive, DT);
        }
        let picture = night.picture(color);
        for (i, (at, rgb)) in lamps.iter().enumerate() {
            let c = usize::from(rgb[2] > 0.0) * 2;
            let (x, y) = (at[0] as u32, at[1] as u32);
            let more = light_at(&picture, x, y)[c] - light_at(&plain, x, y)[c];
            if i < usize::from(n) {
                assert!(more > 0.25, "lamp {i} of {n}: {more}");
            }
        }
        // The paint keeps their light when they have gone.
        night.seconds(None, 3);
        let after = night.picture(color);
        assert!(light_at(&after, 30, 60)[0] - light_at(&plain, 30, 60)[0] > 0.15);
    }
}

#[test]
fn a_torch_writes_on_the_wall_and_the_writing_stays() {
    let mut night = Night::new((160, 90), sharp());
    for i in 0..60u8 {
        night.watch.torch = Some([40.0 + f32::from(i), 70.0]);
        night.frame(None, false);
    }
    night.watch.torch = None;
    night.seconds(None, 2);
    let picture = night.picture(GREEN);
    let (on, off) = (light_at(&picture, 70, 70), light_at(&picture, 70, 84));
    assert!(on[0] > off[0] + 0.2, "{on:?} {off:?}");
}

#[test]
fn with_nobody_there_the_room_s_own_lamp_goes_over_the_wall() {
    let mut night = Night::new((160, 90), Watch::default());
    let sum = |out: &Rgba| -> f32 {
        let all = (0..90).flat_map(|y| (0..160).map(move |x| (x, y)));
        all.map(|(x, y)| light_at(out, x, y)[1]).sum()
    };
    night.seconds(None, 2);
    let before = sum(&night.picture(GREEN));
    night.seconds(None, 8);
    let after = sum(&night.picture(GREEN));
    assert!(after > 1.2 * before, "{before} to {after}");
    assert!(night.keep.lit() <= 0.0 && !night.keep.closing());
}

#[test]
fn black_stays_black_and_a_frame_makes_no_room() {
    let mut pose = Gray::new(160, 90);
    somebody(&mut pose, 60.0, 86.0, 64.0);
    let mut night = Night::new((160, 90), sharp());
    let room = night.keep.capacity();
    let mut out = Rgba::default();
    for i in 0..45 * 30u32 {
        let there = i < 11 * 30;
        night.frame(there.then_some(&pose), false);
        if i.is_multiple_of(9) {
            let drive = Drive::quiet(&night.fields, &night.nobody, 1.0);
            night.keep.render(&mut out, GREEN, &drive);
            assert!(clear_is_black(&out), "frame {i}");
        }
    }
    assert_eq!(night.keep.capacity(), room);
    assert!(lit(&out) > 0);
    assert_eq!(
        lit(&night.picture([1.0, 1.0, 1.0, 0.0])),
        0,
        "no tint, no light"
    );
}

#[test]
fn the_same_seed_is_the_same_wall_and_odd_walls_and_clocks_are_no_trouble() {
    let mut pose = Gray::new(160, 90);
    somebody(&mut pose, 60.0, 86.0, 64.0);
    let run = |seed: u64| {
        let mut night = Night::new((160, 90), sharp());
        night.keep = KeepShadow::new(&night.fields, seed);
        night.pose(&pose);
        night.picture(GREEN).data
    };
    assert!(run(5) == run(5) && run(5) != run(6));
    for size in [(16, 9), (9, 16), (40, 7)] {
        let f = fields(size, None, None, None, &[]);
        let mut keep = KeepShadow::new(&f, 1);
        // A mask of another size is nobody.
        let mask = Gray::new(9, 9);
        let mut out = Rgba::default();
        for dt in [DT, f32::NAN, -1.0, 0.0, 1e9] {
            keep.watch(Watch {
                delay: f32::NAN,
                torch: Some([f32::NAN, 1.0]),
                ..sharp()
            });
            let mut drive = Drive::quiet(&f, &mask, f32::NAN);
            drive.raw_beat = CALLED;
            keep.step(&drive, dt);
            drive.intensity = 1.0;
            keep.render(&mut out, GREEN, &drive);
            assert_eq!((out.width, out.height), size);
        }
    }
}

#[test]
fn the_line_is_full_at_thirty_and_the_first_to_come_go_home() {
    let mut pose = Gray::new(160, 90);
    for x in [30.0, 80.0, 130.0] {
        somebody(&mut pose, x, 86.0, 60.0);
    }
    let fields = wall((160, 90));
    let nobody = Gray::new(160, 90);
    let mut keep = KeepShadow::new(&fields, 5);
    keep.watch(sharp());
    let mut most = 0usize;
    for i in 0..1700 {
        let there = i < 1300;
        let mut drive = Drive::quiet(&fields, if there { &pose } else { &nobody }, 1.0);
        drive.raw_beat = if there { CALLED } else { 0.0 };
        keep.step(&drive, 0.1);
        most = most.max(keep.crowd().0);
    }
    assert!(most > KeepShadow::most(), "somebody had to go: {most}");
    assert!(most <= KeepShadow::most() + 6, "{most}");
    assert_eq!(keep.crowd(), (KeepShadow::most(), KeepShadow::most()));
}

/// Effective WCAG relative luminance of a straight-alpha RGBA pixel, 0 to 1.
fn pixel_luminance(p: [u8; 4]) -> f64 {
    let alpha = f64::from(p[3]) / 255.0;
    if alpha <= 0.0 {
        return 0.0;
    }
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    alpha * (0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2]))
}

/// Worst flash rate (flashes/s) shared by at least a quarter of an 8x8 grid at 30 fps.
fn max_flashes_per_second(frames: &[Vec<f64>]) -> usize {
    const PLACES: usize = 8;
    const RATE: usize = 30;
    if frames.is_empty() {
        return 0;
    }
    let worst_second = |lit: &[f64]| {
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
        let in_sec = |i: &usize| turns.iter().filter(|t| (*i..i + RATE).contains(t)).count();
        turns.iter().map(in_sec).max().unwrap_or(0) / 2
    };
    let mut worst: Vec<usize> = (0..PLACES * PLACES)
        .map(|cell| {
            let series: Vec<f64> = frames.iter().map(|s| s[cell]).collect();
            worst_second(&series)
        })
        .collect();
    worst.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
    worst[worst.len() / 4]
}

fn grid_luminance(frame: &Rgba) -> Vec<f64> {
    const PLACES: usize = 8;
    const POINTS: usize = 4;
    let across = PLACES * POINTS;
    let mut lit = vec![0.0; PLACES * PLACES];
    for y in 0..across {
        for x in 0..across {
            let at = |i: usize, size: u32| (i * size as usize / across) as u32;
            let p = frame.get(at(x, frame.width), at(y, frame.height));
            lit[y / POINTS * PLACES + x / POINTS] += pixel_luminance(p) / (POINTS * POINTS) as f64;
        }
    }
    lit
}

#[test]
fn rendered_frames_never_hit_full_white_across_all_phases() {
    let mut pose = Gray::new(160, 90);
    somebody(&mut pose, 80.0, 86.0, 64.0);
    let mut night = Night::new((160, 90), sharp());
    let lamp = Lamp {
        number: 0,
        pos: [80.0, 45.0],
        rgb: [1.0, 1.0, 1.0],
        trigger: 1.0,
        held: 1.0,
        shake: 0.0,
    };
    let lamps: Lamps = std::iter::once(lamp).collect();
    let mut out = Rgba::default();
    let mut saw_ring = false;
    let mut saw_lit = false;
    for i in 0..14 * 30u32 {
        let mut drive = Drive {
            lamps,
            audio: 1.0,
            beat: 1.0,
            raw_beat: if i == 30 { CALLED } else { 0.0 },
            ..Drive::quiet(&night.fields, &pose, 1.0)
        };
        night.watch.torch = Some([80.0, 45.0]);
        night.keep.watch(night.watch);
        night.keep.step(&drive, DT);
        drive.intensity = 1.0;
        night.keep.render(&mut out, [1.0; 4], &drive);
        saw_ring |= night.keep.closing();
        saw_lit |= night.keep.lit() >= 1.0;
        for px in out.data.chunks_exact(4) {
            let eff = f32::from(px[0].max(px[1]).max(px[2])) * f32::from(px[3]) / (255.0 * 255.0);
            assert!(
                eff < 0.96,
                "frame {i} exceeded soft ceiling: {px:?} ({eff})"
            );
        }
    }
    assert!(saw_ring && saw_lit);
}

#[test]
fn rendered_frames_never_exceed_three_flashes_per_second() {
    let mut pose = Gray::new(160, 90);
    somebody(&mut pose, 80.0, 86.0, 64.0);
    let fields = wall((160, 90));
    let mut keep = KeepShadow::new(&fields, 5);
    keep.watch(Watch {
        real: Some(DT),
        ..sharp()
    });
    let mut drive = Drive::quiet(&fields, &pose, 1.0);
    drive.raw_beat = CALLED;
    let mut out = Rgba::default();
    let mut samples = Vec::with_capacity(24 * 30);
    for _ in 0..24 * 30u32 {
        keep.step(&drive, DT * 4.0);
        keep.render(&mut out, [1.0; 4], &drive);
        samples.push(grid_luminance(&out));
    }
    let flashes = max_flashes_per_second(&samples);
    assert!(
        flashes <= 3,
        "rendered frames hit {flashes} flashes/s (cap is 3)"
    );
}

#[test]
fn at_most_twelve_people_are_kept_in_one_pose() {
    let size = (520, 108);
    let mut pose = Gray::new(size.0, size.1);
    for i in 0..14u32 {
        somebody(&mut pose, 26.0 + (i * 34) as f32, 102.0, 42.0);
    }
    let mut night = Night::new(size, sharp());
    night.pose(&pose);
    assert_eq!(night.keep.crowd().0, MOST_POSED);
}

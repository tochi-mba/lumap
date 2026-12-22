#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::print_stdout)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::Lamps;

const DT: f32 = 1.0 / 30.0;

/// A 120 by 80 wall with an unreached patch from x 50 to 69 and y 50 down to the floor (its
/// rim: 78 pixels), and clutter kept dark from x 36 to 84 and y 8 to 28 above it.
fn shadowed_wall() -> RoomFields {
    let shadow = Gray::from_fn(120, 80, |x, y| {
        if (50..70).contains(&x) && y >= 50 {
            255
        } else {
            0
        }
    });
    fields(
        (120, 80),
        None,
        None,
        Some(&shadow),
        &[feature(FeatureKind::Clutter, 0.3, 0.1, 0.7, 0.35)],
    )
}

#[test]
fn vines_sprout_on_the_rims_of_the_unreached_patches() {
    let f = shadowed_wall();
    let vines = ShadowVines::new(&f, 4);
    // Every other pixel of the 78-pixel rim.
    assert_eq!(vines.seeds().len(), 39);
    for s in vines.seeds() {
        assert_eq!(
            f.unreached_edges.get(s[0] as u32, s[1] as u32),
            1.0,
            "{s:?}"
        );
    }
    let people = Gray::new(120, 80);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut vines = vines;
    for _ in 0..20 {
        vines.step(&drive, DT);
    }
    assert!(vines.tip_count() > 0);
    // The first segments start on the rim.
    let (a, _) = vines.segments().next().unwrap();
    assert!(vines.seeds().contains(&a), "{a:?}");
}

#[test]
fn vines_grow_but_never_into_the_clutter() {
    let f = shadowed_wall();
    let people = Gray::new(120, 80);
    let mut vines = ShadowVines::new(&f, 11);
    for i in 0..600 {
        let drive = Drive {
            beat: if i % 15 < 2 { 1.0 } else { 0.0 },
            ..Drive::quiet(&f, &people, 1.0)
        };
        vines.step(&drive, DT);
    }
    assert!(vines.segments().count() > 50);
    for (a, b) in vines.segments() {
        for p in [a, b] {
            assert!(f.clutter_keep.sample(p[0], p[1]) >= 0.5, "{p:?}");
            assert!((0.0..120.0).contains(&p[0]) && (0.0..80.0).contains(&p[1]));
        }
    }
    let mut out = Rgba::default();
    vines.render(
        &mut out,
        [0.2, 1.0, 0.6, 1.0],
        &Drive::quiet(&f, &people, 1.0),
    );
    assert!(lit(&out) > 0 && clear_is_black(&out));
}

#[test]
fn vines_creep_along_the_room_s_edges() {
    // One upright edge at x 60 and nothing else: it is where they sprout, and they climb it.
    let edges = Gray::from_fn(120, 80, |x, _| if x == 60 { 255 } else { 0 });
    let f = fields((120, 80), Some(&edges), None, None, &[]);
    let people = Gray::new(120, 80);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut vines = ShadowVines::new(&f, 2);
    assert!(vines.seeds().iter().all(|s| s[0] == 60.5));
    for _ in 0..120 {
        vines.step(&drive, DT);
    }
    let (sum, n) = vines.segments().fold((0.0, 0usize), |(s, n), (_, b)| {
        (s + (b[0] - 60.5).abs(), n + 1)
    });
    assert!(n > 0);
    assert!(sum / (n as f32) < 10.0, "{}", sum / n as f32);
    // A wall with nothing at all sprouts from the floor.
    let bare = fields((120, 80), None, None, None, &[]);
    let floor = ShadowVines::new(&bare, 2);
    assert_eq!(floor.seeds().len(), 8);
    assert!(floor.seeds().iter().all(|s| s[1] == 79.5));
}

#[test]
fn people_shed_pollen_and_nothing_grows_once_it_is_running() {
    let f = shadowed_wall();
    let people = Gray::from_fn(120, 80, |_, y| if y >= 40 { 255 } else { 0 });
    let mut vines = ShadowVines::new(&f, 5);
    let mut out = Rgba::default();
    let (fr, pr) = (&f, &people);
    let drive_at = move |i: i32| Drive {
        beat: if i % 10 < 2 { 1.0 } else { 0.0 },
        lamps: Lamps::one([20.0, 20.0], [0.0; 3]),
        ..Drive::quiet(fr, pr, 1.0)
    };
    for i in 0..100 {
        vines.step(&drive_at(i), DT);
        vines.render(&mut out, [1.0; 4], &drive_at(i));
    }
    let caps = vines.capacities();
    let frame_cap = out.data.capacity();
    for i in 100..500 {
        vines.step(&drive_at(i), DT);
        vines.render(&mut out, [1.0; 4], &drive_at(i));
        assert!(vines.tip_count() <= TIPS);
        assert!(vines.segments().count() <= SEGMENTS);
        assert!(vines.spores().0 <= SPORES);
    }
    assert_eq!(vines.capacities(), caps, "no buffer grew");
    assert_eq!(out.data.capacity(), frame_cap);
    assert!(
        vines.spores().1 > 0,
        "people brushing the vines shed pollen"
    );
}

/// A 640 by 360 room: a door frame and a shelf as edges, a shadow by the floor, clutter kept
/// dark on the right.
fn room() -> RoomFields {
    let edges = Gray::from_fn(640, 360, |x, y| {
        let door = (x == 120 || x == 220) && y >= 90 || (y == 90 && (120..=220).contains(&x));
        let shelf = y == 150 && (320..520).contains(&x);
        if door || shelf {
            255
        } else {
            0
        }
    });
    let shadow = Gray::from_fn(640, 360, |x, y| {
        if (380..450).contains(&x) && y >= 280 {
            255
        } else {
            0
        }
    });
    fields(
        (640, 360),
        Some(&edges),
        None,
        Some(&shadow),
        &[feature(FeatureKind::Clutter, 0.82, 0.55, 0.97, 0.95)],
    )
}

/// The ages of the segments, youngest first.
fn ages(v: &ShadowVines) -> Vec<f32> {
    let live = v.segs.iter().filter(|s| v.alive(s));
    let mut a: Vec<f32> = live.map(|s| (v.time - s.born) as f32).collect();
    a.sort_by(f32::total_cmp);
    a
}

#[test]
fn the_wall_fills_and_then_breathes() {
    // Two minutes at the drive a new room effect has. Before this was put right the 2200
    // segments were all taken in a few seconds and from then on the oldest, seconds old and
    // at full glow, was painted over: nothing withered, and a quarter of the wall was all it
    // ever covered.
    let f = room();
    let people = Gray::new(640, 360);
    let drive = Drive::quiet(&f, &people, 0.75);
    let mut vines = ShadowVines::new(&f, 0x5eed_0002);
    let mut made = 0;
    for i in 1..=3600 {
        let before = vines.segs.clone();
        vines.step(&drive, DT);
        for (old, new) in before.iter().zip(&vines.segs) {
            if old.born != new.born {
                made += 1;
                // Its age as this frame saw it: a place may be taken in the very frame its
                // segment is gone.
                let age = vines.time - old.born;
                assert!(
                    age >= f64::from(old.life),
                    "a {age} s old segment was taken"
                );
                assert!(age >= f64::from(SEG_LIFE) * 0.75);
            }
        }
        let live = ages(&vines);
        match i {
            // It is quick on a bare wall: most of the plant in ten seconds.
            300 => assert!(live.len() > SEGMENTS / 2, "{}", live.len()),
            // And then it stays: full, with old segments always among the new.
            1800..=3600 => {
                assert!(live.len() > SEGMENTS * 3 / 4, "{} at {i}", live.len());
                assert!(live[live.len() - 1] > 30.0, "{}", live[live.len() - 1]);
            }
            _ => {}
        }
    }
    // It breathes: what withered was grown again, at the pace it withered (some 40 a
    // second), not hundreds of times over.
    assert!((1500..9000).contains(&made), "{made}");
    assert!(vines.tip_count() > 0);
    // Every age from new to withering, and over half of the wall.
    let live = ages(&vines);
    for from in [0.0_f32, 10.0, 20.0, 30.0, 40.0] {
        let band = live.iter().filter(|a| (from..from + 10.0).contains(*a));
        let n = band.count();
        assert!(n > 10, "{n} segments {from} s old");
    }
    let share = covered(&vines, &drive);
    assert!(share > 0.5, "{share}");
    // It spread from the one shadow it sprouted at over most of the wall's width.
    let (l, r) = vines
        .segments()
        .fold((f32::MAX, 0.0_f32), |(l, r), (_, b)| {
            (l.min(b[0]), r.max(b[0]))
        });
    assert!(r - l > 400.0, "{l} to {r}");
}

/// The share of the wall's 32 by 32 squares, those the vines may enter, with a vine in them.
fn covered(v: &ShadowVines, drive: &Drive<'_>) -> f32 {
    let (cols, rows) = (v.width.div_ceil(32), v.height.div_ceil(32));
    let mut has = vec![false; (cols * rows) as usize];
    for (_, b) in v.segments() {
        has[((b[1] as u32 / 32) * cols + b[0] as u32 / 32) as usize] = true;
    }
    let open: Vec<bool> = (0..rows * cols)
        .filter(|i| {
            let mid = [(i % cols * 32 + 16) as f32, (i / cols * 32 + 16) as f32];
            v.inside(mid) && drive.open(mid)
        })
        .map(|i| has[i as usize])
        .collect();
    open.iter().filter(|h| **h).count() as f32 / open.len() as f32
}

#[test]
fn at_full_strength_on_a_beat_nothing_is_taken_while_it_glows() {
    let f = room();
    let people = Gray::new(640, 360);
    let mut vines = ShadowVines::new(&f, 3);
    let mut made = 0;
    for i in 0..3600 {
        let drive = Drive {
            audio: 1.0,
            // 120 beats a minute, each dying away.
            beat: 1.0 - (i % 15) as f32 / 15.0,
            ..Drive::quiet(&f, &people, 1.0)
        };
        let before = vines.segs.clone();
        vines.step(&drive, DT);
        for (old, new) in before.iter().zip(&vines.segs) {
            if old.born != new.born {
                made += 1;
                assert!(!vines.alive(old), "taken before it had withered");
            }
        }
    }
    assert!(made > 1000, "{made}");
    let live = ages(&vines);
    assert!(live.len() > SEGMENTS / 2, "{}", live.len());
}

#[test]
fn a_month_on_it_grows_as_it_did_at_first() {
    // In f32 seconds a thirtieth of a second is lost to rounding after twelve days: the
    // clock stops, nothing new ever shows and nothing withers.
    let f = room();
    let people = Gray::new(640, 360);
    let drive = Drive::quiet(&f, &people, 0.75);
    let month = 30.0 * 86_400.0;
    let mut fresh = ShadowVines::new(&f, 9);
    let mut old = ShadowVines::new(&f, 9);
    old.time = month;
    let (mut a, mut b) = (Rgba::default(), Rgba::default());
    for _ in 0..300 {
        fresh.step(&drive, DT);
        old.step(&drive, DT);
    }
    assert!(
        (old.time - month - 10.0).abs() < 1e-3,
        "{}",
        old.time - month
    );
    // The same plant, segment for segment.
    assert!(fresh.segments().count() > 500);
    assert!(fresh.segments().eq(old.segments()));
    fresh.render(&mut a, [1.0; 4], &drive);
    old.render(&mut b, [1.0; 4], &drive);
    let (lit_a, lit_b) = (lit(&a) as f64, lit(&b) as f64);
    assert!(
        lit_b > 5000.0 && (lit_a - lit_b).abs() < 0.05 * lit_a,
        "{lit_a} {lit_b}"
    );
    // Its glow still ripples from one frame to the next,
    old.step(&drive, DT);
    old.render(&mut a, [1.0; 4], &drive);
    assert_ne!(a.data, b.data);
    // and a minute later what was there has withered and made room.
    let then = old.time;
    for _ in 0..2400 {
        old.step(&drive, DT);
    }
    let since = old.segs.iter().filter(|s| s.born > then).count();
    assert!(since > SEGMENTS / 2, "{since} grown since");
    assert!(ages(&old).iter().all(|&age| age < SEG_LIFE * 1.5));
}

fn dump(out: &Rgba, name: &str) {
    let Ok(dir) = std::env::var("LUMAP_VINES_DUMP") else {
        return;
    };
    let mut ppm = format!("P6\n{} {}\n255\n", out.width, out.height).into_bytes();
    for p in out.data.chunks_exact(4) {
        ppm.extend_from_slice(&p[..3]);
    }
    std::fs::write(format!("{dir}/{name}.ppm"), ppm).unwrap();
}

/// Not a check: prints what two minutes at the default drive look like, the time a frame
/// costs, and (with `LUMAP_VINES_DUMP` set to a folder) writes frames at 10, 60 and 120 s.
#[test]
#[ignore = "a measurement, run by hand with --nocapture"]
fn measure_two_minutes_at_the_default_drive() {
    let f = room();
    let people = Gray::new(640, 360);
    let drive = Drive::quiet(&f, &people, 0.75);
    let mut vines = ShadowVines::new(&f, 0x5eed_0002);
    let mut out = Rgba::default();
    let (mut made, mut cost, mut young) = (0usize, std::time::Duration::ZERO, f32::MAX);
    for i in 1..=18_000 {
        let before: Vec<_> = vines.segs.iter().map(|s| s.born).collect();
        let t0 = std::time::Instant::now();
        vines.step(&drive, DT);
        vines.render(&mut out, [0.2, 1.0, 0.6, 1.0], &drive);
        if i <= 3600 {
            cost += t0.elapsed();
        }
        // The age at which a segment's place was given to another.
        for (b, s) in before.iter().zip(&vines.segs) {
            if *b != s.born {
                made += 1;
                young = young.min((s.born - b) as f32);
            }
        }
        made += vines.segs.len() - before.len();
        if [300, 1800, 3600].contains(&i) || i % 1800 == 0 {
            let a = ages(&vines);
            println!(
                "t={:>3}s live={} covered={:.2} tips={} made={} lit={} ages min/med/max = {:.1}/{:.1}/{:.1}",
                i / 30,
                a.len(),
                covered(&vines, &drive),
                vines.tip_count(),
                made,
                lit(&out),
                a.first().copied().unwrap_or(0.0),
                a.get(a.len() / 2).copied().unwrap_or(0.0),
                a.last().copied().unwrap_or(0.0),
            );
            dump(&out, &format!("t{}", i / 30));
        }
    }
    println!(
        "youngest segment replaced: {young:.1} s old; {:.3} ms a frame over the first 120 s",
        cost.as_secs_f64() / 3.6
    );
}

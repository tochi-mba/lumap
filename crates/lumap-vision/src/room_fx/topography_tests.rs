//! Tests of Relief contours.

#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::super::Lamp;
use super::*;

/// Fields `n` by `n` whose relief is a cone of radius `r` standing 1 high at the middle
/// of the centre pixel, and nothing else.
fn cone(n: u32, r: f32) -> RoomFields {
    let c = n as f32 / 2.0;
    let relief = Field::from_fn(n, n, |x, y| {
        let d = (x as f32 + 0.5 - c).hypot(y as f32 + 0.5 - c);
        (1.0 - d / r).max(0.0)
    });
    flat(n, n, relief)
}

fn flat(w: u32, h: u32, relief: Field) -> RoomFields {
    let far = (w + h) as f32;
    RoomFields {
        width: w,
        height: h,
        edge_dt: Field::filled(w, h, far),
        edge_grad: VecField::new(w, h),
        crease_dt: Field::filled(w, h, far),
        crease_grad: VecField::new(w, h),
        structural_edge_dt: Field::filled(w, h, far),
        relief_grad: relief.gradient(),
        relief,
        steps_proj: Field::new(w, h),
        unreached_mask: Field::new(w, h),
        unreached_edges: Field::new(w, h),
        unreached_dt: Field::filled(w, h, far),
        unreached_grad: VecField::new(w, h),
        clutter_keep: Field::filled(w, h, 1.0),
        albedo_luma: Field::filled(w, h, 0.5),
        darkness_pref: Field::filled(w, h, 0.5),
        blur_px: Field::new(w, h),
        anchors: crate::room_fields::RoomAnchors::default(),
        reach: crate::reach::Reach::whole(w, h),
    }
}

fn alpha(out: &Rgba, x: u32, y: u32) -> u8 {
    out.get(x, y)[3]
}

/// How much light there is in `out`.
fn total(out: &Rgba) -> u64 {
    out.data.iter().map(|v| u64::from(*v)).sum()
}

fn lit(out: &Rgba) -> usize {
    out.data.chunks_exact(4).filter(|p| p[3] > 0).count()
}

#[test]
fn nothing_jumps_when_the_drift_comes_round() {
    // The lines climb 0.11 of a level a second: five levels, an index line to the next, in
    // 45.45 s. Before the fix the drift came round after one level, and every bright line
    // moved to its neighbour at once.
    let fields = cone(161, 70.0);
    let mut before = Topography::new(&fields, 1);
    let mut after = before.clone();
    let mut wrong = before.clone();
    let round = 5.0 / DRIFT;
    let at = |t: f64| Drive {
        t,
        ..Drive::default()
    };
    let (mut a, mut b, mut c) = (Rgba::default(), Rgba::default(), Rgba::default());
    before.render(&mut a, &fields, &at(round - 0.001));
    after.render(&mut b, &fields, &at(round + 0.001));
    wrong.render(&mut c, &fields, &at(round + 1.0 / DRIFT));
    let off = |x: &Rgba, y: &Rgba| {
        let far = x
            .data
            .iter()
            .zip(&y.data)
            .map(|(p, q)| u64::from(p.abs_diff(*q)));
        far.sum::<u64>()
    };
    assert!(
        off(&a, &b) * 20 < off(&a, &c),
        "{} {}",
        off(&a, &b),
        off(&a, &c)
    );
    assert!(Topography::drift(round - 0.001) > 4.9);
    assert!(Topography::drift(round + 0.001) < 0.1);
    assert!(
        (Topography::drift(1.0 / DRIFT) - 1.0).abs() < 1e-5,
        "no jump at one level"
    );
    assert_eq!(Topography::drift(f64::NAN), 0.0);
}

#[test]
fn contours_ring_what_stands_off_the_wall() {
    let fields = cone(161, 70.0);
    let mut topo = Topography::new(&fields, 1);
    assert_eq!(topo.ground(), Ground::Relief);
    assert_eq!(topo.ground_at(80, 80), 1.0, "the apex is the top");
    assert_eq!(topo.ground_at(999, 0), 0.0);
    let mut out = Rgba::default();
    topo.render(&mut out, &fields, &Drive::default());
    assert_eq!((out.width, out.height), (161, 161));
    assert!(lit(&out) > 500);
    // Between the wandering hills' lines and the cone's, some of the row is dark and some lit.
    let row: Vec<u8> = (0..161).map(|x| alpha(&out, x, 80)).collect();
    let (lo, hi) = (row.iter().min().unwrap(), row.iter().max().unwrap());
    assert!(*hi > 100 && *lo < 40, "{row:?}");
}

#[test]
fn each_lamp_raises_a_hill_in_its_own_colour_and_a_pull_is_felt() {
    let (w, h) = (240u32, 120u32);
    let fields = flat(w, h, Field::new(w, h));
    let mut topo = Topography::new(&fields, 1);
    let mut bare = topo.clone();
    let mut out = Rgba::default();
    let lamp = |number: u8, x: f32, rgb: [f32; 3]| Lamp {
        number,
        pos: [x, 60.0],
        rgb,
        ..Lamp::default()
    };
    let (red, blue) = (
        lamp(0, 60.0, [1.0, 0.0, 0.0]),
        lamp(3, 180.0, [0.0, 0.0, 1.0]),
    );
    let with = |a: Lamp, b: Lamp| Drive {
        lamps: [a, b].into_iter().collect(),
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    for _ in 0..60 {
        topo.render(&mut out, &fields, &with(red, blue));
    }
    bare.render(&mut Rgba::default(), &fields, &Drive::default());
    let rise = |x: usize| topo.now[60 * w as usize + x] - bare.now[60 * w as usize + x];
    assert!(
        rise(60) > 0.3 && rise(180) > 0.3,
        "{} {}",
        rise(60),
        rise(180)
    );
    // The light round each is its own colour.
    let round = |cx: u32, c: usize| -> u64 {
        (40..80)
            .flat_map(|y| (cx - 15..cx + 15).map(move |x| (x, y)))
            .map(|(x, y)| {
                let p = out.get(x, y);
                u64::from(p[c]) * u64::from(p[3])
            })
            .sum()
    };
    assert!(round(60, 0) > round(60, 2) && round(180, 2) > round(180, 0));
    assert_eq!(topo.take_strikes(), 0);
    let pulled = Lamp {
        trigger: 1.0,
        ..blue
    };
    topo.render(&mut out, &fields, &with(red, pulled));
    assert_eq!(topo.take_strikes(), 1 << 3);
    assert_eq!(topo.pulses.len(), 1);
}

#[test]
fn a_beat_and_people_light_it_and_clutter_stays_dark() {
    let mut fields = cone(161, 70.0);
    let mut out = Rgba::default();
    let frame = Drive {
        dt: 1.0 / 30.0,
        ..Drive::default()
    };
    let mut quiet = Topography::new(&fields, 1);
    let mut loud = quiet.clone();
    let mut met = quiet.clone();
    let beat = Drive {
        raw_beat: 1.0,
        audio: 0.5,
        ..frame
    };
    let people = Gray::from_fn(161, 161, |x, _| if x > 80 { 255 } else { 0 });
    let someone = Drive {
        people: Some(&people),
        ..frame
    };
    let mut sums = [0u64; 3];
    for _ in 0..12 {
        quiet.render(&mut out, &fields, &frame);
        sums[0] += total(&out);
        loud.render(&mut out, &fields, &beat);
        sums[1] += total(&out);
        met.render(&mut out, &fields, &someone);
        sums[2] += total(&out);
    }
    assert!(sums[1] > sums[0] && sums[2] > sums[0], "{sums:?}");
    fields.clutter_keep.data.fill(0.0);
    loud.render(&mut out, &fields, &beat);
    assert_eq!(lit(&out), 0);
    let careless = Drive {
        respect_clutter: false,
        ..beat
    };
    loud.render(&mut out, &fields, &careless);
    assert!(lit(&out) > 0);
}

#[test]
fn a_flat_wall_takes_its_shape_from_the_edges_or_has_ranges_of_its_own() {
    let (w, h) = (128u32, 72u32);
    let mut fields = flat(w, h, Field::new(w, h));
    let mut none = Topography::new(&fields, 1);
    assert_eq!(none.ground(), Ground::Ranges);
    let mut out = Rgba::default();
    none.render(&mut out, &fields, &Drive::default());
    assert!(lit(&out) > 200, "a land to draw");
    fields.edge_dt = Field::from_fn(w, h, |x, _| (x as f32 - 64.0).abs());
    let edged = Topography::new(&fields, 1);
    assert_eq!(edged.ground(), Ground::Edges);
    // Highest on the edge, falling away from it on both sides.
    let at = |x: u32| edged.ground_at(x, 30);
    assert!(at(64) > at(70) && at(70) > at(90) && at(64) > at(58));
    // Frozen, it draws the same frame twice.
    let still = Drive::default();
    let (mut a, mut b) = (edged.clone(), Rgba::default());
    a.render(&mut out, &fields, &still);
    a.render(&mut b, &fields, &still);
    assert_eq!(out.data, b.data);
    // A frame of nothing draws nothing.
    let empty = RoomFields::default();
    Topography::new(&empty, 1).render(&mut out, &empty, &still);
    assert!(out.data.is_empty());
}

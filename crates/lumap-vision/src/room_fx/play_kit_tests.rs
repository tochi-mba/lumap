#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::super::fx_kit::Afterglow;
use super::super::portals::tests::scan;
use super::*;
use crate::image::Gray;

#[test]
fn a_family_keeps_white_white_and_walks_the_hue_of_a_colour() {
    for k in [-1.0, 0.0, 0.7] {
        assert!(family([1.0; 3], k).iter().all(|v| *v > 0.99));
    }
    let pink = [1.0, 0.45, 0.6];
    let (h, ..) = hsv_of(pink);
    let (up, s, v) = hsv_of(family(pink, 1.0));
    assert!(((up - h).rem_euclid(1.0) - 0.2).abs() < 0.01);
    assert!(s > 0.7 && v > 0.99);
    assert_eq!(lamp_light([0.0; 3]), [0.7; 3]);
    assert_eq!(lamp_light([0.5, 0.0, 0.25]), [1.0, 0.0, 0.5]);
}

#[test]
fn a_wave_lights_only_edges_and_only_as_it_passes() {
    let line = Gray::from_fn(200, 100, |_, y| if y == 50 { 255 } else { 0 });
    let none = Gray::new(200, 100);
    let fields = scan(200, 100, &line, &none, &none);
    let mut waves = EdgeWaves::new(&fields);
    waves.start(Wave {
        at: [20.0, 50.0],
        rgb: [1.0, 0.0, 0.0],
        power: 1.0,
        speed: 100.0,
        reach: 150.0,
        age: 0.0,
    });
    waves.step(0.5);
    let mut glow = Afterglow::new(200, 100);
    waves.shine(&mut glow);
    assert!(glow.at(70, 50)[0] > 0.3, "{:?}", glow.at(70, 50));
    assert_eq!(glow.at(30, 50), [0.0; 4], "it has passed");
    assert_eq!(glow.at(110, 50), [0.0; 4], "it has not come");
    assert_eq!(glow.at(70, 30), [0.0; 4], "no edge there");
    waves.step(1.1);
    assert_eq!(waves.running().count(), 0);
}

#[test]
fn sparks_and_rings_and_cells_keep_to_their_bounds() {
    let mut rng = Rng::new(3);
    let mut sparks = Sparks::new(100);
    for _ in 0..40 {
        sparks.throw(&mut rng, [50.0; 2], [0.0; 2], (30, 40.0), [1.0; 3]);
    }
    assert_eq!(sparks.len(), MOST_SPARKS);
    sparks.step(1.1);
    assert_eq!(sparks.len(), 0);
    let mut out = Rgba::new(60, 60);
    ring(&mut out, [30.0, 30.0], 20.0, 3.0, |off| {
        light::tint([1.0; 3], hump(off), 0.0)
    });
    assert!(out.get(50, 30)[3] > 150 && out.get(30, 10)[3] > 150);
    assert_eq!((out.get(30, 30)[3], out.get(57, 30)[3]), (0, 0));
    ring(&mut out, [f32::NAN, 0.0], 5.0, 1.0, |_| [1.0; 4]);
    let cells = Cells::of(640, 360);
    assert_eq!((cells.side, cells.cols, cells.rows), (3, 214, 120));
    assert_eq!(cells.between(0, cells.cols), (0, 1, 0.0));
    assert_eq!(cells.between(4, cells.cols), (1, 2, 0.0));
    assert_eq!(cells.between(639, cells.cols).0, 212);
}

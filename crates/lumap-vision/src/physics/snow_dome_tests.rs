#![allow(clippy::unwrap_used)]

use super::*;
use crate::image::Rgba;

const SIZE: (u32, u32) = (480, 270);

/// A mug whose rim slopes a little.
fn mug() -> Vec<[f32; 2]> {
    vec![[0.44, 0.52], [0.56, 0.53], [0.56, 0.80], [0.44, 0.80]]
}

fn geometry(outline: &[[f32; 2]], matte: bool) -> DomeGeometry {
    DomeGeometry::build(SIZE.0, SIZE.1, outline, 1.6, &[], matte).unwrap()
}

fn dome(kind: DomeParticleKind, seed: u64) -> SnowDomeSim {
    SnowDomeSim::new(geometry(&mug(), false), kind, seed)
}

fn run(sim: &mut SnowDomeSim, seconds: f64) {
    for _ in 0..(seconds * 30.0).round() as usize {
        sim.step(1.0 / 30.0);
    }
}

fn picture(sim: &mut SnowDomeSim) -> Rgba {
    let mut out = Rgba::default();
    sim.render(&mut out);
    out
}

/// The mean light of a picture as it is added to the wall, 0 to 1.
fn light(p: &Rgba) -> f64 {
    let sum: f64 = p
        .data
        .chunks_exact(4)
        .map(|c| f64::from(c[0].max(c[1]).max(c[2])) * f64::from(c[3]) / 65025.0)
        .sum();
    sum / f64::from(p.width * p.height)
}

fn resting(sim: &SnowDomeSim) -> f64 {
    let still = sim.flakes().iter().filter(|f| f.place != Place::Air);
    still.count() as f64 / sim.flakes().len() as f64
}

#[test]
fn without_an_object_there_is_no_dome() {
    let build = |outline: &[[f32; 2]]| {
        DomeGeometry::build(SIZE.0, SIZE.1, outline, 1.6, &[], false).is_some()
    };
    assert!(build(&mug()));
    assert!(!build(&[]));
    assert!(!build(&[[0.4, 0.4], [0.6, 0.4]]));
    assert!(!build(&[[0.5, 0.5]; 4]), "an object with no size");
    assert!(!build(&[[1.4, 0.4], [1.6, 0.4], [1.6, 0.6]]), "out of view");
    assert!(!build(&[[f32::NAN, 0.4], [0.6, 0.4], [0.6, 0.6]]));
}

#[test]
fn the_glass_clears_the_object_at_every_size() {
    for scale in [1.2f32, 1.6, 2.5] {
        for outline in [
            mug(),
            vec![[0.47, 0.35], [0.53, 0.35], [0.53, 0.85], [0.47, 0.85]],
            vec![[0.35, 0.70], [0.65, 0.70], [0.65, 0.80], [0.35, 0.80]],
        ] {
            let g = DomeGeometry::build(SIZE.0, SIZE.1, &outline, scale, &[], false).unwrap();
            let [x0, x1, y0, _] = g.object;
            assert!(g.contains(x0, y0) && g.contains(x1, y0), "{scale} {g:?}");
            assert!(!g.contains(g.cx, g.floor_y - g.tall - 3.0));
            assert!(!g.contains(g.cx + g.rx + 3.0, g.floor_y - 5.0));
        }
    }
}

#[test]
fn every_flake_stays_inside_the_glass_also_when_shaken() {
    let mut sim = dome(DomeParticleKind::Snow, 42);
    for second in 0..12 {
        if second % 4 == 0 {
            sim.shake();
        }
        run(&mut sim, 1.0);
        for f in sim.flakes() {
            let at = sim.geometry().seen_at(f.u, f.z, f.v);
            assert!(sim.geometry().contains(at.x, at.y), "{f:?} at {at:?}");
        }
    }
}

#[test]
fn nothing_is_lit_outside_the_glass_and_its_foot_or_below_the_ledge() {
    for matte in [false, true] {
        let mut sim = SnowDomeSim::new(geometry(&mug(), matte), DomeParticleKind::Gold, 3);
        sim.shake();
        run(&mut sim, 0.5);
        let out = picture(&mut sim);
        let g = sim.geometry();
        let mut below = 0;
        for (i, px) in out.data.chunks_exact(4).enumerate() {
            let x = f64::from(i as u32 % out.width) + 0.5;
            let y = f64::from(i as u32 / out.width) + 0.5;
            let foot = y > g.floor_y - g.depth && (x - g.cx).abs() < g.floor_half() * 1.08;
            if !foot && g.inside(x, y) < -1.0 {
                assert_eq!(px, [0; 4], "light outside at {x}, {y}");
            }
            below += usize::from(y > g.base_y && px[3] > 0);
        }
        assert_eq!(below > 0, matte, "only a matte table takes the foot");
    }
}

#[test]
fn a_dome_round_the_whole_wall_never_fills_it_with_light() {
    let wall = [[0.02, 0.03], [0.98, 0.03], [0.98, 0.97], [0.02, 0.97]];
    for outline in [&wall[..], &mug()[..]] {
        for kind in [DomeParticleKind::Snow, DomeParticleKind::Petals] {
            let mut sim = SnowDomeSim::new(geometry(outline, true), kind, 5);
            let mut most = light(&picture(&mut sim));
            for _ in 0..12 {
                sim.shake();
                run(&mut sim, 1.0);
                most = most.max(light(&picture(&mut sim)));
            }
            assert!(most <= f64::from(draw::MOST_LIGHT) + 0.004, "{most}");
            assert!(most > 0.001, "something is drawn: {most}");
        }
    }
}

#[test]
fn the_same_seed_gives_the_same_picture_and_another_seed_another() {
    let after = |seed: u64| {
        let mut sim = dome(DomeParticleKind::Snow, seed);
        run(&mut sim, 1.0);
        sim.shake();
        run(&mut sim, 2.0);
        picture(&mut sim).data
    };
    assert_eq!(after(9), after(9));
    assert_ne!(after(9), after(10));
}

#[test]
fn a_shake_lifts_the_snow_at_once_and_it_is_down_again_in_about_twenty_seconds() {
    let mut sim = dome(DomeParticleKind::Snow, 99);
    assert!(resting(&sim) > 0.7, "it opens with its snow lying");
    let before = picture(&mut sim);
    sim.shake();
    run(&mut sim, 0.1);
    assert!(resting(&sim) < 0.05, "{}", resting(&sim));
    assert_ne!(before.data, picture(&mut sim).data);
    run(&mut sim, 4.0);
    assert!(resting(&sim) < 0.35, "still in the air: {}", resting(&sim));
    run(&mut sim, 18.0);
    assert!(resting(&sim) > 0.65, "settled: {}", resting(&sim));
}

#[test]
fn snow_lies_on_the_objects_own_edge_and_flakes_behind_it_are_hidden() {
    let mut sim = dome(DomeParticleKind::Snow, 7);
    let on_rim: Vec<Flake> = sim
        .flakes()
        .iter()
        .filter(|f| f.place == Place::Object)
        .copied()
        .collect();
    assert!(on_rim.len() > 5, "{}", on_rim.len());
    let g = sim.geometry().clone();
    for f in &on_rim {
        let at = g.seen_at(f.u, 0.0, f.v);
        let top = g.top_y_at(at.x).unwrap();
        assert!((at.y - top).abs() < 1.0, "{} {top}", at.y);
    }

    let [x0, x1, y0, y1] = g.object;
    let (x, y) = (0.5 * (x0 + x1), y0 + 0.5 * (y1 - y0));
    let mut lone = on_rim[0];
    lone.u = (x - g.cx) / g.rx;
    lone.v = (g.floor_y - y) / g.tall;
    (lone.place, lone.size, lone.shown_at) = (Place::Air, 1.4, -10.0);
    let mut lit = |z: f64| {
        lone.z = z;
        sim.flakes = vec![lone];
        let out = picture(&mut sim);
        let at = g.seen_at(lone.u, z, lone.v);
        let i = (at.y as usize * out.width as usize + at.x as usize) * 4;
        u32::from(out.data[i + 3])
    };
    let (behind, front) = (lit(-0.3), lit(0.3));
    assert!(front > behind + 60, "front {front}, behind {behind}");
}

#[test]
fn what_falls_changes_flake_by_flake() {
    let mut sim = dome(DomeParticleKind::Petals, 21);
    sim.set_kind(DomeParticleKind::Gold, 40.0);
    let gold = |sim: &SnowDomeSim| {
        let turned = sim.flakes().iter();
        turned.filter(|f| f.kind == DomeParticleKind::Gold).count()
    };
    let all = sim.flakes().len();
    let (mut was, mut most) = (gold(&sim), 0);
    assert_eq!(was, 0);
    for _ in 0..(42 * 30) {
        sim.step(1.0 / 30.0);
        let now = gold(&sim);
        most = most.max(now - was);
        was = now;
    }
    assert_eq!(was, all, "all of them turned");
    assert!(most <= all / 20 + 1, "{most} of {all} in one frame");
}

/// How often the light goes up and down again by a tenth of full light, over the glass.
fn flashes(lights: &[f64]) -> usize {
    let (mut low, mut high, mut up, mut count) = (lights[0], lights[0], false, 0);
    for &l in lights {
        if up {
            high = high.max(l);
            if high - l > 0.1 {
                (up, low) = (false, l);
                count += 1;
            }
        } else {
            low = low.min(l);
            if l - low > 0.1 {
                (up, high) = (true, l);
            }
        }
    }
    count
}

#[test]
fn a_dome_shaken_without_pause_flashes_less_than_three_times_a_second() {
    let mut sim = dome(DomeParticleKind::Snow, 4);
    let b = sim.bounds();
    let share = (b.w * b.h) as f64 / f64::from(SIZE.0 * SIZE.1);
    let mut lights = Vec::new();
    for _ in 0..(6 * 30) {
        sim.shake();
        sim.step(1.0 / 30.0);
        lights.push(light(&picture(&mut sim)) / share);
    }
    let seen = flashes(&lights);
    assert!(seen <= 18, "{seen} in six seconds");
}

#[test]
fn a_calm_dome_lifts_little_and_never_stirs_by_itself() {
    let mut lively = dome(DomeParticleKind::Snow, 8);
    let mut calm = dome(DomeParticleKind::Snow, 8);
    calm.set_calm(true);
    lively.shake();
    calm.shake();
    assert!(calm.stirred() < 0.5 * lively.stirred());
    let mut most = (0.0f64, 0.0f64);
    run(&mut lively, 30.0);
    run(&mut calm, 30.0);
    for _ in 0..150 {
        run(&mut lively, 1.0);
        run(&mut calm, 1.0);
        most = (most.0.max(lively.stirred()), most.1.max(calm.stirred()));
    }
    assert!(most.0 > 0.3, "it stirs by itself now and then: {}", most.0);
    assert!(most.1 < 0.05, "{}", most.1);
}

#[test]
fn a_touch_counts_only_inside_the_glass() {
    let mut sim = dome(DomeParticleKind::Snow, 2);
    let g = sim.geometry().clone();
    assert!(!sim.touch(g.cx + 2.0 * g.rx, g.floor_y - 5.0, 1.0));
    assert!(sim.stirred() < 0.01);
    assert!(sim.touch(g.cx, g.floor_y - 0.5 * g.tall, 0.8));
    assert!(sim.stirred() > 0.7);
}

#[test]
fn flake_transition_and_shake_never_white_out_the_frame() {
    let mut sim = dome(DomeParticleKind::Snow, 19);
    let b = sim.bounds();
    for (step, kind) in [
        (0, DomeParticleKind::Petals),
        (150, DomeParticleKind::Gold),
        (300, DomeParticleKind::Snow),
    ] {
        sim.set_kind(kind, 12.0);
        for k in 0..90 {
            if k == 10 {
                sim.shake();
            }
            sim.step(1.0 / 30.0);
            if (step + k) % 5 == 0 {
                let frame = picture(&mut sim);
                let luma = light(&frame);
                let share = (b.w * b.h) as f64 / f64::from(SIZE.0 * SIZE.1);
                assert!(
                    luma / share < 0.35,
                    "step {} dome brightness too high: {:.3}",
                    step + k,
                    luma / share
                );
                // Pixels outside the dome bounds must remain strictly unlit (alpha == 0).
                let corner_alpha = frame.data[3];
                assert_eq!(corner_alpha, 0, "light spilled outside the dome");
            }
        }
    }
}

#[test]
fn moving_the_object_takes_the_snow_along() {
    let mut sim = dome(DomeParticleKind::Snow, 12);
    let moved: Vec<[f32; 2]> = mug().iter().map(|p| [p[0] - 0.2, p[1] - 0.05]).collect();
    sim.set_geometry(geometry(&moved, false));
    run(&mut sim, 0.2);
    let out = picture(&mut sim);
    assert_eq!((out.width, out.height), SIZE);
    for f in sim.flakes() {
        let at = sim.geometry().seen_at(f.u, f.z, f.v);
        assert!(sim.geometry().contains(at.x, at.y));
    }
    assert!(light(&out) > 0.001);
}

#[test]
fn peak_pixel_brightness_is_capped_and_outer_border_stays_black() {
    let cap = (crate::room_fx::dome_guard::MAX_DOME_BRIGHTNESS * 255.0).round() as u8;
    let edge_wall = [[0.01, 0.01], [0.99, 0.01], [0.99, 0.99], [0.01, 0.99]];
    for outline in [&edge_wall[..], &mug()[..]] {
        let mut sim = SnowDomeSim::new(geometry(outline, true), DomeParticleKind::Snow, 15);
        sim.shake();
        for _ in 0..32 {
            run(&mut sim, 0.4);
            let out = picture(&mut sim);
            let (w, h) = (out.width as usize, out.height as usize);
            for (i, px) in out.data.chunks_exact(4).enumerate() {
                assert!(px[3] <= cap, "alpha {} exceeded cap {cap}", px[3]);
                let (x, y) = (i % w, i / w);
                if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                    assert_eq!(px, [0, 0, 0, 0], "border lit at ({x}, {y})");
                }
            }
        }
    }
}

#[test]
fn finish_sanitizes_non_finite_and_extreme_values_without_whiteout() {
    let sim = dome(DomeParticleKind::Snow, 13);
    let b = sim.bounds();
    let cap = (crate::room_fx::dome_guard::MAX_DOME_BRIGHTNESS * 255.0).round() as u8;
    let mut canvas = vec![[0.0f32; 3]; b.w * b.h];
    canvas[0] = [f32::NAN, f32::NAN, f32::NAN];
    canvas[1] = [f32::INFINITY, 0.0, 0.0];
    canvas[2] = [f32::NEG_INFINITY, -1.0, 0.0];
    canvas[3] = [1e9, 1e9, 1e9];
    canvas[4] = [10.0, 10.0, 10.0];
    let mut out = Rgba::default();
    sim.finish(&mut canvas, &mut out);
    let px_at = |col: usize| {
        let o = (b.y * out.width as usize + b.x + col) * 4;
        [
            out.data[o],
            out.data[o + 1],
            out.data[o + 2],
            out.data[o + 3],
        ]
    };
    assert_eq!(px_at(0), [0, 0, 0, 0], "NaN must clear to black");
    assert_eq!(px_at(1), [0, 0, 0, 0], "+inf must clear to black");
    assert_eq!(px_at(2), [0, 0, 0, 0], "-inf must clear to black");
    assert_eq!(px_at(3)[3], cap, "1e9 must clamp to cap");
    assert_eq!(px_at(4)[3], cap, "10.0 must clamp to cap");
}

#[test]
fn floor_drift_tapers_smoothly_to_edges_not_a_flat_bar() {
    let mut sim = dome(DomeParticleKind::Snow, 17);
    sim.flakes.clear();
    sim.object.deep = [0.0; COLUMNS];
    sim.floor.deep = [0.0; COLUMNS];
    sim.floor.mix = [1.0, 0.0, 0.0, 0.0];
    let bare = picture(&mut sim);
    sim.floor.deep = [0.85; COLUMNS];
    let snowy = picture(&mut sim);
    let g = sim.geometry();
    let col_light = |u: f64| -> f64 {
        let x = (g.cx + u * g.floor_half()).round() as usize;
        let y0 = (g.floor_y - 26.0 * g.unit).max(0.0) as usize;
        let y1 = ((g.floor_y + g.depth).ceil() as usize).min(snowy.height as usize);
        (y0..y1)
            .map(|y| {
                let o = (y * snowy.width as usize + x) * 4;
                (f64::from(snowy.data[o + 3]) - f64::from(bare.data[o + 3])).max(0.0)
            })
            .sum()
    };
    let center = col_light(0.0);
    let near_edge = col_light(0.90);
    assert!(
        center > near_edge * 3.0 && center > 50.0,
        "expected curved floor drift: center={center}, near_edge={near_edge}"
    );
}

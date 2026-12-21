#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;

fn mug_outline() -> Vec<[f32; 2]> {
    // Slightly tilted mug silhouette so top edge has a natural slope for drift.
    vec![[0.44, 0.56], [0.56, 0.58], [0.56, 0.78], [0.44, 0.78]]
}

#[test]
fn every_flake_stays_strictly_inside_dome_and_drifts_along_object_top_edge() {
    let (w, h) = (320u32, 180u32);
    let geom = DomeGeometry::build(w, h, &mug_outline(), 1.6, &[], None);
    let mut sim = SnowDomeSim::new(geom, DomeParticleKind::Snow, false, 42);

    for _ in 0..360 {
        sim.step(1.0 / 30.0);
        for f in sim.flakes() {
            assert!(
                sim.geometry().contains(f.x, f.y),
                "flake escaped dome: ({}, {}) r2={}",
                f.x,
                f.y,
                sim.geometry().dome_r2(f.x, f.y)
            );
        }
    }

    let on_top: Vec<&DomeFlake> = sim
        .flakes()
        .iter()
        .filter(|f| f.settled && f.settled_on_object)
        .collect();
    assert!(
        on_top.len() >= 4,
        "expected settled drift along mug top edge, got {}",
        on_top.len()
    );
    for f in &on_top {
        let ty = sim.geometry().top_y_at(f.x).unwrap();
        assert!((f.y - (ty - 0.5)).abs() < 1.0, "y={} ty={ty}", f.y);
    }
}

#[test]
fn behind_object_flakes_are_occluded_and_front_crossing_flakes_light_up() {
    let (w, h) = (240u32, 160u32);
    let geom = DomeGeometry::build(w, h, &mug_outline(), 1.6, &[], None);
    let mut sim = SnowDomeSim::new(geom, DomeParticleKind::Snow, false, 7);
    sim.flakes.clear();
    let cx = sim.geom.cx;
    let cy = 0.5 * (sim.geom.obj_bounds[2] + sim.geom.obj_bounds[3]);
    sim.flakes.push(DomeFlake {
        x: cx,
        y: cy,
        z: -0.5,
        vx: 0.0,
        vy: 0.0,
        vz: 0.0,
        size: 1.5,
        phase: 0.0,
        spin: 0.0,
        settled: false,
        settled_on_object: false,
        life: 20.0,
        ember: false,
    });
    let mut out_behind = Rgba::default();
    sim.render(&mut out_behind, [1.0; 4]);
    let px = cx.floor() as u32;
    let py = cy.floor() as u32;
    let idx = (py as usize * w as usize + px as usize) * 4;
    assert_eq!(out_behind.data[idx + 3], 0, "behind flake must be occluded");

    sim.flakes[0].z = 0.5;
    let mut out_front = Rgba::default();
    sim.render(&mut out_front, [1.0; 4]);
    assert!(
        out_front.data[idx + 3] > 180,
        "front flake must light up brightly, got alpha={}",
        out_front.data[idx + 3]
    );
}

#[test]
fn shiny_ledge_keeps_wooden_foot_on_wall_side_only_until_matte() {
    let (w, h) = (240u32, 160u32);
    let geom = DomeGeometry::build(w, h, &mug_outline(), 1.6, &[], None);
    let base_y = geom.base_y;
    let sim_shiny = SnowDomeSim::new(geom.clone(), DomeParticleKind::Snow, false, 1);
    let mut out_shiny = Rgba::default();
    sim_shiny.render(&mut out_shiny, [1.0; 4]);

    let check_y = (base_y + 1.0).floor() as u32;
    assert!(f64::from(check_y) + 0.5 > base_y);
    for x in 0..w {
        let idx = (check_y as usize * w as usize + x as usize) * 4;
        assert_eq!(out_shiny.data[idx + 3], 0, "glare below ledge at x={x}");
    }

    let sim_matte = SnowDomeSim::new(geom, DomeParticleKind::Snow, true, 1);
    let mut out_matte = Rgba::default();
    sim_matte.render(&mut out_matte, [1.0; 4]);
    let has_foot_front = (0..w).any(|x| {
        let idx = (check_y as usize * w as usize + x as usize) * 4;
        out_matte.data[idx + 3] > 0 && out_matte.data[idx] > out_matte.data[idx + 2]
    });
    assert!(
        has_foot_front,
        "matte surface should draw front wooden foot"
    );
}

#[test]
fn shake_throws_settled_particles_back_into_swirl_within_tenth_of_a_second() {
    let (w, h) = (240u32, 160u32);
    let geom = DomeGeometry::build(w, h, &mug_outline(), 1.6, &[], None);
    let mut sim = SnowDomeSim::new(geom, DomeParticleKind::Snow, false, 99);
    for _ in 0..300 {
        sim.step(1.0 / 30.0);
    }
    let settled_before = sim.flakes().iter().filter(|f| f.settled).count();
    assert!(settled_before > 10, "expected settled flakes before shake");
    let avg_y_before: f64 =
        sim.flakes().iter().map(|f| f.y).sum::<f64>() / sim.flakes().len() as f64;

    sim.shake();
    for _ in 0..3 {
        sim.step(1.0 / 30.0);
    }
    assert_eq!(
        sim.flakes().iter().filter(|f| f.settled).count(),
        0,
        "all settled particles must fly back up within 0.1 s"
    );
    let avg_y_after: f64 =
        sim.flakes().iter().map(|f| f.y).sum::<f64>() / sim.flakes().len() as f64;
    assert!(
        avg_y_after < avg_y_before - 2.0,
        "particles must lift upward within 0.1 s: before={avg_y_before} after={avg_y_after}"
    );
    assert!(sim.swirl_energy() > 0.8);
}

#[test]
fn seasonal_modes_gold_petals_ash_render_distinctly_inside_dome() {
    let (w, h) = (200u32, 140u32);
    let geom = DomeGeometry::build(w, h, &mug_outline(), 1.6, &[], None);
    for kind in [
        DomeParticleKind::Snow,
        DomeParticleKind::Gold,
        DomeParticleKind::Petals,
        DomeParticleKind::Ash,
    ] {
        let mut sim = SnowDomeSim::new(geom.clone(), kind, false, 15);
        for _ in 0..45 {
            sim.step(1.0 / 30.0);
        }
        let mut out = Rgba::default();
        sim.render(&mut out, [1.0; 4]);
        let lit = out.data.chunks_exact(4).filter(|p| p[3] > 20).count();
        assert!(lit > 40, "{kind:?} rendered too few pixels: {lit}");
    }
}

#[test]
#[ignore = "exports raw RGBA panels for visual proof PNG"]
fn export_dome_over_your_mug_preview_panels() {
    let (pw, ph) = (480u32, 320u32);
    let mug = vec![[0.39, 0.50], [0.61, 0.52], [0.60, 0.78], [0.40, 0.78]];
    let geom = DomeGeometry::build(pw, ph, &mug, 1.6, &[], None);
    let mut sim = SnowDomeSim::new(geom.clone(), DomeParticleKind::Snow, false, 2026);
    for _ in 0..210 {
        sim.step(1.0 / 30.0);
    }
    let mut before = Rgba::default();
    sim.render(&mut before, [1.0; 4]);

    sim.shake();
    for _ in 0..2 {
        sim.step(1.0 / 30.0);
    }
    let mut after = Rgba::default();
    sim.render(&mut after, [1.0; 4]);

    // LUMAP_VISUAL_OUT, or the system's temporary folder.
    let dir = std::env::var_os("LUMAP_VISUAL_OUT")
        .map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(dir.join("dome_before.rgba"), &before.data).unwrap();
    std::fs::write(dir.join("dome_after.rgba"), &after.data).unwrap();
}

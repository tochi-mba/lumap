//! Unit tests for `map_room_cutouts` split out to keep the module under 1000 lines.

use super::*;
use crate::state::surface_shaped;
use lumap_core::project::demo_project;
use lumap_core::warp::{Quad, WarpKind};
use lumap_render::scene::{MaskRaster, Post, Scene, SurfaceDraw};

fn quad(x0: f64, y0: f64, x1: f64, y1: f64) -> WarpKind {
    WarpKind::Quad(Quad {
        corners: [
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ],
    })
}

#[test]
fn overlap_trims_leave_zero_double_lit_sibling_pixels() {
    let mut p = demo_project();
    p.surfaces.clear();
    let out = p.outputs[0].id.clone();
    p.surfaces.push(surface_shaped(
        "a",
        &out,
        "s",
        0,
        quad(0.1, 0.2, 0.6, 0.7),
        Vec::new(),
    ));
    p.surfaces.push(surface_shaped(
        "b",
        &out,
        "s",
        1,
        quad(0.4, 0.2, 0.9, 0.7),
        Vec::new(),
    ));
    let trimmed = apply_overlap_trims(&mut p, &["a".into(), "b".into()]);
    assert_eq!(trimmed, vec!["b".to_string()]);
    assert_eq!(p.surface("a").unwrap().masks.len(), 0);
    assert_eq!(p.surface("b").unwrap().masks.len(), 1);

    // Verify no pixel in the rendered 100x50 frame is covered by both surfaces.
    let frame = Arc::new(lumap_sources::Frame::from_fn(2, 2, |_, _| [255; 4]));
    let draw_for = |id: &str| {
        let s = p.surface(id).unwrap();
        let WarpKind::Quad(q) = &s.warp else {
            panic!("quad");
        };
        let mask = Arc::new(MaskRaster::from_masks_sized(&s.masks, 100, 50));
        let single = Scene {
            output_id: out.clone(),
            width: 100,
            height: 50,
            draws: vec![SurfaceDraw {
                id: id.into(),
                mesh: Arc::new(lumap_core::warp::Warp::tessellate(q, 1).unwrap()),
                frame: Arc::clone(&frame),
                look: None,
                source_id: "s".into(),
                opacity: 1.0,
                level: 1.0,
                tint: [1.0; 3],
                blend_mode: lumap_core::project::BlendMode::Normal,
                crop: lumap_core::project::Crop::default(),
                source_map: None,
                edge: None,
                mask,
            }],
            post: Post {
                blend: lumap_core::blend::EdgeBlend::none(),
                color: lumap_core::project::ColorAdjust::default(),
                master: 1.0,
                blackout: false,
            },
            beam: None,
            tile: None,
        };
        lumap_render::software::render_at(&single, 100, 50)
    };
    let img_a = draw_for("a");
    let img_b = draw_for("b");
    let double_lit = (0..50u32)
        .flat_map(|y| (0..100u32).map(move |x| (x, y)))
        .filter(|&(x, y)| img_a.get_pixel(x, y).0[0] > 200 && img_b.get_pixel(x, y).0[0] > 200)
        .count();
    assert_eq!(double_lit, 0, "found {double_lit} double-lit pixels");
}

#[test]
fn sync_parent_cutouts_moves_hole_with_child_in_one_undo_step() {
    let mut p = demo_project();
    p.surfaces.clear();
    let out = p.outputs[0].id.clone();
    let wall = surface_shaped("wall", &out, "s", 0, quad(0.0, 0.0, 1.0, 1.0), Vec::new());
    let door = surface_shaped("door", &out, "s", 1, quad(0.2, 0.2, 0.4, 0.6), Vec::new());
    let old = visible_outline(&door).unwrap();
    let hole = cutout_in_surface(&wall, &old).unwrap();
    let mut wall = wall;
    wall.masks.push(hole);
    p.surfaces.push(wall);
    p.surfaces.push(door);
    p.add_cut_by(
        "wall",
        CutEntry {
            child: "door".into(),
            when_hidden: CutWhenHidden::FillWall,
        },
    );
    let mut editor = Editor::new(p, None);
    let before_hole = editor.project.surface("wall").unwrap().masks[0].clone();

    assert!(editor.edit_named("Move door", |p| {
        if let Some(door) = p.surface_mut("door") {
            door.warp = quad(0.5, 0.2, 0.7, 0.6);
        }
        sync_parent_cutouts(p, "door", &old);
    }));

    let moved_hole = &editor.project.surface("wall").unwrap().masks[0];
    assert!((moved_hole.points[0].x - 0.5).abs() < 1e-9);
    assert!((moved_hole.points[1].x - 0.7).abs() < 1e-9);

    assert!(editor.undo());
    assert_eq!(
        editor.project.surface("wall").unwrap().masks[0],
        before_hole
    );
    assert!((editor.project.surface("door").unwrap().warp.outer_corners()[0].x - 0.2).abs() < 1e-9);
}

#[test]
fn hidden_stay_dark_child_keeps_footprint_dark_and_wall_lit() {
    let mut p = demo_project();
    p.surfaces.clear();
    let out = p.outputs[0].id.clone();
    p.surfaces.push(surface_shaped(
        "wall",
        &out,
        "s",
        0,
        quad(0.0, 0.0, 1.0, 1.0),
        Vec::new(),
    ));
    p.surfaces.push(surface_shaped(
        "box-tv",
        &out,
        "s",
        1,
        quad(0.3, 0.2, 0.7, 0.8),
        Vec::new(),
    ));
    apply_new_cutouts(&mut p, &["wall".into(), "box-tv".into()]);
    let mut editor = Editor::new(p, None);
    assert!(set_child_visible(&mut editor, "box-tv", false));
    assert!(!editor.project.surface("box-tv").unwrap().visible);

    let frame = Arc::new(lumap_sources::Frame::from_fn(2, 2, |_, _| [255; 4]));
    let draws: Vec<SurfaceDraw> = editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.visible)
        .map(|s| {
            let WarpKind::Quad(q) = &s.warp else {
                panic!("quad");
            };
            SurfaceDraw {
                id: s.id.clone(),
                mesh: Arc::new(lumap_core::warp::Warp::tessellate(q, 1).unwrap()),
                frame: Arc::clone(&frame),
                look: None,
                source_id: "s".into(),
                opacity: 1.0,
                level: 1.0,
                tint: [1.0; 3],
                blend_mode: lumap_core::project::BlendMode::Normal,
                crop: lumap_core::project::Crop::default(),
                source_map: None,
                edge: None,
                mask: Arc::new(MaskRaster::from_masks_sized(&s.masks, 100, 50)),
            }
        })
        .collect();
    let scene = Scene {
        output_id: out,
        width: 100,
        height: 50,
        draws,
        post: Post {
            blend: lumap_core::blend::EdgeBlend::none(),
            color: lumap_core::project::ColorAdjust::default(),
            master: 1.0,
            blackout: false,
        },
        beam: None,
        tile: None,
    };
    let img = lumap_render::software::render_at(&scene, 100, 50);
    let (mut lit_in_child, mut wall_px, mut unlit_wall) = (0usize, 0usize, 0usize);
    for y in 0..50u32 {
        for x in 0..100u32 {
            let v = img.get_pixel(x, y).0[0];
            if (30..70).contains(&x) && (10..40).contains(&y) {
                if v > 0 {
                    lit_in_child += 1;
                }
            } else {
                wall_px += 1;
                if v < 200 {
                    unlit_wall += 1;
                }
            }
        }
    }
    assert_eq!(lit_in_child, 0, "lit pixels inside hidden StayDark child");
    let unlit_share = unlit_wall as f64 / wall_px.max(1) as f64;
    assert!(unlit_share < 0.002, "unlit wall share {unlit_share:.5}");
}

#[test]
fn near_duplicates_grazing_and_guessed_surfaces_are_bounded() {
    let mut p = demo_project();
    p.surfaces.clear();
    let out = p.outputs[0].id.clone();
    // Ten near-identical copies (IoU >= 0.70) collapse to one instead of C(10, 2) = 45 cuts.
    let ids: Vec<String> = (0..10).map(|i| format!("w{i}")).collect();
    for (i, id) in ids.iter().enumerate() {
        let d = i as f64 * 0.003;
        p.surfaces.push(surface_shaped(
            id,
            &out,
            "s",
            i as i32,
            quad(0.1 + d, 0.1, 0.6 + d, 0.6),
            Vec::new(),
        ));
    }
    // Grazing < 1% overlap must not trigger a trim.
    p.surfaces.push(surface_shaped(
        "graze",
        &out,
        "s",
        11,
        quad(0.599, 0.1, 0.9, 0.6),
        Vec::new(),
    ));
    let mut all_ids = ids;
    all_ids.push("graze".into());
    let trimmed = apply_overlap_trims(&mut p, &all_ids);
    let kept_dups = (0..10)
        .filter(|i| p.surface(&format!("w{i}")).is_some())
        .count();
    assert_eq!(kept_dups, 1, "expected 1 kept duplicate, got {kept_dups}");
    assert!(trimmed.is_empty(), "expected no trims, got {trimmed:?}");
    assert_eq!(p.surface("w0").unwrap().masks.len(), 0);
    // A guessed surface never punches a hole out of another surface.
    let mut g = surface_shaped(
        "guess",
        &out,
        "s",
        12,
        quad(0.45, 0.15, 0.75, 0.45),
        Vec::new(),
    );
    g.guessed = Some(lumap_core::project::GuessedShape {
        why: ShapeGuess::Upright,
        corners: g.warp.outer_corners(),
    });
    p.surfaces.push(g);
    assert!(!try_trim_pair(&mut p, "guess", "w0", &HashMap::new()));
    assert_eq!(p.surface("w0").unwrap().masks.len(), 0);
}

#[test]
fn dark_obstacle_cutout_ignores_specks_and_fills_tv_reflection_hole() {
    let mut p = demo_project();
    p.surfaces.clear();
    let out = p.outputs[0].id.clone();
    p.surfaces.push(surface_shaped(
        "wall",
        &out,
        "s",
        0,
        quad(0.0, 0.0, 1.0, 1.0),
        Vec::new(),
    ));
    let mut scan = crate::scan::leaning_scan(&out);
    scan.photo = lumap_vision::Rgba::from_fn(120, 80, |x, y| {
        if (60..66).contains(&x) && (35..41).contains(&y) {
            return [220, 220, 220, 255];
        }
        if (40..90).contains(&x) && (20..60).contains(&y) {
            return [8, 8, 8, 255];
        }
        if (10..12).contains(&x) && (10..12).contains(&y) {
            return [5, 5, 5, 255];
        }
        [200, 200, 200, 255]
    });
    let found = vec![(Arc::new(scan), Vec::new())];
    apply_dark_obstacle_cutouts(&mut p, &found, &["wall".into()]);
    let wall = p.surface("wall").unwrap();
    assert_eq!(wall.masks.len(), 1, "expected one solid TV cutout mask");
    assert!(wall.masks[0].subtract);
    assert!(wall.masks[0].contains(Vec2::new(63.0 / 120.0, 38.0 / 80.0)));
}

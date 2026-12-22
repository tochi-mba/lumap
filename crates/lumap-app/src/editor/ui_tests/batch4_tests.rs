//! UI & integration regression tests for Batch 4 features:
//! - Ambient style packs (`"Style pack"` selector + per-piece override).
//! - Pre-wall ambient frame linter (`LabRequest::AmbientLint` + Ambient card findings).
//! - Glare & stray-light report (`"Check glare"`, one-click `"Dim wall-left a little"` & `"Cut this spot out of wall-left"`).
//! - Ambient follows a moved projector (8 px silent auto re-fit, 60 px alert + Redesign wizard).

#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use super::{click, harness, settle, workspace};
use crate::editor::follow::{self, FollowOutcome};
use crate::editor::{Editor, Selection};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use lumap_control::lab::{LabRequest, Reply};
use lumap_core::geom::Vec2;
use lumap_core::project::{demo_project, Piece, Source, SourceKind, Surface};
use lumap_core::style_pack::StylePack;
use lumap_core::warp::{Quad, WarpKind};
use lumap_vision::follow::CandidateFace;
use lumap_vision::glare::{GlareKind, GlareReport, GlareSpot};
use std::time::Instant;

fn tick_lab(h: &mut egui_kittest::Harness<'static, crate::editor::LumapApp>) {
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let mut lab = std::mem::take(&mut app.lab);
    lab.tick(app, &ctx, Instant::now());
    app.lab = lab;
}

#[test]
fn style_pack_selector_and_ambient_lint_route_work_in_ui() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.edit(|p| {
        p.sources.push(Source {
            id: "bright-white".into(),
            kind: SourceKind::Solid {
                color: [1.0, 1.0, 1.0, 1.0],
            },
        });
        p.ambient
            .put(Piece::new("glow", "wall-left", "bright-white"));
    });
    h.state_mut().editor.open_new_sources();
    h.state_mut().editor.poll_sources_now(true);

    // Lab lint endpoint inspects the rendered bright-white frame and flags border_bleed.
    let rx = h.state_mut().lab.submit(LabRequest::AmbientLint {
        surface: "wall-left".into(),
        png: None,
    });
    tick_lab(&mut h);
    match rx.try_recv().unwrap() {
        Reply::Json(v) => {
            assert_eq!(v["ok"], false);
            assert!(v["count"].as_u64().unwrap() >= 1);
            let findings = v["findings"].as_array().unwrap();
            assert!(findings.iter().any(|f| f["code"] == "border_bleed"));
        }
        other => panic!("expected lint json reply, got {other:?}"),
    }

    // Open Step 4 -> Room -> Ambient card: verify Style pack ComboBox & Check legibility button.
    workspace(&mut h, "Ambient");
    assert!(h.query_by_label("Check legibility").is_some());
    assert!(h
        .query_by_role_and_label(Role::ComboBox, "Style pack")
        .is_some());

    h.get_by_role_and_label(Role::ComboBox, "Style pack")
        .scroll_to_me();
    h.run_steps(20);
    h.get_by_role_and_label(Role::ComboBox, "Style pack")
        .click_accesskit();
    settle(&mut h);
    click(&mut h, "Neon");
    assert_eq!(
        h.state().editor.project.ambient.style_pack,
        Some(StylePack::Neon)
    );
}

#[test]
fn glare_report_dim_and_mask_update_surface_in_one_click() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().live.glare_reports.insert(
        "left".into(),
        GlareReport {
            projector: "left".into(),
            spots: vec![GlareSpot {
                kind: GlareKind::GlareHotspot,
                camera_rect: [20, 20, 100, 100],
                projector_rect: Some([384, 216, 768, 432]),
                projector_norm_rect: Some([0.2, 0.2, 0.4, 0.4]),
                mean_luma: 0.45,
                peak_luma: 0.85,
                surface_id: Some("wall-left".into()),
            }],
            max_window_luma: 0.45,
            stray_fraction: 0.0,
        },
    );

    workspace(&mut h, "Rig");
    click(&mut h, "left");
    assert!(h.query_by_label("Check glare").is_some());
    assert!(h.query_by_label("Dim wall-left a little").is_some());
    assert!(h.query_by_label("Cut this spot out of wall-left").is_some());

    let before_level = h.state().editor.project.surface("wall-left").unwrap().level;
    let before_masks = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .masks
        .len();

    click(&mut h, "Dim wall-left a little");
    assert!(
        h.state().editor.project.surface("wall-left").unwrap().level < before_level,
        "expected Dim button to lower surface level"
    );

    click(&mut h, "Cut this spot out of wall-left");
    let masks = &h.state().editor.project.surface("wall-left").unwrap().masks;
    assert_eq!(masks.len(), before_masks + 1);
    assert!(masks.last().unwrap().subtract);
}

#[test]
fn moved_projector_8px_refits_silently_and_60px_opens_redesign_wizard() {
    let mut p = demo_project();
    let tmpl = p.surfaces[0].clone();
    let src = p.sources[0].id.clone();
    for i in 1..=3 {
        let sid = format!("amb-{i}");
        p.surfaces.push(Surface {
            id: sid.clone(),
            output: "left".into(),
            source: src.clone(),
            warp: WarpKind::Quad(Quad {
                corners: [
                    Vec2::new(0.1, 0.1 * f64::from(i)),
                    Vec2::new(0.25, 0.1 * f64::from(i)),
                    Vec2::new(0.25, 0.1 * f64::from(i) + 0.1),
                    Vec2::new(0.1, 0.1 * f64::from(i) + 0.1),
                ],
            }),
            ..tmpl.clone()
        });
        p.ambient.put(Piece::new(&format!("piece-{i}"), &sid, &src));
    }

    let mut h = harness(Editor::new(p, None));

    // Redesign needs a camera mapping to anchor the new projector positions.
    let scan = crate::editor::wall::tests::leaning_scan("left");
    h.state_mut()
        .editor
        .project
        .output_mut("left")
        .unwrap()
        .scan = Some(scan.folder.to_string_lossy().into_owned());
    h.state_mut().editor.scans.put(scan);
    // 8 px move auto re-fits silently with zero alert.
    let small =
        follow::evaluate_slide(&mut h.state_mut().editor, "left", 8.0, 0.0, Vec::new(), &[]);
    assert!(matches!(small, FollowOutcome::AutoRefitted { .. }));
    assert!(h.state().live.moved_alert.is_none());

    // 60 px move alerts, disables affected pieces, and Redesign wizard re-places all 3 pieces.
    let target_q = |x: f64| {
        [
            Vec2::new(x, 0.2),
            Vec2::new(x + 0.2, 0.2),
            Vec2::new(x + 0.2, 0.5),
            Vec2::new(x, 0.5),
        ]
    };
    let candidates = vec![
        CandidateFace {
            name: "door-face".into(),
            proj_quad: target_q(0.05),
            area: 0.06,
            sharpness: Some(0.9),
            flatness: Some(0.9),
        },
        CandidateFace {
            name: "wall-mid".into(),
            proj_quad: target_q(0.35),
            area: 0.06,
            sharpness: Some(0.85),
            flatness: Some(0.95),
        },
        CandidateFace {
            name: "shelf-end".into(),
            proj_quad: target_q(0.65),
            area: 0.06,
            sharpness: Some(0.80),
            flatness: Some(0.85),
        },
    ];
    let big = follow::evaluate_slide(
        &mut h.state_mut().editor,
        "left",
        60.0,
        0.0,
        vec!["door-face".into()],
        &candidates,
    );
    let FollowOutcome::Alerted(alert) = big else {
        panic!("expected Alert for 60 px move");
    };
    assert_eq!(alert.proposals.len(), 3);
    h.state_mut().live.moved_alert = Some(alert);
    settle(&mut h);

    assert!(h.query_by_label(crate::editor::put_back::BUMPED).is_some());
    assert!(h.query_by_label("Put it back: left").is_some());
    assert!(h.query_by_label("Choose new places").is_some());
    assert!(h.query_by_label("Leave it where it is").is_some());

    click(&mut h, "Choose new places");
    assert!(h.query_by_label("Apply redesign").is_some());
    // Each face is told in words, not by a percentage.
    assert!(h
        .query_all_by_label_contains(", sharp, flat")
        .next()
        .is_some());
    assert!(h.query_all_by_label_contains("% match").next().is_none());
    click(&mut h, "Apply redesign");

    assert!(h.state().live.moved_alert.is_none());
    for i in 1..=3 {
        let s = h
            .state()
            .editor
            .project
            .surface(&format!("amb-{i}"))
            .unwrap();
        assert!(s.face_anchor.is_some());
        assert!(
            h.state()
                .editor
                .project
                .ambient
                .piece(&format!("piece-{i}"))
                .unwrap()
                .visible
        );
    }
    let _ = Selection::None;
}

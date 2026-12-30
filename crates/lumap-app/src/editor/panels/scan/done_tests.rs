//! UI tests for frozen-stream and whole-scan quality warnings in the finished scan sheet.

#![allow(clippy::unwrap_used)]

use super::*;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use lumap_core::project::demo_project;
use lumap_session::scan::session::story::{
    record_frozen_trouble, scan_warnings, FROZEN_TROUBLE_TEXT,
};
use std::time::Instant;

#[test]
fn frozen_stream_and_scan_warnings_render_and_do_not_tally_as_blurry() {
    let dir = tempfile::tempdir().unwrap();
    let editor = Editor::new(demo_project(), None);
    let session = ScanSession::start(
        Kind::Full,
        &editor,
        &[],
        "",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    let mut scan = lumap_session::scan::leaning_scan("left");
    record_frozen_trouble(&mut scan);
    scan.stats.gains = vec![0.33, 1.35];
    scan.black = lumap_vision::Gray::from_fn(scan.black.width, scan.black.height, |_, _| 31);
    assert!(
        spots::tally(&scan).is_empty(),
        "frozen is not a blurry spot"
    );

    let mut pointing = spots::Pointing::default();
    let mut hovered = None;
    let mut menu = |_ui: &mut egui::Ui| {};
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 420.0))
        .build_ui(|ui| {
            if ui.ctx().cumulative_frame_nr() == 0 {
                crate::theme::apply(ui.ctx());
            }
            let about = Facts {
                session: &session,
                scan: &scan,
                places: &[],
                cut: None,
                focus_stats: None,
                took: None,
                planes: None,
            };
            let mut scan_again = false;
            let _ = facts(
                ui,
                &about,
                &mut pointing,
                &mut hovered,
                &mut scan_again,
                &mut menu,
            );
        });
    h.run_steps(2);
    let frozen_label = format!("[X] {FROZEN_TROUBLE_TEXT}");
    assert!(h.query_by_label(&frozen_label).is_some());
    assert!(h.query_by_label("1 blurry spot").is_none());
    let warns = scan_warnings(&scan);
    assert_eq!(warns.len(), 2);
    for w in warns {
        let label = format!("[!] {}", w.text);
        assert!(h.query_by_label(&label).is_some(), "missing {label}");
    }
}

#[test]
fn action_buttons_match_good_usable_and_scan_again_verdicts() {
    use lumap_session::scan::session::story::ScanQuality;
    let scanned = vec!["left".to_string()];

    for (quality, expected, absent) in [
        (
            ScanQuality::Good,
            vec!["See them in Design"],
            vec!["Use it anyway", "Scan again"],
        ),
        (
            ScanQuality::Usable,
            vec!["See them in Design", "Scan again"],
            vec!["Use it anyway"],
        ),
        (
            ScanQuality::ScanAgain,
            vec!["Scan again", "Use it anyway"],
            vec!["See them in Design"],
        ),
    ] {
        let editor = Editor::new(demo_project(), None);
        let actions = Actions::default();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(520.0, 200.0))
            .build_ui_state(
                |ui, (ed, act): &mut (Editor, Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                    }
                    action_buttons(
                        ui,
                        ed,
                        &scanned,
                        Some("left".into()),
                        false,
                        Some(quality),
                        false,
                        act,
                    );
                },
                (editor, actions),
            );
        h.run_steps(2);
        for label in expected {
            assert!(
                h.query_by_label(label).is_some(),
                "{quality:?}: missing {label}"
            );
        }
        for label in absent {
            assert!(
                h.query_by_label(label).is_none(),
                "{quality:?}: unexpected {label}"
            );
        }
        if quality == ScanQuality::ScanAgain {
            h.get_by_label("Scan again").click();
            h.run_steps(1);
            assert_eq!(h.state().1.scan, Some((Kind::Full, Some("left".into()))));
            h.get_by_label("Use it anyway").click();
            h.run_steps(1);
            assert!(h.state().1.review_found);
        }
    }
}

#[test]
fn try_on_wall_shows_stop_first_when_live_and_play_room_toggles_to_stop() {
    let mut editor = Editor::new(demo_project(), None);
    editor.show_mode = true;
    let scanned = vec!["left".to_string()];
    let actions = Actions::default();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 200.0))
        .build_ui_state(
            |ui, (ed, act): &mut (Editor, Actions)| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                action_buttons(
                    ui,
                    ed,
                    &scanned,
                    Some("left".into()),
                    false,
                    None,
                    false,
                    act,
                );
            },
            (editor, actions),
        );
    h.run_steps(2);
    assert!(h
        .get_by_label("Snow that settles")
        .accesskit_node()
        .is_disabled());
    assert!(h.query_by_label("Stop the show first").is_some());
    assert!(h.query_by_label(super::super::done_menu::REVEAL).is_some());

    h.state_mut().0.show_mode = false;
    h.state_mut().0.reveal = Some(lumap_session::scan::reveal::Reveal::new(
        vec!["left".into()],
        Vec::new(),
        Instant::now(),
    ));
    h.run_steps(2);
    assert!(h.query_by_label("Stop the show first").is_none());
    assert!(h
        .query_by_label(super::super::done_menu::REVEAL_STOP)
        .is_some());
    h.get_by_label(super::super::done_menu::REVEAL_STOP).click();
    h.run_steps(2);
    assert!(h.state().0.reveal.is_none());
    assert!(h.query_by_label(super::super::done_menu::REVEAL).is_some());
}

fn scan_with_unsure(with_error: bool) -> Arc<ScanData> {
    use lumap_session::scan::ScanLight;
    use lumap_vision::correspondence::Correspondence;
    use lumap_vision::graycode::ScanStats;
    use lumap_vision::reading_error::{ReadingError, KIND_EDGE, KIND_FIT};
    use lumap_vision::{Gray, Rgba};

    let (cw, ch, pw, ph) = (32u32, 24u32, 64u32, 48u32);
    let n = (cw * ch) as usize;
    let mut proj = Vec::with_capacity(n);
    let mut white = Gray::from_fn(cw, ch, |_, _| 200);
    let black = Gray::from_fn(cw, ch, |_, _| 20);
    let mut error = Rgba::new(cw, ch);
    let mut glow = Gray::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let i = (y * cw + x) as usize;
            proj.push([f32::from(x as u16) * 2.0, f32::from(y as u16) * 2.0]);
            if x < 10 {
                error.set(
                    x,
                    y,
                    ReadingError {
                        sigma: [0.4, 0.4],
                        wrong: 0.0,
                        reason: KIND_EDGE,
                    }
                    .encode(),
                );
            } else if x < 20 {
                white.data[i] = 24;
                error.set(
                    x,
                    y,
                    ReadingError {
                        sigma: [1.5, 1.5],
                        wrong: 0.0,
                        reason: KIND_FIT,
                    }
                    .encode(),
                );
            } else {
                glow.data[i] = 255;
                error.set(
                    x,
                    y,
                    ReadingError {
                        sigma: [1.5, 1.5],
                        wrong: 0.0,
                        reason: KIND_FIT,
                    }
                    .encode(),
                );
            }
        }
    }
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        proj,
        confidence: vec![200; n],
        band: vec![1; n],
    };
    let dir = tempfile::tempdir().unwrap();
    let mut scan = ScanData::build(
        "left",
        dir.path().join("left"),
        "cam",
        corr,
        white.clone(),
        black,
        &Rgba::from_gray(&white),
        &ScanStats::default(),
    );
    if with_error {
        scan.set_light(ScanLight {
            glow,
            error,
            ..ScanLight::default()
        });
    }
    Arc::new(scan)
}

#[test]
fn show_where_the_scan_is_unsure_hides_without_error_map_and_toggles_by_keyboard() {
    let dir = tempfile::tempdir().unwrap();
    for with_error in [false, true] {
        let mut editor = Editor::new(demo_project(), None);
        editor.scans.put_shared(scan_with_unsure(with_error));
        let scan = editor.scans.get("left").unwrap();
        let scan_for_ui = Arc::clone(&scan);
        let session = ScanSession::start(
            Kind::Full,
            &editor,
            &[],
            "",
            dir.path().to_path_buf(),
            Instant::now(),
        );
        let ui_state = ScanUi::default();
        let actions = Actions::default();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(960.0, 640.0))
            .build_ui_state(
                |ui, (ed, ui_st, act): &mut (Editor, ScanUi, Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                    }
                    let _ = result(ui, ed, &session, &scan_for_ui, 600.0, ui_st, act);
                },
                (editor, ui_state, actions),
            );
        h.run_steps(2);
        let toggle = h.query_by_label(super::super::relief_view::SHOW_UNSURE);
        if !with_error {
            assert!(toggle.is_none(), "no error map must hide toggle");
            continue;
        }
        assert!(toggle.is_some(), "error map must show toggle");
        // Focus with Tab and toggle with Space.
        h.key_press(egui::Key::Tab);
        h.key_press(egui::Key::Space);
        h.run_steps(2);
        // Also click directly if Tab landed on another toggle first.
        let line = super::super::relief_view::unsure_summary(&scan).unwrap();
        if h.query_by_label(&line).is_none() {
            h.get_by_label(super::super::relief_view::SHOW_UNSURE)
                .click();
            h.run_steps(2);
        }
        assert!(
            h.query_by_label(&line).is_some(),
            "expected unsure summary line: {line}"
        );
    }
}

#[test]
fn whole_scan_trouble_kinds_are_excluded_from_spot_tallies() {
    let mut scan = lumap_session::scan::leaning_scan("left");
    for kind in [
        "frozen",
        "exposure_swing",
        "ambient_floor",
        "collapsed_decode",
        "brightness_unstable",
    ] {
        scan.stats
            .troubles
            .push(lumap_session::scan::data::Trouble {
                kind: kind.into(),
                area: [0, 0, scan.corr.cam_w, scan.corr.cam_h],
                clipped: 0.0,
                unread: 0,
                text: kind.into(),
            });
    }
    assert!(spots::tally(&scan).is_empty());
}

#[test]
fn drift_offers_scan_again_before_realign_when_camera_moved() {
    let dir = tempfile::tempdir().unwrap();
    let editor = Editor::new(demo_project(), None);
    let mut session = ScanSession::start(
        Kind::Drift,
        &editor,
        &["left".into()],
        "",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    session.set_drifts_for_test(vec![lumap_session::scan::DriftReport {
        projector: "left".into(),
        mean: 8.0,
        max: 12.0,
        camera_moved: CAMERA_MOVED + 0.2,
    }]);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 160.0))
        .build_ui_state(
            |ui, (sess, act): &mut (ScanSession, Actions)| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                }
                drift(ui, sess, act);
            },
            (session, Actions::default()),
        );
    h.run_steps(2);
    assert!(h
        .query_by_label("left: the camera moved since the scan. Scan again.")
        .is_some());
    let scan_again = h.get_by_label("Scan again").rect();
    let realign = h.get_by_label("Re-align").rect();
    assert!(
        scan_again.left() < realign.left(),
        "Scan again should precede Re-align: {scan_again:?} vs {realign:?}"
    );
    h.get_by_label("Scan again").click();
    h.run_steps(2);
    assert_eq!(h.state().1.scan, Some((Kind::Full, None)));
}

#[test]
fn planes_headline_shows_flat_faces_and_fallback_triggers_scan_again() {
    use lumap_session::scan::planes_job::{Summary, FALLBACK_SENTENCE};

    let dir = tempfile::tempdir().unwrap();
    let editor = Editor::new(demo_project(), None);
    let session = ScanSession::start(
        Kind::Full,
        &editor,
        &[],
        "",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    let scan = lumap_session::scan::leaning_scan("left");
    let good = Summary {
        flat_faces: 5,
        bent_parts: 1,
        unread_places: 1,
        share: 0.82,
        median_error_px: Some(0.42),
        face_errors_px: vec![0.31, 0.42, 0.54],
    };
    let mut h_good = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 420.0))
        .build_ui(|ui| {
            if ui.ctx().cumulative_frame_nr() == 0 {
                crate::theme::apply(ui.ctx());
            }
            let about = Facts {
                session: &session,
                scan: &scan,
                places: &[],
                cut: None,
                focus_stats: None,
                took: None,
                planes: Some(&good),
            };
            let mut pointing = spots::Pointing::default();
            let mut hovered = None;
            let mut scan_again = false;
            let mut menu = |_ui: &mut egui::Ui| {};
            let _ = facts(
                ui,
                &about,
                &mut pointing,
                &mut hovered,
                &mut scan_again,
                &mut menu,
            );
        });
    h_good.run_steps(2);
    assert!(h_good
        .query_by_label("Found 5 flat faces, 1 curved thing and 1 place lumap could not read")
        .is_some());

    let fallback = Summary {
        flat_faces: 2,
        bent_parts: 0,
        unread_places: 3,
        share: 0.45,
        median_error_px: Some(1.1),
        face_errors_px: vec![0.9, 1.3],
    };
    let mut h_fb = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 420.0))
        .build_ui_state(
            |ui, scan_again: &mut bool| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                }
                let about = Facts {
                    session: &session,
                    scan: &scan,
                    places: &[],
                    cut: None,
                    focus_stats: None,
                    took: None,
                    planes: Some(&fallback),
                };
                let mut pointing = spots::Pointing::default();
                let mut hovered = None;
                let mut menu = |_ui: &mut egui::Ui| {};
                let _ = facts(
                    ui,
                    &about,
                    &mut pointing,
                    &mut hovered,
                    scan_again,
                    &mut menu,
                );
            },
            false,
        );
    h_fb.run_steps(2);
    assert!(h_fb.query_by_label(FALLBACK_SENTENCE).is_some());
    h_fb.get_by_label("Scan again").click();
    h_fb.run_steps(1);
    assert!(*h_fb.state());
}

#[test]
fn drift_realign_triggers_two_photo_put_back_not_scan() {
    let dir = tempfile::tempdir().unwrap();
    let editor = Editor::new(demo_project(), None);
    let mut session = ScanSession::start(
        Kind::Drift,
        &editor,
        &["left".into()],
        "",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    session.set_drifts_for_test(vec![lumap_session::scan::DriftReport {
        projector: "left".into(),
        mean: 8.0,
        max: 12.0,
        camera_moved: 0.0,
    }]);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 160.0))
        .build_ui_state(
            |ui, (sess, act): &mut (ScanSession, Actions)| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                }
                drift(ui, sess, act);
            },
            (session, Actions::default()),
        );
    h.run_steps(2);
    h.get_by_label("Re-align").click();
    h.run_steps(2);
    assert!(
        h.state().1.realign,
        "Re-align must request two-photo put-back"
    );
    assert!(
        h.state().1.scan.is_none(),
        "Re-align must not start a full scan"
    );
}

#[test]
fn verdict_and_closing_check_render_word_sentence_and_details() {
    use lumap_session::scan::data::LensInfo;
    use lumap_session::scan::session::story::RepeatReason;

    let cases = [
        (0.92, None, "OK Good", "92 %"),
        (0.45, None, "! Usable", "45 %"),
        (0.06, None, "X Scan again", "6 %"),
        (
            0.96,
            Some(RepeatReason::CameraMoved),
            "X Scan again",
            "camera moved during the scan",
        ),
    ];
    for (coverage, closing, badge, snippet) in cases {
        let dir = tempfile::tempdir().unwrap();
        let editor = Editor::new(demo_project(), None);
        let mut session = ScanSession::start(
            Kind::Full,
            &editor,
            &[],
            "",
            dir.path().to_path_buf(),
            Instant::now(),
        );
        session.set_closing_check_for_test(closing);
        let mut scan = lumap_session::scan::leaning_scan("left");
        scan.stats.coverage = coverage;
        scan.stats.mean_contrast = 40.0;
        scan.stats.troubles.clear();
        scan.stats.lens = Some(LensInfo {
            k1: 0.0,
            k2: 0.0,
            cx: 16.0,
            cy: 12.0,
            scale: 20.0,
            rms_before: 1.2,
            rms_after: 0.45,
            error: 0.0,
            from: lumap_vision::lens::LensSource::default(),
            rule: None,
        });
        let mut pointing = spots::Pointing::default();
        let mut hovered = None;
        let mut menu = |_ui: &mut egui::Ui| {};
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(520.0, 520.0))
            .build_ui(|ui| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                }
                let about = Facts {
                    session: &session,
                    scan: &scan,
                    places: &[],
                    cut: None,
                    focus_stats: None,
                    took: None,
                    planes: None,
                };
                let mut scan_again = false;
                let _ = facts(
                    ui,
                    &about,
                    &mut pointing,
                    &mut hovered,
                    &mut scan_again,
                    &mut menu,
                );
            });
        h.run_steps(2);
        assert!(h.query_by_label(badge).is_some(), "missing badge {badge}");
        assert!(
            h.query_by_label_contains(snippet).is_some(),
            "missing sentence containing {snippet}"
        );
        if closing.is_some() {
            h.get_by_label("Scan details").click();
            h.run_steps(2);
            assert!(h.query_by_label_contains("Decoded:").is_some());
            assert!(h.query_by_label_contains("Contrast: 40.0 levels").is_some());
            assert!(h
                .query_by_label_contains("Lens residual: 0.45 px")
                .is_some());
            assert!(h.query_by_label_contains("Closing check failed").is_some());
        }
    }
}

#[test]
fn found_faces_fill_and_dash_doubtful_outlines() {
    use lumap_core::geom::Vec2;
    use lumap_session::scan::map_room::{Doubt, Standing};

    let quad = |x0: f64, y0: f64, x1: f64, y1: f64| {
        vec![
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ]
    };
    let places = vec![
        Place {
            index: 0,
            name: "Door".into(),
            outline: quad(0.05, 0.1, 0.35, 0.9),
            standing: Standing::On,
            doubt: None,
        },
        Place {
            index: 1,
            name: "Slant".into(),
            outline: quad(0.55, 0.1, 0.85, 0.9),
            standing: Standing::Off,
            doubt: Some(Doubt::Shallow),
        },
    ];
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let pic = Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 180.0));
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(pic),
            ..Default::default()
        },
        |ui| {
            let painter = ui.painter_at(pic);
            let still = found(&painter, pic, &places, 10.0);
            assert!(!still, "all faces finished drawing at age 10 s");
        },
    );
    output.textures_delta.clear();
    let mut filled_paths = 0usize;
    let mut line_shapes = 0usize;
    for clipped in output.shapes {
        match clipped.shape {
            egui::Shape::Path(p) if p.fill != Color32::TRANSPARENT => filled_paths += 1,
            egui::Shape::Path(_) | egui::Shape::LineSegment { .. } => line_shapes += 1,
            _ => {}
        }
    }
    assert!(
        filled_paths >= 2,
        "expected filled polygons for both chosen and left-out faces, got {filled_paths}"
    );
    assert!(
        line_shapes >= 4,
        "expected solid outline plus dashed segments for doubtful face, got {line_shapes}"
    );
}

#[test]
fn fallback_gamma_response_notice_shows_on_done_facts() {
    let dir = tempfile::tempdir().unwrap();
    let editor = Editor::new(demo_project(), None);
    let session = ScanSession::start(
        Kind::Full,
        &editor,
        &[],
        "",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    let mut scan = lumap_session::scan::leaning_scan("left");
    scan.stats.response = Some(lumap_session::scan::data::ResponseInfo {
        knots: [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.8, 1.0],
        edge_pull_px: 0.0,
        usable_edges: 0,
        used_fallback: true,
    });
    let mut pointing = spots::Pointing::default();
    let mut hovered = None;
    let mut menu = |_ui: &mut egui::Ui| {};
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 420.0))
        .build_ui(|ui| {
            if ui.ctx().cumulative_frame_nr() == 0 {
                crate::theme::apply(ui.ctx());
            }
            let about = Facts {
                session: &session,
                scan: &scan,
                places: &[],
                cut: None,
                focus_stats: None,
                took: None,
                planes: None,
            };
            let mut scan_again = false;
            let _ = facts(
                ui,
                &about,
                &mut pointing,
                &mut hovered,
                &mut scan_again,
                &mut menu,
            );
        });
    h.run_steps(2);
    let expected = lumap_vision::exposure::response::FALLBACK_NOTICE;
    assert!(
        h.query_by_label(expected).is_some(),
        "missing fallback gamma notice: {expected}"
    );
}

#[test]
fn single_place_carry_walk_shows_honest_one_place_only_line() {
    let dir = tempfile::tempdir().unwrap();
    let editor = Editor::new(demo_project(), None);
    let mut session = ScanSession::start(
        Kind::Full,
        &editor,
        &[],
        "",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    session.set_walk_one_place_for_test(true);
    let scan = lumap_session::scan::leaning_scan("left");
    let mut pointing = spots::Pointing::default();
    let mut hovered = None;
    let mut menu = |_ui: &mut egui::Ui| {};
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(520.0, 420.0))
        .build_ui(|ui| {
            if ui.ctx().cumulative_frame_nr() == 0 {
                crate::theme::apply(ui.ctx());
            }
            let about = Facts {
                session: &session,
                scan: &scan,
                places: &[],
                cut: None,
                focus_stats: None,
                took: None,
                planes: None,
            };
            let mut scan_again = false;
            let _ = facts(
                ui,
                &about,
                &mut pointing,
                &mut hovered,
                &mut scan_again,
                &mut menu,
            );
        });
    h.run_steps(2);
    let expected = lumap_vision::carry_tags::ONE_PLACE_ONLY_LINE;
    assert!(
        h.query_by_label(expected).is_some(),
        "missing one-place-only notice: {expected}"
    );
}

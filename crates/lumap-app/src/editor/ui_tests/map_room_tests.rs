//! A finished scan becomes a mapped room: one press on the finish sheet, or on the strip over
//! the canvas, makes a named surface on everything that is on, and one Undo takes them away.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::item;
use super::*;
use crate::editor::panels::scan::mapped::{DRAW_MYSELF, DRESS, EMPTY_HINT, EMPTY_TITLE, TAKE_AWAY};
use egui_kittest::kittest::NodeT;
use lumap_core::project::Placement;
use lumap_session::scan::map_room::{scan_of, LIVE};

/// A door with a panel in it, and a frame beside it, in a picture of 320 by 180.
const THINGS: [(&str, [f64; 4]); 3] = [
    ("Door", [190.0, 30.0, 80.0, 140.0]),
    ("Panel", [205.0, 50.0, 50.0, 50.0]),
    ("Frame", [30.0, 40.0, 90.0, 60.0]),
];

/// Puts a scan of the left projector that found `things` in the show, as taking one in does.
fn land(h: &mut Harness<'static, LumapApp>, things: &[(&str, [f64; 4])]) {
    let scan = scan_of("left", things);
    let _ = scan.trust();
    let folder = scan.folder.to_string_lossy().into_owned();
    let app = h.state_mut();
    app.editor.edit(|p| p.outputs[0].scan = Some(folder));
    app.editor.scans.put(scan);
}

/// An empty show with the finish sheet of a scan that found `things`.
fn finished(things: &[(&str, [f64; 4])]) -> Harness<'static, LumapApp> {
    let mut show = demo_project();
    show.surfaces.clear();
    let mut h = harness(Editor::new(show, None));
    h.state_mut().editor.edit(|p| {
        p.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
    });
    let actions = crate::editor::panels::Actions {
        scan: Some((crate::editor::scan::Kind::Full, Some("left".into()))),
        ..Default::default()
    };
    h.state_mut()
        .run_scan_action(&actions, std::time::Instant::now());
    h.run_steps(2);
    land(&mut h, things);
    h.state_mut().scan.as_mut().unwrap().set_done_for_test();
    settle(&mut h);
    let key = h
        .state()
        .editor
        .scans
        .get("left")
        .map(|s| std::sync::Arc::as_ptr(&s) as usize);
    if let Some(key) = key {
        let job = h.ctx.data(|d| {
            d.get_temp::<std::sync::Arc<std::sync::Mutex<lumap_session::scan::planes_job::Job>>>(
                egui::Id::unique("scan-done-planes-job"),
            )
        });
        if let Some(job) = job {
            for _ in 0..400 {
                if job.lock().unwrap().cached(key).is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
                h.run_steps(1);
            }
        }
    }
    settle(&mut h);
    h
}

fn surfaces(h: &Harness<'static, LumapApp>) -> Vec<String> {
    let made = &h.state().editor.project.surfaces;
    made.iter().map(|s| s.id.clone()).collect()
}

#[test]
fn one_press_maps_the_room_with_names_and_one_undo_takes_it_all_away() {
    let _settings = settings_guard();
    let mut h = finished(&THINGS);
    let steps = h.state().editor.history.undo_len();
    assert!(surfaces(&h).is_empty(), "a scan by itself adds nothing");

    click(&mut h, "Use these 3");
    assert_eq!(surfaces(&h), ["door", "frame", "panel"]);
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    assert!(
        h.state().panels.scan_sheet,
        "the sheet stays, to go on from"
    );
    assert!(h.query_by_label("Use these 3").is_none(), "not made twice");
    assert!(h.query_by_label("Door, in your show").is_some());

    // Undone with the sheet open: everything is on offer again.
    click(&mut h, TAKE_AWAY);
    assert!(surfaces(&h).is_empty());
    assert!(h.query_by_label("Use these 3").is_some());
}

#[test]
fn choose_myself_sits_beside_use_these_and_opens_design_review() {
    use crate::editor::panels::scan::mapped::CHOOSE_MYSELF;
    let _settings = settings_guard();
    let mut h = finished(&THINGS);
    assert!(h.query_by_label("Use these 3").is_some());
    assert!(h.query_by_label(CHOOSE_MYSELF).is_some());

    click(&mut h, CHOOSE_MYSELF);
    assert!(!h.state().panels.scan_sheet);
    assert!(h.state().canvas.show_found);
    assert!(surfaces(&h).is_empty(), "choosing myself adds nothing");
}

#[test]
fn a_place_is_switched_off_by_its_name_and_on_again_in_the_picture() {
    let _settings = settings_guard();
    let mut h = finished(&THINGS);
    click(&mut h, "Door, on");
    assert!(h.query_by_label("Door, off").is_some(), "it stays listed");
    assert!(h.query_by_label("Use these 2").is_some());

    // The frame, pressed in the picture: the picture is 16:9 like the pane it fills.
    let pane = h.get_by_label("What the projector sees").rect();
    let on_frame = pane.min + egui::vec2(75.0 / 320.0, 70.0 / 180.0) * pane.size();
    click_at(&mut h, on_frame);
    assert!(h.query_by_label("Frame, off").is_some());
    click_at(&mut h, on_frame);
    assert!(h.query_by_label("Frame, on").is_some());

    click(&mut h, "Use these 2");
    assert_eq!(surfaces(&h), ["frame", "panel"]);
    // What was left out can still be added, in a step of its own.
    click(&mut h, "Door, off");
    click(&mut h, "Use this one");
    assert_eq!(surfaces(&h).len(), 3);
}

#[test]
fn from_a_mapped_room_the_next_press_goes_to_the_library_with_all_of_it_selected() {
    let _settings = settings_guard();
    let mut h = finished(&THINGS);
    click(&mut h, "Use these 3");
    h.state_mut().editor.selection = Selection::None;
    h.state_mut().editor.extra_selected.clear();
    click(&mut h, DRESS);
    let app = h.state();
    assert!(!app.panels.scan_sheet);
    assert_eq!(
        app.panels.design_tab,
        crate::editor::panels::DesignTab::Library
    );
    assert_eq!(app.editor.selected_surfaces().len(), 3);
}

#[test]
fn a_scan_that_found_nothing_says_what_to_do_and_a_live_show_refuses() {
    let _settings = settings_guard();
    let mut h = finished(&[]);
    assert!(h.query_by_label(EMPTY_TITLE).is_some());
    assert!(h.query_by_label(EMPTY_HINT).is_some());
    assert!(h.query_by_label(DRAW_MYSELF).is_some());
    assert!(h.query_by_label("Use these").is_none());

    land(&mut h, &THINGS);
    h.state_mut().editor.show_mode = true;
    let projector = "left";
    crate::editor::panels::scan::mapped::use_them(&mut h.state_mut().editor, projector, true);
    assert!(surfaces(&h).is_empty());
    assert_eq!(h.state().editor.problem.as_deref(), Some(LIVE));
}

#[test]
fn messy_room_shows_more_found_expands_toggles_maps_and_undoes() {
    let _settings = settings_guard();
    let names: Vec<String> = (0..15).map(|i| format!("Panel {}", i + 1)).collect();
    let things: Vec<(&str, [f64; 4])> = names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let x = 10.0 + ((i % 5) as f64) * 60.0;
            let y = 10.0 + ((i / 5) as f64) * 55.0;
            (n.as_str(), [x, y, 45.0, 40.0])
        })
        .collect();
    let mut h = finished(&things);
    assert!(h.query_by_label("More found (5)").is_some());
    click(&mut h, "More found (5)");
    let extra_on = "Panel 11, on";
    let extra_off = "Panel 11, off";
    let before = h.query_all_by_label(extra_on).count();
    assert!(before >= 1, "expected expanded row {extra_on}");
    h.query_all_by_label(extra_on).last().unwrap().click();
    settle(&mut h);
    assert!(h.query_all_by_label(extra_off).count() >= 1);

    let steps = h.state().editor.history.undo_len();
    click(&mut h, "Use these 14");
    assert_eq!(surfaces(&h).len(), 14);
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    assert!(h.state_mut().editor.undo());
    assert!(surfaces(&h).is_empty());
}

#[test]
fn the_strip_over_the_canvas_does_the_same_and_a_click_on_an_outline_leaves_it_out() {
    let _settings = settings_guard();
    let mut show = demo_project();
    show.surfaces.clear();
    let mut h = harness(Editor::new(show, None));
    design_surfaces(&mut h);
    land(&mut h, &THINGS);
    h.state_mut().canvas.show_found = true;
    settle(&mut h);

    // Low in the door, clear of the panel in it and of the strip in the corner.
    let picture = h.state().canvas.last_rect.unwrap();
    let in_door = picture.min + egui::vec2(230.0 / 320.0, 150.0 / 180.0) * picture.size();
    click_at(&mut h, in_door);
    assert!(h.query_by_label("Use these 2").is_some());
    click(&mut h, "More");
    assert!(h.query_by_label("Combine into one surface").is_some());
    item(&mut h, "Door, off");
    assert!(h.query_by_label("Use these 3").is_some());
    h.key_press(Key::Escape);
    settle(&mut h);

    let steps = h.state().editor.history.undo_len();
    click(&mut h, "Use these 3");
    assert_eq!(surfaces(&h), ["door", "frame", "panel"]);
    assert!(!h.state().canvas.show_found);
    assert!(h.state_mut().editor.undo());
    assert!(surfaces(&h).is_empty());
    assert_eq!(h.state().editor.history.undo_len(), steps);
}

#[test]
fn combine_into_one_surface_creates_single_surface_and_undoes() {
    let _settings = settings_guard();
    let mut show = demo_project();
    show.surfaces.clear();
    let mut h = harness(Editor::new(show, None));
    design_surfaces(&mut h);
    land(&mut h, &THINGS);
    h.state_mut().canvas.show_found = true;
    settle(&mut h);

    let steps = h.state().editor.history.undo_len();
    click(&mut h, "More");
    item(&mut h, "Combine into one surface");
    let made = surfaces(&h);
    assert_eq!(made.len(), 1);
    let combined_id = &made[0];
    let status = h.state().editor.status.clone();
    assert!(
        status.starts_with(&format!("Made {combined_id}")),
        "unexpected status line: {status}"
    );
    let corners = h
        .state()
        .editor
        .project
        .surface(combined_id)
        .unwrap()
        .warp
        .outer_corners();
    assert!(corners.iter().all(|c| c.is_finite()), "{corners:?}");
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    assert!(h.state_mut().editor.undo());
    assert!(surfaces(&h).is_empty());
}

#[test]
fn remake_it_true_button_shows_for_legacy_surface_and_respects_lock() {
    let _settings = settings_guard();
    let mut h = finished(&THINGS);
    let legacy_id = h
        .state_mut()
        .editor
        .add_surface_shaped(
            "left",
            "legacy-wall",
            WarpKind::Quad(lumap_core::warp::Quad {
                corners: [
                    Vec2::new(0.2, 0.2),
                    Vec2::new(0.8, 0.2),
                    Vec2::new(0.8, 0.8),
                    Vec2::new(0.2, 0.8),
                ],
            }),
            Vec::new(),
        )
        .unwrap();
    h.state_mut().panels.scan_sheet = false;
    workspace(&mut h, "Design");
    h.state_mut().editor.select_surface(&legacy_id, false);
    settle(&mut h);
    click(&mut h, "Transform");
    settle(&mut h);

    assert!(h
        .query_by_label("This surface was made before lumap learned true shapes.")
        .is_some());
    assert!(h.query_by_label("Remake it true").is_some());
    let before_warp = h
        .state()
        .editor
        .project
        .surface(&legacy_id)
        .unwrap()
        .warp
        .clone();
    let before_steps = h.state().editor.history.undo_len();
    click(&mut h, "Remake it true");
    let after = h.state().editor.project.surface(&legacy_id).unwrap();
    if after.warp != before_warp || after.guessed.is_some() {
        assert_eq!(h.state().editor.history.undo_len(), before_steps + 1);
        assert!(h.state_mut().editor.undo());
        settle(&mut h);
        assert_eq!(
            h.state().editor.project.surface(&legacy_id).unwrap().warp,
            before_warp
        );
    }
    h.state_mut().editor.set_locked(&legacy_id, true);
    settle(&mut h);
    assert!(h
        .get_by_label("Remake it true")
        .accesskit_node()
        .is_disabled());
    h.state_mut().editor.set_locked(&legacy_id, false);
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(
        h.query_by_label("Remake it true").is_none(),
        "LIVE LOCK hides surface shape editing while the show is live"
    );
    assert_eq!(
        lumap_session::outline_surface::remake_surface_true(&mut h.state_mut().editor, &legacy_id),
        Err("Cannot change shapes while the show is live.".into())
    );
}

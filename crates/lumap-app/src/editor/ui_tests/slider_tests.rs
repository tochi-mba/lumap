//! Regression tests for live-drag sliders, single-undo coalescing, and Surface <-> Content navigation.

#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]

use super::super::LumapApp;
use super::*;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_core::project::{demo_project, GeneratorKind, NowPlaying, SourceKind, TestPattern};

fn slider_rect(h: &mut Harness<'static, LumapApp>, label: &str) -> egui::Rect {
    h.get_by_role_and_label(Role::Slider, label).scroll_to_me();
    settle(h);
    h.get_by_role_and_label(Role::Slider, label).rect()
}

#[test]
fn generator_speed_slider_retains_dragged_value_with_one_undo_step() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h.state_mut().editor.add_source(SourceKind::Generator {
        pattern: GeneratorKind::Plasma,
        speed: 1.0,
        color: [1.0; 4],
    });
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);

    let before_undo = h.state().editor.history.undo_len();
    let r = slider_rect(&mut h, "Animation speed");
    drag(
        &mut h,
        egui::pos2(r.center().x, r.center().y),
        egui::pos2(r.right() - 6.0, r.center().y),
    );
    let after = match &h.state().editor.project.source(&id).unwrap().kind {
        SourceKind::Generator { speed, .. } => *speed,
        other => panic!("unexpected source kind: {other:?}"),
    };
    assert!(after > 1.5, "expected speed > 1.5 after drag, got {after}");
    assert_eq!(h.state().editor.history.undo_len(), before_undo + 1);
    assert!(h.state_mut().editor.undo());
    let reverted = match &h.state().editor.project.source(&id).unwrap().kind {
        SourceKind::Generator { speed, .. } => *speed,
        other => panic!("unexpected source kind: {other:?}"),
    };
    assert_eq!(reverted, 1.0);
}

#[test]
fn cutout_feather_slider_retains_dragged_value_with_one_undo_step() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "2 Map");
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "+ cut-out");

    let before_undo = h.state().editor.history.undo_len();
    let r = slider_rect(&mut h, "Feather");
    drag(
        &mut h,
        egui::pos2(r.left() + 8.0, r.center().y),
        egui::pos2(r.right() - 8.0, r.center().y),
    );
    let feather = h.state().editor.project.surface("wall-left").unwrap().masks[0].feather;
    assert!(feather > 0.05, "expected feather > 0.05, got {feather}");
    assert_eq!(h.state().editor.history.undo_len(), before_undo + 1);
}

#[test]
fn now_playing_brightness_drag_does_not_flood_undo_stack() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h
        .state_mut()
        .editor
        .add_source(SourceKind::NowPlaying(NowPlaying::default()));
    h.state_mut().editor.selection = Selection::Source(id);
    settle(&mut h);

    let before_undo = h.state().editor.history.undo_len();
    let r = slider_rect(&mut h, "Now playing brightness");
    drag(
        &mut h,
        egui::pos2(r.right() - 10.0, r.center().y),
        egui::pos2(r.left() + 12.0, r.center().y),
    );
    assert_eq!(h.state().editor.history.undo_len(), before_undo + 1);
}

#[test]
fn surface_inspector_jumps_to_content_settings_and_returns_to_surface() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "3 Content");
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    let expected_source = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .source
        .clone();
    click(&mut h, "Edit content settings…");
    assert_eq!(
        h.state().editor.selection,
        Selection::Source(expected_source)
    );
    click(&mut h, "← Back to wall-left");
    assert_eq!(
        h.state().editor.selection,
        Selection::Surface {
            id: "wall-left".into(),
            mask: None
        }
    );
}

#[test]
fn source_inspector_edits_test_pattern_and_spout_sender() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let tp_id = h.state_mut().editor.add_source(SourceKind::TestPattern {
        pattern: TestPattern::Grid,
    });
    h.state_mut().editor.selection = Selection::Source(tp_id.clone());
    settle(&mut h);
    click(&mut h, "Test pattern");
    h.get_all_by_label("Grey ramp")
        .last()
        .unwrap()
        .scroll_to_me();
    settle(&mut h);
    h.get_all_by_label("Grey ramp").last().unwrap().click();
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.source(&tp_id).unwrap().kind,
        SourceKind::TestPattern {
            pattern: TestPattern::Ramp
        }
    );

    let sp_id = h.state_mut().editor.add_source(SourceKind::Spout {
        sender: String::new(),
    });
    h.state_mut().editor.selection = Selection::Source(sp_id.clone());
    settle(&mut h);
    let field = h.get_by_role_and_label(Role::TextInput, "Spout sender");
    field.focus();
    field.type_text("TouchDesigner");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.source(&sp_id).unwrap().kind,
        SourceKind::Spout {
            sender: "TouchDesigner".into()
        }
    );
}

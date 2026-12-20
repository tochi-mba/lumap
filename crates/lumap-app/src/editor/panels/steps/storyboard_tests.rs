//! Storyboard tests: the plain-English labels, the starter, the moment cards and their pills,
//! the beat flashes badge, and the song strip moving the playing moment.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::ui_tests::app;
use crate::editor::LumapApp;
use egui_kittest::kittest::{NodeT as _, Queryable};
use egui_kittest::Harness;
use lumap_core::project::demo_project;

fn settle(h: &mut Harness<'static, LumapApp>) {
    h.run_steps(4);
}

fn click(h: &mut Harness<'static, LumapApp>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    settle(h);
    h.get_by_label(label).click();
    settle(h);
}

fn perform_harness(editor: Editor) -> Harness<'static, LumapApp> {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, a: &mut LumapApp| a.frame(ui), app(editor));
    crate::theme::apply(&h.ctx);
    settle(&mut h);
    click(&mut h, "Perform");
    h
}

#[test]
fn plain_english_transition_and_timing_labels_match_presets() {
    assert_eq!(transition_label(0.0), "Snap on the beat");
    assert_eq!(transition_label(0.15), "Flash blackout");
    assert_eq!(transition_label(1.0), "Smooth fade (1 s)");
    assert_eq!(transition_label(3.0), "Slow melt (3 s)");
    assert_eq!(transition_label(5.0), "Smooth fade (5.0 s)");

    let mut e = Editor::new(demo_project(), None);
    e.store_moment();
    assert_eq!(timing_label(&e, 0, None), "Wait for my click");
    assert!(e.set_cue_stay_seconds(0, 10.0));
    assert_eq!(timing_label(&e, 0, Some(0.0)), "Stay for 10 s");
}

#[test]
fn storyboard_starter_captures_moments_presets_remixes_and_switches_views() {
    let mut h = perform_harness(Editor::new(demo_project(), None));
    assert!(h.query_by_label("Storyboard").is_some());
    assert!(h.query_by_label("Cue list").is_some());
    assert!(h.query_by_label("Start your show in 3 steps").is_some());

    click(&mut h, "Preview in Practice Wall");
    assert!(h.state().wall_sim.open);
    h.state_mut().wall_sim.open = false;
    settle(&mut h);

    click(&mut h, SAVE_MOMENT_CTA);
    assert_eq!(h.state().editor.project.cues.len(), 1);
    assert_eq!(h.state().editor.project.cues[0].name, "Moment 1");
    assert!(h.query_by_label("Room preview for Moment 1").is_some());
    assert!(h.query_by_label("Start your show in 3 steps").is_some());

    click(&mut h, SAVE_MOMENT_CTA);
    assert_eq!(h.state().editor.project.cues.len(), 2);
    assert!(h.query_by_label("Start your show in 3 steps").is_none());

    let before = h.state().editor.project.cues[0].values.clone();
    click(&mut h, "Remix look for Moment 1");
    assert_ne!(h.state().editor.project.cues[0].values, before);

    click(&mut h, "Timing for Moment 1: Wait for my click");
    click(&mut h, "Stay for 10 s");
    assert!(h
        .query_by_label("Timing for Moment 1: Stay for 10 s")
        .is_some());

    click(&mut h, "Transition for Moment 1: Smooth fade (1 s)");
    click(&mut h, "Snap on the beat");
    assert!(
        h.state().editor.project.cues[0].fade_seconds.abs() < 1e-9,
        "transition preset sets fade"
    );

    click(&mut h, "Duplicate Moment 1");
    assert_eq!(h.state().editor.project.cues.len(), 3);
    click(&mut h, "Delete Moment 1 copy");
    assert_eq!(h.state().editor.project.cues.len(), 2);

    click(&mut h, "Cue list");
    assert!(h.query_by_label("Running order").is_some());
    click(&mut h, "Storyboard");
    assert!(h.query_by_label(SAVE_MOMENT_CTA).is_some());
}

#[test]
fn storyboard_tucks_hits_behind_beat_flashes_badge() {
    let mut editor = Editor::new(demo_project(), None);
    editor.make_show(60.0);
    let mut h = perform_harness(editor);
    assert!(h.query_by_label("GO Hit").is_none());
    let first_badge = h
        .query_all_by_label_contains("Beat flashes for ")
        .next()
        .unwrap()
        .accesskit_node()
        .label()
        .unwrap()
        .clone();
    assert!(first_badge.ends_with(": On"), "{first_badge}");
    click(&mut h, &first_badge);
    let off_label = first_badge.replace(": On", ": Off");
    assert!(h.query_by_label(&off_label).is_some());
}

#[test]
fn storyboard_capture_shot_when_requested() {
    let Some(out) = std::env::var_os("LUMAP_STORYBOARD_SHOT") else {
        return;
    };
    let mut editor = Editor::new(demo_project(), None);
    editor.store_moment();
    editor.remix_cue(0);
    editor.store_moment();
    editor.remix_cue(1);
    editor.remix_cue(1);
    editor.store_moment();
    editor.rename_cue(0, "Verse - Warm gold");
    editor.rename_cue(1, "Chorus - Ocean cyan");
    editor.rename_cue(2, "Bridge - Sunset coral");
    editor.set_cue_stay_seconds(0, 10.0);
    editor.set_cue_fade(1, 0.0);
    editor.cue_go(0, 0.0);

    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::default())
        .build_ui_state(|ui, a: &mut LumapApp| a.frame(ui), app(editor));
    crate::theme::apply(&h.ctx);
    settle(&mut h);
    click(&mut h, "Perform");
    h.state_mut().wall_sim.open = true;
    settle(&mut h);
    let img = h.render().unwrap();
    let path = std::path::PathBuf::from(out);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    img.save(path).unwrap();
}

//! Picture shape in the surface inspector, through the real UI: Automatic and the three manual
//! choices, the point Fill keeps in view, the one press for every photo, and an undo step for
//! each.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::editor::panels::steps::media_fit::{ALL_LIKE_THIS, AUTOMATIC, POINT, POINT_RESET};
use eframe::egui::accesskit::Toggled;
use egui_kittest::kittest::NodeT;
use lumap_core::project::fit::FOCUS;
use lumap_core::project::{Fit, FitMode, GeneratorKind, LookTuning, Source, SourceKind};

/// wall-left's Transform tab. It shows a photo, and so does wall-right.
fn on_photo() -> Harness<'static, LumapApp> {
    let mut project = demo_project();
    project.sources.push(Source {
        id: "face".into(),
        kind: SourceKind::Image {
            path: "no-such-face.png".into(),
        },
    });
    for s in &mut project.surfaces {
        if ["wall-left", "wall-right"].contains(&s.id.as_str()) {
            s.source = "face".into();
            s.source_quad = None;
            s.locked = false;
        }
    }
    let mut h = harness(Editor::new(project, None));
    // The photo's file is not here: its picture is given.
    let face = lumap_sources::Frame::solid(64, 64, [120, 90, 80, 255]);
    let face = lumap_sources::StaticSource(std::sync::Arc::new(face));
    let sources = &mut h.state_mut().editor.sources;
    sources.insert("face".into(), Box::new(face));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    click(&mut h, "Transform");
    h
}

fn fit(h: &Harness<'static, LumapApp>, id: &str) -> Fit {
    h.state().editor.project.surface(id).unwrap().fit
}

fn undo_len(h: &Harness<'static, LumapApp>) -> usize {
    h.state().editor.history.undo_len()
}

fn selected(h: &Harness<'static, LumapApp>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn each_choice_is_one_press_and_one_undo_step() {
    let mut h = on_photo();
    assert_eq!(
        fit(&h, "wall-left"),
        Fit::default(),
        "a saved show keeps its look"
    );
    assert!(selected(&h, AUTOMATIC));
    assert!(!selected(&h, "Stretch"));
    let steps = undo_len(&h);
    click(&mut h, "Fill");
    assert_eq!(fit(&h, "wall-left").mode, FitMode::Fill);
    assert!(fit(&h, "wall-left").chosen);
    assert!(!selected(&h, AUTOMATIC));
    assert!(selected(&h, "Fill"));
    click(&mut h, "Whole picture");
    assert_eq!(fit(&h, "wall-left").mode, FitMode::Whole);
    assert!(fit(&h, "wall-left").chosen);
    assert_eq!(undo_len(&h), steps + 2);
    assert!(h.state_mut().editor.undo());
    settle(&mut h);
    assert_eq!(fit(&h, "wall-left").mode, FitMode::Fill);
    click(&mut h, AUTOMATIC);
    let photo = SourceKind::Image {
        path: "no-such-face.png".into(),
    };
    assert_eq!(fit(&h, "wall-left"), Fit::for_content(&photo));
    assert!(selected(&h, AUTOMATIC));
}

#[test]
fn automatic_restores_a_tall_scene_after_a_manual_choice() {
    let subway = SourceKind::Generator {
        pattern: GeneratorKind::NeonSubway,
        speed: 1.0,
        color: [1.0; 4],
        audio_reactive: false,
        beats_per_cycle: None,
        dial: None,
        restart_token: 0,
        own: LookTuning::default(),
    };
    let mut project = demo_project();
    project.sources.push(Source {
        id: "subway".into(),
        kind: subway.clone(),
    });
    if let Some(s) = project.surface_mut("wall-left") {
        s.source = "subway".into();
        s.source_quad = None;
        s.locked = false;
    }
    let mut h = harness(Editor::new(project, None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    click(&mut h, "Transform");
    assert!(selected(&h, AUTOMATIC));
    assert_eq!(
        lumap_sources::chosen_fit(&h.state().editor.project, "subway"),
        None
    );

    click(&mut h, "Stretch");
    assert!(fit(&h, "wall-left").chosen);
    assert_eq!(
        lumap_sources::chosen_fit(&h.state().editor.project, "subway"),
        Some(FitMode::Stretch)
    );
    assert!(!selected(&h, AUTOMATIC));

    click(&mut h, "Whole picture");
    assert_eq!(
        lumap_sources::chosen_fit(&h.state().editor.project, "subway"),
        Some(FitMode::Whole)
    );

    let steps = undo_len(&h);
    click(&mut h, AUTOMATIC);
    assert_eq!(fit(&h, "wall-left"), Fit::for_content(&subway));
    assert!(selected(&h, AUTOMATIC));
    assert_eq!(
        lumap_sources::chosen_fit(&h.state().editor.project, "subway"),
        None
    );
    assert_eq!(undo_len(&h), steps + 1);
    assert!(h.state_mut().editor.undo());
    settle(&mut h);
    assert_eq!(
        lumap_sources::chosen_fit(&h.state().editor.project, "subway"),
        Some(FitMode::Whole)
    );
}

#[test]
fn the_point_is_dragged_on_the_picture_moved_with_keys_and_put_back() {
    let mut h = on_photo();
    assert!(h.query_by_label(POINT).is_none(), "only Fill has a point");
    click(&mut h, "Fill");
    h.get_by_label(POINT).scroll_to_me();
    settle(&mut h);
    let steps = undo_len(&h);
    let rect = h.get_by_label(POINT).rect();
    drag(&mut h, rect.center(), rect.min + rect.size() * 0.25);
    let at = fit(&h, "wall-left").focus;
    // wall-left shows the left 60% of its content, so a quarter of the way is 0.25 / 0.6.
    assert!((at.x - 0.25 / 0.6).abs() < 0.03, "{at:?}");
    assert!((at.y - 0.25).abs() < 0.03, "{at:?}");
    assert_eq!(undo_len(&h), steps + 1, "one drag is one step");

    h.get_by_label(POINT).focus();
    settle(&mut h);
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    assert!((fit(&h, "wall-left").focus.x - at.x - 0.01).abs() < 1e-6);
    assert_eq!(undo_len(&h), steps + 2);

    click(&mut h, POINT_RESET);
    assert_eq!(fit(&h, "wall-left").focus, FOCUS);
    assert!(h.get_by_label(POINT_RESET).accesskit_node().is_disabled());
}

#[test]
fn one_press_fits_the_other_photos_the_same() {
    let mut h = on_photo();
    assert!(h.get_by_label(ALL_LIKE_THIS).accesskit_node().is_disabled());
    click(&mut h, "Fill");
    let steps = undo_len(&h);
    click(&mut h, ALL_LIKE_THIS);
    assert_eq!(fit(&h, "wall-right").mode, FitMode::Fill);
    assert_eq!(undo_len(&h), steps + 1);
    assert!(h.get_by_label(ALL_LIKE_THIS).accesskit_node().is_disabled());
}

#[test]
fn a_double_click_puts_the_point_back_as_one_undo_step() {
    let mut h = on_photo();
    click(&mut h, "Fill");
    let id = "wall-left";
    let mut off = fit(&h, id);
    off.focus.x = 0.9;
    assert!(h.state_mut().editor.set_fit(id, off));
    h.state_mut().editor.commit();
    h.get_by_label(POINT).scroll_to_me();
    settle(&mut h);
    let steps = undo_len(&h);
    let rect = h.get_by_label(POINT).rect();
    let spot = rect.min + rect.size() * 0.2;
    h.hover_at(spot);
    settle(&mut h);
    // Quicker than the harness's own quarter of a second a frame, which is no double click.
    for pressed in [true, false, true, false] {
        let now = h.ctx.input(|i| i.time);
        let input = h.input_mut();
        input.time = Some(now + 0.05);
        input.events.push(egui::Event::PointerButton {
            pos: spot,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    settle(&mut h);
    assert_eq!(fit(&h, id).focus, FOCUS);
    assert_eq!(undo_len(&h), steps + 1, "both clicks are one step");
    assert!(h.state_mut().editor.undo());
    assert_eq!(fit(&h, id), off);
}

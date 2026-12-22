//! What a Library tile says it needs, at the real Library: a camera, a controller with a gyro,
//! music; and the button for the day people decorate for that is near.

#![allow(clippy::unwrap_used)]

use super::pad_cards_tests::sony;
use super::*;
use crate::editor::camera::{fakes::listed, CameraHub};
use egui_kittest::kittest::NodeT;
use lumap_sources::live_input::camera::{CameraBackend, FakeCamera};
use lumap_sources::Frame;
use std::sync::Arc;

type Ui = Harness<'static, LumapApp>;

/// 14 December 2026, counted from 1 January 1970.
const DECEMBER: i64 = 20_801;

fn on_library() -> Ui {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.library.today = Some(DECEMBER - 166); // 1 July: no such day is near.
    design_library(&mut h);
    h
}

fn use_camera(h: &mut Ui, camera: FakeCamera) {
    let camera: Arc<dyn CameraBackend> = Arc::new(camera);
    h.state_mut().editor.cameras = Arc::clone(&camera);
    h.state_mut().camera = listed(CameraHub::new(camera));
    settle(h);
}

fn no_camera() -> FakeCamera {
    FakeCamera::stepped(
        Vec::new(),
        Arc::new(|_| Frame::solid(64, 36, [90, 90, 90, 255])),
    )
}

/// What a screen reader is told of the tile called `name`, beside its name.
fn says(h: &Ui, name: &str) -> String {
    let tile = h.get_by_label(name);
    tile.accesskit_node().description().unwrap_or_default()
}

/// Whether `words` are written somewhere in the window.
fn written(h: &Ui, words: &str) -> bool {
    fn has(shape: &egui::Shape, words: &str) -> bool {
        match shape {
            egui::Shape::Text(text) => text.galley.text() == words,
            egui::Shape::Vec(shapes) => shapes.iter().any(|s| has(s, words)),
            _ => false,
        }
    }
    h.output().shapes.iter().any(|s| has(&s.shape, words))
}

fn show(h: &mut Ui, tile: &str) {
    for frames in [20, 6] {
        h.get_by_label(tile).scroll_to_me();
        h.run_steps(frames);
    }
}

#[test]
fn tiles_say_that_there_is_no_camera_until_there_is_one() {
    let mut h = on_library();
    use_camera(&mut h, no_camera());
    show(&mut h, "Shadow fill");
    assert!(written(&h, "needs a camera"));
    for tile in ["Shadow fill", "Shadow monsters", "Paint with light"] {
        let said = says(&h, tile);
        assert!(
            said.contains("Needs a camera. There is no camera."),
            "{tile}: {said}"
        );
    }
    // Snow falls without one: it is not said to need it.
    let said = says(&h, "Snow that settles");
    assert!(said.contains("Runs without a camera"), "{said}");
    assert!(!said.contains("Needs a camera"), "{said}");
    assert!(!says(&h, "Trace the room").contains("camera"));

    use_camera(
        &mut h,
        FakeCamera::solid("plugged in (ui test)", 64, 36, [30, 30, 30, 255]),
    );
    show(&mut h, "Shadow fill");
    assert!(!written(&h, "needs a camera") && !written(&h, "no camera"));
    for tile in ["Shadow fill", "Paint with light", "Snow that settles"] {
        let said = says(&h, tile);
        assert!(said.contains("Uses the camera."), "{tile}: {said}");
        assert!(!said.contains("There is no camera"), "{tile}: {said}");
    }
}

#[test]
fn a_tile_that_draws_with_a_controller_says_so_while_it_is_greyed_out() {
    let mut h = on_library();
    let tile = "Paint with a controller";
    let greyed = |h: &Ui| h.get_by_label(tile).accesskit_node().is_disabled();
    show(&mut h, tile);
    assert!(greyed(&h) && written(&h, "needs a gyro"));
    assert!(says(&h, tile).contains("gyro-capable controller"));

    let mut pad = sony(0);
    pad.state.motion = true;
    h.state_mut().editor.set_pads(&[pad]);
    h.run_steps(1);
    assert!(!greyed(&h) && !written(&h, "needs a gyro"));
    assert!(!says(&h, tile).contains("gyro-capable controller"));
}

#[test]
fn the_audio_scope_says_it_needs_music_and_a_clock_needs_nothing() {
    let mut h = on_library();
    show(&mut h, "Audio scope");
    assert!(written(&h, "needs music"));
    assert!(says(&h, "Audio scope").contains("Needs music"));
    assert!(!says(&h, "Word clock").contains("Needs"));
}

#[test]
fn in_december_one_press_finds_what_suits_christmas() {
    let mut h = on_library();
    assert!(h.query_by_label_contains("Ideas for").is_none(), "July");
    h.state_mut().panels.library.today = Some(DECEMBER);
    settle(&mut h);
    click(&mut h, "Ideas for Christmas");
    assert_eq!(h.state().panels.library.search, "christmas");
    assert!(h.query_by_label("Frost crystal").is_some());
    assert!(h.query_by_label("Snow that settles").is_some());
    assert!(h.query_by_label("Campfire").is_none());
    click(&mut h, "Clear search");
    assert!(h.query_by_label("Ideas for Christmas").is_some());
}

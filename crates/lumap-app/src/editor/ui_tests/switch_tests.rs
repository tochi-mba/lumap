//! What the switches, the foldable cards and the messages of the editor have in common, each
//! pressed twice through the real UI.

#![allow(clippy::unwrap_used)]

use super::*;
use eframe::egui::accesskit::Toggled;
use egui_kittest::kittest::NodeT as _;

fn on(h: &Harness<'static, LumapApp>, name: &str) -> bool {
    h.get_by_label(name).accesskit_node().toggled() == Some(Toggled::True)
}

fn press(h: &mut Harness<'static, LumapApp>, name: &str) {
    h.get_by_label(name).click();
    settle(h);
}

#[test]
fn the_canvas_switches_go_on_and_off_in_one_place() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    for name in ["Snap", "Magnifier", "Edit on the wall"] {
        let (was, place) = (on(&h, name), h.get_by_label(name).rect());
        press(&mut h, name);
        assert_eq!(on(&h, name), !was, "{name}");
        assert_eq!(h.get_by_label(name).rect(), place, "{name} stays put");
        press(&mut h, name);
        assert_eq!(on(&h, name), was, "{name} again");
    }
}

#[test]
fn the_eye_and_the_lock_of_a_layer_say_what_they_are() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    assert!(on(&h, "Show wall-left") && !on(&h, "Lock wall-left"));
    press(&mut h, "Show wall-left");
    press(&mut h, "Lock wall-left");
    assert!(!on(&h, "Show wall-left") && on(&h, "Lock wall-left"));
    press(&mut h, "Show wall-left");
    press(&mut h, "Lock wall-left");
    assert!(on(&h, "Show wall-left") && !on(&h, "Lock wall-left"));
}

#[test]
fn a_tab_says_that_it_is_the_open_one() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    assert!(on(&h, "Surfaces") && !on(&h, "Library"));
    press(&mut h, "Library");
    assert!(!on(&h, "Surfaces") && on(&h, "Library"));
}

#[test]
fn blackout_is_put_on_and_ended_from_one_place_at_every_window_size() {
    use crate::editor::panels::shell::END_BLACKOUT;
    for width in [1000.0, 1280.0, 1536.0] {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(width, 800.0))
            .build_ui_state(
                |ui, app: &mut LumapApp| app.frame(ui),
                app(Editor::new(demo_project(), None)),
            );
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        let place = h.get_by_label("Blackout").rect();
        press(&mut h, "Blackout");
        assert!(h.state().editor.project.blackout, "{width}");
        assert!(h.get_by_label(END_BLACKOUT).rect().intersects(place));
        press(&mut h, END_BLACKOUT);
        assert!(!h.state().editor.project.blackout, "{width}");
        // Put on from somewhere else, the button knows.
        h.state_mut().editor.project.blackout = true;
        settle(&mut h);
        assert!(h.query_by_label("Blackout").is_none());
        press(&mut h, END_BLACKOUT);
        assert!(!h.state().editor.project.blackout, "{width}");
    }
}

#[test]
fn what_could_not_be_done_stays_until_it_is_closed() {
    const WHY: &str = "A made-up reason: open a projector first.";
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.problem(WHY);
    settle(&mut h);
    // Longer than a piece of news is shown.
    std::thread::sleep(std::time::Duration::from_millis(4300));
    settle(&mut h);
    assert_eq!(h.state().panels.error.as_deref(), Some(WHY));
    assert!(h.query_all_by_label(WHY).next().is_some());
    press(&mut h, "Dismiss");
    assert!(h.state().panels.error.is_none());
    assert!(
        h.state().editor.problem.is_none(),
        "it does not come back by itself"
    );
}

/// What only a right-click did before has a "..." that Tab reaches.
#[test]
fn tiles_and_rows_have_a_menu_without_a_right_click() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Design");
    // A row of the surface tree: the "..." is on the one that is in hand.
    h.state_mut().editor.select_surface("logo", false);
    settle(&mut h);
    assert!(h.query_by_label("More for wall-left").is_none());
    press(&mut h, "More for logo");
    press(&mut h, "Send to back");
    let order = h.state().editor.project.surfaces_for_output("right");
    assert_eq!(order[0].id, "logo");

    // A tile of the library: while it is on, and for who comes by with the keyboard.
    design_library(&mut h);
    assert!(h.query_by_label("More for Campfire").is_none());
    click(&mut h, "Campfire");
    assert!(h.state().editor.project.source("look-campfire").is_some());
    click(&mut h, "More for Campfire");
    assert!(h
        .query_by_label(crate::editor::panels::steps::library_menu::INSPECT)
        .is_some());
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_the_switches() {
    let Some(dir) = std::env::var_os("LUMAP_PICTURES").map(PathBuf::from) else {
        return;
    };
    let _settings = settings_guard();
    std::fs::create_dir_all(&dir).unwrap();
    for (size, name) in [([1400.0, 900.0], "wide"), ([900.0, 640.0], "narrow")] {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::from(size))
            .renderer(egui_kittest::wgpu::WgpuTestRenderer::default())
            .build_ui_state(
                |ui, app: &mut LumapApp| app.frame(ui),
                app(Editor::new(demo_project(), None)),
            );
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        design_surfaces(&mut h);
        h.state_mut().editor.select_surface("wall-left", false);
        settle(&mut h);
        let picture = h.render().unwrap();
        picture
            .save(dir.join(format!("controls 01 Design switches, {name}.png")))
            .unwrap();
        workspace(&mut h, "Interactive");
        let picture = h.render().unwrap();
        picture
            .save(dir.join(format!("controls 02 Interactive cards, {name}.png")))
            .unwrap();
    }
}

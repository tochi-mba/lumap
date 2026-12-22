//! The steps lumap does at once for a greyed control: a surface, a tick, an unlocked or copied
//! surface, a view of the Practice wall. Each is pressed through the real panels, and the
//! control it stood beside is live after it.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::{item, right_click_at};
use super::*;
use crate::editor::canvas_menu::{BEND, PASTE_HERE};
use crate::editor::panels::missing::{self, Press, Step};
use crate::editor::panels::shell::Workspace;
use crate::editor::panels::steps::map::ADD_MENU;
use crate::settings::{WallSimModeSetting, WallSimSettings};
use egui_kittest::kittest::NodeT as _;
use lumap_core::project::{NowPlaying, Project, SourceKind};

const ADD_FOR_GRAB: &str = "Add a surface, to grab and move things";
const GRAB: &str = "Grab & move in the room";

/// The demo show with nothing mapped.
fn unmapped() -> Project {
    let mut project = demo_project();
    project.surfaces.clear();
    project.ambient.pieces.clear();
    project
}

fn greyed(h: &Harness<'static, LumapApp>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

fn has(h: &Harness<'static, LumapApp>, label: &str) -> bool {
    h.query_by_label(label).is_some()
}

/// Where normalised point `p` of the projector picture is on screen now.
fn on_canvas(h: &Harness<'static, LumapApp>, p: Vec2) -> egui::Pos2 {
    Mapping {
        rect: h.state().canvas.last_rect.unwrap(),
    }
    .to_screen(p)
}

#[test]
fn a_wall_is_mapped_from_ambient_and_what_waited_for_it_is_live() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(unmapped(), None));
    workspace(&mut h, "Ambient");
    assert!(greyed(&h, GRAB));
    click(&mut h, ADD_FOR_GRAB);
    assert_eq!(h.state().editor.project.surfaces.len(), 1);
    assert_eq!(h.state().panels.workspace, Workspace::Ambient, "still here");
    assert_eq!(h.state().editor.selection, Selection::None);
    assert!(h.state().panels.missing.is_none(), "nothing to offer");
    assert!(!has(&h, ADD_FOR_GRAB));
    assert!(!h.state().editor.grab_config().enabled, "that step only");
    click(&mut h, GRAB);
    assert!(h.state().editor.grab_config().enabled);

    // Undo takes the two apart again.
    h.state_mut().editor.undo();
    h.state_mut().editor.undo();
    assert!(h.state().editor.project.surfaces.is_empty());
}

#[test]
fn without_a_projector_the_first_step_is_a_projector_and_the_next_a_surface() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(Project::default(), None));
    workspace(&mut h, "Ambient");
    click(&mut h, "Add a projector, to grab and move things");
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    assert!(h.state().editor.project.surfaces.is_empty(), "one step");
    click(&mut h, ADD_FOR_GRAB);
    assert_eq!(h.state().editor.project.surfaces.len(), 1);
    assert!(!greyed(&h, GRAB));
}

#[test]
fn an_empty_room_gets_a_clock_and_can_be_shown() {
    let _settings = settings_guard();
    let mut project = demo_project();
    project.ambient.pieces.clear();
    let mut h = harness(Editor::new(project, None));
    workspace(&mut h, "Ambient");
    assert!(greyed(&h, "Room: On Now"));
    click(&mut h, "Add a clock, to have something to show");
    assert_eq!(h.state().editor.project.ambient.pieces.len(), 1);
    assert!(!h.state().editor.ambient.asked_for(), "not shown by itself");
    assert!(!greyed(&h, "Room: On Now"));
    h.state_mut().editor.undo();
    assert!(h.state().editor.project.ambient.pieces.is_empty());
}

#[test]
fn vibration_and_then_blackout_are_put_right_beside_the_rumble_test() {
    const TICK: &str = "Turn on Vibration, to set its strength and test it";
    const LIGHT: &str = "End blackout, to test the rumble";
    let _settings = settings_guard();
    let mut project = demo_project();
    project.game.vibration = false;
    project.blackout = true;
    let mut h = harness(Editor::new(project, None));
    workspace(&mut h, "Interactive");
    assert!(greyed(&h, "Test rumble"));
    assert!(!has(&h, LIGHT), "one step at a time");
    click(&mut h, TICK);
    assert!(h.state().editor.project.game.vibration);
    assert!(h.state().editor.project.blackout, "that step only");
    assert!(greyed(&h, "Test rumble"));
    click(&mut h, LIGHT);
    assert!(!h.state().editor.project.blackout);
    assert!(!greyed(&h, "Test rumble"));
    assert!(!has(&h, TICK) && !has(&h, LIGHT));
}

#[test]
fn muted_game_sound_is_heard_again_from_beside_its_volume() {
    let _settings = settings_guard();
    let mut editor = Editor::new(demo_project(), None);
    editor.game.sfx_muted = true;
    let mut h = harness(editor);
    workspace(&mut h, "Interactive");
    click(&mut h, "Unmute the game sounds, to set how loud it is");
    assert!(!h.state().editor.game.sfx_muted);
    assert!(!has(&h, "Unmute the game sounds, to set how loud it is"));
}

#[test]
fn a_panel_gets_its_own_colour_and_undo_takes_it_back() {
    const OWN: &str = "Give it its own colour, to pick what this panel wears";
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h
        .state_mut()
        .editor
        .add_source(SourceKind::NowPlaying(NowPlaying::default()));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    design_library(&mut h);
    let coloured = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::NowPlaying(np) => np.color.is_some(),
        other => panic!("not a now playing panel: {other:?}"),
    };
    click(&mut h, OWN);
    assert!(coloured(&h));
    assert!(!has(&h, OWN));
    h.state_mut().editor.undo();
    assert!(!coloured(&h));
}

#[test]
fn a_locked_surface_is_unlocked_from_its_menu_and_then_bent_with_one_press() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h.state_mut().editor.set_locked("wall-left", true);
    settle(&mut h);
    let centre = on_canvas(&h, Vec2::new(0.5, 0.5));
    right_click_at(&mut h, centre);
    item(&mut h, "Unlock this surface, to bend it or match its shape");
    assert!(!h.state().editor.is_locked("wall-left"));
    assert!(matches!(surface_warp(&h, "wall-left"), WarpKind::Quad(_)));
    settle(&mut h);
    item(&mut h, &format!("{BEND}, now it is unlocked"));
    assert!(matches!(surface_warp(&h, "wall-left"), WarpKind::Bezier(_)));
    assert!(h.state().panels.missing.is_none(), "offered once");
}

#[test]
fn the_selected_surface_is_copied_from_the_empty_canvas_and_pasted_there() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h.state_mut().editor.edit(|p| {
        if let Some(s) = p.surface_mut("wall-left") {
            s.warp = WarpKind::Quad(lumap_core::warp::Quad {
                corners: [
                    Vec2::new(0.6, 0.2),
                    Vec2::new(0.8, 0.2),
                    Vec2::new(0.8, 0.4),
                    Vec2::new(0.6, 0.4),
                ],
            });
        }
    });
    settle(&mut h);
    let spot = Vec2::new(0.25, 0.7);
    let at = on_canvas(&h, spot);

    // Nothing selected: which one to copy is not lumap's to guess.
    right_click_at(&mut h, at);
    assert!(greyed(&h, PASTE_HERE));
    assert!(!has(&h, "Copy the selected surface, to paste it here"));
    h.key_press(egui::Key::Escape);
    settle(&mut h);

    h.state_mut().editor.select_surface("wall-left", false);
    settle(&mut h);
    let count = h.state().editor.project.surfaces.len();
    right_click_at(&mut h, at);
    item(&mut h, "Copy the selected surface, to paste it here");
    assert_eq!(h.state().editor.project.surfaces.len(), count, "no paste");
    settle(&mut h);
    item(&mut h, &format!("{PASTE_HERE}, now it is copied"));
    let surfaces = &h.state().editor.project.surfaces;
    assert_eq!(surfaces.len(), count + 1);
    let pasted = surfaces.iter().find(|s| s.id == "wall-left-copy").unwrap();
    assert!(pasted.warp.centre().distance(spot) < 0.01);
}

#[test]
fn the_only_surface_is_selected_for_a_cut_out() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);
    click(&mut h, ADD_MENU);
    item(&mut h, "Select the surface, to cut a shape out of it");
    settle(&mut h);
    let masks = |h: &Harness<'static, LumapApp>| {
        let s = h.state().editor.project.surface("wall-left").unwrap();
        s.masks.len()
    };
    assert_eq!(masks(&h), 0);
    item(&mut h, "Add cut-out, now one is selected");
    assert_eq!(masks(&h), 1);
}

#[test]
fn the_practice_wall_leaves_side_by_side_for_the_touch_simulator() {
    const SWITCH: &str = "Switch to Simulated, to use the touch simulator";
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.wall_sim = WallSimSettings::default();
    h.state_mut().wall_sim.open = true;
    settle(&mut h);
    assert!(!has(&h, SWITCH));
    click(&mut h, "Side by side");
    assert!(greyed(&h, "Sim: Off"));
    click(&mut h, SWITCH);
    assert_eq!(
        h.state().settings.wall_sim.mode,
        WallSimModeSetting::SimulatedWall
    );
    assert!(!greyed(&h, "Sim: Off"));

    click(&mut h, "Room and light");
    item(&mut h, "Switch to Side by side, to turn its divider");
    click(&mut h, "Room and light");
    assert!(!greyed(&h, "Flip wipe axis"));
    h.state_mut().settings.wall_sim = WallSimSettings::default();
}

#[test]
fn a_press_that_reaches_a_live_show_changes_nothing() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(unmapped(), None));
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    let step = Step::AddSurface;
    let wants = Vec::new();
    missing::post(&h.ctx, Press::Do { step, wants });
    settle(&mut h);
    assert!(h.state().editor.project.surfaces.is_empty());
    assert!(missing::take(&h.ctx).is_none(), "and it does not wait");
}

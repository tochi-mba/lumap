//! Choosing built-in looks through the real UI: the welcome chips, the surface inspector and
//! the "+ content" menu grouped by category.

use super::*;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::looks::find;
use lumap_core::project::{demo_project, BlendMode, GeneratorKind, SourceKind};
use lumap_core::warp::Quad;

#[test]
fn a_welcome_chip_puts_the_look_on_every_surface_and_closes_the_welcome() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.home = true;
    settle(&mut h);
    click(&mut h, "Campfire");
    let state = h.state();
    assert!(!state.panels.home);
    assert_eq!(
        state.panels.workspace,
        crate::editor::panels::shell::Workspace::Design
    );
    assert_eq!(
        state.panels.design_tab,
        crate::editor::panels::DesignTab::Library
    );
    assert!(state
        .editor
        .project
        .surfaces
        .iter()
        .all(|s| s.source == "look-campfire"));
    assert!(matches!(
        state.editor.project.source("look-campfire").unwrap().kind,
        SourceKind::Generator {
            pattern: GeneratorKind::Fire,
            ..
        }
    ));
    assert_eq!(state.editor.status, "Campfire on every surface");
    // One undo puts every surface back.
    click(&mut h, "Undo");
    assert!(h
        .state()
        .editor
        .project
        .surfaces
        .iter()
        .all(|s| s.source != "look-campfire"));
}

#[test]
fn the_surface_inspector_applies_the_chosen_look_to_that_surface() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    design_library(&mut h);
    click(&mut h, "Night windows");
    let p = &h.state().editor.project;
    let left = p.surface("wall-left").unwrap();
    assert_eq!(left.source, "look-night-windows");
    assert_eq!(left.blend_mode, BlendMode::Normal);
    assert_ne!(
        p.surface("wall-right").unwrap().source,
        "look-night-windows"
    );
}

#[test]
fn the_wheels_that_turn_go_on_the_chosen_surface_and_one_undo_takes_them_off() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.clone();
    design_library(&mut h);
    click(&mut h, "Wheels that turn");
    let p = &h.state().editor.project;
    assert_eq!(
        p.surface("wall-left").unwrap().source,
        "look-wheels-that-turn"
    );
    assert_eq!(
        p.source("look-wheels-that-turn").unwrap().kind,
        find("Wheels that turn").unwrap().source_kind()
    );
    click(&mut h, "Undo");
    assert_eq!(h.state().editor.project.surfaces, before.surfaces);
}

#[test]
fn hand_in_the_door_applies_shows_dial_and_undoes() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.surfaces.clone();
    design_library(&mut h);
    click(&mut h, "Hand in the door");
    let p = &h.state().editor.project;
    assert_eq!(
        p.surface("wall-left").unwrap().source,
        "look-hand-in-the-door"
    );
    assert_eq!(
        p.source("look-hand-in-the-door").unwrap().kind,
        find("Hand in the door").unwrap().source_kind()
    );
    assert!(h
        .query_all_by_label_contains("Who is there (hand, two hands, cat's paws)")
        .next()
        .is_some());
    click(&mut h, "Undo");
    assert_eq!(h.state().editor.project.surfaces, before);
}

#[test]
fn mirror_ball_spots_go_on_the_chosen_surface_and_one_undo_takes_them_away() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.surfaces.clone();
    design_library(&mut h);
    click(&mut h, "Mirror ball spots");
    let p = &h.state().editor.project;
    assert_eq!(
        p.surface("wall-left").unwrap().source,
        "look-mirror-ball-spots"
    );
    assert_eq!(
        p.source("look-mirror-ball-spots").unwrap().kind,
        find("Mirror ball spots").unwrap().source_kind()
    );
    click(&mut h, "Undo");
    assert_eq!(h.state().editor.project.surfaces, before);
}

#[test]
fn the_door_is_a_loudspeaker_goes_on_the_chosen_surface_and_one_undo_takes_it_away() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.surfaces.clone();
    design_library(&mut h);
    click(&mut h, "The door is a loudspeaker");
    let p = &h.state().editor.project;
    let left = p.surface("wall-left").unwrap();
    assert_eq!(left.source, "look-the-door-is-a-loudspeaker");
    assert_eq!(left.blend_mode, BlendMode::Normal);
    assert!(matches!(
        p.source("look-the-door-is-a-loudspeaker").unwrap().kind,
        SourceKind::Generator {
            pattern: GeneratorKind::LoudspeakerDoor,
            audio_reactive: true,
            ..
        }
    ));
    // Its own setting is among the look's, under its own name.
    h.state_mut().editor.selection = Selection::Source("look-the-door-is-a-loudspeaker".into());
    settle(&mut h);
    assert!(h.query_all_by_label("How far the cones move").count() > 0);
    click(&mut h, "Undo");
    assert_eq!(h.state().editor.project.surfaces, before);
}

#[test]
fn written_in_the_steam_goes_on_the_chosen_surface_and_one_undo_takes_it_off() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.surfaces.clone();
    design_library(&mut h);
    click(&mut h, "Written in the steam");
    let p = &h.state().editor.project;
    assert_eq!(
        p.surface("wall-left").unwrap().source,
        "look-written-in-the-steam"
    );
    assert!(matches!(
        p.source("look-written-in-the-steam").unwrap().kind,
        SourceKind::Generator {
            pattern: GeneratorKind::WrittenInTheSteam,
            ..
        }
    ));
    click(&mut h, "Undo");
    assert_eq!(h.state().editor.project.surfaces, before);
}

#[test]
fn the_source_menu_groups_generators_by_category() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_library(&mut h);
    click(&mut h, "+ Add");
    click(&mut h, "Generator");
    // Two "Nature"s: the open menu's and the library's category header; take the menu item.
    h.get_all_by_label("Nature").next().unwrap().click();
    settle(&mut h);
    click(&mut h, "Generator: Northern lights");
    // It comes as its look does, not plain white.
    let aurora = find("Northern lights").unwrap().source_kind();
    assert!(h
        .state()
        .editor
        .project
        .sources
        .iter()
        .any(|s| s.kind == aurora));
}

#[test]
fn two_birds_go_on_the_chosen_surface_and_start_again_from_their_settings() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    design_library(&mut h);
    click(&mut h, "Two birds on a wire");
    let id = "look-two-birds-on-a-wire";
    let restarts = |h: &Harness<'static, LumapApp>| {
        let p = &h.state().editor.project;
        match p.source(id).unwrap().kind {
            SourceKind::Generator {
                pattern: GeneratorKind::TwoBirds,
                audio_reactive: true,
                restart_token,
                ..
            } => restart_token,
            _ => panic!("the birds, moving with the music"),
        }
    };
    let p = &h.state().editor.project;
    assert_eq!(p.surface("wall-left").unwrap().source, id);
    assert_eq!(restarts(&h), 0);
    // The evening has a beginning, and its settings go back to it.
    h.state_mut().editor.selection = Selection::Source(id.into());
    settle(&mut h);
    let how_long = GeneratorKind::TwoBirds.dial().unwrap().label;
    assert!(h.query_all_by_label(how_long).next().is_some());
    click(&mut h, "Start again");
    assert_eq!(restarts(&h), 1);
}

#[test]
fn a_look_keeps_its_colour_on_a_second_surface_until_it_is_reset() {
    let blue = [0.1, 0.2, 1.0, 1.0];
    let own = find("Campfire").unwrap().source_kind();
    let kind = |h: &Harness<'static, LumapApp>| {
        let p = &h.state().editor.project;
        p.source("look-campfire").unwrap().kind.clone()
    };
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    design_library(&mut h);
    click(&mut h, "Campfire");
    assert_eq!(kind(&h), own, "a first choice is the look as it comes");
    h.state_mut().editor.edit_source("look-campfire", |k| {
        if let SourceKind::Generator { color, speed, .. } = k {
            (*color, *speed) = (blue, 0.4);
        }
    });
    let mine = kind(&h);
    // The same look on the other wall is the same content: blue there too.
    // It is the other projector's, and the layers show one projector at a time.
    design_surfaces(&mut h);
    click(&mut h, "right");
    click(&mut h, "wall-right");
    design_library(&mut h);
    click(&mut h, "Campfire");
    let p = &h.state().editor.project;
    assert_eq!(p.surface("wall-right").unwrap().source, "look-campfire");
    assert_eq!(kind(&h), mine);
    assert!(
        h.state().editor.status.contains("as it already is"),
        "{}",
        h.state().editor.status
    );
    // The way back, in its settings, and one undo to take that back.
    h.state_mut().editor.selection = Selection::Source("look-campfire".into());
    settle(&mut h);
    click(&mut h, "Reset this look");
    assert_eq!(kind(&h), own);
    click(&mut h, "Undo");
    assert_eq!(kind(&h), mine);
}

#[test]
fn a_look_set_to_flash_too_fast_says_so_where_the_speed_is() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    design_library(&mut h);
    click(&mut h, "Disco floor");
    h.state_mut().editor.selection = Selection::Source("look-disco-floor".into());
    settle(&mut h);
    let warned = |h: &Harness<'static, LumapApp>| {
        h.query_all_by_label_contains("no faster than at speed 1.5")
            .count()
    };
    assert_eq!(warned(&h), 0, "safe as it comes");
    h.state_mut().editor.edit_source("look-disco-floor", |k| {
        if let SourceKind::Generator { speed, .. } = k {
            *speed = 4.0;
        }
    });
    settle(&mut h);
    assert!(warned(&h) >= 1);
}

#[test]
fn the_library_lays_the_edges_of_the_room_over_every_scanned_projector() {
    let mut p = demo_project();
    p.outputs[0].scan = Some("demo.scan/left".into());
    p.outputs[1].scan = Some("demo.scan/right".into());
    let mut h = harness(Editor::new(p, None));
    design_library(&mut h);
    h.get_by_label("Room view of");
    // On, off again from the same place, and on.
    let bare = h.state().editor.project.surfaces.clone();
    let put_over = crate::editor::panels::steps::roomview::PUT_OVER;
    let take_off = crate::editor::panels::steps::roomview::TAKE_OFF;
    click(&mut h, put_over);
    assert_ne!(h.state().editor.project.surfaces, bare);
    click(&mut h, take_off);
    assert_eq!(h.state().editor.project.surfaces, bare);
    click(&mut h, put_over);
    let p = &h.state().editor.project;
    assert!(matches!(
        &p.source("room-edges").unwrap().kind,
        SourceKind::RoomEdges { projector, .. } if projector == "left"
    ));
    assert_eq!(
        p.source("room-room-edges").map(|s| &s.kind),
        Some(&SourceKind::RoomView {
            content: "room-edges".into()
        })
    );
    let outputs: Vec<&str> = p
        .surfaces
        .iter()
        .filter(|s| s.source == "room-room-edges")
        .map(|s| s.output.as_str())
        .collect();
    assert_eq!(outputs, ["left", "right"]);
    // The room view's own panel: what it shows and each projector's share.
    h.state_mut().editor.selection = Selection::Source("room-room-edges".into());
    settle(&mut h);
    h.get_by_label("Shows");
    h.get_by_label("left: its scan is not in yet");
    h.get_by_label("Lay over every scanned projector");
}

#[test]
fn somebodys_in_there_lights_round_the_chosen_door_and_one_undo_takes_it_away() {
    let mut h = harness(Editor::new(door_demo(0.8), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.clone();
    design_library(&mut h);
    click(&mut h, "Somebody's in there");
    let behind = lumap_core::behind_door::behind_id("wall-left");
    let p = &h.state().editor.project;
    // A surface behind the door, a little larger, carries the light; the door shows black.
    let light = p.surface(&behind).unwrap();
    assert_eq!(light.source, "look-somebodys-in-there");
    assert_eq!(light.blend_mode, BlendMode::Screen);
    assert!(matches!(
        p.source("look-somebodys-in-there").unwrap().kind,
        SourceKind::Generator {
            pattern: GeneratorKind::SomebodysInThere,
            audio_reactive: true,
            ..
        }
    ));
    let door = p.surface("wall-left").unwrap();
    assert!(matches!(
        p.source(&door.source).unwrap().kind,
        SourceKind::Solid {
            color: [0.0, 0.0, 0.0, 1.0]
        }
    ));
    assert_eq!(p.surfaces.len(), before.surfaces.len() + 1);
    assert_ne!(p.surface("wall-right").unwrap().source, door.source);
    // One undo takes the light's surface away and gives the door back what it showed.
    click(&mut h, "Undo");
    let p = &h.state().editor.project;
    assert!(p.surface(&behind).is_none());
    assert_eq!(p.surfaces, before.surfaces);
}

/// The demo show with `wall-left` a door-sized surface whose bottom is `bottom` down the
/// picture.
fn door_demo(bottom: f64) -> lumap_core::project::Project {
    let mut p = demo_project();
    p.surface_mut("wall-left").unwrap().warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.4, 0.3),
            Vec2::new(0.6, 0.3),
            Vec2::new(0.6, bottom),
            Vec2::new(0.4, bottom),
        ],
    });
    p
}

#[test]
fn a_door_the_projector_does_not_reach_below_gets_no_floor_light_and_says_why() {
    use lumap_core::behind_door::sides;
    let mut h = harness(Editor::new(door_demo(1.05), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    design_library(&mut h);
    click(&mut h, "Somebody's in there");
    assert_eq!(
        sides::off(&h.state().editor.project, "wall-left"),
        [false, false, true, false]
    );
    // The door's own panel shows the side off, and why, and turns it back on by hand.
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    h.get_by_label(sides::OUT_OF_REACH);
    click(&mut h, sides::Side::Bottom.label());
    assert_eq!(
        sides::off(&h.state().editor.project, "wall-left"),
        [false; 4]
    );
    // And off again, now as a person's choice; one undo is one switch.
    click(&mut h, sides::Side::Top.label());
    assert!(sides::off(&h.state().editor.project, "wall-left")[0]);
    click(&mut h, "Undo");
    assert_eq!(
        sides::off(&h.state().editor.project, "wall-left"),
        [false; 4]
    );
}

#[test]
fn a_door_with_no_wall_in_the_picture_is_refused_in_plain_words() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut()
        .editor
        .project
        .surface_mut("wall-left")
        .unwrap()
        .warp = WarpKind::Quad(Quad::full_frame());
    let before = h.state().editor.project.clone();
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    design_library(&mut h);
    click(&mut h, "Somebody's in there");
    let state = h.state();
    assert_eq!(state.editor.project.surfaces, before.surfaces);
    assert_eq!(state.editor.status, lumap_core::behind_door::sides::NOWHERE);
}

#[test]
fn colours_you_made_up_goes_on_a_surface_and_can_be_started_again() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.surfaces.clone();
    design_library(&mut h);
    click(&mut h, "Colours you made up");
    let id = "look-colours-you-made-up";
    let p = &h.state().editor.project;
    assert_eq!(p.surface("wall-left").unwrap().source, id);
    let own = find("Colours you made up").unwrap().source_kind();
    assert_eq!(p.source(id).unwrap().kind, own);
    // One undo takes it off the wall, and one redo puts it back.
    click(&mut h, "Undo");
    assert_eq!(h.state().editor.project.surfaces, before);
    click(&mut h, "Redo");
    let p = &h.state().editor.project;
    assert_eq!(p.surface("wall-left").unwrap().source, id);
    // Its settings have its staring time and run it from its beginning.
    h.state_mut().editor.selection = Selection::Source(id.into());
    settle(&mut h);
    assert!(h
        .query_all_by_label("Staring time (12 to 30 s)")
        .next()
        .is_some());
    click(&mut h, "Start again");
    assert!(matches!(
        h.state().editor.project.source(id).unwrap().kind,
        SourceKind::Generator {
            restart_token: 1,
            ..
        }
    ));
}

#[test]
fn flame_organ_goes_on_a_surface_and_shows_its_dial_and_music_warning() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.surfaces.clone();
    design_library(&mut h);
    click(&mut h, "Flame organ");
    let id = "look-flame-organ";
    let p = &h.state().editor.project;
    assert_eq!(p.surface("wall-left").unwrap().source, id);
    let own = find("Flame organ").unwrap().source_kind();
    assert_eq!(p.source(id).unwrap().kind, own);
    click(&mut h, "Undo");
    assert_eq!(h.state().editor.project.surfaces, before);
    click(&mut h, "Redo");
    h.state_mut().editor.selection = Selection::Source(id.into());
    settle(&mut h);
    assert!(h.query_all_by_label("Flames (5 to 24)").next().is_some());
    assert!(h
        .query_by_label("This look needs the music to do anything.")
        .is_none());
    click(&mut h, "Move with the music");
    assert!(h
        .query_by_label("This look needs the music to do anything.")
        .is_some());
}

#[test]
fn theatre_curtain_is_in_the_library_and_exposes_its_opening_dial() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.surfaces.clone();
    design_library(&mut h);
    click(&mut h, "Theatre curtain");
    let id = "look-theatre-curtain";
    let p = &h.state().editor.project;
    assert_eq!(p.surface("wall-left").unwrap().source, id);
    let own = find("Theatre curtain").unwrap().source_kind();
    assert_eq!(p.source(id).unwrap().kind, own);
    click(&mut h, "Undo");
    assert_eq!(h.state().editor.project.surfaces, before);
    click(&mut h, "Redo");
    h.state_mut().editor.selection = Selection::Source(id.into());
    settle(&mut h);
    assert!(h.query_all_by_label("How far it opens").next().is_some());
}

#[test]
fn the_sleeping_door_goes_on_a_surface_with_its_dial() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.surfaces.clone();
    design_library(&mut h);
    click(&mut h, "The sleeping door");
    let id = "look-the-sleeping-door";
    let p = &h.state().editor.project;
    assert_eq!(p.surface("wall-left").unwrap().source, id);
    let own = find("The sleeping door").unwrap().source_kind();
    assert_eq!(p.source(id).unwrap().kind, own);
    click(&mut h, "Undo");
    assert_eq!(h.state().editor.project.surfaces, before);
    click(&mut h, "Redo");
    h.state_mut().editor.selection = Selection::Source(id.into());
    settle(&mut h);
    assert!(h
        .query_all_by_label("How lightly it sleeps")
        .next()
        .is_some());
}

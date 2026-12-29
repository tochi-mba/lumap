//! The light and relief room effects in the editor: their tuning in the content panel and
//! their actions in the command palette.

use super::*;
use lumap_core::project::{ChristmasMood, RoomEffect, RoomTuning, SourceKind};

fn room(effect: RoomEffect) -> SourceKind {
    SourceKind::Room {
        projector: "left".into(),
        effect,
        color: [1.0; 4],
        speed: 1.0,
        text: String::new(),
        tuning: RoomTuning::default(),
    }
}

fn tuning_of(h: &Harness<'static, LumapApp>, id: &str) -> RoomTuning {
    match h.state().editor.project.source(id).map(|s| &s.kind) {
        Some(SourceKind::Room { tuning, .. }) => *tuning,
        _ => panic!("{id} is not a room source"),
    }
}

#[test]
fn a_light_effect_shows_its_tuning_with_midi_learn_and_the_first_seven_do_too() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h
        .state_mut()
        .editor
        .add_source(room(RoomEffect::Topography));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);
    // A preview that arrives between a click's aim and its press moves the rows, and an edit
    // starts the source again: the picture is put back before each click.
    set_test_preview(&mut h, &id);
    for slider in ["Intensity", "Audio reactivity"] {
        assert!(
            h.query_by_role_and_label(Role::Slider, slider).is_some(),
            "{slider}"
        );
    }
    for check in ["Respect keep-dark clutter", "Live camera reaction"] {
        assert!(
            h.query_by_role_and_label(Role::CheckBox, check).is_some(),
            "{check}"
        );
    }
    for param in [
        "intensity",
        "audio_react",
        "respect_clutter",
        "camera_react",
    ] {
        let learn = format!("MIDI learn /source/{id}/{param}");
        assert!(h.query_by_label(&learn).is_some(), "{learn}");
    }
    // The scan layers it reads, as badges.
    assert!(h.query_by_label("Reads the scan's").is_some());
    // Turning the camera's reaction on is an edit of the source, undone in one step.
    assert!(!tuning_of(&h, &id).camera_react);
    click(&mut h, "Live camera reaction");
    assert!(tuning_of(&h, &id).camera_react);
    set_test_preview(&mut h, &id);
    click(&mut h, "Respect keep-dark clutter");
    assert!(!tuning_of(&h, &id).respect_clutter);
    assert!(h.state_mut().editor.undo());
    assert!(tuning_of(&h, &id).respect_clutter);
    // Arming MIDI learn for the intensity.
    settle(&mut h);
    set_test_preview(&mut h, &id);
    click(&mut h, &format!("MIDI learn /source/{id}/intensity"));
    assert_eq!(
        h.state().editor.midi_learn.as_ref().map(|(a, _)| a.clone()),
        Some(format!("/source/{id}/intensity"))
    );

    // Every one of the first seven effects shows its usable tuning controls too.
    for effect in [
        RoomEffect::Trace,
        RoomEffect::Letters,
        RoomEffect::ShadowFill,
        RoomEffect::ShadowMonsters,
        RoomEffect::Bounce,
        RoomEffect::MarbleRun,
    ] {
        let fx = h.state_mut().editor.add_source(room(effect));
        h.state_mut().editor.selection = Selection::Source(fx.clone());
        settle(&mut h);
        set_test_preview(&mut h, &fx);
        for slider in ["Intensity", "Audio reactivity"] {
            assert!(
                h.query_by_role_and_label(Role::Slider, slider).is_some(),
                "{effect:?} missing {slider}"
            );
        }
        let has_clutter = effect
            .scan_tags()
            .contains(&lumap_core::project::ScanLayer::Clutter);
        assert_eq!(
            h.query_by_role_and_label(Role::CheckBox, "Respect keep-dark clutter")
                .is_some(),
            has_clutter,
            "{effect:?} Respect keep-dark clutter"
        );
        assert!(
            h.query_by_label("Live camera reaction").is_none(),
            "{effect:?} should not show Live camera reaction"
        );
        assert!(
            h.query_by_label("Follows the game controller once it is located in the room.")
                .is_some(),
            "{effect:?} missing controller note"
        );
    }

    // Snow shows its tuning too, and driving Intensity through the UI updates it in one undo step.
    let snow = h.state_mut().editor.add_source(room(RoomEffect::Snow));
    h.state_mut().editor.selection = Selection::Source(snow.clone());
    settle(&mut h);
    set_test_preview(&mut h, &snow);
    assert!(h
        .query_by_role_and_label(Role::Slider, "Intensity")
        .is_some());
    assert!(h.query_by_label("Live camera reaction").is_none());
    let before_intensity = tuning_of(&h, &snow).intensity;
    let steps = h.state().editor.history.undo_len();
    h.get_by_role_and_label(Role::Slider, "Intensity")
        .scroll_to_me();
    h.run_steps(24);
    let r = h.get_by_role_and_label(Role::Slider, "Intensity").rect();
    drag(
        &mut h,
        egui::pos2(r.center().x, r.center().y),
        egui::pos2(r.left() + r.width() * 0.2, r.center().y),
    );
    let after_intensity = tuning_of(&h, &snow).intensity;
    assert!(
        (after_intensity - before_intensity).abs() > 0.05,
        "Intensity slider moved: {before_intensity} -> {after_intensity}"
    );
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    assert!(h.state_mut().editor.undo());
    assert!((tuning_of(&h, &snow).intensity - before_intensity).abs() < 1e-6);

    // Shadow portals read sound, camera, and controller too.
    let portals = h
        .state_mut()
        .editor
        .add_source(room(RoomEffect::ShadowPortals));
    h.state_mut().editor.selection = Selection::Source(portals);
    settle(&mut h);
    assert!(h
        .query_by_role_and_label(Role::Slider, "Audio reactivity")
        .is_some());
    assert!(h
        .query_by_label("Follows the game controller once it is located in the room.")
        .is_some());
}

#[test]
fn christmas_room_is_dressed_from_its_panel_and_no_other_effect_shows_that() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h
        .state_mut()
        .editor
        .add_source(room(RoomEffect::ChristmasRoom));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);
    set_test_preview(&mut h, &id);
    assert!(h
        .query_by_role_and_label(Role::Slider, "Falling snow")
        .is_some());
    click(&mut h, "Tree of light");
    assert!(!tuning_of(&h, &id).christmas.tree);
    set_test_preview(&mut h, &id);
    click(&mut h, "Christmas visitors");
    assert!(!tuning_of(&h, &id).christmas.visitors);
    assert!(h.state_mut().editor.undo());
    assert!(tuning_of(&h, &id).christmas.visitors, "one step back");
    settle(&mut h);
    set_test_preview(&mut h, &id);
    click(&mut h, "Christmas lights");
    click(&mut h, "White and icy");
    assert_eq!(tuning_of(&h, &id).christmas.mood, ChristmasMood::Icy);
    // Another effect has none of it.
    let other = h.state_mut().editor.add_source(room(RoomEffect::Kintsugi));
    h.state_mut().editor.selection = Selection::Source(other);
    settle(&mut h);
    assert!(h.query_by_label("Tree of light").is_none());
}

#[test]
fn the_palette_puts_a_light_effect_across_the_room() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    settle(&mut h);
    assert!(h.state().panels.palette.open);
    h.state_mut().panels.palette.query = "Apply room effect: Kintsugi".into();
    h.state_mut().panels.palette.selected = 0;
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(!h.state().panels.palette.open);
    let kintsugi = h.state().editor.project.sources.iter().any(|s| {
        matches!(
            s.kind,
            SourceKind::Room {
                effect: RoomEffect::Kintsugi,
                ..
            }
        )
    });
    assert!(kintsugi, "Kintsugi is live");
    let id = h.state().editor.project.sources.iter().find_map(|s| {
        matches!(
            &s.kind,
            SourceKind::Room {
                effect: RoomEffect::Kintsugi,
                ..
            }
        )
        .then(|| s.id.clone())
    });
    let Some(id) = id else {
        panic!("no Kintsugi source");
    };
    assert_eq!(
        colour_of(&h, &id),
        RoomEffect::Kintsugi.default_color(),
        "in its own colour, not white"
    );
}

fn colour_of(h: &Harness<'static, LumapApp>, id: &str) -> [f32; 4] {
    match h.state().editor.project.source(id).map(|s| &s.kind) {
        Some(
            SourceKind::Room { color, .. }
            | SourceKind::Paint { color, .. }
            | SourceKind::RoomEdges { color, .. },
        ) => *color,
        _ => panic!("{id} has no room colour"),
    }
}

// Hold the inspector layout steady with a preview independent of room rendering.
fn set_test_preview(h: &mut Harness<'static, LumapApp>, id: &str) {
    use lumap_sources::{Frame, StaticSource};
    let sources = &mut h.state_mut().editor.sources;
    let frame = std::sync::Arc::new(Frame::solid(16, 16, [0, 0, 0, 255]));
    sources.insert(id.into(), Box::new(StaticSource(frame)));
    sources.poll_one(id);
    assert!(sources.frame(id).is_some());
    settle(h);
}

/// Right-clicks the colour button named `label`, scrolled into view.
fn colour_menu_on(h: &mut Harness<'static, LumapApp>, label: &str) {
    use super::context_menu_tests::right_click_at;
    h.get_by_role_and_label(Role::ColorWell, label)
        .scroll_to_me();
    h.run_steps(22);
    h.get_by_role_and_label(Role::ColorWell, label)
        .scroll_to_me();
    h.run_steps(22);
    let at = h
        .get_by_role_and_label(Role::ColorWell, label)
        .rect()
        .center();
    right_click_at(h, at);
}

#[test]
fn the_room_effect_paint_and_room_edges_colour_buttons_have_the_colour_menu() {
    use crate::editor::panels::param_menu::colour::{
        copied_colour_status, COPY_COLOUR_OSC, RESET_COLOUR,
    };
    use lumap_core::project::{Brush, PaintInput};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    // Keep the complete inspector in view while its controls change between sources.
    h.set_size(egui::vec2(1400.0, 1800.0));
    design_library(&mut h);

    // The room effect's Tint: Reset colour puts back the effect's own, and one undo takes
    // it back.
    let fx = h.state_mut().editor.add_source(SourceKind::Room {
        projector: "left".into(),
        effect: RoomEffect::Topography,
        color: [0.2, 0.4, 0.6, 0.8],
        speed: 1.0,
        text: String::new(),
        tuning: RoomTuning::default(),
    });
    h.state_mut().editor.selection = Selection::Source(fx.clone());
    settle(&mut h);
    // Render the source preview before measuring the button below it.
    set_test_preview(&mut h, &fx);
    colour_menu_on(&mut h, "Tint");
    assert!(h.query_by_label(COPY_COLOUR_OSC).is_some());
    h.get_by_label(RESET_COLOUR).click_accesskit();
    settle(&mut h);
    assert_eq!(colour_of(&h, &fx), RoomEffect::Topography.default_color());
    assert!(h.state_mut().editor.undo());
    let back = colour_of(&h, &fx);
    assert!(
        (back[0] - 0.2).abs() < 1e-6 && (back[3] - 0.8).abs() < 1e-6,
        "one undo gives all four parts back: {back:?}"
    );
    settle(&mut h);

    // Paint's Colour and the room edges' Line colour offer both items.
    let paint = h.state_mut().editor.add_source(SourceKind::Paint {
        projector: "left".into(),
        input: PaintInput::default(),
        brush: Brush::default(),
        color: [0.5; 4],
        size: 8.0,
        fade_seconds: 0.0,
    });
    let edges = h.state_mut().editor.add_source(SourceKind::RoomEdges {
        projector: "left".into(),
        color: [0.5; 4],
        speed: 1.0,
    });
    for (id, label) in [(paint, "Colour"), (edges, "Line colour")] {
        h.state_mut().editor.selection = Selection::Source(id.clone());
        settle(&mut h);
        set_test_preview(&mut h, &id);
        colour_menu_on(&mut h, label);
        assert!(h.query_by_label(RESET_COLOUR).is_some(), "{label}");
        h.get_by_label(COPY_COLOUR_OSC).click_accesskit();
        settle(&mut h);
        assert_eq!(
            h.state().editor.status,
            copied_colour_status(&id),
            "{label}"
        );
    }
}

/// Puts source `id` on the first wall of the show.
fn on_a_wall(h: &mut Harness<'static, LumapApp>, id: &str) {
    let editor = &mut h.state_mut().editor;
    assert!(editor.edit(|p| p.surfaces[0].source = id.to_string()));
}

#[test]
fn big_moment_now_is_a_button_on_effects_that_have_one() {
    use crate::editor::panels::steps::room::moment::NOW;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let arcs = h.state_mut().editor.add_source(room(RoomEffect::RoomArcs));
    h.state_mut().editor.selection = Selection::Source(arcs.clone());
    settle(&mut h);
    set_test_preview(&mut h, &arcs);
    // On no wall it says so, and the press goes nowhere.
    assert!(h
        .query_by_label_contains("Nothing on the wall shows this effect now")
        .is_some());
    click(&mut h, NOW);
    assert_eq!(h.state().editor.moments.asked_at(&arcs), None);

    on_a_wall(&mut h, &arcs);
    settle(&mut h);
    set_test_preview(&mut h, &arcs);
    let says = RoomEffect::RoomArcs.moment().unwrap();
    assert!(h.query_by_label(says).is_some(), "what will happen");
    let learn = format!("MIDI learn /source/{arcs}/moment");
    assert!(h.query_by_label(&learn).is_some());
    let steps = h.state().editor.history.undo_len();
    click(&mut h, NOW);
    let editor = &h.state().editor;
    assert!(editor.moments.asked_at(&arcs).is_some());
    assert_eq!(editor.history.undo_len(), steps, "nothing to undo");
    assert_eq!(editor.status, "The big moment is on its way.");

    // An effect with nothing of the kind has no button.
    let plain = RoomEffect::ALL.into_iter().find(|e| e.moment().is_none());
    if let Some(plain) = plain {
        let id = h.state_mut().editor.add_source(room(plain));
        h.state_mut().editor.selection = Selection::Source(id);
        settle(&mut h);
        assert!(h.query_by_label(NOW).is_none());
    }
}

#[test]
fn a_live_show_has_the_big_moments_and_the_key() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let arcs = h.state_mut().editor.add_source(room(RoomEffect::RoomArcs));
    on_a_wall(&mut h, &arcs);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    click(&mut h, "Big moment of Tesla arcs");
    assert!(h.state().editor.moments.asked_at(&arcs).is_some());
    // The key asks every effect on the wall, live too.
    h.state_mut().editor.moments = lumap_session::state::big_moment::Asked::default();
    h.key_press(Key::E);
    settle(&mut h);
    assert!(h.state().editor.moments.asked_at(&arcs).is_some());
    assert!(h.state().editor.show_mode);
}

#[test]
fn the_room_comes_apart_shows_its_own_settings_and_two_colours_only_when_asked() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.set_size(egui::vec2(1400.0, 1800.0));
    let id = h.state_mut().editor.add_source(room(RoomEffect::RoomApart));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);
    set_test_preview(&mut h, &id);
    for slider in [
        "How wild",
        "How many points",
        "Stays apart for",
        "Intensity",
    ] {
        assert!(
            h.query_by_role_and_label(Role::Slider, slider).is_some(),
            "{slider}"
        );
    }
    for param in ["wildness", "points", "apart_seconds", "room_colors"] {
        let learn = format!("MIDI learn /source/{id}/{param}");
        assert!(h.query_by_label(&learn).is_some(), "{learn}");
    }
    // With the room's own colours a tint would do nothing, so none is offered.
    assert!(h.query_by_label("Tint").is_none());
    assert!(h.query_by_label("Second colour").is_none());
    click(&mut h, "The room's own colours");
    assert!(!tuning_of(&h, &id).apart.room_colors);
    settle(&mut h);
    set_test_preview(&mut h, &id);
    for well in ["Tint", "Second colour"] {
        assert!(
            h.query_by_role_and_label(Role::ColorWell, well).is_some(),
            "{well}"
        );
    }
    assert!(h.state_mut().editor.undo());
    assert!(tuning_of(&h, &id).apart.room_colors, "one step back");
}

#[test]
fn fade_the_room_shows_its_four_controls_and_undoes_in_one_step() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.set_size(egui::vec2(1400.0, 1800.0));
    let id = h
        .state_mut()
        .editor
        .add_source(room(RoomEffect::FadeTheRoom));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);
    set_test_preview(&mut h, &id);
    assert!(h.query_by_label("Scan the room first").is_some());
    assert!(h.query_by_label("How far").is_some());
    for slider in ["Time to fade", "Light level"] {
        assert!(
            h.query_by_role_and_label(Role::Slider, slider).is_some(),
            "{slider}"
        );
    }
    assert!(h
        .query_by_role_and_label(Role::CheckBox, "People keep their colour")
        .is_some());
    for param in [
        "fade_stage",
        "fade_seconds",
        "fade_light_level",
        "people_keep_colour",
    ] {
        let learn = format!("MIDI learn /source/{id}/{param}");
        assert!(h.query_by_label(&learn).is_some(), "{learn}");
    }
    assert!(h.query_by_label("Tint").is_none());
    assert!(tuning_of(&h, &id).fade.people_keep_colour);
    click(&mut h, "People keep their colour");
    assert!(!tuning_of(&h, &id).fade.people_keep_colour);
    assert!(h.state_mut().editor.undo());
    assert!(tuning_of(&h, &id).fade.people_keep_colour, "one step back");
}

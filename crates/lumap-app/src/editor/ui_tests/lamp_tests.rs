//! The Room Lamp card's one Controller Lamp selector: four tiles over the stored lamp fields,
//! the Light Bridge's readiness banner, and shade chips that switch the lamp so they show.

use super::*;
use crate::editor::panels::steps::lamp_ui::{CHIP_SWITCHES, HOLD_SHADE, THROUGH_SHOWS, TILE_ALERT};
use egui_kittest::kittest::NodeT as _;
use lumap_core::game::{AmbientLampMode, ControllerLocation, LampEffect, LampMode};
use lumap_core::haptics::{LampChoice, LampTile};

fn lamp(h: &Harness<'static, LumapApp>) -> (LampMode, AmbientLampMode) {
    let lb = &h.state().editor.project.game.lightbar;
    (lb.lamp_mode, lb.ambient_lamp)
}

#[test]
fn the_four_tiles_round_trip_through_the_stored_lamp_fields() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    for tile in LampTile::ALL {
        assert!(h.query_by_label(tile.label()).is_some(), "{}", tile.label());
    }
    assert!(h.query_by_label("Priority").is_some());

    click(&mut h, "Ambient Glow");
    assert_eq!(lamp(&h), (LampMode::FollowShow, AmbientLampMode::Fixed));
    click(&mut h, "Solar Sun");
    assert_eq!(lamp(&h), (LampMode::FollowShow, AmbientLampMode::DayCycle));
    click(&mut h, THROUGH_SHOWS);
    assert_eq!(lamp(&h), (LampMode::Ambient, AmbientLampMode::DayCycle));

    click(&mut h, "Light Bridge");
    assert_eq!(lamp(&h), (LampMode::Ambient, AmbientLampMode::LightBridge));
    // Off, and the same press lights it the way it was.
    click(&mut h, "Lamp off");
    assert_eq!(lamp(&h).0, LampMode::Off);
    click(&mut h, "Lamp off");
    assert_eq!(lamp(&h), (LampMode::Ambient, AmbientLampMode::LightBridge));
    click(&mut h, "Lamp off");
    assert_eq!(lamp(&h).0, LampMode::Off);
    click(&mut h, "Follow Show");
    assert_eq!(lamp(&h), (LampMode::FollowShow, AmbientLampMode::Off));
    click(&mut h, HOLD_SHADE);
    assert_eq!(lamp(&h).0, LampMode::Manual);

    // Whatever a wire (OSC, the phone, the lab) stores reads back as one tile.
    h.state_mut().editor.project.game.lightbar.lamp_mode = LampMode::FollowShow;
    h.state_mut().editor.project.game.lightbar.ambient_lamp = AmbientLampMode::LightBridge;
    settle(&mut h);
    assert_eq!(
        LampChoice::from_config(&h.state().editor.project.game.lightbar).tile,
        LampTile::LightBridge
    );
    assert!(h.query_by_label(THROUGH_SHOWS).is_some());
    assert!(h.query_by_label(HOLD_SHADE).is_none());
}

#[test]
fn the_light_bridge_shows_its_readiness_until_the_controller_is_in_a_beam() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    click(&mut h, "Light Bridge");
    let pad = pads_tests::fake_pad(0, 0x11);
    h.state_mut().editor.set_pads(&[pad]);
    settle(&mut h);
    assert!(h
        .query_by_label("1. Controller OK -- 2. Locate in beam")
        .is_some());
    assert!(!h.state().editor.light_bridge_readiness().is_ready());
    // Not located: the lamp glows the steady ambient shade, not the orb's colours.
    let ambient_rgb = h.state().editor.project.game.lightbar.ambient_rgb;
    h.state_mut().editor.project.game.lightbar.lamp_mode = LampMode::Ambient;
    let (rgb, _, _) = h.state_mut().editor.eval_lamp(0.0);
    assert_eq!(rgb, ambient_rgb);

    h.state_mut().editor.project.game.controller_location = Some(ControllerLocation {
        camera_pos: [0.5, 0.5],
        projector: Some("left".into()),
        projector_pos: Some([0.6, 0.5]),
        stage_pos: [0.3, 0.5],
        surface_id: None,
        confidence: 0.95,
        by_hand: false,
    });
    settle(&mut h);
    assert!(h.state().editor.light_bridge_readiness().is_ready());
    assert!(h
        .query_by_label("1. Controller OK -- 2. In the beam")
        .is_some());
}

#[test]
fn a_shade_chip_the_ambient_glow_would_cover_switches_the_lamp_to_hold_it() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    click(&mut h, "Ambient Glow");
    click(&mut h, THROUGH_SHOWS);
    assert_eq!(lamp(&h), (LampMode::Ambient, AmbientLampMode::Fixed));
    assert!(h.query_by_label(CHIP_SWITCHES).is_some());

    let steps = h.state().editor.history.undo_len();
    click(&mut h, "Cyan");
    let lb = h.state().editor.project.game.lightbar;
    assert_eq!(lb.rgb, [56, 189, 248]);
    assert_eq!(lb.lamp_mode, LampMode::Manual);
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    // The colour now holds: the next frame shows it instead of overwriting it.
    let (rgb, _, _) = h.state_mut().editor.eval_lamp(0.0);
    assert_eq!(rgb, [56, 189, 248]);
    assert!(h.query_by_label(CHIP_SWITCHES).is_none());
}

#[test]
fn the_paced_breath_says_whether_it_follows_the_breath_pacer() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    let own = "Its own 5.5 s breath";
    let pacer = "Following the Breath pacer (coherent)";
    assert!(h.query_by_label(own).is_none(), "only under Paced breath");
    h.state_mut().editor.project.game.lightbar.effect = LampEffect::BreathSync;
    settle(&mut h);
    assert!(h.query_by_label(own).is_some());
    assert!(h.query_by_label(pacer).is_none());
    // A coherent Breath pacer shown on a surface: the lamp follows it, and says so.
    {
        let p = &mut h.state_mut().editor.project;
        let mut cfg =
            lumap_core::project::WidgetConfig::preset(lumap_core::project::WidgetKind::BreathPacer);
        cfg.mode = "coherent".into();
        p.sources.push(lumap_core::project::Source {
            id: "wall-pacer".into(),
            kind: lumap_core::project::SourceKind::Widget(cfg),
        });
        p.surfaces[0].source = "wall-pacer".into();
    }
    h.state_mut().editor.reload_sources();
    settle(&mut h);
    assert!(h.query_by_label(pacer).is_some());
    assert!(h.query_by_label(own).is_none());
}

#[test]
fn the_tile_alert_flash_can_be_switched_off() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    assert!(h.state().editor.project.game.lightbar.tile_alert);
    let steps = h.state().editor.history.undo_len();
    click(&mut h, TILE_ALERT);
    assert!(!h.state().editor.project.game.lightbar.tile_alert);
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    click(&mut h, TILE_ALERT);
    assert!(h.state().editor.project.game.lightbar.tile_alert);
}

#[test]
fn light_bridge_tile_description_matches_canonical_terms_list() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    let expected = crate::editor::panels::term_description("Light Bridge").unwrap();
    assert_eq!(LampTile::LightBridge.help(), expected);
    let tile = h.get_by_label("Light Bridge");
    assert_eq!(
        tile.accesskit_node().description().as_deref(),
        Some(expected)
    );
}

#[test]
fn cues_remember_each_lamp_and_storyboard_shows_the_count() {
    use lumap_core::game::ControllerRole;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Perform");
    click(&mut h, "Storyboard");

    // No lamps: cue card hides the badge.
    h.state_mut().panels.cue_name = "Empty".into();
    h.state_mut().panels.cue_fade = 0.0;
    settle(&mut h);
    click(&mut h, "Keep this look as a new cue");
    assert!(h.query_by_label("Also keeps 1 lamp").is_none());
    assert!(h.query_by_label("Also keeps 0 lamps").is_none());

    // One lamp set to blue: cue stores it and shows singular label.
    {
        let p = &mut h.state_mut().editor.project;
        p.game
            .set_pad_role("lamp-1", ControllerRole::RoomLamp, None);
        p.game.lamp_mut("lamp-1").rgb = Some([0, 0, 255]);
        p.game.lamp_mut("lamp-1").brightness = 80;
    }
    h.state_mut().panels.cue_name = "Blue".into();
    h.state_mut().panels.cue_fade = 0.0;
    settle(&mut h);
    click(&mut h, "Keep this look as a new cue");
    assert!(h.query_by_label("Also keeps 1 lamp").is_some());
    assert!(h.query_by_label("Also keeps 2 lamps").is_none());

    // Second lamp added: next cue stores both and shows plural label.
    {
        let p = &mut h.state_mut().editor.project;
        p.game
            .set_pad_role("lamp-2", ControllerRole::RoomLamp, None);
        p.game.lamp_mut("lamp-2").rgb = Some([0, 255, 0]);
    }
    h.state_mut().panels.cue_name = "Two".into();
    h.state_mut().panels.cue_fade = 0.0;
    settle(&mut h);
    click(&mut h, "Keep this look as a new cue");
    assert!(h.query_by_label("Also keeps 1 lamp").is_some());
    assert!(h.query_by_label("Also keeps 2 lamps").is_some());

    // Change lamp 1 and lamp 2, GO back to Blue: lamp 1 returns, lamp 2 is left alone.
    {
        let p = &mut h.state_mut().editor.project;
        p.game.lamp_mut("lamp-1").rgb = Some([255, 0, 0]);
        p.game.lamp_mut("lamp-1").brightness = 30;
        p.game.lamp_mut("lamp-2").rgb = Some([255, 255, 0]);
    }
    settle(&mut h);
    click(&mut h, "GO Blue");
    assert_eq!(
        h.state().editor.project.game.lamps[0].rgb,
        Some([0, 0, 255])
    );
    assert_eq!(h.state().editor.project.game.lamps[0].brightness, 80);
    assert_eq!(
        h.state().editor.project.game.lamps[1].rgb,
        Some([255, 255, 0])
    );
}

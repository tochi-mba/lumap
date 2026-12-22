#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::lamps::LightShape;
use lumap_core::params::ParamValue;
use lumap_core::project::{demo_project, Source, SourceKind};

/// The demo with a light on its left wall that the controllers match.
fn matched(shape: LightShape) -> Editor {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "lamp".into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    LightSettings {
        match_controllers: true,
        ..LightSettings::new(shape)
    }
    .write(&mut p, "lamp");
    p.surface_mut("wall-left").unwrap().source = "lamp".into();
    Editor::new(p, None)
}

fn hand(e: &mut Editor, t: f64) -> ([u8; 3], &'static str) {
    let (rgb, _, _) = e.eval_lamp(t);
    (rgb, e.game.lamp_owner)
}

#[test]
fn the_controllers_take_the_lights_colour_level_and_flicker() {
    let mut e = matched(LightShape::CandleGlow);
    let (first, owner) = hand(&mut e, 0.0);
    assert_eq!(owner, "Wall light");
    assert!(first[0] > first[1] && first[1] > first[2], "{first:?}");
    let levels: Vec<u8> = (0..60)
        .map(|i| hand(&mut e, f64::from(i) / 20.0).0[0])
        .collect();
    let (low, high) = (levels.iter().min().unwrap(), levels.iter().max().unwrap());
    assert!(high - low > 8, "it flickers: {levels:?}");
    // Turned down on the wall, turned down in the hand.
    assert!(e.set_param("/source/lamp/brightness", ParamValue::Number(0.3)));
    assert!(hand(&mut e, 0.0).0[0] < first[0] / 2);
}

#[test]
fn they_go_back_when_the_light_leaves_the_wall_and_return_with_it() {
    let mut e = matched(LightShape::Lamplight);
    assert_eq!(hand(&mut e, 0.0).1, "Wall light");
    assert!(e.set_param("/surface/wall-left/visible", ParamValue::Bool(false)));
    assert_eq!(e.light_match(), Some(MatchState::NotShown));
    assert_ne!(hand(&mut e, 0.1).1, "Wall light");
    assert!(e.set_param("/surface/wall-left/visible", ParamValue::Bool(true)));
    assert_eq!(hand(&mut e, 0.2).1, "Wall light");
    e.project.blackout = true;
    assert_eq!(hand(&mut e, 0.3).1, "Blackout");
}

#[test]
fn a_cue_that_sets_the_lamp_takes_it_until_it_is_given_back() {
    let mut e = matched(LightShape::Lamplight);
    assert_eq!(hand(&mut e, 0.0).1, "Wall light");
    assert!(e.set_param("/lightbar/r", ParamValue::Number(0.1)));
    assert_ne!(hand(&mut e, 0.1).1, "Wall light");
    assert_eq!(e.light_match(), Some(MatchState::Taken));
    // Put back as it was, it is still not the light's.
    assert!(e.undo());
    assert_ne!(hand(&mut e, 0.2).1, "Wall light");
    e.match_light_again();
    assert_eq!(hand(&mut e, 0.3).1, "Wall light");
    // The Room Lamp switched off stays off.
    e.game_settings(|g| g.lightbar.lamp_mode = LampMode::Off);
    assert_eq!(e.light_match(), Some(MatchState::LampOff));
    assert_eq!(hand(&mut e, 0.4).0, [0, 0, 0]);
}

#[test]
fn the_lights_hear_of_the_evening_and_of_reduced_motion() {
    let mut e = matched(LightShape::SoftWash);
    e.poll_sources(true);
    assert_eq!(e.sources.light_room().night_warmth, Some(0.0));
    let _ = e.set_night_mode(true);
    e.poll_sources(true);
    let warmth = e.sources.light_room().night_warmth.unwrap();
    // The same warmth the picture is tinted with.
    let laid = e.effective_project_for_night().unwrap().night_mode.warmth;
    assert!(
        warmth > 0.0 && (warmth - laid).abs() < 0.01,
        "{warmth} {laid}"
    );
    e.hold_lights_still(true);
    e.poll_sources(true);
    let room = e.sources.light_room();
    assert!(room.calm && room.night_warmth == Some(warmth));
}

#[test]
fn one_drag_over_several_lights_is_one_undo_step() {
    let mut e = matched(LightShape::Lamplight);
    e.edit(|p| {
        p.sources.push(Source {
            id: "second".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        LightSettings::new(LightShape::CandleGlow).write(p, "second");
    });
    let ids = ["lamp".to_string(), "second".to_string()];
    let steps = e.history.undo_len();
    for v in [0.8, 0.6, 0.4] {
        assert!(e.set_source_params(&ids, "brightness", &ParamValue::Number(v)));
    }
    e.commit();
    assert_eq!(e.history.undo_len(), steps + 1);
    let level = |e: &Editor, id: &str| {
        e.get_param(&format!("/source/{id}/brightness"))
            .and_then(|v| v.as_f64())
            .unwrap()
    };
    assert!((level(&e, "second") - 0.4).abs() < 1e-6);
    assert!(e.undo());
    for id in ["lamp", "second"] {
        assert!((level(&e, id) - 1.0).abs() < 1e-6);
    }
}

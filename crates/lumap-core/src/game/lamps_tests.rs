#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::super::{build_stage_kit, StageKit};
use super::*;
use crate::params::{ParamAddress, ParamPatch};
use crate::project::{demo_project, Project};

fn place(x: f64) -> ControllerLocation {
    ControllerLocation {
        camera_pos: [x, 0.5],
        projector: None,
        projector_pos: None,
        stage_pos: [x, 0.5],
        surface_id: Some("wall-left".into()),
        confidence: 0.9,
        by_hand: false,
    }
}

fn set(p: &mut Project, address: &str, value: ParamValue) -> bool {
    p.apply_patch(&ParamPatch {
        address: address.parse::<ParamAddress>().unwrap(),
        value,
    })
    .is_ok()
}

fn get(p: &Project, address: &str) -> Option<ParamValue> {
    p.get_param(&address.parse::<ParamAddress>().unwrap())
}

/// A show saved before there could be several lamps, word for word.
const OLD_SHOW: &str = r#"
schema_version = 2
name = "Old show"

[game]
enabled = true

[game.controller_location]
camera_pos = [0.25, 0.5]
projector = "left"
projector_pos = [0.4, 0.6]
stage_pos = [0.3, 0.5]
surface_id = "wall-left"
confidence = 0.8

[[game.controller_roles]]
id = "mac:aabbccddeeff"
role = "room_lamp"

[[game.controller_roles]]
id = "slot:1"
role = "player2"
"#;

#[test]
fn two_pads_that_changed_places_change_everything_back() {
    let mut g = GameConfig::default();
    g.set_pad_role("slot:0", ControllerRole::RoomLamp, None);
    g.lamp_mut("slot:0").rgb = Some([9, 8, 7]);
    g.set_pad_role("slot:1", ControllerRole::Player(2), None);
    g.swap_pads("slot:0", "slot:1");
    assert!(g.is_lamp("slot:1") && !g.is_lamp("slot:0"));
    assert_eq!(g.lamp("slot:1").and_then(|l| l.rgb), Some([9, 8, 7]));
    assert_eq!(g.lamp_number("slot:1"), Some(1));
    // With one that has no part, the lamp moves over and nothing is left behind.
    g.swap_pads("slot:1", "slot:3");
    assert!(g.is_lamp("slot:3") && g.lamp("slot:1").is_none());
    // Its own address is read at last.
    g.same_pad("slot:3", "mac:a");
    assert!(g.is_lamp("mac:a") && g.lamp("slot:3").is_none());
    assert_eq!(g.lamp("mac:a").and_then(|l| l.rgb), Some([9, 8, 7]));
    // One that has a part of its own keeps it.
    g.set_pad_role("slot:3", ControllerRole::Player(4), None);
    g.same_pad("slot:3", "mac:a");
    assert!(g.is_lamp("mac:a"));
    assert!(g.controller_roles.iter().all(|r| r.id != "slot:3"));
}

#[test]
fn a_show_from_before_opens_with_its_lamp_and_its_place() {
    let p = Project::from_toml(OLD_SHOW).unwrap();
    let g = &p.game;
    assert!(g.is_lamp("mac:aabbccddeeff") && !g.is_lamp("slot:1"));
    assert_eq!(g.lamp_number("mac:aabbccddeeff"), Some(1));
    let at = g.place_of("mac:aabbccddeeff").unwrap();
    assert_eq!(at.projector.as_deref(), Some("left"));
    assert_eq!(at.stage_pos, [0.3, 0.5]);
    let lamp = g.lamp("mac:aabbccddeeff").unwrap();
    assert_eq!((lamp.rgb, lamp.brightness, lamp.rumble), (None, 100, true));
    assert_eq!(g.controller_roles[1].role, ControllerRole::Player(2));
    // Engines that read one controller still find it.
    let kit = build_stage_kit(&p);
    assert_eq!(kit.controller_location.as_ref(), Some(at));
    assert!(kit.controller.located);
    // Saved and opened again, nothing moves.
    let again = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(again.game, p.game);
}

#[test]
fn a_show_with_one_controller_and_no_roles_keeps_its_place_where_it_was() {
    let text = OLD_SHOW.split("[[game.controller_roles]]").next().unwrap();
    let p = Project::from_toml(text).unwrap();
    assert!(p.game.lamps.is_empty() && !p.game.has_lamps());
    assert_eq!(p.game.first_place(), p.game.controller_location.as_ref());
    assert!(p.game.place_of("whichever pad it is").is_some());
    assert!(build_stage_kit(&p).lamps.is_empty());
}

#[test]
fn every_lamp_has_its_own_place_and_keeps_it_while_it_is_played_with() {
    let mut g = GameConfig::default();
    for (i, id) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
        g.set_pad_role(id, ControllerRole::RoomLamp, None);
        g.set_place(id, Some(place(f64::from(u8::try_from(i).unwrap()) / 10.0)));
    }
    assert_eq!(g.active_lamps().count(), 5);
    assert_eq!(g.place_of("d").unwrap().stage_pos, [0.3, 0.5]);
    // Picked up to play with: no lamp now, and nobody else's number changes.
    g.set_pad_role("a", ControllerRole::Player(1), None);
    assert_eq!(g.place_of("a"), None);
    assert_eq!(g.first_place().unwrap().stage_pos, [0.1, 0.5]);
    assert_eq!(g.active_lamps().next().unwrap().0, 2);
    // Put back: where it was.
    g.set_pad_role("a", ControllerRole::RoomLamp, None);
    assert_eq!(g.place_of("a").unwrap().stage_pos, [0.0, 0.5]);
    g.forget_pad("a");
    assert_eq!((g.lamp("a"), g.is_lamp("a")), (None, false));
    assert_eq!(g.places_mut().count(), 4);
}

#[test]
fn the_place_kept_for_the_one_controller_goes_with_it_and_to_nobody_else() {
    let located = GameConfig {
        controller_location: Some(place(0.7)),
        ..GameConfig::default()
    };
    // The located controller is made a lamp: its place is its own now.
    let mut same = located.clone();
    same.set_pad_role("a", ControllerRole::RoomLamp, Some("a"));
    assert_eq!(same.place_of("a").unwrap().stage_pos, [0.7, 0.5]);
    assert_eq!(same.controller_location, None);
    // Another one is made a lamp: it was never located, so it has no place yet.
    let mut other = located;
    other.set_pad_role("b", ControllerRole::RoomLamp, Some("a"));
    assert_eq!(other.place_of("b"), None);
    assert_eq!(other.first_place(), None);
    // With no lamp left, the controller that does everything is where it was.
    other.set_pad_role("b", ControllerRole::Player(2), Some("b"));
    assert_eq!(other.place_of("a").unwrap().stage_pos, [0.7, 0.5]);
    other.set_place("a", None);
    assert_eq!(other.first_place(), None);
}

#[test]
fn a_lamp_follows_the_room_until_it_has_a_colour_of_its_own() {
    let mut p = demo_project();
    for id in ["a", "b"] {
        p.game.set_pad_role(id, ControllerRole::RoomLamp, None);
    }
    let room = [200, 100, 50];
    assert_eq!(p.game.lamps[1].light(room, false), room);
    assert!(set(
        &mut p,
        "/game/lamp/2/rgb",
        ParamValue::Text("#0000ff".into())
    ));
    assert!(set(
        &mut p,
        "/game/lamp/2/brightness",
        ParamValue::Number(0.5)
    ));
    assert_eq!(p.game.lamps[1].light(room, false), [0, 0, 127]);
    assert_eq!(
        p.game.lamps[0].light(room, false),
        room,
        "only its own lamp"
    );
    assert_eq!(
        p.game.lamps[1].light(room, true),
        [0, 0, 0],
        "a blackout wins"
    );
    assert_eq!(
        get(&p, "/game/lamp/2/rgb"),
        Some(ParamValue::Text("#0000ff".into()))
    );
    assert_eq!(
        get(&p, "/game/lamp/2/follow"),
        Some(ParamValue::Bool(false))
    );
    assert!(set(&mut p, "/game/lamp/2/follow", ParamValue::Bool(true)));
    assert_eq!(p.game.lamps[1].rgb, None);
    assert!(set(&mut p, "/game/lamp/2/follow", ParamValue::Bool(false)));
    assert_eq!(p.game.lamps[1].rgb, Some(p.game.lightbar.rgb));
    assert!(set(
        &mut p,
        "/game/lamp/2/rgb",
        ParamValue::Text("room".into())
    ));
    assert_eq!(
        get(&p, "/game/lamp/2/rgb"),
        Some(ParamValue::Text("room".into()))
    );
    assert!(set(&mut p, "/game/lamp/1/rumble", ParamValue::Bool(false)));
    assert_eq!(
        get(&p, "/game/lamp/1/rumble"),
        Some(ParamValue::Bool(false))
    );
    assert_eq!(
        get(&p, "/game/lamp/2/brightness"),
        Some(ParamValue::Number(0.5))
    );
}

#[test]
fn a_lamp_address_that_means_nothing_is_refused() {
    let mut p = demo_project();
    p.game.set_pad_role("a", ControllerRole::RoomLamp, None);
    for (address, value) in [
        ("/game/lamp/0/rumble", ParamValue::Bool(true)),
        ("/game/lamp/2/rumble", ParamValue::Bool(true)),
        ("/game/lamp/one/rumble", ParamValue::Bool(true)),
        ("/game/lamp/1/wings", ParamValue::Bool(true)),
        ("/game/lamp/1/rgb", ParamValue::Text("not a colour".into())),
        ("/game/lamp/1/rgb", ParamValue::Number(1.0)),
        ("/game/lamp/1/rumble", ParamValue::Text("maybe".into())),
        ("/game/lamp/1/brightness", ParamValue::Text("bright".into())),
        ("/game/lamp/1/follow", ParamValue::Text("sometimes".into())),
    ] {
        let before = p.game.clone();
        assert!(!set(&mut p, address, value), "{address}");
        assert_eq!(p.game, before, "{address}");
    }
    assert_eq!(get(&p, "/game/lamp/0/rumble"), None);
    assert_eq!(get(&p, "/game/lamp/1/wings"), None);
}

#[test]
fn stage_json_lists_every_lamp_beside_the_first() {
    let mut p = demo_project();
    for (id, x) in [("a", None), ("b", Some(0.2)), ("c", Some(0.8))] {
        p.game.set_pad_role(id, ControllerRole::RoomLamp, None);
        p.game.set_place(id, x.map(place));
    }
    let kit = build_stage_kit(&p);
    let seen: Vec<(u32, bool, f32)> = kit
        .lamps
        .iter()
        .map(|l| (l.number, l.located, l.stage_x))
        .collect();
    assert_eq!(seen, [(1, false, 0.0), (2, true, 0.2), (3, true, 0.8)]);
    assert_eq!(kit.lamps[1].surface_id, "wall-left");
    assert!(
        (kit.controller.stage_x - 0.2).abs() < 1e-6,
        "the first located"
    );
    // A file from before has no list of lamps, and still reads.
    let mut json: serde_json::Value = serde_json::from_str(&kit.to_json_pretty().unwrap()).unwrap();
    json.as_object_mut().unwrap().remove("lamps");
    let old: StageKit = serde_json::from_value(json).unwrap();
    assert!(old.lamps.is_empty() && old.controller.located);
}

#[test]
fn a_place_says_whether_a_person_gave_it_and_an_older_show_was_found_by_the_camera() {
    let old = "camera_pos = [0.5, 0.5]\nprojector = \"left\"\nprojector_pos = [0.2, 0.3]\n\
               stage_pos = [0.1, 0.3]\nconfidence = 0.9\n";
    let read: ControllerLocation = toml::from_str(old).unwrap();
    assert!(!read.by_hand);
    let written = toml::to_string(&read).unwrap();
    assert!(!written.contains("by_hand"), "an older lumap reads it");
    let by_hand = ControllerLocation {
        by_hand: true,
        ..read
    };
    let written = toml::to_string(&by_hand).unwrap();
    let again: ControllerLocation = toml::from_str(&written).unwrap();
    assert_eq!(again, by_hand);
}

#[test]
fn forgetting_an_earlier_lamp_keeps_later_numbers_stable_across_save_and_add() {
    let mut p = demo_project();
    p.game.set_pad_role("a", ControllerRole::RoomLamp, None);
    p.game.set_pad_role("b", ControllerRole::RoomLamp, None);
    p.game.set_pad_role("c", ControllerRole::RoomLamp, None);
    assert_eq!(
        (
            p.game.lamp_number("a"),
            p.game.lamp_number("b"),
            p.game.lamp_number("c"),
        ),
        (Some(1), Some(2), Some(3))
    );
    // Forgetting "a" keeps "b" at #2 and "c" at #3; #1 is now vacant.
    p.game.forget_pad("a");
    assert_eq!(
        (
            p.game.lamp_number("a"),
            p.game.lamp_number("b"),
            p.game.lamp_number("c"),
        ),
        (None, Some(2), Some(3))
    );
    assert!(!set(
        &mut p,
        "/game/lamp/1/rgb",
        ParamValue::Text("#ff0000".into())
    ));
    assert!(set(
        &mut p,
        "/game/lamp/2/rgb",
        ParamValue::Text("#00ff00".into())
    ));
    assert!(set(
        &mut p,
        "/game/lamp/3/rgb",
        ParamValue::Text("#0000ff".into())
    ));
    assert_eq!(p.game.lamp("b").and_then(|l| l.rgb), Some([0, 255, 0]));
    assert_eq!(p.game.lamp("c").and_then(|l| l.rgb), Some([0, 0, 255]));
    // A new lamp "d" takes #4 instead of reusing forgotten #1.
    p.game.set_pad_role("d", ControllerRole::RoomLamp, None);
    assert_eq!(p.game.lamp_number("d"), Some(4));
    // Saving and reloading preserves pinned lamp numbers.
    let reloaded = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(reloaded.game.lamp_number("b"), Some(2));
    assert_eq!(reloaded.game.lamp_number("c"), Some(3));
    assert_eq!(reloaded.game.lamp_number("d"), Some(4));
    assert_eq!(
        reloaded.game.lamp("c").and_then(|l| l.rgb),
        Some([0, 0, 255])
    );
}

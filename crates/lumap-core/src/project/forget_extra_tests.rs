//! A delete reaching the tables kept in `extra`, on the same fixture the rename tests use.

use super::rewrite_extra_tests::{assert_gone, at, errors, every_reference_show, s, ODD_SHAPES};
use super::*;

/// The fixture show, its cue holding no values so a delete leaves nothing dangling in the
/// typed project either (the typed delete is not what these tests are about).
fn show() -> Project {
    let mut p = every_reference_show();
    p.cues[0].values.clear();
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    p
}

fn ids(p: &Project, path: &[&str]) -> Vec<String> {
    at(p, path)
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            t.get("id")
                .and_then(toml::Value::as_str)
                .unwrap()
                .to_string()
        })
        .collect()
}

fn strings(p: &Project, path: &[&str]) -> Vec<String> {
    at(p, path)
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

fn has(p: &Project, path: &[&str], key: &str) -> bool {
    at(p, path).get(key).is_some()
}

/// The surface delete the editor does, extra tables included.
fn delete_surface(p: &mut Project, id: &str) {
    p.surfaces.retain(|s| s.id != id);
    p.prune_groups();
    p.forget_extra_ids(IdKind::Surface, id);
}

const HELD: [&str; 2] = ["rules_held", "holds"];

fn cat<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<&'a str> {
    [a, b].concat()
}

#[test]
fn deleting_a_surface_clears_every_extra_table() {
    let mut p = show();
    delete_surface(&mut p, "wall-left");
    assert_gone(&p, "wall-left");
    assert_eq!(ids(&p, &["cast_rules", "rules"]), ["drop-2"]);
    assert_eq!(s(&p, &["cast_rules", "default_policy"]), "replace");
    let path = ["bedside_dock", "path_light", "surfaces"];
    assert_eq!(strings(&p, &path), ["logo"]);
    assert_eq!(strings(&p, &["sketchpad", "allowed_surfaces"]), ["logo"]);
    assert!(!has(&p, &["sketchpad"], "allow_guest_sketch"));
    assert!(ids(&p, &["sketchpad", "strokes"]).is_empty());
    assert_eq!(
        ids(&p, &["wall_buttons", "buttons"]),
        [
            "button-path",
            "button-cue",
            "button-param-output",
            "button-param-source",
            "button-param-cue",
            "button-blackout"
        ]
    );
    let path_button = ["wall_buttons", "buttons", "0", "action", "surfaces"];
    assert_eq!(strings(&p, &path_button), ["logo"]);
    assert!(has(&p, &["wall_buttons"], "cooldown_ms"));
    assert_eq!(s(&p, &["borrow_colour", "ring"]), "right");
    assert!(has(&p, &["borrow_colour"], "boost_pct"));
    assert_eq!(s(&p, &["surface_zones", "logo"]), "hall");
    assert!(ids(&p, &["soundboard_loops"]).is_empty());
    assert!(!has(&p, &["snow_dome", "grid"], "object"));
    assert!(has(&p, &["snow_dome", "grid"], "dome_scale"));
    let atmosphere = ["custom_atmospheres", "0"];
    assert_eq!(
        s(&p, &cat(&atmosphere, &["follower_pins", "slot-2"])),
        "logo"
    );
    assert!(!has(&p, &cat(&atmosphere, &["follower_pins"]), "slot-1"));
    assert!(ids(&p, &cat(&atmosphere, &["pieces"])).is_empty());
    assert_eq!(ids(&p, &cat(&atmosphere, &["owned_sources"])).len(), 6);
    assert_eq!(
        at(&p, &HELD).as_array().unwrap().len(),
        3,
        "no hold was started by a wall"
    );
    let changes = at(&p, &cat(&HELD, &["0", "changes"])).as_array().unwrap();
    let kinds: Vec<&str> = changes
        .iter()
        .map(|c| c["target"]["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["param", "ambient_snapshot", "blackout"]);
    assert_eq!(
        changes[2]["before"].as_str(),
        Some("a value from a newer build"),
        "a value of an unknown shape survives"
    );
    let snapshot = &changes[1]["before"]["snapshot"];
    assert!(snapshot["ambient"]["pieces"].as_array().unwrap().is_empty());
    assert_eq!(snapshot["owned_sources"].as_array().unwrap().len(), 1);
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    let saved = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(saved.extra, p.extra);
}

#[test]
fn deleting_a_source_clears_every_extra_table() {
    let mut p = show();
    // The editor refuses to delete a source a wall still shows, so the walls move off it first.
    for wall in &mut p.surfaces {
        if wall.source == "grid" {
            wall.source = "bars".into();
        }
    }
    p.sources.retain(|s| s.id != "grid");
    p.forget_extra_ids(IdKind::Source, "grid");
    assert_gone(&p, "grid");
    assert_eq!(strings(&p, &["borrow_colour_sources"]), ["bars"]);
    assert!(strings(&p, &["last_light_sources"]).is_empty());
    for key in ["solid_light", "hidden_strip_lights", "snow_dome"] {
        assert!(at(&p, &[key]).as_table().unwrap().is_empty(), "{key}");
    }
    assert!(!ids(&p, &["wall_buttons", "buttons"]).contains(&"button-param-source".into()));
    assert_eq!(ids(&p, &["wall_buttons", "buttons"]).len(), 8);
    let atmosphere = ["custom_atmospheres", "0"];
    assert!(ids(&p, &cat(&atmosphere, &["pieces"])).is_empty());
    assert_eq!(
        ids(&p, &cat(&atmosphere, &["owned_sources"])),
        [
            "ambient-room",
            "ambient-paint",
            "ambient-edges",
            "ambient-globe",
            "ambient-solid"
        ]
    );
    let snapshot = at(
        &p,
        &cat(&HELD, &["0", "changes", "2", "before", "snapshot"]),
    );
    assert!(snapshot["ambient"]["pieces"].as_array().unwrap().is_empty());
    assert!(snapshot["owned_sources"].as_array().unwrap().is_empty());
    assert_eq!(
        s(&p, &["surface_zones", "wall-left"]),
        "kitchen",
        "no wall changed"
    );
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
}

#[test]
fn deleting_an_output_clears_every_extra_table() {
    let mut p = show();
    let walls: Vec<String> = p
        .surfaces_for_output("left")
        .iter()
        .map(|s| s.id.clone())
        .collect();
    assert_eq!(walls, ["wall-left"]);
    p.outputs.retain(|o| o.id != "left");
    p.surfaces.retain(|s| s.output != "left");
    p.prune_groups();
    p.forget_extra_ids(IdKind::Output, "left");
    for wall in &walls {
        p.forget_extra_ids(IdKind::Surface, wall);
    }
    assert_gone(&p, "left");
    assert_gone(&p, "wall-left");
    assert!(at(&p, &["tool_stage_results"])
        .as_table()
        .unwrap()
        .is_empty());
    assert_eq!(
        ids(&p, &["custom_atmospheres", "0", "owned_sources"]),
        ["ambient-view", "ambient-globe", "ambient-solid"]
    );
    assert!(!ids(&p, &["wall_buttons", "buttons"]).contains(&"button-param-output".into()));
    let changes = at(&p, &cat(&HELD, &["0", "changes"])).as_array().unwrap();
    assert_eq!(changes.len(), 2, "the wall and the gamma change went");
    assert_eq!(
        changes[0]["target"]["kind"].as_str(),
        Some("ambient_snapshot")
    );
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
}

#[test]
fn deleting_a_cue_zone_or_viewpoint_clears_every_extra_table() {
    let mut p = show();
    p.cues.retain(|c| c.id != "intro");
    p.forget_extra_ids(IdKind::Cue, "intro");
    assert_gone(&p, "intro");
    let buttons = ids(&p, &["wall_buttons", "buttons"]);
    assert_eq!(buttons.len(), 7);
    assert!(!buttons.contains(&"button-cue".into()));
    assert!(!buttons.contains(&"button-param-cue".into()));
    assert_eq!(
        ids(&p, &["room_shortcuts"]),
        ["shortcut-blackout", "shortcut-loose"]
    );
    let rules = |p: &Project| -> Vec<String> {
        at(p, &HELD)
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["rule_id"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(rules(&p), ["zone-rule", "empty-rule"]);

    p.camera.zones.retain(|z| z.id != "doorway");
    p.forget_extra_ids(IdKind::Zone, "doorway");
    assert_gone(&p, "doorway");
    assert_eq!(rules(&p), ["empty-rule"]);
    assert!(!at(&p, &["rules_held", "rule_blackout"]).as_bool().unwrap());

    p.viewpoints.retain(|v| v.id != "sofa");
    p.forget_extra_ids(IdKind::Viewpoint, "sofa");
    assert_gone(&p, "sofa");
    assert_eq!(
        ids(&p, &["custom_atmospheres", "0", "owned_sources"]),
        [
            "ambient-view",
            "ambient-room",
            "ambient-paint",
            "ambient-edges",
            "ambient-solid"
        ]
    );
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
}

#[test]
fn a_delete_follows_owned_sources_and_lists_it_empties() {
    let mut p = demo_project();
    p.extra = r#"
        [sketchpad]
        allow_guest_sketch = true
        allowed_surfaces = ["wall-left"]

        [bedside_dock.path_light]
        surfaces = ["wall-left"]

        [wall_buttons]
        buttons = [
            { id = "gone", surface_id = "logo", action = { kind = "path_light", surfaces = ["wall-left"] } },
            { id = "kept", surface_id = "logo", action = { kind = "path_light", surfaces = ["logo"] } },
        ]

        [[custom_atmospheres]]
        id = "evening"

        [[custom_atmospheres.owned_sources]]
        id = "room-1"
        kind = "room"
        projector = "left"

        [[custom_atmospheres.owned_sources]]
        id = "view-1"
        kind = "room_view"
        content = "room-1"

        [[custom_atmospheres.pieces]]
        id = "on-the-view"
        surface = "logo"
        source = "view-1"

        [[custom_atmospheres.pieces]]
        id = "on-bars"
        surface = "logo"
        source = "bars"
        layers = [{ id = "view-layer", source = "view-1" }, { id = "bars-layer", source = "bars" }]
    "#
    .parse::<toml::Table>()
    .unwrap();
    delete_surface(&mut p, "wall-left");
    // Guests could draw on that wall alone; an empty list would let them draw on every wall.
    assert_eq!(
        at(&p, &["sketchpad", "allow_guest_sketch"]).as_bool(),
        Some(false)
    );
    assert!(strings(&p, &["sketchpad", "allowed_surfaces"]).is_empty());
    assert!(strings(&p, &["bedside_dock", "path_light", "surfaces"]).is_empty());
    assert_eq!(ids(&p, &["wall_buttons", "buttons"]), ["kept"]);

    p.forget_extra_ids(IdKind::Output, "left");
    let atmosphere = ["custom_atmospheres", "0"];
    assert!(ids(&p, &cat(&atmosphere, &["owned_sources"])).is_empty());
    assert_eq!(ids(&p, &cat(&atmosphere, &["pieces"])), ["on-bars"]);
    assert_eq!(
        ids(&p, &cat(&atmosphere, &["pieces", "0", "layers"])),
        ["bars-layer"]
    );
    assert_gone(&p, "view-1");
    assert_gone(&p, "room-1");
}

#[test]
fn a_delete_leaves_tables_of_an_unexpected_shape_alone() {
    let mut p = demo_project();
    p.extra = ODD_SHAPES.parse::<toml::Table>().unwrap();
    let mut expected = p.extra.clone();
    for (kind, id) in [
        (IdKind::Surface, "wall-left"),
        (IdKind::Source, "grid"),
        (IdKind::Output, "left"),
        (IdKind::Cue, "intro"),
        (IdKind::Zone, "doorway"),
        (IdKind::Viewpoint, "sofa"),
    ] {
        p.forget_extra_ids(kind, id);
    }
    // The one entry of the right shape among them is the only change.
    expected
        .get_mut("last_light_sources")
        .and_then(toml::Value::as_array_mut)
        .unwrap()
        .remove(1);
    assert_eq!(p.extra, expected);
}

#[test]
fn forgetting_an_id_nothing_names_changes_nothing() {
    let mut p = show();
    let before = p.extra.clone();
    for kind in [
        IdKind::Surface,
        IdKind::Source,
        IdKind::Output,
        IdKind::Cue,
        IdKind::Zone,
        IdKind::Viewpoint,
    ] {
        p.forget_extra_ids(kind, "nothing-is-called-this");
    }
    assert_eq!(p.extra, before);
}
